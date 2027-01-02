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
//! A group the invoice does not need, such as a delivery address or an
//! invoice line, is discarded whole. What was read in it is set aside as when
//! its places are removed one by one. Any occurrence of a group that repeats
//! can go, but never the only one of a group every invoice needs.
//!
//! An occurrence that holds nothing any more, discarded whole or place by
//! place, leaves no gap in the count of its group: the later ones move up
//! ([`numbering`](super::numbering)), once the change is made.
//!
//! Only what names no place of a draft is refused here. Whether a value is
//! valid is decided by the conversion alone, so that a value typed and a
//! value read are checked the same way.

use std::collections::{BTreeMap, BTreeSet};
use std::mem;

use doc2einvoice_model::{
    Entry, Misplacement, Occurrence, Origin, ProblemKind, Scheme, check_value, group_by_number,
    group_chain, repeatable_groups, stands_at, term_by_number,
};

use super::demands::{
    asked_of_the_last, demanded_places_beside, needed_at_least_once, standing_for_all,
};
use super::legal::{detected, law_check, legal_places, offered_places};
use super::numbering::{IdPath, Meant, Named, path_named, placed, set_aside_at};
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

/// A group of a draft: its number, and the occurrences of the repeatable
/// groups it stands in, itself last where it repeats.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct GroupAt {
    /// The number of the business group.
    pub group: u16,
    /// The occurrences of the repeatable groups, outermost first.
    pub within: Vec<Occurrence>,
}

impl GroupAt {
    /// Whether a place stands in the group, or in a group within it. All
    /// that stands in an occurrence counts to it, also a term that cannot.
    #[must_use]
    pub fn holds(&self, term: u16, within: &[Occurrence]) -> bool {
        within.starts_with(&self.within)
            && (self
                .within
                .last()
                .is_some_and(|last| last.group == self.group)
                || group_chain(term_by_number(term).and_then(|term| term.group))
                    .iter()
                    .any(|group| group.number == self.group))
    }
}

impl Slot {
    /// Whether an entry stands at this place.
    pub(super) fn holds(&self, entry: &Entry) -> bool {
        entry.term == self.term && entry.within == self.within
    }
}

/// A place as it is named from outside: its occurrences by their identifiers.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct NamedPlace {
    /// The number of the business term.
    pub term: u16,
    /// The occurrences of the repeatable groups, outermost first.
    pub within: Vec<Named>,
}

/// A group as it is named from outside: its occurrences by their identifiers.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct NamedGroup {
    /// The number of the business group.
    pub group: u16,
    /// The occurrences of the repeatable groups, outermost first.
    pub within: Vec<Named>,
}

impl NamedPlace {
    /// Its occurrences by their identifiers; one without, by its index.
    #[must_use]
    pub fn path(&self) -> IdPath {
        path_named(&self.within)
    }
}

impl From<Slot> for NamedPlace {
    fn from(Slot { term, within }: Slot) -> Self {
        Self {
            term,
            within: within.into_iter().map(Named::from).collect(),
        }
    }
}

