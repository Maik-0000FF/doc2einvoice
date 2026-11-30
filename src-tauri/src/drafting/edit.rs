// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Changing a draft at one place: setting a value, removing what stands
//! there, and bringing back what was read.
//!
//! A change names a place, a business term at the occurrences of the groups
//! it stands in, not a single entry. The value of the user takes the place of
//! everything that stood there: two values found for the same term are both
//! replaced, and a place that held nothing is filled the same way. What was
//! read is set aside the first time a place is changed and kept beside the
//! draft, to be shown and brought back, never to be made into an invoice.
//!
//! Only what names no place of a draft is refused here. Whether a value is
//! valid is decided by the conversion alone, so that a value typed and a
//! value read are checked the same way.

use std::mem;

use doc2einvoice_model::{Entry, Misplacement, Occurrence, Origin, Scheme, stands_at};

use super::session::Held;

/// The most characters a value, the identifier of its scheme or the version
/// of its scheme may have. The standard sets no length for most terms, the
/// notes of an invoice among them; this only keeps a whole document pasted
/// by mistake out of a draft. Characters are counted, not bytes, so that an
/// umlaut counts once.
pub const VALUE_LIMIT: usize = 10_000;

/// A place of a draft: a business term at the occurrences of the repeatable
/// groups named, outermost first. The form shows one field for each.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Slot {
    /// The number of the business term.
    pub term: u16,
    /// The occurrences of the repeatable groups, outermost first.
    pub within: Vec<Occurrence>,
}

impl Slot {
    /// Whether an entry stands at this place.
    fn holds(&self, entry: &Entry) -> bool {
        entry.term == self.term && entry.within == self.within
    }
}

/// What the user does at a place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// The value of the user takes the place of what stands there.
    Set {
        /// The value as text, in the form a draft writes its data type in.
        text: String,
        /// The scheme an identifier is formed after, if it states one.
        scheme: Option<Scheme>,
    },
    /// Nothing stands there any more: the value does not belong into the
    /// invoice.
    Remove,
    /// What was read there stands there again.
    Restore,
}

/// Why a change was not made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditError {
    /// The number is no business term of the standard.
    UnknownTerm,
    /// The term does not stand at the occurrences named.
    Misplaced,
    /// The value or its scheme has more characters than are taken.
    TooLong {
        /// The most characters taken.
        limit: usize,
    },
    /// Nothing stands at the place, and nothing was read there.
    NothingThere,
    /// The place was not changed, so there is nothing to bring back.
    NothingToRestore,
}

impl From<Misplacement> for EditError {
    fn from(misplacement: Misplacement) -> Self {
        match misplacement {
            Misplacement::UnknownTerm => Self::UnknownTerm,
            Misplacement::Misplaced => Self::Misplaced,
        }
    }
}

/// A place after a change, as the core holds it.
#[derive(Debug, Clone, PartialEq)]
pub struct SlotState {
    /// The revision of the draft after the change.
    pub revision: u64,
    /// What stands at the place now, as it is made into an invoice.
    pub entries: Vec<Entry>,
    /// What stood there before the user first changed it, if the user did:
    /// the values read, or none if the place held nothing. A value of the
    /// user was found on no page; where its place is marked on a page is
    /// told by these.
    pub read: Option<Vec<Entry>>,
}

