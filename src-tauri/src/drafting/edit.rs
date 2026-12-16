// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Changing a draft at one place: setting a value, removing what stands
//! there, bringing back what was read, and adding a place to fill.
//!
//! A change names a place, a business term at the occurrences of the groups
//! it stands in, not a single entry. The value of the user takes the place of
//! everything that stood there: two values found for the same term are both
//! replaced, and a place that held nothing is filled the same way. What was
//! read is set aside the first time a place is changed and kept beside the
//! draft, to be shown and brought back, never to be made into an invoice.
//!
//! Removing takes a place out of the invoice and out of the form. What was
//! read there stays set aside: the place is offered to add again, and what
//! was read is brought back there. A value the user typed goes with the
//! place. The text of a value is emptied in its field, by setting it.
//!
//! A place the user adds holds nothing: it is kept beside the draft as well,
//! and shown empty until a value is set there or it is removed.
//!
//! The last occurrence of a repeatable group, such as an invoice line added
//! by mistake, is discarded whole where nothing was read in it: no other
//! occurrence changes its count then, and nothing found on a page is lost.
//!
//! Only what names no place of a draft is refused here. Whether a value is
//! valid is decided by the conversion alone, so that a value typed and a
//! value read are checked the same way.

use std::mem;

use doc2einvoice_model::{
    Entry, Misplacement, Occurrence, Origin, ProblemKind, Scheme, check_value, repeatable_groups,
    stands_at, term_by_number,
};

use super::conversion::invoice_profile;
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
    /// The place is shown empty, for the user to fill: a term nothing was
    /// found for.
    Add,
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
    /// A later occurrence of the group holds something: discarding this one
    /// would leave a gap in their count.
    NotLast,
    /// Something was read in the occurrence: what was found on a page is
    /// removed place by place, so that it can be brought back.
    ReadThere,
    /// The value is not one the conversion takes, for the reason given: the
    /// draft keeps what stood there.
    Invalid(ProblemKind),
}

impl From<Misplacement> for EditError {
    fn from(misplacement: Misplacement) -> Self {
        match misplacement {
            Misplacement::UnknownTerm => Self::UnknownTerm,
            Misplacement::Misplaced => Self::Misplaced,
        }
    }
}