impl From<GroupAt> for NamedGroup {
    fn from(GroupAt { group, within }: GroupAt) -> Self {
        Self {
            group,
            within: within.into_iter().map(Named::from).collect(),
        }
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
    /// The occurrence named is gone: it was deleted before the change came.
    Gone,
    /// The invoice would still demand a value in the group: its places would
    /// come back empty.
    StillDemanded,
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
/// | set, a control character in the text                      | refused: invalid, forbidden character          |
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
                check_value(term, &entry).map_err(EditError::Invalid)?;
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

/// Makes a change at a place named by the identifiers of its occurrences, and
/// tells where that is now. One of a group is made ready where the change
/// fills a new one or brings back what was read in one gone ([`placed`]).
///
/// # Errors
///
/// Returns the [`EditError`] that says why the change was not made; what was
/// made ready for it, the caller takes back.
pub fn apply_at(held: &mut Held, place: &NamedPlace, change: Change) -> Result<Slot, EditError> {
    let meant = match change {
        Change::Set { .. } => Meant::Filled,
        Change::Remove => Meant::TakenOut,
        Change::Restore => Meant::BroughtBack,
        Change::Add => adding(held, place),
    };
    let slot = Slot {
        term: place.term,
        within: placed(held, &place.within, meant)?,
    };
    apply(held, &slot, change)?;
    Ok(slot)
}

/// Makes a change at a place of an occurrence that is gone, which is brought
/// back first as a new one, with all that is set aside for it: what a step
/// does that brought it back and was revised to another value. One that
/// stands is changed as it is.
///
/// # Errors
///
/// As [`apply_at`].
pub fn apply_brought_back(
    held: &mut Held,
    place: &NamedPlace,
    change: Change,
) -> Result<Slot, EditError> {
    let slot = Slot {
        term: place.term,
        within: placed(held, &place.within, Meant::BroughtBack)?,
    };
    apply(held, &slot, change)?;
    Ok(slot)
}

/// What adding a place means: a place set aside in an occurrence that is gone
/// is brought back, any other is filled.
fn adding(held: &Held, place: &NamedPlace) -> Meant {
    match set_aside_at(held, place.term, &place.within) {
        Some(_) => Meant::BroughtBack,
        None => Meant::Filled,
    }
}

/// Adds places together ([`add_all`]), named by the identifiers of their
/// occurrences, and tells where they are now: those named in the same new
/// occurrence stand in the same one.
///
/// # Errors
///
/// Returns the [`EditError`] of the first place that cannot be added; what was
/// made ready, the caller takes back.
pub fn add_all_at(held: &mut Held, places: &[NamedPlace]) -> Result<Vec<Slot>, EditError> {
    // One brought back takes the places along that are added beside it, such
    // as those its line needs: they are named in the occurrence that is gone.
    let bringing = places
        .iter()
        .any(|place| adding(held, place) == Meant::BroughtBack);
    // Where the occurrences named are, once one of their places was added.
    let mut ready: BTreeMap<&[Named], Vec<Occurrence>> = BTreeMap::new();
    let mut slots = Vec::new();
    for place in places {
        let known = (0..=place.within.len())
            .rev()
            .find_map(|depth| Some((depth, ready.get(&place.within[..depth])?.clone())));
        let (depth, around) = known.unwrap_or_default();
        let meant = if bringing && place.within.iter().all(|each| each.id.is_some()) {
            Meant::BroughtBack
        } else {
            Meant::Filled
        };
        let around = around.into_iter().map(Named::from);
        let named: Vec<Named> = around
            .chain(place.within[depth..].iter().copied())
            .collect();
        let within = placed(held, &named, meant)?;
        for depth in 1..=within.len() {
            ready.insert(&place.within[..depth], within[..depth].to_vec());
        }
        slots.push(Slot {
            term: place.term,
            within,
        });
    }
    add_all(held, &slots)?;
    Ok(slots)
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

/// The places of a draft that are shown for what they hold: those with a
/// value, and those the user added. What is only set aside is shown nowhere.
///
/// They are kept by the outermost occurrence they stand in, such as their
/// line: of a group within one, only the places of that one tell whether it
/// can go, and a draft may have hundreds.
pub struct Standing<'a> {
    held: &'a Held,
    /// The places that stand in no occurrence.
    of_invoice: Places<'a>,
    by_occurrence: BTreeMap<Occurrence, Places<'a>>,
    /// Those of the occurrences that stand for all that look alike to the
    /// rules ([`standing_for_all`]).
    alike: Vec<Occurrence>,
}

/// Places with a value, and places added.
#[derive(Default)]
struct Places<'a> {
    entries: Vec<&'a Entry>,
    added: Vec<&'a Slot>,
}

impl<'a> Places<'a> {
    fn all(&self) -> impl Iterator<Item = (u16, &'a [Occurrence])> {
        let entries = self.entries.iter();
        let added = self.added.iter();
        entries
            .map(|entry| (entry.term, entry.within.as_slice()))
            .chain(added.map(|slot| (slot.term, slot.within.as_slice())))
    }
}

impl<'a> Standing<'a> {
    /// The places of the draft held.
    #[must_use]
    pub fn of(held: &'a Held) -> Self {
        let mut standing = Self {
            held,
            of_invoice: Places::default(),
            by_occurrence: BTreeMap::new(),
            alike: Vec::new(),
        };
        for entry in &held.draft.entries {
            standing.beside(&entry.within).entries.push(entry);
        }
        for slot in &held.added {
            standing.beside(&slot.within).added.push(slot);
        }
        standing.alike = standing_for_all(
            standing
                .by_occurrence
                .iter()
                .map(|(at, places)| (*at, places.entries.as_slice())),
            held.profile,
        );
        standing
    }

