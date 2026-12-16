// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The history of a draft: every change made of it, to be undone and done
//! again while the draft is open.
//!
//! A step keeps what it changed alone: the places whose values, set aside
//! values or marks it changed, as they were before and after, and the
//! profile and the tax law where it changed them. What a change does is not
//! repeated here: it is looked at before and after ([`recorded`]), so that a
//! change of any kind is undone the same way, also one added later.
//!
//! The history belongs to its draft while that is open: it is neither saved
//! nor backed up.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use doc2einvoice_model::{Entry, Occurrence};
use doc2einvoice_validation::Profile;

use super::edit::Slot;
use super::legal::TaxLawChoice;
use super::session::Held;

/// The most steps kept: the oldest goes for each one more. Far more than
/// anyone goes back through, and no more than a draft edited all day needs.
pub const STEPS_LIMIT: usize = 1_000;

/// What a step did, as the interface names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Did {
    /// A value was set at a place.
    Set(Slot),
    /// The field of a place was emptied.
    Emptied(Slot),
    /// A place was removed.
    Removed(Slot),
    /// What was read at a place was brought back.
    Restored(Slot),
    /// Places were added together: one field, or those a group begins with.
    Added(Vec<Slot>),
    /// An occurrence of a repeatable group was discarded, the one named
    /// last.
    Discarded(Vec<Occurrence>),
    /// The draft was written for another profile.
    Standard,
    /// The draft was checked by another tax law.
    TaxLaw,
}

/// A place of a draft at a moment.
#[derive(Debug, Clone, PartialEq, Default)]
struct PlaceState {
    /// What stands there, each with its position among all values of the
    /// draft, so that it is put back where it stood.
    entries: Vec<(usize, Entry)>,
    /// What is set aside for it.
    read: Option<Vec<Entry>>,
    /// Whether the user added it.
    added: bool,
}

impl PlaceState {
    /// Whether both say the same of the place, wherever among the values of
    /// the other places its own stand: those move as others come and go.
    fn same_as(&self, other: &Self) -> bool {
        let values = |state: &Self| -> Vec<Entry> {
            state
                .entries
                .iter()
                .map(|(_, entry)| entry.clone())
                .collect()
        };
        self.read == other.read && self.added == other.added && values(self) == values(other)
    }
}

/// The tax law of a draft as it is chosen: the choice, and the name of one
/// the draft file chose that this version does not know.
type Law = (TaxLawChoice, Option<String>);

/// All a user can change of a draft, at a moment: what two states are
/// compared by, to find what a change did and whether a draft is as it was
/// saved.
#[derive(Debug, Clone, PartialEq)]
pub struct Content {
    places: BTreeMap<Slot, PlaceState>,
    profile: Profile,
    law: Law,
}

impl Content {
    /// The content of the draft held, as it is now.
    #[must_use]
    pub fn of(held: &Held) -> Self {
        let mut places: BTreeMap<Slot, PlaceState> = BTreeMap::new();
        for (position, entry) in held.draft.entries.iter().enumerate() {
            places
                .entry(slot_of(entry))
                .or_default()
                .entries
                .push((position, entry.clone()));
        }
        for (slot, read) in &held.read {
            places.entry(slot.clone()).or_default().read = Some(read.clone());
        }
        for slot in &held.added {
            places.entry(slot.clone()).or_default().added = true;
        }
        Self {
            places,
            profile: held.profile,
            law: law_of(held),
        }
    }

    /// Whether both hold the same: at every place the same values in the
    /// same order, the same profile and the same tax law.
    ///
    /// | The two differ in                              | Same |
    /// |------------------------------------------------|------|
    /// | nothing                                        | yes  |
    /// | the order of values of different places        | yes  |
    /// | the order of two values of one place           | no   |
    /// | a value, its scheme or its origin              | no   |
    /// | what is set aside for a place, a place added   | no   |
    /// | the profile, the tax law, one not known        | no   |
    #[must_use]
    pub fn same_as(&self, other: &Self) -> bool {
        self.profile == other.profile
            && self.law == other.law
            && self.changed_places(other).next().is_none()
    }

    /// The places at which the two differ.
    fn changed_places<'a>(&'a self, other: &'a Self) -> impl Iterator<Item = &'a Slot> {
        let named: BTreeSet<&Slot> = self.places.keys().chain(other.places.keys()).collect();
        named.into_iter().filter(
            |slot| match (self.places.get(slot), other.places.get(slot)) {
                (Some(one), Some(another)) => !one.same_as(another),
                _ => true,
            },
        )
    }