/// Makes a change at a place of a draft.
///
/// | Change                                                    | Afterwards                                     |
/// |-----------------------------------------------------------|------------------------------------------------|
/// | set, the term stands at the place, any text               | the value of the user alone, what was read set aside |
/// | set where two values were read                            | both set aside, the value of the user alone    |
/// | set where nothing was read                                | the value of the user; set aside: nothing      |
/// | set a second time                                         | the second value; set aside: still what was read |
/// | set the value that stands there already                   | the same, the revision does not count          |
/// | set, empty text (the field emptied), values were read     | nothing stands there, what was read set aside; the place added, so it stays shown |
/// | set, empty text, only typed there before                  | nothing stands there, nothing set aside; the place added |
/// | set, only spaces                                          | refused: invalid, blank; the draft keeps what stood there |
/// | set, text in another form (`21.11.2026`)                  | refused: invalid, not a date ([`check_value`]) |
/// | set, a scheme for a term that has none                    | refused: invalid, scheme not allowed           |
/// | set, a value given by the profile (BT-24)                 | refused: invalid, given by the profile         |
/// | set, an occurrence far beyond the last one                | taken: the conversion names the gap            |
/// | set, a number that is no term (0, 4, 9999)                | refused: unknown term                          |
/// | set, the term does not stand at the occurrences named     | refused: misplaced                             |
/// | set, text over the limit, counted in characters           | refused: too long                              |
/// | set, identifier or version of the scheme over the limit   | refused: too long                              |
/// | remove where values were read                             | nothing stands there, what was read set aside: the place goes from the form |
/// | remove a value read at a place its term cannot stand at   | removed: removing checks no place              |
/// | remove after set, values were read before                 | nothing stands there, what was read still set aside |
/// | remove after set, nothing was read before                 | nothing stands there, nothing set aside        |
/// | remove twice                                              | the same; the revision does not count          |
/// | remove where nothing stands and nothing was read          | refused: nothing there                         |
/// | restore after set or remove                               | what was read stands there again               |
/// | restore after set where nothing was read                  | nothing stands there                           |
/// | restore after setting twice                               | what was read, not the first value of the user |
/// | restore where nothing was changed                         | refused: nothing to restore                    |
/// | add where nothing stands and nothing is set aside         | added: shown empty                             |
/// | add twice                                                 | the same; the revision does not count          |
/// | add where values stand                                    | nothing changes: the place is shown already    |
/// | add where what was read was removed (it is set aside)     | added: shown empty again, what was read still set aside, to be brought back |
/// | add where the place is shown empty only for a value the conversion lacks | added like any empty place: removing it takes only that away, and it stays shown while the value is lacking |
/// | add, an occurrence far beyond the last one                | added: the conversion names the gap once it is filled |
/// | add, a number that is no term (0, 4, 9999)                | refused: unknown term                          |
/// | add, the term does not stand at the occurrences named     | refused: misplaced                             |
/// | set at an added place                                     | the value of the user; still added             |
/// | remove at an added place, with a value or without         | gone: not added, the value of the user with it |
/// | remove at a place added again, what was read brought back | what was read set aside again: none of it is lost |
/// | restore at an added place after set, values were read     | what was read stands there; no more added      |
/// | restore at an added place after set, nothing was read     | nothing stands there; still added              |
/// | restore at an added place never filled, nothing read      | refused: nothing to restore                    |
///
/// Removing never loses what was read: it is set aside the first time the
/// place is changed and stays there until it is brought back. A value of the
/// user is not kept. Where nothing was read, what is set aside for a place
/// is nothing and says nothing: it goes with the place when it is removed.
///
/// The revision counts only a change of what stands at the place, of what is
/// set aside for it, or of whether it is added. A refused change changes
/// nothing.
///
/// # Errors
///
/// Returns the [`EditError`] that says why the change was not made.
pub fn apply(held: &mut Held, slot: &Slot, change: Change) -> Result<(), EditError> {
    let before = state_at(held, slot);
    match change {
        Change::Set { text, scheme } => {
            stands_at(slot.term, &slot.within)?;
            let term = term_by_number(slot.term).ok_or(EditError::UnknownTerm)?;
            within_limit(&text)?;
            if let Some(scheme) = &scheme {
                within_limit(&scheme.identifier)?;
                if let Some(version) = &scheme.version {
                    within_limit(version)?;
                }
            }
            if text.is_empty() {
                // An emptied field: no value, the place stays shown.
                set_aside(held, slot);
                forget_nothing_read(held, slot);
                held.added.insert(slot.clone());
            } else {
                let entry =
                    Entry::new(slot.term, text, Origin::User).in_occurrences(slot.within.clone());
                let entry = match scheme {
                    Some(scheme) => entry.formed_after(scheme),
                    None => entry,
                };
                check_value(term, &entry, &invoice_profile(held.profile))
                    .map_err(EditError::Invalid)?;
                set_aside(held, slot);
                held.draft.entries.push(entry);
            }
        }
        Change::Remove => {
            if before.entries.is_empty() && !before.added && before.read.is_none() {
                return Err(EditError::NothingThere);
            }
            set_aside(held, slot);
            held.added.remove(slot);
            forget_nothing_read(held, slot);
        }
        Change::Restore => {
            let read = held.read.remove(slot).ok_or(EditError::NothingToRestore)?;
            let _users = take_out(held, slot);
            // What was read stands again: the place is one read, no more one
            // added, as after emptying its field. One the user added keeps
            // being shown where nothing was read.
            if !read.is_empty() {
                held.added.remove(slot);
            }
            held.draft.entries.extend(read);
        }
        Change::Add => {
            stands_at(slot.term, &slot.within)?;
            if before.entries.is_empty() {
                held.added.insert(slot.clone());
            }
        }
    }
    if state_at(held, slot) != before {
        held.count_change();
    }
    Ok(())
}