    /// Where the places within the occurrences named are kept.
    fn beside(&mut self, within: &[Occurrence]) -> &mut Places<'a> {
        match within.first() {
            None => &mut self.of_invoice,
            Some(first) => self.by_occurrence.entry(*first).or_default(),
        }
    }

    /// All places.
    pub fn places(&self) -> impl Iterator<Item = (u16, &'a [Occurrence])> {
        std::iter::once(&self.of_invoice)
            .chain(self.by_occurrence.values())
            .flat_map(Places::all)
    }

    /// The places a group may hold: those of the outermost occurrence it
    /// stands in, or all for one that stands in none, as a group within it
    /// may repeat.
    fn around(&self, target: &GroupAt) -> Vec<(u16, &'a [Occurrence])> {
        match target.within.first() {
            None => self.places().collect(),
            Some(first) => self
                .by_occurrence
                .get(first)
                .map(|places| places.all().collect())
                .unwrap_or_default(),
        }
    }

    /// Whether a group of the draft can be discarded whole.
    ///
    /// | Group named                                               | Outcome                 |
    /// |-----------------------------------------------------------|-------------------------|
    /// | a number that is no group                                 | refused: misplaced      |
    /// | one that repeats, without its occurrence or that of a     | refused: misplaced      |
    /// | group around it, or with one it does not stand in         |                         |
    /// | nothing stands in it and nothing is added, also where     | refused: nothing there  |
    /// | what was read is set aside                                |                         |
    /// | one that repeats, with others before or after it          | does not matter         |
    /// | the only occurrence of a group every invoice needs at     | refused: still demanded |
    /// | least once, such as the invoice lines, or all it holds    |                         |
    /// | a place in it would be demanded once it is gone: by the   | refused: still demanded |
    /// | profile, the tax law, under a condition the rest meets,   |                         |
    /// | or as a field of an address that is always offered        |                         |
    /// | any other, whether its values were read or typed          | can be discarded        |
    ///
    /// # Errors
    ///
    /// Returns the [`EditError`] that says why it cannot.
    pub fn discardable(&self, target: &GroupAt) -> Result<(), EditError> {
        if !group_stands(target.group, target.within.iter().map(|at| at.group)) {
            return Err(EditError::Misplaced);
        }
        let around = self.around(target);
        if !around
            .iter()
            .any(|(term, within)| target.holds(*term, within))
        {
            return Err(EditError::NothingThere);
        }
        // Each occurrence that would hold nothing any more, the group itself
        // where it repeats, goes with it, but not the only one of a group the
        // invoice needs.
        for depth in 0..target.within.len() {
            let named = &target.within[..=depth];
            let emptied = !around
                .iter()
                .any(|(term, within)| within.starts_with(named) && !target.holds(*term, within));
            if emptied && self.is_needed(named) {
                return Err(EditError::StillDemanded);
            }
        }
        if self.demanded_once_gone(target) {
            return Err(EditError::StillDemanded);
        }
        Ok(())
    }

    /// Whether an occurrence is the only one of a group every invoice needs.
    fn is_needed(&self, named: &[Occurrence]) -> bool {
        let [only] = named else {
            return false;
        };
        let mut others = self.by_occurrence.keys();
        needed_at_least_once(only.group, self.held.profile)
            && !others.any(|other| other.group == only.group && other != only)
    }

    /// Whether a value in a group would be demanded once the group is gone.
    ///
    /// What is demanded within an occurrence is decided by the values in the
    /// outermost occurrence around it, by those of the invoice itself, and by
    /// what other occurrences there are: of those that look alike to the rules
    /// two stand for all. A test holds this to the answer all values give.
    fn demanded_once_gone(&self, target: &GroupAt) -> bool {
        match target.within.first() {
            None => self.demanded_in(
                target,
                std::iter::once(&self.of_invoice).chain(self.by_occurrence.values()),
            ),
            Some(first) => self.demanded_in(
                target,
                std::iter::once(&self.of_invoice).chain(
                    std::iter::once(first)
                        .chain(self.alike.iter().filter(|other| *other != first))
                        .filter_map(|at| self.by_occurrence.get(at)),
                ),
            ),
        }
    }