/// Makes a change at a place of a draft and answers what stands there then.
///
/// | Change                                                    | Answer                                         |
/// |-----------------------------------------------------------|------------------------------------------------|
/// | set, the term stands at the place, any text               | the value of the user alone, what was read set aside |
/// | set where two values were read                            | both set aside, the value of the user alone    |
/// | set where nothing was read                                | the value of the user; set aside: nothing      |
/// | set a second time                                         | the second value; set aside: still what was read |
/// | set the value that stands there already                   | the same, the revision does not count          |
/// | set, empty text or only spaces                            | taken: the conversion names it blank           |
/// | set, text in another form (`21.11.2026`)                  | taken as it is: the conversion names it        |
/// | set, a scheme for a term that has none                    | taken: the conversion names it                 |
/// | set, an occurrence far beyond the last one                | taken: the conversion names the gap            |
/// | set, a number that is no term (0, 4, 9999)                | refused: unknown term                          |
/// | set, the term does not stand at the occurrences named     | refused: misplaced                             |
/// | set, text over the limit, counted in characters           | refused: too long                              |
/// | set, identifier or version of the scheme over the limit   | refused: too long                              |
/// | remove where values were read                             | nothing stands there, what was read set aside  |
/// | remove a value read at a place its term cannot stand at   | removed: removing checks no place              |
/// | remove after set                                          | nothing stands there, what was read still set aside |
/// | remove twice                                              | the same; the revision does not count          |
/// | remove where nothing stands and nothing was read          | refused: nothing there                         |
/// | restore after set or remove                               | what was read stands there again               |
/// | restore after set where nothing was read                  | nothing stands there                           |
/// | restore after setting twice                               | what was read, not the first value of the user |
/// | restore where nothing was changed                         | refused: nothing to restore                    |
///
/// The revision counts only a change of what stands at the place or of what
/// is set aside for it. A refused change changes nothing.
///
/// # Errors
///
/// Returns the [`EditError`] that says why the change was not made.
pub fn apply(held: &mut Held, slot: &Slot, change: Change) -> Result<SlotState, EditError> {
    let before = state_at(held, slot);
    match change {
        Change::Set { text, scheme } => {
            stands_at(slot.term, &slot.within)?;
            within_limit(&text)?;
            if let Some(scheme) = &scheme {
                within_limit(&scheme.identifier)?;
                if let Some(version) = &scheme.version {
                    within_limit(version)?;
                }
            }
            set_aside(held, slot);
            let entry =
                Entry::new(slot.term, text, Origin::User).in_occurrences(slot.within.clone());
            held.draft.entries.push(match scheme {
                Some(scheme) => entry.formed_after(scheme),
                None => entry,
            });
        }
        Change::Remove => {
            if before == (Vec::new(), None) {
                return Err(EditError::NothingThere);
            }
            set_aside(held, slot);
        }
        Change::Restore => {
            let read = held.read.remove(slot).ok_or(EditError::NothingToRestore)?;
            let _users = take_out(held, slot);
            held.draft.entries.extend(read);
        }
    }
    let (entries, read) = state_at(held, slot);
    if (&entries, &read) != (&before.0, &before.1) {
        held.revision = held.revision.saturating_add(1);
    }
    Ok(SlotState {
        revision: held.revision,
        entries,
        read,
    })
}

/// What stands at a place and what is set aside for it.
fn state_at(held: &Held, slot: &Slot) -> (Vec<Entry>, Option<Vec<Entry>>) {
    let entries = held
        .draft
        .entries
        .iter()
        .filter(|entry| slot.holds(entry))
        .cloned()
        .collect();
    (entries, held.read.get(slot).cloned())
}

/// Takes what stands at a place out of the draft. The other entries keep
/// their order.
fn take_out(held: &mut Held, slot: &Slot) -> Vec<Entry> {
    let (taken, kept) = mem::take(&mut held.draft.entries)
        .into_iter()
        .partition(|entry| slot.holds(entry));
    held.draft.entries = kept;
    taken
}

/// Takes what stands at a place out of the draft and, the first time the
/// place is changed, sets it aside as what was read there. Later it is a
/// value of the user and goes.
fn set_aside(held: &mut Held, slot: &Slot) {
    let taken = take_out(held, slot);
    held.read.entry(slot.clone()).or_insert(taken);
}

