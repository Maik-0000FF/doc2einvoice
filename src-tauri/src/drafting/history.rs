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
//! Any step can be undone alone, the later ones standing, as long as none of
//! them rests on it ([`Step::rests_with`]); those that do go with it, as
//! the draft would lose or falsify them otherwise. Doing again is the same
//! the other way round.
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

    /// The occurrences of repeatable groups something stands in, is set
    /// aside in or is added in.
    fn occurrences(&self) -> BTreeSet<Vec<Occurrence>> {
        self.places
            .keys()
            .flat_map(|slot| (1..=slot.within.len()).map(|length| slot.within[..length].to_vec()))
            .collect()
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

/// What names a step in the history of its draft, also once it is undone.
pub type StepId = u64;

/// A change made of a draft.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    /// What names it.
    pub id: StepId,
    /// What it did.
    pub did: Did,
    before: Side,
    after: Side,
    /// The occurrences of repeatable groups that came with it or went: those
    /// something stood in only before it, or only after it.
    occurrences: BTreeSet<Vec<Occurrence>>,
}

impl Step {
    /// The places it changed, in their order.
    pub fn places(&self) -> impl Iterator<Item = &Slot> {
        self.before.places.iter().map(|(slot, _)| slot)
    }

    /// The step that led from one content to another.
    fn between(id: StepId, did: Did, before: &Content, after: &Content) -> Self {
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
            id,
            did,
            before: side(before),
            after: side(after),
            occurrences: before
                .occurrences()
                .symmetric_difference(&after.occurrences())
                .cloned()
                .collect(),
        }
    }

    /// The value the step set, as a draft writes it; none for a step of
    /// another kind.
    #[must_use]
    pub fn value(&self) -> Option<&str> {
        let Did::Set(slot) = &self.did else {
            return None;
        };
        self.after
            .places
            .iter()
            .find(|(each, _)| each == slot)
            .and_then(|(_, state)| state.entries.first())
            .map(|(_, entry)| entry.text.as_str())
    }

    /// Whether one of two steps rests on the other, so that neither can be
    /// undone or done again without the other where that one came later.
    ///
    /// | The two steps                                    | Rest on each other |
    /// |--------------------------------------------------|--------------------|
    /// | change the same place                            | yes                |
    /// | both change the profile, or both the tax law     | yes                |
    /// | one brings or takes an occurrence of a group,    | yes                |
    /// | the other changes a place in it                  |                    |
    /// | the same, a place in a later occurrence of the   | yes: their count   |
    /// | group                                            | would have a gap   |
    /// | the same, a place in an earlier occurrence       | no                 |
    /// | change different places of one occurrence that   | no                 |
    /// | stood before and after both                      |                    |
    /// | a place and the profile or the tax law           | no                 |
    fn rests_with(&self, other: &Self) -> bool {
        let (one, another) = (&self.before, &other.before);
        let both = |a: bool, b: bool| a && b;
        both(one.profile.is_some(), another.profile.is_some())
            || both(one.law.is_some(), another.law.is_some())
            || one
                .places
                .iter()
                .any(|(slot, _)| another.places.iter().any(|(each, _)| each == slot))
            || self.carries(other)
            || other.carries(self)
    }

    /// Whether the other step changes a place in an occurrence this one
    /// brings or takes, or in a later one of the same group.
    fn carries(&self, other: &Self) -> bool {
        self.occurrences.iter().any(|named| {
            let Some((last, around)) = named.split_last() else {
                return false;
            };
            other.before.places.iter().any(|(slot, _)| {
                slot.within.starts_with(around)
                    && slot
                        .within
                        .get(around.len())
                        .is_some_and(|at| at.group == last.group && at.index >= last.index)
            })
        })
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
    /// The identifier of the next step.
    next: StepId,
}

impl History {
    /// The steps that can be undone, the newest first, at most `count`.
    #[must_use]
    pub fn undoable(&self, count: usize) -> Vec<Listed<'_>> {
        listed(self.done.iter().rev(), count)
    }

    /// The steps that can be done again, the one undone last first, at most
    /// `count`.
    #[must_use]
    pub fn redoable(&self, count: usize) -> Vec<Listed<'_>> {
        listed(self.undone.iter().rev(), count)
    }

    /// Takes a new step: what was undone before it is never done again, as
    /// it was made of a draft that is another one now.
    fn push(&mut self, did: Did, before: &Content, after: &Content) {
        self.undone.clear();
        let step = Step::between(self.next, did, before, after);
        self.next += 1;
        self.done.push_back(Arc::new(step));
        if self.done.len() > STEPS_LIMIT {
            self.done.pop_front();
        }
    }
}