    /// What stands at a place; nothing for one it does not name.
    fn at(&self, slot: &Slot) -> PlaceState {
        self.places.get(slot).cloned().unwrap_or_default()
    }
}

/// What a step found and what it left, of all it changed.
#[derive(Debug, Clone, PartialEq)]
struct Side {
    places: Vec<(Slot, PlaceState)>,
    profile: Option<Profile>,
    law: Option<Law>,
}

/// A change made of a draft.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    /// What it did.
    pub did: Did,
    before: Side,
    after: Side,
}

impl Step {
    /// The places it changed, in their order.
    pub fn places(&self) -> impl Iterator<Item = &Slot> {
        self.before.places.iter().map(|(slot, _)| slot)
    }

    /// The step that led from one content to another.
    fn between(did: Did, before: &Content, after: &Content) -> Self {
        let changed: Vec<&Slot> = before.changed_places(after).collect();
        let side = |of: &Content| Side {
            places: changed
                .iter()
                .map(|slot| ((*slot).clone(), of.at(slot)))
                .collect(),
            profile: (before.profile != after.profile).then_some(of.profile),
            law: (before.law != after.law).then(|| of.law.clone()),
        };
        Self {
            did,
            before: side(before),
            after: side(after),
        }
    }
}

/// The steps of a draft. A copy of a draft shares them, so that copying it
/// costs no copy of what they hold.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct History {
    /// The steps that stand, the newest last.
    done: VecDeque<Arc<Step>>,
    /// The steps undone, the one undone last at the end: it is done again
    /// first.
    undone: Vec<Arc<Step>>,
}

impl History {
    /// The step undone next, if any.
    #[must_use]
    pub fn next_undone(&self) -> Option<&Step> {
        self.done.back().map(Arc::as_ref)
    }

    /// The step done again next, if any.
    #[must_use]
    pub fn next_redone(&self) -> Option<&Step> {
        self.undone.last().map(Arc::as_ref)
    }

    /// Takes a new step: what was undone before it is never done again, as
    /// it was made of a draft that is another one now.
    fn push(&mut self, step: Step) {
        self.undone.clear();
        self.done.push_back(Arc::new(step));
        if self.done.len() > STEPS_LIMIT {
            self.done.pop_front();
        }
    }
}

/// Makes a change of a draft and keeps it as a step of its history.
///
/// | The change                              | The history                        |
/// |-----------------------------------------|------------------------------------|
/// | changes the draft                       | one step more, whatever number of  |
/// |                                         | places it changed; nothing is left |
/// |                                         | to be done again                   |
/// | leaves it as it was (a value set again) | as it was, also what was undone    |
/// | is refused                              | as it was                          |
/// | is one step over the limit              | the oldest step goes               |
///
/// # Errors
///
/// Returns why `change` was not made.
pub fn recorded<Error>(
    held: &mut Held,
    did: Did,
    change: impl FnOnce(&mut Held) -> Result<(), Error>,
) -> Result<(), Error> {
    let before = Content::of(held);
    change(held)?;
    let after = Content::of(held);
    if !before.same_as(&after) {
        held.history.push(Step::between(did, &before, &after));
    }
    Ok(())
}

/// Undoes the newest step that stands. Returns it, or nothing where there is
/// none: what the interface then says was undone is what was.
///
/// | The draft                                  | Afterwards                      |
/// |--------------------------------------------|---------------------------------|
/// | changed by one step or more                | as before the newest, which can |
/// |                                            | be done again                   |
/// | not changed, or every step undone          | as it was: none                 |
/// | a place the step added                     | gone with its value             |
/// | an occurrence the step discarded           | there with all it held          |
/// | a tax law of the file this version does    | named again as the one chosen   |
/// | not know, given up by the step             |                                 |
///
/// Undoing counts as a change of the draft: its revision goes on, as the
/// answers of the core are told apart by it.
pub fn undo(held: &mut Held) -> Option<Arc<Step>> {
    let step = held.history.done.pop_back()?;
    put(held, &step.before);
    held.history.undone.push(Arc::clone(&step));
    Some(step)
}

/// Does the step undone last again. Returns it, or nothing where there is
/// none.
pub fn redo(held: &mut Held) -> Option<Arc<Step>> {
    let step = held.history.undone.pop()?;
    put(held, &step.after);
    held.history.done.push_back(Arc::clone(&step));
    Some(step)
}