/// Adds places together, each as [`Change::Add`] adds one: those a group
/// begins with, such as what every invoice line needs.
///
/// | Places                                    | Outcome                          |
/// |-------------------------------------------|----------------------------------|
/// | each one its term stands at               | every one added                  |
/// | one of them holds values                  | that one as it is, the others    |
/// |                                           | added                            |
/// | one of a number that is no term, or at    | refused: none is added           |
/// | occurrences its term does not stand at    |                                  |
/// | none                                      | nothing changes                  |
///
/// # Errors
///
/// Returns the [`EditError`] of the first place that cannot be added.
pub fn add_all(held: &mut Held, slots: &[Slot]) -> Result<(), EditError> {
    for slot in slots {
        stands_at(slot.term, &slot.within)?;
    }
    for slot in slots {
        apply(held, slot, Change::Add)?;
    }
    Ok(())
}

/// Whether the occurrence of a repeatable group can be discarded: `within`
/// names it last, after the occurrences of the groups it stands in.
///
/// | Occurrence named                                          | Outcome                |
/// |-----------------------------------------------------------|------------------------|
/// | none                                                      | refused: misplaced     |
/// | of a group that stands once, or of no group               | refused: misplaced     |
/// | of a group, without the occurrences of those around it    | refused: misplaced     |
/// | nothing stands in it, nothing set aside, nothing added    | refused: nothing there |
/// | a later occurrence of the group holds something           | refused: not the last  |
/// | a later occurrence within another occurrence around it    | does not count         |
/// | a value read stands in it, also in a group within it      | refused: read there    |
/// | a value read there was removed or replaced (set aside)    | refused: read there    |
/// | only values of the user, places added, nothing set aside  | can be discarded       |
/// | the last one, an earlier one holds values read            | can be discarded       |
///
/// # Errors
///
/// Returns the [`EditError`] that says why it cannot.
pub fn discardable(held: &Held, within: &[Occurrence]) -> Result<(), EditError> {
    let Some((last, around)) = within.split_last() else {
        return Err(EditError::Misplaced);
    };
    let named = within.iter().map(|occurrence| occurrence.group);
    if !named.eq(repeatable_groups(Some(last.group))) {
        return Err(EditError::Misplaced);
    }
    let later = |place: &[Occurrence]| {
        place.starts_with(around)
            && place
                .get(around.len())
                .is_some_and(|next| next.group == last.group && next.index > last.index)
    };
    let places = || {
        let entries = held
            .draft
            .entries
            .iter()
            .map(|entry| entry.within.as_slice());
        let kept = held.read.keys().chain(&held.added);
        entries.chain(kept.map(|slot| slot.within.as_slice()))
    };
    if !places().any(|place| place.starts_with(within)) {
        return Err(EditError::NothingThere);
    }
    if places().any(later) {
        return Err(EditError::NotLast);
    }
    let read_stands = held
        .draft
        .entries
        .iter()
        .any(|entry| entry.within.starts_with(within) && entry.origin != Origin::User);
    let read_aside = held
        .read
        .iter()
        .any(|(slot, read)| slot.within.starts_with(within) && !read.is_empty());
    if read_stands || read_aside {
        return Err(EditError::ReadThere);
    }
    Ok(())
}

/// Discards the occurrence of a repeatable group that `within` names last:
/// every value of the user in it, every place added in it, and what is set
/// aside for its places, also in the groups within it. The table of
/// [`discardable`] says when; a refused request changes nothing.
///
/// # Errors
///
/// Returns the [`EditError`] that says why nothing was discarded.
pub fn discard(held: &mut Held, within: &[Occurrence]) -> Result<(), EditError> {
    discardable(held, within)?;
    held.draft
        .entries
        .retain(|entry| !entry.within.starts_with(within));
    held.read.retain(|slot, _| !slot.within.starts_with(within));
    held.added.retain(|slot| !slot.within.starts_with(within));
    held.count_change();
    Ok(())
}