/// A step as a list names it, with those that go with it.
#[derive(Debug, Clone, PartialEq)]
pub struct Listed<'a> {
    /// The step.
    pub step: &'a Step,
    /// The steps before it in the list that rest with it: chosen, it takes
    /// them along. Empty where it goes alone.
    pub with: Vec<StepId>,
}

/// The first `count` steps of a list, the one that goes next first, each
/// with the steps before it that go with it.
fn listed<'a>(steps: impl Iterator<Item = &'a Arc<Step>>, count: usize) -> Vec<Listed<'a>> {
    let steps: Vec<&Step> = steps.take(count).map(Arc::as_ref).collect();
    (0..steps.len())
        .map(|chosen| Listed {
            step: steps[chosen],
            with: going_with(&steps, chosen)
                .into_iter()
                .filter(|at| *at != chosen)
                .map(|at| steps[at].id)
                .collect(),
        })
        .collect()
}

/// The positions of the steps that go where the one at `chosen` does, in the
/// order of the list, that one last. The list begins with the step that goes
/// next: only those before the chosen one can rest on it, and those that
/// rest on one of these go as well.
fn going_with(steps: &[&Step], chosen: usize) -> Vec<usize> {
    let mut going = vec![chosen];
    for at in (0..chosen).rev() {
        if going.iter().any(|each| steps[*each].rests_with(steps[at])) {
            going.push(at);
        }
    }
    going.reverse();
    going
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
        held.history.push(did, &before, &after);
    }
    Ok(())
}

/// Undoes a step that stands: the one named, or the newest where none is,
/// with those resting on it. Returns the steps undone, the one asked for
/// last, or none where there was none: what the interface then says was
/// undone is what was.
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
/// | changed further, the step named an earlier | without that one, the others    |
/// | one                                        | standing                        |
/// | the same, later steps rest on it           | without those as well; each can |
/// |                                            | be done again                   |
/// | has no step of that name                   | as it was: none                 |
///
/// Undoing counts as a change of the draft: its revision goes on, as the
/// answers of the core are told apart by it.
pub fn undo(held: &mut Held, chosen: Option<StepId>) -> Vec<Arc<Step>> {
    let (going, left) = parted(held.history.done.iter().rev(), chosen);
    for step in &going {
        put(held, &step.before);
    }
    held.history.done = left.into_iter().rev().collect();
    held.history.undone.extend(going.iter().cloned());
    going
}

/// Does a step undone again: the one named, or the one undone last where
/// none is, with those undone it rests on. Returns the steps done again, the
/// one asked for last, or none where there was none.
pub fn redo(held: &mut Held, chosen: Option<StepId>) -> Vec<Arc<Step>> {
    let (going, left) = parted(held.history.undone.iter().rev(), chosen);
    for step in &going {
        put(held, &step.after);
    }
    held.history.undone = left.into_iter().rev().collect();
    held.history.done.extend(going.iter().cloned());
    going
}