    /// Whether the rules or the tax law demand a value in a group, or always
    /// offer a field of it, in a draft that has the places given alone, but
    /// for those of the group.
    fn demanded_in<'p>(
        &self,
        target: &GroupAt,
        places: impl Iterator<Item = &'p Places<'a>>,
    ) -> bool
    where
        'a: 'p,
    {
        let mut entries: Vec<Entry> = Vec::new();
        let mut added: Vec<&Slot> = Vec::new();
        for each in places {
            let left = each.entries.iter();
            let left = left.filter(|entry| !target.holds(entry.term, &entry.within));
            entries.extend(left.map(|entry| (*entry).clone()));
            let left = each.added.iter().copied();
            added.extend(left.filter(|slot| !target.holds(slot.term, &slot.within)));
        }
        let there = |slot: &Slot| target.holds(slot.term, &slot.within);
        offered_places().iter().any(there)
            || asked_of_the_last(
                demanded_places_beside(&entries, &added, self.held.profile),
                target.within.first(),
                &entries,
                &added,
            )
            .iter()
            .any(there)
            // The law demands nothing within an occurrence.
            || (target.within.is_empty()
                && legal_places(&entries, &added, law_check(
                    self.held.tax_law,
                    &detected(&entries),
                    self.held.law_kept.as_deref(),
                ))
                    .iter()
                    .any(|place| there(&place.slot)))
    }
}

/// Discards a group: every value of the user in it and every place added in
/// it goes, also in the groups within it; what was read there is set aside,
/// as when its places are removed one by one ([`Change::Remove`]). The table
/// of [`Standing::discardable`] says when; a refused request changes nothing.
///
/// # Errors
///
/// Returns the [`EditError`] that says why nothing was discarded.
pub fn discard(held: &mut Held, target: &GroupAt) -> Result<(), EditError> {
    Standing::of(held).discardable(target)?;
    let (gone, kept) = mem::take(&mut held.draft.entries)
        .into_iter()
        .partition::<Vec<Entry>, _>(|entry| target.holds(entry.term, &entry.within));
    held.draft.entries = kept;
    // The first change of a place sets aside what was read there.
    let before: BTreeSet<Slot> = held.read.keys().cloned().collect();
    for entry in gone {
        let slot = Slot {
            term: entry.term,
            within: entry.within.clone(),
        };
        if entry.origin != Origin::User && !before.contains(&slot) {
            held.read.entry(slot).or_default().push(entry);
        }
    }
    held.read
        .retain(|slot, read| !read.is_empty() || !target.holds(slot.term, &slot.within));
    held.added
        .retain(|slot| !target.holds(slot.term, &slot.within));
    held.count_change();
    Ok(())
}

/// Whether a group can stand in the occurrences named by their groups: the
/// standard knows it, and they are the repeatable groups it stands in, itself
/// last where it repeats.
#[must_use]
pub fn group_stands(group: u16, within: impl Iterator<Item = u16>) -> bool {
    group_by_number(group).is_some() && within.eq(repeatable_groups(Some(group)))
}