/// Puts one side of a step into the draft: its places hold what they held
/// then, every other place is left as it is.
///
/// The values go back to their positions from the first on: with the others
/// in their order, each then stands where it stood.
fn put(held: &mut Held, side: &Side) {
    let touched: BTreeSet<&Slot> = side.places.iter().map(|(slot, _)| slot).collect();
    held.draft
        .entries
        .retain(|entry| !touched.contains(&slot_of(entry)));
    let mut entries: Vec<&(usize, Entry)> = side
        .places
        .iter()
        .flat_map(|(_, state)| &state.entries)
        .collect();
    entries.sort_by_key(|(position, _)| *position);
    for (position, entry) in entries {
        let position = (*position).min(held.draft.entries.len());
        held.draft.entries.insert(position, entry.clone());
    }
    for (slot, state) in &side.places {
        match &state.read {
            Some(read) => held.read.insert(slot.clone(), read.clone()),
            None => held.read.remove(slot),
        };
        if state.added {
            held.added.insert(slot.clone());
        } else {
            held.added.remove(slot);
        }
    }
    if let Some(profile) = side.profile {
        held.profile = profile;
    }
    if let Some((choice, unread)) = &side.law {
        held.tax_law = *choice;
        held.tax_law_unread.clone_from(unread);
    }
    held.count_change();
}

/// The place a value stands at.
fn slot_of(entry: &Entry) -> Slot {
    Slot {
        term: entry.term,
        within: entry.within.clone(),
    }
}