/// A list of steps parted into those that go with the one chosen, in the
/// order they go in, and those left; none go where the list has none of that
/// name.
fn parted<'a>(
    steps: impl Iterator<Item = &'a Arc<Step>>,
    chosen: Option<StepId>,
) -> (Vec<Arc<Step>>, Vec<Arc<Step>>) {
    let steps: Vec<&Arc<Step>> = steps.collect();
    let at = match chosen {
        None => (!steps.is_empty()).then_some(0),
        Some(id) => steps.iter().position(|step| step.id == id),
    };
    let plain: Vec<&Step> = steps.iter().map(AsRef::as_ref).collect();
    let going = at.map_or_else(Vec::new, |at| going_with(&plain, at));
    let (gone, left): (Vec<_>, Vec<_>) = steps
        .iter()
        .enumerate()
        .partition(|(at, _)| going.contains(at));
    let plain = |part: Vec<(usize, &&Arc<Step>)>| {
        part.into_iter()
            .map(|(_, step)| Arc::clone(step))
            .collect::<Vec<_>>()
    };
    (plain(gone), plain(left))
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

    use super::{Content, Did, STEPS_LIMIT, StepId, recorded};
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
        !super::undo(held, None).is_empty()
    }

    fn redo(held: &mut Held) -> bool {
        !super::redo(held, None).is_empty()
    }

    /// The steps that can be undone, the newest first, each with those that
    /// go with it.
    fn undoable(held: &Held) -> Vec<(StepId, Vec<StepId>)> {
        held.history
            .undoable(STEPS_LIMIT)
            .into_iter()
            .map(|listed| (listed.step.id, listed.with))
            .collect()
    }

    /// The same of those that can be done again.
    fn redoable(held: &Held) -> Vec<(StepId, Vec<StepId>)> {
        held.history
            .redoable(STEPS_LIMIT)
            .into_iter()
            .map(|listed| (listed.step.id, listed.with))
            .collect()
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
        assert!(!redoable(&held).is_empty());
        assert_eq!(change(&mut held, &number, set("C")), Ok(()));
        assert!(redoable(&held).is_empty());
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

    /// Adds an item name and a quantity at an invoice line, as one step.
    fn add_line(held: &mut Held, index: usize) -> Result<(), EditError> {
        let within = [at(bg::LINE, index)];
        let places = [
            slot(bt::ITEM_NAME, &within),
            slot(bt::INVOICED_QUANTITY, &within),
        ];
        recorded(held, Did::Added(places.to_vec()), |held| {
            edit::add_all(held, &places)
        })
    }

    // The table of Step::rests_with, row by row: the steps each takes along.
    #[test]
    fn a_step_takes_along_the_later_ones_that_rest_on_it() {
        let name = |index| slot(bt::ITEM_NAME, &[at(bg::LINE, index)]);
        let mut held = held();
        assert_eq!(
            change(&mut held, &slot(bt::INVOICE_NUMBER, &[]), set("A")),
            Ok(())
        );
        assert_eq!(change(&mut held, &name(0), set("First")), Ok(()));
        assert_eq!(add_line(&mut held, 1), Ok(()));
        assert_eq!(change(&mut held, &name(1), set("Second")), Ok(()));
        assert_eq!(add_line(&mut held, 2), Ok(()));
        assert_eq!(
            change(&mut held, &slot(bt::INVOICE_NUMBER, &[]), set("B")),
            Ok(())
        );
        assert_eq!(
            undoable(&held),
            [
                (5, vec![]),
                // The third line goes alone, the second with what was typed
                // in it and the third, whose count would have a gap.
                (4, vec![]),
                (3, vec![]),
                (2, vec![4, 3]),
                (1, vec![]),
                (0, vec![5]),
            ]
        );
    }

    #[test]
    fn a_step_undone_alone_leaves_the_later_ones_and_is_done_again_alone() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let buyer = slot(bt::BUYER_NAME, &[]);
        let mut held = held();
        assert_eq!(change(&mut held, &number, set("A")), Ok(()));
        assert_eq!(change(&mut held, &buyer, set("Buyer")), Ok(()));
        let both = Content::of(&held);
        assert!(!super::undo(&mut held, Some(0)).is_empty());
        let text = |held: &Held, term: u16| -> Vec<String> {
            held.draft
                .entries
                .iter()
                .filter(|entry| entry.term == term)
                .map(|entry| entry.text.clone())
                .collect()
        };
        assert_eq!(text(&held, bt::INVOICE_NUMBER), ["RE-1"]);
        assert_eq!(text(&held, bt::BUYER_NAME), ["Buyer"]);
        assert_eq!(redoable(&held), [(0, vec![])]);
        assert!(super::undo(&mut held, Some(0)).is_empty());
        assert!(super::redo(&mut held, Some(1)).is_empty());
        assert!(!super::redo(&mut held, Some(0)).is_empty());
        assert!(both.same_as(&Content::of(&held)));
    }

    #[test]
    fn a_step_done_again_takes_along_those_it_rests_on() {
        let name = slot(bt::ITEM_NAME, &[at(bg::LINE, 1)]);
        let mut held = held();
        assert_eq!(add_line(&mut held, 1), Ok(()));
        assert_eq!(change(&mut held, &name, set("Second")), Ok(()));
        let whole = Content::of(&held);
        assert!(!super::undo(&mut held, Some(0)).is_empty());
        assert_eq!(redoable(&held), [(0, vec![]), (1, vec![0])]);
        assert!(!super::redo(&mut held, Some(1)).is_empty());
        assert!(whole.same_as(&Content::of(&held)));
        assert_eq!(undoable(&held).len(), 2);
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

    /// How many drafts are changed by chance, and how often each.
    const RUNS: u64 = 60;
    const CHANGES: usize = 40;

    /// The places changed by chance: with two values read, one and none, in
    /// a line read and in one that comes and goes.
    fn places() -> [Slot; 6] {
        let line = |index| [at(bg::LINE, index)];
        [
            slot(bt::BUYER_NAME, &[]),
            slot(bt::INVOICE_NUMBER, &[]),
            slot(bt::BUYER_REFERENCE, &[]),
            slot(bt::ITEM_NAME, &line(0)),
            slot(bt::ITEM_NAME, &line(1)),
            slot(bt::INVOICED_QUANTITY, &line(1)),
        ]
    }

    /// Numbers below the one asked for, the same for a seed on every run.
    fn drawn(seed: u64) -> impl FnMut(usize) -> usize {
        // The multiplier and increment of a common linear congruential
        // generator (Knuth's MMIX).
        const MULTIPLIER: u64 = 6_364_136_223_846_793_005;
        const INCREMENT: u64 = 1_442_695_040_888_963_407;
        let mut state = seed;
        move |below| {
            state = state.wrapping_mul(MULTIPLIER).wrapping_add(INCREMENT);
            usize::try_from(state >> 33).unwrap_or_default() % below.max(1)
        }
    }

    /// Whether the occurrences of the lines are counted without a gap.
    fn lines_without_a_gap(held: &Held) -> bool {
        let lines: BTreeSet<usize> = Content::of(held)
            .occurrences()
            .iter()
            .filter_map(|within| within.first())
            .filter(|first| first.group == bg::LINE)
            .map(|first| first.index)
            .collect();
        lines.iter().copied().eq(0..lines.len())
    }

    /// Single steps undone and done again by chance, anywhere in the lists:
    /// the draft is always the one read with the steps that stand, made in
    /// their order; no line is left behind a gap; and all undone, it is as
    /// it was read.
    #[test]
    fn steps_undone_and_done_again_by_choice_leave_what_the_others_made() {
        let places = places();
        for seed in 0..RUNS {
            let mut draw = drawn(seed);
            let mut held = held();
            let first = held.clone();
            for count in 0..CHANGES {
                let place = &places[draw(places.len())];
                // A change refused is none: the lists are what is looked at.
                let _refused = match draw(7) {
                    0 => change(&mut held, place, Change::Remove),
                    1 => change(&mut held, place, Change::Restore),
                    2 => add_line(&mut held, 1),
                    3 | 4 => {
                        let ids = undoable(&held);
                        if let Some((id, _)) = ids.get(draw(ids.len())) {
                            assert!(!super::undo(&mut held, Some(*id)).is_empty());
                        }
                        Ok(())
                    }
                    5 => {
                        let ids = redoable(&held);
                        if let Some((id, _)) = ids.get(draw(ids.len())) {
                            assert!(!super::redo(&mut held, Some(*id)).is_empty());
                        }
                        Ok(())
                    }
                    _ => change(&mut held, place, set(&format!("{}", count % 3))),
                };
                let mut made = first.clone();
                for step in &held.history.done {
                    super::put(&mut made, &step.after);
                }
                assert!(
                    Content::of(&made).same_as(&Content::of(&held)),
                    "run {seed}, change {count}"
                );
            }
            while undo(&mut held) {}
            assert!(
                Content::of(&first).same_as(&Content::of(&held)),
                "run {seed}"
            );
        }
    }

    /// Lines added and typed in, any of them undone: none is left behind a
    /// gap in their count, which would keep the draft from becoming an
    /// invoice.
    #[test]
    fn no_step_undone_by_choice_leaves_a_gap_between_the_lines() {
        const LINES: usize = 4;
        for chosen in 0..2 * LINES {
            let mut held = held();
            for index in 1..=LINES {
                assert_eq!(add_line(&mut held, index), Ok(()));
                let name = slot(bt::ITEM_NAME, &[at(bg::LINE, index)]);
                assert_eq!(change(&mut held, &name, set("Item")), Ok(()));
            }
            let id = undoable(&held)[chosen].0;
            assert!(!super::undo(&mut held, Some(id)).is_empty());
            assert!(lines_without_a_gap(&held), "step {id}");
        }
    }

    /// Changes drawn by chance, undone and done again in between: going all
    /// the way back meets the draft as it was read, whatever was done.
    #[test]
    fn any_run_of_changes_leads_back_to_the_draft_as_it_was_read() {
        let line = |index| [at(bg::LINE, index)];
        let places = places();
        for seed in 0..RUNS {
            let mut draw = drawn(seed);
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