/// Discards a group ([`discard`]) named by the identifiers of its occurrences,
/// and tells where it stood.
///
/// # Errors
///
/// Returns the [`EditError`] that says why nothing was discarded.
pub fn discard_at(held: &mut Held, group: &NamedGroup) -> Result<GroupAt, EditError> {
    let target = GroupAt {
        group: group.group,
        within: placed(held, &group.within, Meant::TakenOut)?,
    };
    discard(held, &target)?;
    Ok(target)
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
        Draft, Entry, GROUPS, Location, Occurrence, Origin, ProblemKind, Scheme, UNASSIGNED_TERMS,
        bg, bt, repeatable_groups,
    };

    use doc2einvoice_validation::Profile;

    use super::{
        Change, EditError, GroupAt, Slot, SlotState, Standing, VALUE_LIMIT, discard, state_at,
    };
    use crate::drafting::conversion::{Converted, judge};
    use crate::drafting::legal::TaxLawChoice;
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

    /// The group the occurrences name last.
    fn occurrence(within: &[Occurrence]) -> GroupAt {
        GroupAt {
            group: within.last().map_or(0, |last| last.group),
            within: within.to_vec(),
        }
    }

    /// A group that stands once, at the invoice itself.
    fn once(group: u16) -> GroupAt {
        GroupAt {
            group,
            within: Vec::new(),
        }
    }

    // The table of discardable, row by row.
    #[test]
    fn only_a_group_named_with_its_occurrences_is_discarded() {
        let mut held = held(vec![users(bt::ITEM_NAME, &[LINE], "Item")]);

        let group = |group: u16, within: &[Occurrence]| GroupAt {
            group,
            within: within.to_vec(),
        };
        for misplaced in [
            once(0),
            once(9999),
            once(bg::LINE),
            group(bg::SELLER, &[at(bg::SELLER, 0)]),
            group(bg::LINE_ALLOWANCE, &[ALLOWANCE]),
            group(bg::LINE, &[LINE, LINE]),
            group(bg::SELLER, &[LINE]),
        ] {
            assert_eq!(
                discard(&mut held, &misplaced),
                Err(EditError::Misplaced),
                "{misplaced:?}"
            );
        }
        assert_eq!(
            discard(&mut held, &occurrence(&[SECOND])),
            Err(EditError::NothingThere)
        );
        assert_eq!(
            discard(&mut held, &once(bg::PAYEE)),
            Err(EditError::NothingThere)
        );
        assert_eq!(held.revision, FIRST_REVISION);
    }

    #[test]
    fn any_occurrence_but_the_only_one_needed_is_discarded() {
        let mut held = held(vec![
            users(bt::ITEM_NAME, &[LINE], "First"),
            users(bt::ITEM_NAME, &[SECOND], "Second"),
        ]);

        for gone in [LINE, SECOND] {
            let mut held = held.clone();
            assert_eq!(discard(&mut held, &occurrence(&[gone])), Ok(()));
            assert_eq!(held.draft.entries.len(), 1);
        }
        // A place added in another, or one emptied there, counts as well.
        assert_eq!(discard(&mut held, &occurrence(&[SECOND])), Ok(()));
        let only = occurrence(&[LINE]);
        let second = slot(bt::ITEM_NAME, &[SECOND]);
        assert_eq!(
            discard(&mut held.clone(), &only),
            Err(EditError::StillDemanded)
        );
        let _added = apply(&mut held, &second, Change::Add);
        assert_eq!(discard(&mut held.clone(), &only), Ok(()));
        // The only one left stays: every invoice has a line.
        let _removed = apply(&mut held, &second, Change::Remove);
        assert_eq!(discard(&mut held, &only), Err(EditError::StillDemanded));
        assert_eq!(held.draft.entries.len(), 1);
    }

    /// A credit transfer demands an account: one of two can go, the only one
    /// not.
    #[test]
    fn a_credit_transfer_is_discarded_while_another_is_left() {
        let transfer = |index: usize| at(bg::CREDIT_TRANSFER, index);
        let mut held = held(vec![
            users(bt::PAYMENT_MEANS_TYPE_CODE, &[], "58"),
            users(bt::PAYMENT_ACCOUNT_IDENTIFIER, &[transfer(0)], "DE1"),
            users(bt::PAYMENT_ACCOUNT_IDENTIFIER, &[transfer(1)], "DE2"),
        ]);
        let first = occurrence(&[transfer(0)]);
        assert_eq!(discard(&mut held.clone(), &first), Ok(()));
        assert_eq!(discard(&mut held, &occurrence(&[transfer(1)])), Ok(()));
        assert_eq!(discard(&mut held, &first), Err(EditError::StillDemanded));
    }

    /// Whichever of two goes first, the other stays, and is no more emptied
    /// than it is discarded.
    #[test]
    fn the_last_credit_transfer_stays_whichever_it_is() {
        let transfer = |index: usize| at(bg::CREDIT_TRANSFER, index);
        let mut held = held(vec![
            users(bt::PAYMENT_MEANS_TYPE_CODE, &[], "58"),
            users(bt::PAYMENT_ACCOUNT_IDENTIFIER, &[transfer(0)], "DE1"),
            users(bt::PAYMENT_ACCOUNT_IDENTIFIER, &[transfer(1)], "DE2"),
        ]);
        let second = occurrence(&[transfer(1)]);
        assert_eq!(discard(&mut held, &occurrence(&[transfer(0)])), Ok(()));
        assert_eq!(
            discard(&mut held.clone(), &second),
            Err(EditError::StillDemanded)
        );
        // Without the means that demands it, it goes.
        let means = slot(bt::PAYMENT_MEANS_TYPE_CODE, &[]);
        let _other = apply(&mut held, &means, set("10"));
        assert_eq!(discard(&mut held, &second), Ok(()));
    }

    #[test]
    fn a_group_that_is_all_its_line_holds_takes_the_line_with_it() {
        let mut held = held(vec![
            users(bt::INVOICE_LINE_ALLOWANCE_AMOUNT, &[LINE, ALLOWANCE], "1"),
            users(
                bt::INVOICE_LINE_ALLOWANCE_AMOUNT,
                &[SECOND, at(bg::LINE_ALLOWANCE, 1)],
                "2",
            ),
        ]);

        let allowance = occurrence(&[LINE, ALLOWANCE]);
        assert_eq!(discard(&mut held.clone(), &allowance), Ok(()));
        // Not where the line is the only one: every invoice has one.
        let mut only = held.clone();
        assert_eq!(discard(&mut only, &occurrence(&[SECOND])), Ok(()));
        assert_eq!(
            discard(&mut only, &allowance),
            Err(EditError::StillDemanded)
        );
        let _name = apply(&mut held, &slot(bt::ITEM_NAME, &[LINE]), set("Item"));
        assert_eq!(discard(&mut held, &allowance), Ok(()));
        assert_eq!(held.draft.entries.len(), 2);
    }

    #[test]
    fn what_was_read_in_a_group_discarded_is_set_aside() {
        let name = slot(bt::ITEM_NAME, &[SECOND]);
        let found = read(bt::ITEM_NAME, &[SECOND], "Read");
        // Untouched, replaced by the user, or emptied: the value read is kept.
        for change in [None, Some(set("Typed")), Some(set(""))] {
            let mut held = held(vec![read(bt::ITEM_NAME, &[LINE], "First"), found.clone()]);
            if let Some(change) = change {
                let _changed = apply(&mut held, &name, change);
            }
            let _quantity = apply(&mut held, &slot(bt::INVOICED_QUANTITY, &[SECOND]), set("2"));
            assert_eq!(discard(&mut held, &occurrence(&[SECOND])), Ok(()));
            assert_eq!(held.draft.entries.len(), 1);
            assert!(held.added.is_empty());
            let aside: Vec<_> = held.read.iter().collect();
            assert_eq!(aside, [(&name, &vec![found.clone()])]);
            // The line before it is the only one now, though what was read in
            // the one gone is kept.
            assert_eq!(
                discard(&mut held, &occurrence(&[LINE])),
                Err(EditError::StillDemanded)
            );
            // Brought back, the line stands again.
            let restored = apply(&mut held, &name, Change::Restore);
            assert_eq!(
                restored.map(|changed| changed.entries),
                Ok(vec![found.clone()])
            );
        }
    }

    #[test]
    fn discarding_takes_the_values_and_places_of_the_user_without_a_trace() {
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

        assert_eq!(discard(&mut held, &occurrence(&[SECOND])), Ok(()));

        // The line read before it is untouched; of the second nothing is left.
        assert_eq!(held.draft.entries, [first]);
        assert!(held.read.is_empty());
        assert!(held.added.is_empty());
        assert_eq!(held.revision, revision + 1);
        assert_eq!(
            discard(&mut held, &occurrence(&[SECOND])),
            Err(EditError::NothingThere)
        );
    }

    #[test]
    fn a_group_that_stands_once_is_discarded_with_the_groups_within_it() {
        let city = read(bt::DELIVER_TO_CITY, &[], "Berlin");
        let mut held = held(vec![
            city.clone(),
            users(bt::ACTUAL_DELIVERY_DATE, &[], "2026-11-21"),
            users(bt::INVOICE_NUMBER, &[], "RE-1"),
        ]);
        assert_eq!(discard(&mut held, &once(bg::DELIVERY)), Ok(()));
        assert_eq!(held.draft.entries.len(), 1);
        assert_eq!(
            held.read.get(&slot(bt::DELIVER_TO_CITY, &[])),
            Some(&vec![city])
        );
    }

    /// A group stays as long as a rule would demand a value in it: always,
    /// under a condition the rest meets, by the tax law, or as a field of an
    /// address always offered.
    #[test]
    fn a_group_still_demanded_is_not_discarded() {
        let seller = users(bt::SELLER_NAME, &[], "Seller");
        let country = users(bt::SELLER_COUNTRY_CODE, &[], "DE");
        let name = users(bt::ITEM_NAME, &[LINE], "Item");
        let price = users(bt::ITEM_NET_PRICE, &[LINE], "1");
        let date = users(bt::ACTUAL_DELIVERY_DATE, &[], "2026-11-21");
        let outcome = |entries: &[&Entry], target: &GroupAt, law: TaxLawChoice| {
            let mut held = held(entries.iter().map(|entry| (*entry).clone()).collect());
            held.tax_law = law;
            discard(&mut held, target)
        };
        let unchecked = TaxLawChoice::Unchecked;
        let demanded = Err(EditError::StillDemanded);
        assert_eq!(outcome(&[&seller], &once(bg::SELLER), unchecked), demanded);
        assert_eq!(
            outcome(&[&country], &once(bg::SELLER_ADDRESS), unchecked),
            demanded
        );
        // The price is demanded in a line that holds more than it.
        let details = GroupAt {
            group: bg::PRICE,
            within: vec![LINE],
        };
        assert_eq!(outcome(&[&name, &price], &details, unchecked), demanded);
        // All the only line holds, it would take the line with it.
        assert_eq!(outcome(&[&price], &details, unchecked), demanded);
        // So it is in a line just added, though all its fields are empty:
        // the line goes as a whole, not the groups it needs.
        let mut line = held(Vec::new());
        for term in [bt::ITEM_NAME, bt::ITEM_NET_PRICE, bt::INVOICED_QUANTITY] {
            let _added = apply(&mut line, &slot(term, &[LINE]), Change::Add);
        }
        assert_eq!(discard(&mut line, &details), demanded);
        assert_eq!(discard(&mut line, &occurrence(&[LINE])), demanded);
        // A note is needed by no invoice: the only one goes.
        let note = [at(bg::NOTE, 0)];
        let mut noted = held(vec![users(bt::INVOICE_NOTE, &note, "Note")]);
        assert_eq!(discard(&mut noted, &occurrence(&note)), Ok(()));
        // German law demands the day of delivery, no law does not.
        let delivery = once(bg::DELIVERY);
        assert_eq!(
            outcome(&[&country, &date], &delivery, TaxLawChoice::Automatic),
            demanded
        );
        assert_eq!(outcome(&[&country, &date], &delivery, unchecked), Ok(()));
    }

    /// The answer for a group is that of the whole draft, also where some of the
    /// lines and credit transfers that look alike are left out.
    #[test]
    fn a_group_is_judged_as_by_the_whole_draft() {
        const CATEGORIES: [&str; 7] = ["S", "S", "S", "S", "E", "AE", "AE"];
        let lines: Vec<Entry> = (0..CATEGORIES.len())
            .flat_map(|index| {
                let line = [at(bg::LINE, index)];
                let allowance = [at(bg::LINE, index), at(bg::LINE_ALLOWANCE, 0)];
                [
                    users(bt::ITEM_NAME, &line, "Item"),
                    users(bt::ITEM_NET_PRICE, &line, "1"),
                    users(
                        bt::INVOICED_ITEM_VAT_CATEGORY_CODE,
                        &line,
                        CATEGORIES[index],
                    ),
                    users(bt::INVOICE_LINE_ALLOWANCE_AMOUNT, &allowance, "1"),
                ]
            })
            .chain([
                users(bt::SELLER_NAME, &[], "Seller"),
                users(bt::PAYMENT_MEANS_TYPE_CODE, &[], "58"),
            ])
            .chain((0..4).map(|index| {
                users(
                    bt::PAYMENT_ACCOUNT_IDENTIFIER,
                    &[at(bg::CREDIT_TRANSFER, index)],
                    "DE1",
                )
            }))
            .collect();
        for profile in [Profile::En16931, Profile::XRechnung] {
            let mut held = held(lines.clone());
            held.profile = profile;
            let standing = Standing::of(&held);
            assert!(standing.alike.len() < standing.by_occurrence.len());
            for group in GROUPS {
                for index in 0..CATEGORIES.len() {
                    let within: Vec<Occurrence> = repeatable_groups(Some(group.number))
                        .into_iter()
                        .enumerate()
                        .map(|(depth, number)| at(number, if depth == 0 { index } else { 0 }))
                        .collect();
                    let target = GroupAt {
                        group: group.number,
                        within,
                    };
                    assert_eq!(
                        standing.demanded_once_gone(&target),
                        standing.demanded_in(
                            &target,
                            std::iter::once(&standing.of_invoice)
                                .chain(standing.by_occurrence.values())
                        ),
                        "{target:?} under {profile:?}"
                    );
                }
            }
        }
    }
}