/// The tax law of the draft held, as it is chosen.
fn law_of(held: &Held) -> Law {
    (held.tax_law, held.tax_law_unread.clone())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::Arc;

    use doc2einvoice_model::{Draft, Entry, Occurrence, Origin, Scheme, bg, bt};
    use doc2einvoice_validation::Profile;

    use super::{Content, Did, STEPS_LIMIT, recorded};
    use crate::drafting::edit::{self, Change, EditError, Slot};
    use crate::drafting::legal::TaxLawChoice;
    use crate::drafting::session::Held;

    fn at(group: u16, index: usize) -> Occurrence {
        Occurrence { group, index }
    }

    fn slot(term: u16, within: &[Occurrence]) -> Slot {
        Slot {
            term,
            within: within.to_vec(),
        }
    }

    fn read(term: u16, within: &[Occurrence], text: &str) -> Entry {
        Entry::new(term, text, Origin::Rule).in_occurrences(within.to_vec())
    }

    /// A draft with two values read for the buyer's name, so that places
    /// with several values and the order of all values are looked at.
    fn held() -> Held {
        let line = [at(bg::LINE, 0)];
        Held::read_from(
            "invoice.pdf".to_owned(),
            Arc::default(),
            Vec::new(),
            Draft {
                entries: vec![
                    read(bt::BUYER_NAME, &[], "Head"),
                    read(bt::INVOICE_NUMBER, &[], "RE-1"),
                    read(bt::BUYER_NAME, &[], "Foot"),
                    read(bt::ITEM_NAME, &line, "Item"),
                ],
            },
        )
    }

    fn set(text: &str) -> Change {
        Change::Set {
            text: text.to_owned(),
            scheme: None,
        }
    }

    fn change(held: &mut Held, slot: &Slot, change: Change) -> Result<(), EditError> {
        recorded(held, Did::Set(slot.clone()), |held| {
            edit::apply(held, slot, change)
        })
    }

    fn undo(held: &mut Held) -> bool {
        super::undo(held).is_some()
    }

    fn redo(held: &mut Held) -> bool {
        super::redo(held).is_some()
    }

    /// What a user sees and saves of a draft, with the order of its values.
    fn all(held: &Held) -> (Vec<Entry>, Content) {
        (held.draft.entries.clone(), Content::of(held))
    }

    #[test]
    fn a_change_is_undone_and_done_again_with_every_value_at_its_position() {
        let buyer = slot(bt::BUYER_NAME, &[]);
        let mut held = held();
        let first = all(&held);
        assert_eq!(change(&mut held, &buyer, set("Buyer")), Ok(()));
        let second = all(&held);
        assert_ne!(first, second);
        assert!(undo(&mut held));
        assert_eq!(all(&held), first);
        assert!(redo(&mut held));
        assert_eq!(all(&held), second);
        assert!(!redo(&mut held));
    }

    #[test]
    fn nothing_is_undone_in_a_draft_not_changed() {
        let mut held = held();
        let revision = held.revision;
        assert!(!undo(&mut held));
        assert!(!redo(&mut held));
        assert_eq!(held.revision, revision);
    }

    /// Every kind of change, undone from the last to the first and done
    /// again: each state on the way is met again exactly, and the revision
    /// only goes on.
    #[test]
    fn every_kind_of_change_is_undone_to_the_state_before_it() {
        let buyer = slot(bt::BUYER_NAME, &[]);
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let second_line = [at(bg::LINE, 1)];
        let added = [
            slot(bt::ITEM_NAME, &second_line),
            slot(bt::INVOICED_QUANTITY, &second_line),
        ];
        let mut held = held();
        held.tax_law_unread = Some("later".to_owned());
        let mut states = vec![all(&held)];
        let mut made = |held: &mut Held, outcome: Result<(), EditError>| {
            assert_eq!(outcome, Ok(()));
            states.push(all(held));
        };
        let outcome = change(&mut held, &buyer, set("Buyer"));
        made(&mut held, outcome);
        let outcome = change(&mut held, &buyer, set("Other"));
        made(&mut held, outcome);
        let outcome = change(&mut held, &buyer, set(""));
        made(&mut held, outcome);
        let outcome = change(&mut held, &buyer, Change::Restore);
        made(&mut held, outcome);
        let outcome = change(&mut held, &number, Change::Remove);
        made(&mut held, outcome);
        let outcome = recorded(&mut held, Did::Added(added.to_vec()), |held| {
            edit::add_all(held, &added)
        });
        made(&mut held, outcome);
        let outcome = change(&mut held, &added[0], set("Second"));
        made(&mut held, outcome);
        let outcome = recorded(&mut held, Did::Discarded(second_line.to_vec()), |held| {
            edit::discard(held, &second_line)
        });
        made(&mut held, outcome);
        let outcome = recorded(&mut held, Did::Standard, |held| {
            held.write_for(Profile::XRechnung);
            Ok(())
        });
        made(&mut held, outcome);
        let outcome = recorded(&mut held, Did::TaxLaw, |held| {
            held.check_by(TaxLawChoice::Unchecked);
            Ok(())
        });
        made(&mut held, outcome);

        let mut revision = held.revision;
        for state in states.iter().rev().skip(1) {
            assert!(undo(&mut held));
            assert_eq!(&all(&held), state);
            assert!(held.revision > revision);
            revision = held.revision;
        }
        assert!(!undo(&mut held));
        assert_eq!(held.tax_law_unread.as_deref(), Some("later"));
        for state in states.iter().skip(1) {
            assert!(redo(&mut held));
            assert_eq!(&all(&held), state);
        }
        assert!(!redo(&mut held));
    }

    // The table of recorded, row by row.
    #[test]
    fn a_step_is_kept_only_for_a_change_and_clears_what_was_undone() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let mut held = held();
        assert_eq!(change(&mut held, &number, set("A")), Ok(()));
        assert_eq!(change(&mut held, &number, set("B")), Ok(()));
        assert!(undo(&mut held));
        // The value that stands set again, and a change refused: neither is
        // a step, and what was undone can still be done again.
        assert_eq!(change(&mut held, &number, set("A")), Ok(()));
        assert!(change(&mut held, &number, set("  ")).is_err());
        assert!(held.history.next_redone().is_some());
        assert_eq!(change(&mut held, &number, set("C")), Ok(()));
        assert!(held.history.next_redone().is_none());
        assert!(undo(&mut held));
        assert!(undo(&mut held));
        assert!(!undo(&mut held));
    }

    #[test]
    fn the_oldest_step_goes_over_the_limit() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let mut held = held();
        for count in 0..=STEPS_LIMIT {
            assert_eq!(change(&mut held, &number, set(&count.to_string())), Ok(()));
        }
        let undone = std::iter::from_fn(|| undo(&mut held).then_some(())).count();
        assert_eq!(undone, STEPS_LIMIT);
        // The first value set stands: what was before it is out of reach.
        let left: Vec<&str> = held
            .draft
            .entries
            .iter()
            .filter(|entry| entry.term == bt::INVOICE_NUMBER)
            .map(|entry| entry.text.as_str())
            .collect();
        assert_eq!(left, ["0"]);
    }

    // The table of Content::same_as, row by row.
    #[test]
    fn two_contents_are_the_same_by_what_stands_at_each_place() {
        let one = held();
        let content = Content::of(&one);
        let differs = |change: &dyn Fn(&mut Held)| {
            let mut other = one.clone();
            change(&mut other);
            !content.same_as(&Content::of(&other))
        };
        assert!(!differs(&|_| {}));
        assert!(!differs(&|held| held.draft.entries.swap(0, 1)));
        assert!(differs(&|held| held.draft.entries.swap(0, 2)));
        assert!(differs(&|held| held.draft.entries[1].text.push('x')));
        assert!(differs(&|held| {
            held.draft.entries[1].scheme = Some(Scheme {
                identifier: "EM".to_owned(),
                version: None,
            });
        }));
        assert!(differs(&|held| {
            held.draft.entries[1].origin = Origin::User;
        }));
        assert!(differs(&|held| {
            held.added = BTreeSet::from([slot(bt::BUYER_REFERENCE, &[])]);
        }));
        assert!(differs(&|held| {
            held.read.insert(slot(bt::BUYER_REFERENCE, &[]), Vec::new());
        }));
        assert!(differs(&|held| held.profile = Profile::XRechnung));
        assert!(differs(&|held| held.tax_law = TaxLawChoice::Unchecked));
        assert!(differs(&|held| held.tax_law_unread = Some("x".to_owned())));
    }

    // The table of Held::unsaved, row by row.
    #[test]
    fn a_draft_is_unsaved_by_what_it_holds_not_by_how_often_it_changed() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let mut held = held();
        assert!(!held.unsaved());
        assert_eq!(change(&mut held, &number, set("A")), Ok(()));
        assert!(held.unsaved());
        assert!(undo(&mut held));
        assert!(!held.unsaved());
        assert!(redo(&mut held));
        assert!(held.unsaved());
        let mut held = held.with_nothing_unsaved();
        assert!(!held.unsaved());
        assert!(undo(&mut held));
        assert!(held.unsaved());
        held.saved_content = None;
        assert!(held.unsaved());
    }

    /// Changes drawn by chance, undone and done again in between: going all
    /// the way back meets the draft as it was read, whatever was done.
    #[test]
    fn any_run_of_changes_leads_back_to_the_draft_as_it_was_read() {
        // The multiplier and increment of a common linear congruential
        // generator (Knuth's MMIX).
        const MULTIPLIER: u64 = 6_364_136_223_846_793_005;
        const INCREMENT: u64 = 1_442_695_040_888_963_407;
        const RUNS: u64 = 60;
        const CHANGES: usize = 40;
        let line = |index| [at(bg::LINE, index)];
        let places = [
            slot(bt::BUYER_NAME, &[]),
            slot(bt::INVOICE_NUMBER, &[]),
            slot(bt::BUYER_REFERENCE, &[]),
            slot(bt::ITEM_NAME, &line(0)),
            slot(bt::ITEM_NAME, &line(1)),
            slot(bt::INVOICED_QUANTITY, &line(1)),
        ];
        for seed in 0..RUNS {
            let mut state = seed;
            let mut draw = |below: usize| {
                state = state.wrapping_mul(MULTIPLIER).wrapping_add(INCREMENT);
                usize::try_from(state >> 33).unwrap_or_default() % below
            };
            let mut held = held();
            let first = all(&held);
            for count in 0..CHANGES {
                let place = &places[draw(places.len())];
                // A change refused is none: what is asked for is the way
                // back over those made.
                let _refused = match draw(8) {
                    0 => change(&mut held, place, set("")),
                    1 => change(&mut held, place, Change::Remove),
                    2 => change(&mut held, place, Change::Restore),
                    3 => change(&mut held, place, Change::Add),
                    4 => recorded(&mut held, Did::Discarded(line(1).to_vec()), |held| {
                        edit::discard(held, &line(1))
                    }),
                    5 => {
                        undo(&mut held);
                        Ok(())
                    }
                    6 => {
                        redo(&mut held);
                        Ok(())
                    }
                    _ => change(&mut held, place, set(&format!("{}", count % 3))),
                };
            }
            let last = all(&held);
            let steps = std::iter::from_fn(|| undo(&mut held).then_some(())).count();
            assert_eq!(all(&held), first, "run {seed}");
            assert!(!held.unsaved(), "run {seed}");
            for _ in 0..steps {
                assert!(redo(&mut held));
            }
            assert_eq!(all(&held), last, "run {seed}");
        }
    }
}