/// Whether a text has no more characters than are taken.
fn within_limit(text: &str) -> Result<(), EditError> {
    if text.chars().count() > VALUE_LIMIT {
        Err(EditError::TooLong { limit: VALUE_LIMIT })
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use doc2einvoice_model::{
        Draft, Entry, Location, Occurrence, Origin, Scheme, UNASSIGNED_TERMS, bg, bt,
    };

    use super::{Change, EditError, Slot, SlotState, VALUE_LIMIT, apply};
    use crate::drafting::session::{FIRST_REVISION, Held};

    fn at(group: u16, index: usize) -> Occurrence {
        Occurrence { group, index }
    }

    fn slot(term: u16, within: &[Occurrence]) -> Slot {
        Slot {
            term,
            within: within.to_vec(),
        }
    }

    /// A value found on the first page.
    fn read(term: u16, within: &[Occurrence], text: &str) -> Entry {
        Entry::new(term, text, Origin::Rule)
            .in_occurrences(within.to_vec())
            .found_at(Some(Location {
                page: 0,
                left: 1.0,
                top: 2.0,
                right: 3.0,
                bottom: 4.0,
            }))
    }

    fn users(term: u16, within: &[Occurrence], text: &str) -> Entry {
        Entry::new(term, text, Origin::User).in_occurrences(within.to_vec())
    }

    fn held(entries: Vec<Entry>) -> Held {
        Held::read_from("invoice.pdf".to_owned(), Draft { entries })
    }

    fn set(text: &str) -> Change {
        Change::Set {
            text: text.to_owned(),
            scheme: None,
        }
    }

    fn state(revision: u64, entries: Vec<Entry>, read: Option<Vec<Entry>>) -> SlotState {
        SlotState {
            revision,
            entries,
            read,
        }
    }

    const LINE: Occurrence = Occurrence {
        group: bg::LINE,
        index: 0,
    };

    #[test]
    fn a_value_set_takes_the_place_of_what_was_read() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let found = read(bt::INVOICE_NUMBER, &[], "RE-1");
        let buyer = read(bt::BUYER_NAME, &[], "Buyer");
        let mut held = held(vec![found.clone(), buyer.clone()]);

        assert_eq!(
            apply(&mut held, &number, set("RE-2")),
            Ok(state(
                1,
                vec![users(bt::INVOICE_NUMBER, &[], "RE-2")],
                Some(vec![found])
            ))
        );
        // Another place is left as it was.
        assert!(held.draft.entries.contains(&buyer));
    }

    #[test]
    fn a_value_set_takes_the_place_of_two_values_read() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let first = read(bt::INVOICE_NUMBER, &[], "RE-1");
        let second = read(bt::INVOICE_NUMBER, &[], "RE-7");
        let mut held = held(vec![first.clone(), second.clone()]);

        assert_eq!(
            apply(&mut held, &number, set("RE-1")),
            Ok(state(
                1,
                vec![users(bt::INVOICE_NUMBER, &[], "RE-1")],
                Some(vec![first, second])
            ))
        );
    }

    #[test]
    fn a_value_set_where_nothing_was_read_fills_the_place() {
        let name = slot(bt::ITEM_NAME, &[LINE]);
        let mut held = held(Vec::new());

        assert_eq!(
            apply(&mut held, &name, set("Item")),
            Ok(state(
                1,
                vec![users(bt::ITEM_NAME, &[LINE], "Item")],
                Some(Vec::new())
            ))
        );
    }

    #[test]
    fn a_value_set_twice_keeps_what_was_read_aside() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let found = read(bt::INVOICE_NUMBER, &[], "RE-1");
        let mut held = held(vec![found.clone()]);
        let _first = apply(&mut held, &number, set("RE-2"));

        assert_eq!(
            apply(&mut held, &number, set("RE-3")),
            Ok(state(
                2,
                vec![users(bt::INVOICE_NUMBER, &[], "RE-3")],
                Some(vec![found.clone()])
            ))
        );
        // The same value again changes nothing and is not counted.
        assert_eq!(
            apply(&mut held, &number, set("RE-3")),
            Ok(state(
                2,
                vec![users(bt::INVOICE_NUMBER, &[], "RE-3")],
                Some(vec![found])
            ))
        );
    }

    #[test]
    fn a_value_is_taken_as_it_is_typed() {
        let scheme = Scheme {
            identifier: "0088".to_owned(),
            version: None,
        };
        let cases = [
            (bt::INVOICE_ISSUE_DATE, "", None),
            (bt::INVOICE_ISSUE_DATE, "   ", None),
            (bt::INVOICE_ISSUE_DATE, "21.11.2026", None),
            (bt::INVOICE_NUMBER, "RE-1", Some(scheme)),
        ];
        for (term, text, scheme) in cases {
            let place = slot(term, &[]);
            let mut held = held(Vec::new());
            let change = Change::Set {
                text: text.to_owned(),
                scheme: scheme.clone(),
            };

            let expected = users(term, &[], text);
            let expected = match scheme {
                Some(scheme) => expected.formed_after(scheme),
                None => expected,
            };
            assert_eq!(
                apply(&mut held, &place, change),
                Ok(state(1, vec![expected], Some(Vec::new()))),
                "{text:?}"
            );
        }
    }

    #[test]
    fn an_occurrence_far_beyond_the_last_is_taken() {
        let far = [at(bg::LINE, 10_000)];
        let mut held = held(vec![read(bt::ITEM_NAME, &[LINE], "Item")]);

        assert!(apply(&mut held, &slot(bt::ITEM_NAME, &far), set("Far")).is_ok());
    }

    #[test]
    fn a_value_is_set_only_where_its_term_can_stand() {
        let refused = [
            (slot(0, &[]), EditError::UnknownTerm),
            (slot(UNASSIGNED_TERMS[0], &[]), EditError::UnknownTerm),
            (slot(9_999, &[]), EditError::UnknownTerm),
            (slot(bt::INVOICE_NUMBER, &[LINE]), EditError::Misplaced),
            (slot(bt::ITEM_NAME, &[]), EditError::Misplaced),
            (
                slot(bt::ITEM_NAME, &[at(bg::VAT_BREAKDOWN, 0)]),
                EditError::Misplaced,
            ),
            (
                slot(bt::ITEM_ATTRIBUTE_NAME, &[at(bg::ITEM_ATTRIBUTE, 0), LINE]),
                EditError::Misplaced,
            ),
        ];
        for (place, error) in refused {
            let mut held = held(Vec::new());

            assert_eq!(apply(&mut held, &place, set("x")), Err(error), "{place:?}");
            assert_eq!(held.draft.entries, []);
            assert_eq!(held.revision, FIRST_REVISION);
        }
    }

    #[test]
    fn a_value_is_taken_up_to_the_limit_in_characters() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let too_long = Err(EditError::TooLong { limit: VALUE_LIMIT });
        let at_limit = "ä".repeat(VALUE_LIMIT);
        let over = "a".repeat(VALUE_LIMIT + 1);
        let scheme = |identifier: &str, version: Option<&str>| Change::Set {
            text: "RE-1".to_owned(),
            scheme: Some(Scheme {
                identifier: identifier.to_owned(),
                version: version.map(str::to_owned),
            }),
        };

        assert!(apply(&mut held(Vec::new()), &number, set(&at_limit)).is_ok());
        assert_eq!(apply(&mut held(Vec::new()), &number, set(&over)), too_long);
        assert_eq!(
            apply(&mut held(Vec::new()), &number, scheme(&over, None)),
            too_long
        );
        assert_eq!(
            apply(&mut held(Vec::new()), &number, scheme("0088", Some(&over))),
            too_long
        );
    }

    #[test]
    fn removing_sets_aside_what_stands_there() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let found = read(bt::INVOICE_NUMBER, &[], "RE-1");
        let mut held = held(vec![found.clone()]);

        assert_eq!(
            apply(&mut held, &number, Change::Remove),
            Ok(state(1, Vec::new(), Some(vec![found.clone()])))
        );
        // Removing again changes nothing and is not counted.
        assert_eq!(
            apply(&mut held, &number, Change::Remove),
            Ok(state(1, Vec::new(), Some(vec![found])))
        );
    }

    #[test]
    fn removing_after_setting_keeps_what_was_read_aside() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let found = read(bt::INVOICE_NUMBER, &[], "RE-1");
        let mut held = held(vec![found.clone()]);
        let _set = apply(&mut held, &number, set("RE-2"));

        assert_eq!(
            apply(&mut held, &number, Change::Remove),
            Ok(state(2, Vec::new(), Some(vec![found])))
        );
    }

    #[test]
    fn a_value_read_where_its_term_cannot_stand_can_be_removed() {
        let misplaced = [
            read(bt::INVOICE_NUMBER, &[LINE], "RE-1"),
            read(bt::ITEM_NAME, &[], "Item"),
            read(UNASSIGNED_TERMS[0], &[], "x"),
        ];
        for entry in misplaced {
            let place = slot(entry.term, &entry.within);
            let mut held = held(vec![entry.clone()]);

            assert_eq!(
                apply(&mut held, &place, Change::Remove),
                Ok(state(1, Vec::new(), Some(vec![entry.clone()]))),
                "{entry:?}"
            );
        }
    }

    #[test]
    fn nothing_is_removed_where_nothing_stands() {
        let mut held = held(vec![read(bt::INVOICE_NUMBER, &[], "RE-1")]);

        assert_eq!(
            apply(&mut held, &slot(bt::BUYER_NAME, &[]), Change::Remove),
            Err(EditError::NothingThere)
        );
        assert_eq!(held.revision, FIRST_REVISION);
    }

    #[test]
    fn restoring_brings_back_what_was_read() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let found = read(bt::INVOICE_NUMBER, &[], "RE-1");
        for changes in [
            vec![set("RE-2")],
            vec![Change::Remove],
            vec![set("RE-2"), set("RE-3")],
            vec![set("RE-2"), Change::Remove],
        ] {
            let mut held = held(vec![found.clone()]);
            let count = u64::try_from(changes.len()).unwrap_or(u64::MAX);
            for change in changes {
                let _changed = apply(&mut held, &number, change);
            }

            assert_eq!(
                apply(&mut held, &number, Change::Restore),
                Ok(state(count + 1, vec![found.clone()], None))
            );
            assert!(held.read.is_empty());
        }
    }

    #[test]
    fn restoring_a_place_where_nothing_was_read_empties_it() {
        let name = slot(bt::ITEM_NAME, &[LINE]);
        let mut held = held(Vec::new());
        let _set = apply(&mut held, &name, set("Item"));

        assert_eq!(
            apply(&mut held, &name, Change::Restore),
            Ok(state(2, Vec::new(), None))
        );
        assert_eq!(held.draft.entries, []);
    }

    #[test]
    fn nothing_is_restored_where_nothing_was_changed() {
        let mut held = held(vec![read(bt::INVOICE_NUMBER, &[], "RE-1")]);

        assert_eq!(
            apply(&mut held, &slot(bt::INVOICE_NUMBER, &[]), Change::Restore),
            Err(EditError::NothingToRestore)
        );
        assert_eq!(held.revision, FIRST_REVISION);
    }
}