/// A place as a change finds and leaves it.
#[derive(Debug, PartialEq)]
struct SlotState {
    /// What stands there.
    entries: Vec<Entry>,
    /// What is set aside for it.
    read: Option<Vec<Entry>>,
    /// Whether the user added it.
    added: bool,
}

/// What stands at a place, what is set aside for it, and whether it is added.
fn state_at(held: &Held, slot: &Slot) -> SlotState {
    SlotState {
        entries: held
            .draft
            .entries
            .iter()
            .filter(|entry| slot.holds(entry))
            .cloned()
            .collect(),
        read: held.read.get(slot).cloned(),
        added: held.added.contains(slot),
    }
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

/// Drops what is set aside for a place where nothing was read there: it says
/// nothing, and kept, the field would offer to bring back nothing.
fn forget_nothing_read(held: &mut Held, slot: &Slot) {
    if held.read.get(slot).is_some_and(Vec::is_empty) {
        held.read.remove(slot);
    }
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
        Draft, Entry, Location, Occurrence, Origin, ProblemKind, Scheme, UNASSIGNED_TERMS, bg, bt,
    };

    use super::{Change, EditError, Slot, SlotState, VALUE_LIMIT, discard, state_at};
    use crate::drafting::conversion::{Converted, judge};
    use crate::drafting::session::{FIRST_REVISION, Held};

    /// A place after a change: the revision of the draft, what stands there,
    /// what is set aside for it, and whether it is added.
    #[derive(Debug, PartialEq)]
    struct Changed {
        revision: u64,
        entries: Vec<Entry>,
        read: Option<Vec<Entry>>,
        added: bool,
    }

    /// Makes a change and tells what the place holds afterwards.
    fn apply(held: &mut Held, slot: &Slot, change: Change) -> Result<Changed, EditError> {
        super::apply(held, slot, change)?;
        let SlotState {
            entries,
            read,
            added,
        } = state_at(held, slot);
        Ok(Changed {
            revision: held.revision,
            entries,
            read,
            added,
        })
    }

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
        Held::read_from(
            "invoice.pdf".to_owned(),
            std::sync::Arc::default(),
            Vec::new(),
            Draft { entries },
        )
    }

    fn set(text: &str) -> Change {
        Change::Set {
            text: text.to_owned(),
            scheme: None,
        }
    }

    /// A place that is not added.
    fn state(revision: u64, entries: Vec<Entry>, read: Option<Vec<Entry>>) -> Changed {
        Changed {
            revision,
            entries,
            read,
            added: false,
        }
    }

    /// A place the user added.
    fn added(revision: u64, entries: Vec<Entry>, read: Option<Vec<Entry>>) -> Changed {
        Changed {
            added: true,
            ..state(revision, entries, read)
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
    fn an_emptied_field_holds_no_value_and_stays_shown() {
        // Read there: what was read is set aside, to be brought back, and
        // bringing it back makes the place one read again.
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let found = read(bt::INVOICE_NUMBER, &[], "RE-1");
        let mut was_read = held(vec![found.clone()]);
        assert_eq!(
            apply(&mut was_read, &number, set("")),
            Ok(added(1, Vec::new(), Some(vec![found.clone()])))
        );
        assert_eq!(
            apply(&mut was_read, &number, Change::Restore),
            Ok(state(2, vec![found], None))
        );

        // Only typed there, never read: nothing is set aside, so the field
        // offers nothing to bring back.
        let note = slot(bt::INVOICE_NOTE, &[at(bg::NOTE, 0)]);
        let mut typed_only = held(Vec::new());
        let _typed = apply(&mut typed_only, &note, set("Note"));
        assert_eq!(
            apply(&mut typed_only, &note, set("")),
            Ok(added(2, Vec::new(), None))
        );
    }

    #[test]
    fn an_emptied_line_between_others_is_a_gap_the_conversion_names() {
        let name = |index| slot(bt::ITEM_NAME, &[at(bg::LINE, index)]);
        let mut held = held(Vec::new());
        for index in 0..3 {
            let _typed = apply(&mut held, &name(index), set("Item"));
        }
        let _emptied = apply(&mut held, &name(1), set(""));

        assert!(held.added.contains(&name(1)));
        let Converted::Problems(problems) = judge(&held).converted().clone() else {
            unreachable!("a draft with a gap is no invoice")
        };
        assert!(problems.iter().any(|problem| {
            problem.kind == ProblemKind::Gap && problem.within == [at(bg::LINE, 1)]
        }));
    }

    #[test]
    fn a_value_is_checked_when_it_is_confirmed() {
        let scheme = Scheme {
            identifier: "0088".to_owned(),
            version: None,
        };
        let refused = [
            (bt::INVOICE_ISSUE_DATE, "   ", None, ProblemKind::Blank),
            (
                bt::INVOICE_ISSUE_DATE,
                "21.11.2026",
                None,
                ProblemKind::NotADate,
            ),
            (
                bt::INVOICE_NUMBER,
                "RE-1",
                Some(scheme),
                ProblemKind::SchemeNotAllowed,
            ),
        ];
        for (term, text, scheme, problem) in refused {
            let place = slot(term, &[]);
            let found = read(term, &[], "kept");
            let mut held = held(vec![found.clone()]);
            let change = Change::Set {
                text: text.to_owned(),
                scheme,
            };

            assert_eq!(
                apply(&mut held, &place, change),
                Err(EditError::Invalid(problem)),
                "{text:?}"
            );
            // The draft keeps what stood there.
            assert_eq!(held.draft.entries, vec![found], "{text:?}");
        }
        let place = slot(bt::INVOICE_ISSUE_DATE, &[]);
        let mut held = held(Vec::new());
        assert_eq!(
            apply(&mut held, &place, set("2026-11-21")),
            Ok(state(
                1,
                vec![users(bt::INVOICE_ISSUE_DATE, &[], "2026-11-21")],
                Some(Vec::new())
            ))
        );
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

    #[test]
    fn a_place_is_added_where_nothing_stands() {
        let name = slot(bt::ITEM_NAME, &[LINE]);
        let mut held = held(Vec::new());

        assert_eq!(
            apply(&mut held, &name, Change::Add),
            Ok(added(1, Vec::new(), None))
        );
        // A second time changes nothing and is not counted.
        assert_eq!(
            apply(&mut held, &name, Change::Add),
            Ok(added(1, Vec::new(), None))
        );
        // Nothing of it is made into an invoice.
        assert_eq!(held.draft.entries, []);
    }

    #[test]
    fn a_place_that_holds_values_is_not_added() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let found = read(bt::INVOICE_NUMBER, &[], "RE-1");
        let mut held = held(vec![found.clone()]);

        assert_eq!(
            apply(&mut held, &number, Change::Add),
            Ok(state(FIRST_REVISION, vec![found], None))
        );
    }

    #[test]
    fn a_place_whose_value_read_was_removed_is_added_again_and_keeps_it() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let found = read(bt::INVOICE_NUMBER, &[], "RE-1");
        let aside = Some(vec![found.clone()]);
        let mut held = held(vec![found.clone()]);
        let _removed = apply(&mut held, &number, Change::Remove);

        // Added again, it is shown empty, what was read still set aside.
        assert_eq!(
            apply(&mut held, &number, Change::Add),
            Ok(added(2, Vec::new(), aside.clone()))
        );
        // Removed empty, it is gone again, and what was read stays.
        assert_eq!(
            apply(&mut held, &number, Change::Remove),
            Ok(state(3, Vec::new(), aside.clone()))
        );
        // Added and brought back, what was read stands there, and the
        // place is one read again, no more one added.
        let _added = apply(&mut held, &number, Change::Add);
        assert_eq!(
            apply(&mut held, &number, Change::Restore),
            Ok(state(5, vec![found], None))
        );
        // Removed then, it is set aside once more: none of it is lost.
        assert_eq!(
            apply(&mut held, &number, Change::Remove),
            Ok(state(6, Vec::new(), aside.clone()))
        );
        // A value typed over it at the added place goes, what was read stays.
        let _added = apply(&mut held, &number, Change::Add);
        let _set = apply(&mut held, &number, set("RE-2"));
        assert_eq!(
            apply(&mut held, &number, Change::Remove),
            Ok(state(9, Vec::new(), aside))
        );
    }

    #[test]
    fn removing_a_value_typed_where_nothing_was_read_leaves_nothing() {
        let name = slot(bt::ITEM_NAME, &[LINE]);
        let mut held = held(Vec::new());
        let _set = apply(&mut held, &name, set("Item"));

        assert_eq!(
            apply(&mut held, &name, Change::Remove),
            Ok(state(2, Vec::new(), None))
        );
        assert!(held.read.is_empty());
        assert_eq!(
            apply(&mut held, &name, Change::Remove),
            Err(EditError::NothingThere)
        );
    }

    #[test]
    fn a_place_is_added_only_where_its_term_can_stand() {
        let mut held = held(Vec::new());

        for unknown in UNASSIGNED_TERMS.into_iter().chain([0, 9999]) {
            assert_eq!(
                apply(&mut held, &slot(unknown, &[]), Change::Add),
                Err(EditError::UnknownTerm)
            );
        }
        for misplaced in [slot(bt::ITEM_NAME, &[]), slot(bt::INVOICE_NUMBER, &[LINE])] {
            assert_eq!(
                apply(&mut held, &misplaced, Change::Add),
                Err(EditError::Misplaced)
            );
        }
        assert_eq!(held.revision, FIRST_REVISION);
        assert!(held.added.is_empty());

        // An occurrence far beyond the last one is taken, as for a value.
        assert_eq!(
            apply(
                &mut held,
                &slot(bt::ITEM_NAME, &[at(bg::LINE, 40)]),
                Change::Add
            ),
            Ok(added(1, Vec::new(), None))
        );
    }

    #[test]
    fn an_added_place_stays_added_while_it_is_filled_and_restored() {
        let name = slot(bt::ITEM_NAME, &[LINE]);
        let item = users(bt::ITEM_NAME, &[LINE], "Item");
        let mut held = held(Vec::new());
        let _added = apply(&mut held, &name, Change::Add);

        assert_eq!(
            apply(&mut held, &name, set("Item")),
            Ok(added(2, vec![item], Some(Vec::new())))
        );
        assert_eq!(
            apply(&mut held, &name, Change::Restore),
            Ok(added(3, Vec::new(), None))
        );
        assert_eq!(
            apply(&mut held, &name, Change::Restore),
            Err(EditError::NothingToRestore)
        );
    }

    #[test]
    fn an_added_place_removed_is_gone_with_its_value() {
        let name = slot(bt::ITEM_NAME, &[LINE]);
        for filled in [false, true] {
            let mut held = held(Vec::new());
            let _added = apply(&mut held, &name, Change::Add);
            if filled {
                let _set = apply(&mut held, &name, set("Item"));
            }
            let revision = held.revision;

            assert_eq!(
                apply(&mut held, &name, Change::Remove),
                Ok(state(revision + 1, Vec::new(), None))
            );
            assert_eq!(held.draft.entries, []);
            assert!(held.added.is_empty());
            assert!(held.read.is_empty());
            // Nothing is there any more to remove.
            assert_eq!(
                apply(&mut held, &name, Change::Remove),
                Err(EditError::NothingThere)
            );
        }
    }

    /// The second invoice line, and an allowance within the first.
    const SECOND: Occurrence = Occurrence {
        group: bg::LINE,
        index: 1,
    };
    const ALLOWANCE: Occurrence = Occurrence {
        group: bg::LINE_ALLOWANCE,
        index: 0,
    };

    #[test]
    fn only_an_occurrence_of_a_repeatable_group_is_discarded() {
        let mut held = held(vec![users(bt::ITEM_NAME, &[LINE], "Item")]);

        for misplaced in [
            Vec::new(),
            vec![at(bg::SELLER, 0)],
            vec![at(0, 0)],
            vec![ALLOWANCE],
            vec![LINE, LINE],
        ] {
            assert_eq!(
                discard(&mut held, &misplaced),
                Err(EditError::Misplaced),
                "{misplaced:?}"
            );
        }
        assert_eq!(discard(&mut held, &[SECOND]), Err(EditError::NothingThere));
        assert_eq!(held.revision, FIRST_REVISION);
    }

    #[test]
    fn only_the_last_occurrence_is_discarded() {
        let mut held = held(vec![
            users(bt::ITEM_NAME, &[LINE], "First"),
            users(bt::ITEM_NAME, &[SECOND], "Second"),
        ]);

        assert_eq!(discard(&mut held, &[LINE]), Err(EditError::NotLast));
        // A place added in a later one, or one emptied there, counts as well.
        let third = slot(bt::ITEM_NAME, &[at(bg::LINE, 2)]);
        let _added = apply(&mut held, &third, Change::Add);
        assert_eq!(discard(&mut held, &[SECOND]), Err(EditError::NotLast));
        let _removed = apply(&mut held, &third, Change::Remove);
        assert_eq!(discard(&mut held, &[SECOND]), Ok(()));
        assert_eq!(discard(&mut held, &[LINE]), Ok(()));
        assert_eq!(held.draft.entries, []);
    }

    #[test]
    fn a_later_occurrence_counts_only_within_the_same_occurrence_around_it() {
        let mut held = held(vec![
            users(bt::INVOICE_LINE_ALLOWANCE_AMOUNT, &[LINE, ALLOWANCE], "1"),
            users(
                bt::INVOICE_LINE_ALLOWANCE_AMOUNT,
                &[SECOND, at(bg::LINE_ALLOWANCE, 1)],
                "2",
            ),
        ]);

        // The allowance of the first line is its last, whatever the second holds.
        assert_eq!(discard(&mut held, &[LINE, ALLOWANCE]), Ok(()));
        assert_eq!(held.draft.entries.len(), 1);
    }

    #[test]
    fn an_occurrence_something_was_read_in_is_not_discarded() {
        let name = slot(bt::ITEM_NAME, &[SECOND]);
        let found = read(bt::ITEM_NAME, &[SECOND], "Read");
        let within = read(
            bt::INVOICE_LINE_ALLOWANCE_AMOUNT,
            &[SECOND, at(bg::LINE_ALLOWANCE, 0)],
            "1",
        );
        for entry in [found.clone(), within] {
            let mut held = held(vec![entry]);
            assert_eq!(discard(&mut held, &[SECOND]), Err(EditError::ReadThere));
            assert_eq!(held.revision, FIRST_REVISION);
        }
        // Nor one whose value read was replaced or removed: it is set aside.
        for change in [set("Typed"), Change::Remove] {
            let mut held = held(vec![found.clone()]);
            let _changed = apply(&mut held, &name, change);
            assert_eq!(discard(&mut held, &[SECOND]), Err(EditError::ReadThere));
            assert_eq!(held.read.len(), 1);
        }
    }

    #[test]
    fn discarding_takes_the_values_the_places_added_and_what_is_set_aside() {
        let first = read(bt::ITEM_NAME, &[LINE], "Read");
        let mut held = held(vec![first.clone()]);
        let name = slot(bt::ITEM_NAME, &[SECOND]);
        let quantity = slot(bt::INVOICED_QUANTITY, &[SECOND]);
        let allowance = slot(
            bt::INVOICE_LINE_ALLOWANCE_AMOUNT,
            &[SECOND, at(bg::LINE_ALLOWANCE, 0)],
        );
        let _name = apply(&mut held, &name, set("Typed"));
        let _quantity = apply(&mut held, &quantity, Change::Add);
        let _allowance = apply(&mut held, &allowance, set("1"));
        let revision = held.revision;

        assert_eq!(discard(&mut held, &[SECOND]), Ok(()));

        // The line read before it is untouched; of the second nothing is left.
        assert_eq!(held.draft.entries, [first]);
        assert!(held.read.is_empty());
        assert!(held.added.is_empty());
        assert_eq!(held.revision, revision + 1);
        assert_eq!(discard(&mut held, &[SECOND]), Err(EditError::NothingThere));
    }
}
