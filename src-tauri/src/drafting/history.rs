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
//! A step names its places as they are counted now: where an occurrence of a
//! group went and the later ones moved up, the steps made in those before
//! that moved with them ([`numbering`](super::numbering)).
//!
//! The history belongs to its draft while that is open: it is neither saved
//! nor backed up.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use doc2einvoice_model::{Entry, Occurrence};
use doc2einvoice_validation::Profile;

use super::edit::{GroupAt, Slot};
use super::legal::TaxLawChoice;
use super::numbering::{self, Renumbered};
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
    /// A group was discarded whole.
    Discarded(GroupAt),
    /// The draft was written for another profile.
    Standard,
    /// The draft was checked by another tax law.
    TaxLaw,
}

impl Did {
    /// Names its places as they are counted from now on.
    fn rename(&mut self, renumbered: &Renumbered) {
        match self {
            Self::Set(slot) | Self::Emptied(slot) | Self::Removed(slot) | Self::Restored(slot) => {
                renumbered.rename(&mut slot.within);
            }
            Self::Added(slots) => {
                for slot in slots {
                    renumbered.rename(&mut slot.within);
                }
            }
            Self::Discarded(group) => renumbered.rename(&mut group.within),
            Self::Standard | Self::TaxLaw => {}
        }
    }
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
    /// Names where its values stand as it is counted from now on.
    fn rename(&mut self, renumbered: &Renumbered) {
        let standing = self.entries.iter_mut().map(|(_, entry)| entry);
        for entry in standing.chain(self.read.iter_mut().flatten()) {
            renumbered.rename(&mut entry.within);
        }
    }

    /// Whether the place is shown for what it holds: a value, or that the
    /// user added it.
    fn stands(&self) -> bool {
        self.added || !self.entries.is_empty()
    }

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

    /// Names its places as they are counted from now on.
    fn rename(&mut self, renumbered: &Renumbered) {
        self.places = std::mem::take(&mut self.places)
            .into_iter()
            .map(|(mut slot, mut state)| {
                renumbered.rename(&mut slot.within);
                state.rename(renumbered);
                (slot, state)
            })
            .collect();
    }

    /// The occurrences of repeatable groups something stands in or is added
    /// in. One with nothing but what is set aside is shown nowhere, and
    /// counts for none.
    #[must_use]
    pub fn occurrences(&self) -> BTreeSet<Vec<Occurrence>> {
        self.places
            .iter()
            .filter(|(_, state)| state.stands())
            .flat_map(|(slot, _)| occurrences_of(slot))
            .map(<[Occurrence]>::to_vec)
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
    /// Those of them that held nothing before it without being gone: an index
    /// nothing was read for. Undone, they hold nothing again.
    empty: BTreeSet<Vec<Occurrence>>,
}

impl Step {
    /// The places it changed, in their order.
    pub fn places(&self) -> impl Iterator<Item = &Slot> {
        self.before.places.iter().map(|(slot, _)| slot)
    }

    /// What stands at the places it changed once it went the way given.
    fn side(&self, way: Way) -> &Side {
        match way {
            Way::Back => &self.before,
            Way::On => &self.after,
        }
    }

    /// Whether it names a place in the occurrences renumbered.
    fn is_concerned_by(&self, renumbered: &Renumbered) -> bool {
        self.places().any(|slot| renumbered.concerns(&slot.within))
            || self
                .occurrences
                .iter()
                .any(|each| renumbered.concerns(each))
    }

    /// Names its places as they are counted from now on.
    fn rename(&mut self, renumbered: &Renumbered) {
        self.did.rename(renumbered);
        for side in [&mut self.before, &mut self.after] {
            for (slot, state) in &mut side.places {
                renumbered.rename(&mut slot.within);
                state.rename(renumbered);
            }
            side.places.sort_by(|(one, _), (other, _)| one.cmp(other));
        }
        self.occurrences = renamed(&self.occurrences, renumbered);
        self.empty = renamed(&self.empty, renumbered);
    }

    /// The step that led from one content to another. `empty` are the
    /// occurrences that held nothing before it without being gone.
    fn between(
        id: StepId,
        did: Did,
        before: &Content,
        after: &Content,
        empty: &BTreeSet<Vec<Occurrence>>,
    ) -> Self {
        let changed: Vec<&Slot> = before.changed_places(after).collect();
        let side = |of: &Content| Side {
            places: changed
                .iter()
                .map(|slot| ((*slot).clone(), of.at(slot)))
                .collect(),
            profile: (before.profile != after.profile).then_some(of.profile),
            law: (before.law != after.law).then(|| of.law.clone()),
        };
        let (stood, stands) = (before.occurrences(), after.occurrences());
        let occurrences: BTreeSet<Vec<Occurrence>> =
            stood.symmetric_difference(&stands).cloned().collect();
        let empty = occurrences.intersection(empty).cloned().collect();
        Self {
            id,
            did,
            before: side(before),
            after: side(after),
            occurrences,
            empty,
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
    /// | the same, a place in another occurrence of the   | no: that one moves |
    /// | group, before or after it                        | up or down         |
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
    /// brings or takes.
    fn carries(&self, other: &Self) -> bool {
        self.occurrences
            .iter()
            .any(|named| other.places().any(|slot| slot.within.starts_with(named)))
    }
}

/// Occurrences named as they are counted from now on.
fn renamed(
    named: &BTreeSet<Vec<Occurrence>>,
    renumbered: &Renumbered,
) -> BTreeSet<Vec<Occurrence>> {
    let mut named: Vec<Vec<Occurrence>> = named.iter().cloned().collect();
    for each in &mut named {
        renumbered.rename(each);
    }
    named.into_iter().collect()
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
    /// Takes a new step: what was undone before it is never done again, as
    /// it was made of a draft that is another one now.
    fn push(
        &mut self,
        did: Did,
        before: &Content,
        after: &Content,
        empty: &BTreeSet<Vec<Occurrence>>,
    ) {
        self.undone.clear();
        let step = Step::between(self.next, did, before, after, empty);
        self.next += 1;
        self.done.push_back(Arc::new(step));
        if self.done.len() > STEPS_LIMIT {
            self.done.pop_front();
        }
    }

    /// Names the places of its steps as they are counted from now on.
    pub fn rename(&mut self, renumbered: &Renumbered) {
        for step in self.done.iter_mut().chain(&mut self.undone) {
            if step.is_concerned_by(renumbered) {
                Arc::make_mut(step).rename(renumbered);
            }
        }
    }

    /// The steps of the names given, in that order.
    fn named(&self, ids: &[StepId]) -> Vec<Arc<Step>> {
        let find = |id: &StepId| {
            let mut steps = self.done.iter().chain(&self.undone);
            steps.find(|step| step.id == *id).map(Arc::clone)
        };
        ids.iter().filter_map(find).collect()
    }
}

/// The steps of a draft that can be undone, the newest first, at most
/// `count`.
#[must_use]
pub fn undoable(held: &Held, count: usize) -> Vec<Listed<'_>> {
    Going::new(held.history.done.iter().rev()).listed(count)
}

/// The steps of a draft that can be done again, the one undone last first,
/// at most `count`.
#[must_use]
pub fn redoable(held: &Held, count: usize) -> Vec<Listed<'_>> {
    Going::new(held.history.undone.iter().rev()).listed(count)
}

/// A step as a list names it, with those that go with it.
#[derive(Debug, Clone, PartialEq)]
pub struct Listed<'a> {
    /// The step.
    pub step: &'a Step,
    /// The other steps that go with it: chosen, it takes them along. Empty
    /// where it goes alone.
    pub with: Vec<StepId>,
}

/// Which way the steps of a list go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    /// Undone: what each found stands again.
    Back,
    /// Done again: what each left stands again.
    On,
}

/// The occurrences of repeatable groups a place stands in, the outer ones
/// first, each with those around it.
fn occurrences_of(slot: &Slot) -> impl Iterator<Item = &[Occurrence]> {
    (1..=slot.within.len()).map(|length| &slot.within[..length])
}

/// The steps that can go one way, the one that goes next first, with what
/// tells which of them go together.
struct Going<'a> {
    steps: Vec<&'a Arc<Step>>,
}

impl<'a> Going<'a> {
    fn new(steps: impl Iterator<Item = &'a Arc<Step>>) -> Self {
        Self {
            steps: steps.collect(),
        }
    }

    /// The first `count` steps, each with those that go with it.
    fn listed(&self, count: usize) -> Vec<Listed<'a>> {
        (0..self.steps.len().min(count))
            .map(|chosen| Listed {
                step: self.steps[chosen],
                with: self
                    .resting_on(BTreeSet::from([chosen]))
                    .into_iter()
                    .filter(|at| *at != chosen)
                    .map(|at| self.steps[at].id)
                    .collect(),
            })
            .collect()
    }

    /// The positions of the steps that go where those at `going` do: with
    /// each, those that go before it and rest on it or on another that goes.
    /// Any other stays: an occurrence left with nothing makes room for the
    /// later ones, so no step is needed to keep the count without a gap.
    fn resting_on(&self, mut going: BTreeSet<usize>) -> BTreeSet<usize> {
        let last = going.last().copied().unwrap_or_default();
        for at in (0..last).rev() {
            if going
                .range(at + 1..)
                .any(|each| self.steps[*each].rests_with(self.steps[at]))
            {
                going.insert(at);
            }
        }
        going
    }

    /// The steps parted into those that go with the ones chosen, or with the
    /// next where none is, in the order they go in, and those left; and the
    /// one asked for, the first of those chosen.
    ///
    /// | Chosen                                  | Parted                     |
    /// |-----------------------------------------|----------------------------|
    /// | none, the list has steps                | the next, with its own     |
    /// | one or more of the list                 | all of them, with theirs   |
    /// | some the list has not, or no longer     | the others alone           |
    /// | only such                               | none                       |
    /// | any, the list is empty                  | none                       |
    /// | one twice                               | as once                    |
    fn parted(&self, chosen: &[StepId]) -> Option<Parted> {
        let at: Vec<usize> = if chosen.is_empty() {
            vec![0]
        } else {
            let found = chosen
                .iter()
                .filter_map(|id| self.steps.iter().position(|step| step.id == *id));
            found.collect()
        };
        let chosen = Arc::clone(self.steps.get(*at.first()?)?);
        let with = self.resting_on(at.into_iter().collect());
        let part = |goes: bool| {
            let steps = self.steps.iter().enumerate();
            steps
                .filter(|(at, _)| with.contains(at) == goes)
                .map(|(_, step)| Arc::clone(step))
                .collect()
        };
        Some(Parted {
            chosen,
            going: part(true),
            left: part(false),
        })
    }
}

/// The steps of a list parted by those that go.
struct Parted {
    chosen: Arc<Step>,
    going: Vec<Arc<Step>>,
    left: Vec<Arc<Step>>,
}

impl Parted {
    /// The names of the steps that go, the one asked for last.
    fn ids(&self) -> Vec<StepId> {
        let chosen = self.chosen.id;
        let along = self.going.iter().map(|step| step.id);
        along.filter(|id| *id != chosen).chain([chosen]).collect()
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
/// | is refused                              | as it was, the draft as well       |
/// | is one step over the limit              | the oldest step goes               |
/// | leaves an occurrence of a group with    | one step as well: the later ones   |
/// | nothing                                 | moved up, and the steps made in    |
/// |                                         | them before name them so           |
///
/// # Errors
///
/// Returns why `change` was not made.
pub fn recorded<Error>(
    held: &mut Held,
    did: Did,
    change: impl FnOnce(&mut Held) -> Result<(), Error>,
) -> Result<(), Error> {
    recorded_as(held, |held| change(held).map(|()| did))
}

/// Makes a change as [`recorded`] does, one that tells what it did once it is
/// made: where a place is, is known only then.
///
/// # Errors
///
/// Returns why `change` was not made.
pub fn recorded_as<Error>(
    held: &mut Held,
    change: impl FnOnce(&mut Held) -> Result<Did, Error>,
) -> Result<(), Error> {
    numbering::begin(held);
    let whole = held.clone();
    let mut did = match change(held) {
        Ok(did) => did,
        Err(error) => {
            *held = whole;
            return Err(error);
        }
    };
    let mut before = Content::of(&whole);
    let mut empty = numbering::empty_ones(&whole, &before.occurrences());
    // What was there before is named as the change names it, and again once
    // the count is put in order.
    let made_ready = held.numbering.renumbered().to_vec();
    for renumbered in &made_ready {
        before.rename(renumbered);
        empty = renamed(&empty, renumbered);
    }
    numbering::settle(held, &before.occurrences(), &BTreeSet::new());
    for renumbered in &held.numbering.renumbered()[made_ready.len()..] {
        before.rename(renumbered);
        empty = renamed(&empty, renumbered);
        did.rename(renumbered);
    }
    let after = Content::of(held);
    if before.same_as(&after) {
        // A value set again went to the end of all: no step tells of it, so
        // that it stays where the steps find it.
        held.draft.entries = whole.draft.entries;
    } else {
        held.history.push(did, &before, &after, &empty);
    }
    Ok(())
}

/// Undoes steps that stand: those named, or the newest where none is, with
/// those resting on them. Returns the steps undone, the first one named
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
/// | an occurrence of a group is left with      | the later ones moved up         |
/// | nothing                                    |                                 |
/// | an occurrence that was gone holds          | it stands at its place, the     |
/// | something again                            | later ones moved down           |
/// | has no step of that name                   | as it was: none                 |
///
/// Undoing counts as a change of the draft: its revision goes on, as the
/// answers of the core are told apart by it.
pub fn undo(held: &mut Held, chosen: &[StepId]) -> Vec<Arc<Step>> {
    let steps = held.history.done.iter().rev();
    let Some(parted) = Going::new(steps).parted(chosen) else {
        return Vec::new();
    };
    let empty = parted.going.iter().flat_map(|step| step.empty.clone());
    let empty: BTreeSet<Vec<Occurrence>> = empty.collect();
    let stood = go(held, &parted, Way::Back);
    held.history.done = parted.left.iter().rev().cloned().collect();
    held.history.undone.extend(parted.going.iter().cloned());
    counted_again(held, &parted, &stood, &empty)
}

/// Does steps undone again: those named, or the one undone last where none
/// is, with those undone they rest on. Returns the steps done again, the
/// first one named last, or none where there was none.
pub fn redo(held: &mut Held, chosen: &[StepId]) -> Vec<Arc<Step>> {
    let steps = held.history.undone.iter().rev();
    let Some(parted) = Going::new(steps).parted(chosen) else {
        return Vec::new();
    };
    let stood = go(held, &parted, Way::On);
    held.history.undone = parted.left.iter().rev().cloned().collect();
    held.history.done.extend(parted.going.iter().cloned());
    counted_again(held, &parted, &stood, &BTreeSet::new())
}

/// Takes the steps the way given, and tells which occurrences held something
/// before.
fn go(held: &mut Held, parted: &Parted, way: Way) -> BTreeSet<Vec<Occurrence>> {
    numbering::begin(held);
    let stood = Content::of(held).occurrences();
    for step in &parted.going {
        put(held, step.side(way));
    }
    stood
}

/// Puts the count of the occurrences in order once steps went, and gives
/// those steps as they name their places then.
fn counted_again(
    held: &mut Held,
    parted: &Parted,
    stood: &BTreeSet<Vec<Occurrence>>,
    empty: &BTreeSet<Vec<Occurrence>>,
) -> Vec<Arc<Step>> {
    numbering::settle(held, stood, empty);
    held.history.named(&parted.ids())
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
    use std::collections::{BTreeMap, BTreeSet};
    use std::sync::Arc;

    use doc2einvoice_model::{Draft, Entry, Occurrence, Origin, Scheme, bg, bt};
    use doc2einvoice_validation::Profile;

    use super::{Content, Did, PlaceState, STEPS_LIMIT, StepId, recorded, recorded_as};
    use crate::drafting::edit::{self, Change, EditError, GroupAt, NamedGroup, NamedPlace, Slot};
    use crate::drafting::legal::TaxLawChoice;
    use crate::drafting::numbering::{self, Named};
    use crate::drafting::session::Held;

    fn at(group: u16, index: usize) -> Occurrence {
        Occurrence { group, index }
    }

    /// An invoice line as a group to discard.
    fn line_at(index: usize) -> GroupAt {
        GroupAt {
            group: bg::LINE,
            within: vec![at(bg::LINE, index)],
        }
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
        !super::undo(held, &[]).is_empty()
    }

    fn redo(held: &mut Held) -> bool {
        !super::redo(held, &[]).is_empty()
    }

    /// The steps that can be undone, the newest first, each with those that
    /// go with it.
    fn undoable(held: &Held) -> Vec<(StepId, Vec<StepId>)> {
        super::undoable(held, STEPS_LIMIT)
            .into_iter()
            .map(|listed| (listed.step.id, listed.with))
            .collect()
    }

    /// The same of those that can be done again.
    fn redoable(held: &Held) -> Vec<(StepId, Vec<StepId>)> {
        super::redoable(held, STEPS_LIMIT)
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
        let outcome = recorded(&mut held, Did::Discarded(line_at(1)), |held| {
            edit::discard(held, &line_at(1))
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
                // The third line goes alone, and so does the second, with
                // what was typed in it alone: the third moves up.
                (4, vec![]),
                (3, vec![]),
                (2, vec![3]),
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
        assert!(!super::undo(&mut held, &[0]).is_empty());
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
        assert!(super::undo(&mut held, &[0]).is_empty());
        assert!(super::redo(&mut held, &[1]).is_empty());
        assert!(!super::redo(&mut held, &[0]).is_empty());
        assert!(both.same_as(&Content::of(&held)));
    }

    #[test]
    fn a_step_done_again_takes_along_those_it_rests_on() {
        let name = slot(bt::ITEM_NAME, &[at(bg::LINE, 1)]);
        let mut held = held();
        assert_eq!(add_line(&mut held, 1), Ok(()));
        assert_eq!(change(&mut held, &name, set("Second")), Ok(()));
        let whole = Content::of(&held);
        assert!(!super::undo(&mut held, &[0]).is_empty());
        assert_eq!(redoable(&held), [(0, vec![]), (1, vec![0])]);
        assert!(!super::redo(&mut held, &[1]).is_empty());
        assert!(whole.same_as(&Content::of(&held)));
        assert_eq!(undoable(&held).len(), 2);
    }

    /// A second line whose name was removed once its quantity was there, and
    /// a third: the quantity alone holds the second one.
    fn held_by_its_quantity() -> Held {
        let second = [at(bg::LINE, 1)];
        let name = slot(bt::ITEM_NAME, &second);
        let quantity = slot(bt::INVOICED_QUANTITY, &second);
        let third = slot(bt::ITEM_NAME, &[at(bg::LINE, 2)]);
        let mut held = held();
        for (place, change_made) in [
            (&name, Change::Add),
            (&quantity, Change::Add),
            (&name, Change::Remove),
            (&third, Change::Add),
        ] {
            assert_eq!(change(&mut held, place, change_made), Ok(()));
        }
        held
    }

    #[test]
    fn a_line_left_with_nothing_makes_room_for_the_later_ones() {
        let mut held = held_by_its_quantity();
        assert_eq!(
            undoable(&held),
            [(3, vec![]), (2, vec![]), (1, vec![]), (0, vec![2, 1])]
        );
        let whole = all(&held);
        // Without the quantity nothing is in the second line: the third is
        // the second now, and each comes back to its place.
        assert_eq!(super::undo(&mut held, &[1]).len(), 1);
        assert_eq!(lines(&held), [0, 1]);
        let third = slot(bt::ITEM_NAME, &[at(bg::LINE, 1)]);
        assert!(held.added.contains(&third));
        assert_eq!(redoable(&held), [(1, vec![])]);
        assert_eq!(super::redo(&mut held, &[1]).len(), 1);
        assert_eq!(all(&held), whole);
    }

    /// An index nothing was read for is named as missing: filled and undone,
    /// it is without anything again, where it was.
    #[test]
    fn a_line_that_was_not_read_stays_missing_until_it_is_filled() {
        let mut held = Held::read_from(
            "invoice.pdf".to_owned(),
            Arc::default(),
            Vec::new(),
            Draft {
                entries: vec![
                    read(bt::ITEM_NAME, &[at(bg::LINE, 0)], "First"),
                    read(bt::ITEM_NAME, &[at(bg::LINE, 2)], "Third"),
                ],
            },
        );
        let first = all(&held);
        let number = slot(bt::INVOICE_NUMBER, &[]);
        assert_eq!(change(&mut held, &number, set("A")), Ok(()));
        assert_eq!(lines(&held), [0, 2]);
        let second = slot(bt::ITEM_NAME, &[at(bg::LINE, 1)]);
        assert_eq!(change(&mut held, &second, Change::Add), Ok(()));
        assert_eq!(lines(&held), [0, 1, 2]);
        assert!(undo(&mut held));
        assert_eq!(lines(&held), [0, 2]);
        assert!(undo(&mut held));
        assert_eq!(all(&held), first);
        // Another line deleted moves it up as it is.
        let outcome = recorded(&mut held, Did::Discarded(line_at(0)), |held| {
            edit::discard(held, &line_at(0))
        });
        assert_eq!(outcome, Ok(()));
        assert_eq!(lines(&held), [1]);
        assert!(undo(&mut held));
        assert_eq!(all(&held), first);
    }

    // The table of Going::parted, row by row.
    #[test]
    fn steps_named_together_go_together() {
        let mut held = held_by_its_quantity();
        let before = Content::of(&held);
        assert!(super::undo(&mut held, &[9999]).is_empty());
        assert!(super::redo(&mut held, &[]).is_empty());
        let gone = super::undo(&mut held, &[3, 9999, 2, 3]);
        assert_eq!(gone.iter().map(|step| step.id).collect::<Vec<_>>(), [2, 3]);
        let ids: Vec<StepId> = gone.iter().rev().map(|step| step.id).collect();
        assert_eq!(super::redo(&mut held, &ids).len(), 2);
        assert!(before.same_as(&Content::of(&held)));
    }

    /// What went together comes back by its names, all of it and in its
    /// order, however much it was.
    #[test]
    fn all_that_went_along_comes_back_by_its_names() {
        // More than the interface lists.
        const CHANGES_MADE: usize = 130;
        let mut held = held();
        assert_eq!(add_line(&mut held, 1), Ok(()));
        let name = slot(bt::ITEM_NAME, &[at(bg::LINE, 1)]);
        for count in 1..CHANGES_MADE {
            assert_eq!(change(&mut held, &name, set(&count.to_string())), Ok(()));
        }
        let whole = Content::of(&held);
        let gone = super::undo(&mut held, &[0]);
        let ids: Vec<StepId> = gone.iter().rev().map(|step| step.id).collect();
        assert_eq!(ids.len(), CHANGES_MADE);
        let back = super::redo(&mut held, &ids);
        assert_eq!(
            (back.len(), back.last().map(|step| step.id)),
            (CHANGES_MADE, Some(0))
        );
        assert!(whole.same_as(&Content::of(&held)));
        assert!(held.history.done.iter().is_sorted_by_key(|step| step.id));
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
    /// a line read and in two that come and go.
    fn places() -> [Slot; 8] {
        let line = |index| [at(bg::LINE, index)];
        [
            slot(bt::BUYER_NAME, &[]),
            slot(bt::INVOICE_NUMBER, &[]),
            slot(bt::BUYER_REFERENCE, &[]),
            slot(bt::ITEM_NAME, &line(0)),
            slot(bt::ITEM_NAME, &line(1)),
            slot(bt::INVOICED_QUANTITY, &line(1)),
            slot(bt::ITEM_NAME, &line(2)),
            slot(bt::INVOICED_QUANTITY, &line(2)),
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

    /// The indexes of the lines that hold something.
    fn lines(held: &Held) -> Vec<usize> {
        let standing = Content::of(held).occurrences();
        let lines = standing
            .iter()
            .filter_map(|within| match within.as_slice() {
                [only] if only.group == bg::LINE => Some(only.index),
                _ => None,
            });
        lines.collect()
    }

    /// Whether the occurrences of every group are counted without a gap.
    fn without_a_gap(held: &Held) -> bool {
        let standing = Content::of(held).occurrences();
        standing.iter().all(|named| {
            let Some((last, around)) = named.split_last() else {
                return true;
            };
            (0..last.index).all(|index| {
                let before = [around, &[at(last.group, index)]].concat();
                standing.contains(&before)
            })
        })
    }

    /// An occurrence by its identifiers, whatever its index is.
    fn known(held: &Held, within: &[Occurrence]) -> Vec<Occurrence> {
        let ids = held.numbering.ids_also_gone(within);
        within
            .iter()
            .zip(ids)
            .map(|(each, id)| at(each.group, id))
            .collect()
    }

    /// What stands at places, each by the identifiers of its occurrences.
    fn by_identifier<'a>(
        held: &Held,
        places: impl Iterator<Item = (&'a Slot, &'a PlaceState)>,
    ) -> Vec<(Slot, PlaceState)> {
        let same = |entry: &Entry| Entry {
            within: known(held, &entry.within),
            ..entry.clone()
        };
        places
            .map(|(place, state)| {
                let state = PlaceState {
                    entries: state
                        .entries
                        .iter()
                        .map(|(at, each)| (*at, same(each)))
                        .collect(),
                    read: state
                        .read
                        .as_ref()
                        .map(|read| read.iter().map(same).collect()),
                    added: state.added,
                };
                (slot(place.term, &known(held, &place.within)), state)
            })
            .collect()
    }

    /// Whether a draft holds what it was read with and what the steps that
    /// stand made of it, each at the occurrence it was made in.
    fn is_made_by_its_steps(first: &Held, held: &Held) -> bool {
        let content = Content::of(first);
        let mut made: BTreeMap<Slot, PlaceState> = by_identifier(first, content.places.iter())
            .into_iter()
            .collect();
        for step in &held.history.done {
            let places = step.after.places.iter().map(|(slot, state)| (slot, state));
            made.extend(by_identifier(held, places));
        }
        let content = Content::of(held);
        let is: BTreeMap<Slot, PlaceState> = by_identifier(held, content.places.iter())
            .into_iter()
            .collect();
        let nothing = PlaceState::default();
        let named: BTreeSet<&Slot> = made.keys().chain(is.keys()).collect();
        named.into_iter().all(|slot| {
            let of = |places: &BTreeMap<Slot, PlaceState>| places.get(slot).cloned();
            of(&made)
                .unwrap_or_default()
                .same_as(is.get(slot).unwrap_or(&nothing))
        })
    }

    /// A place as the interface names it: by the identifiers of its
    /// occurrences, one shown where none stands by the one it will have.
    fn named(held: &Held, slot: &Slot) -> NamedPlace {
        let numbering = numbering::counted(held);
        let ids = if held.read.contains_key(slot) {
            numbering.ids_also_gone(&slot.within)
        } else {
            numbering.ids_of(&slot.within)
        };
        let within = slot.within.iter().zip(ids);
        NamedPlace {
            term: slot.term,
            within: within
                .map(|(each, id)| Named {
                    group: each.group,
                    index: each.index,
                    id: Some(id),
                })
                .collect(),
        }
    }

    fn slot_within(place: &NamedPlace) -> Vec<Occurrence> {
        let within = place.within.iter();
        within.map(|each| at(each.group, each.index)).collect()
    }

    /// Makes one change drawn by chance, as the interface would ask for it;
    /// one refused is none.
    fn change_by_chance(held: &mut Held, draw: &mut impl FnMut(usize) -> usize, count: usize) {
        /// More lines and allowances than stand at most times, so that new
        /// ones are added as well.
        const LINES: usize = 5;
        const ALLOWANCES: usize = 3;
        let line = [at(bg::LINE, draw(LINES))];
        let allowance = [line[0], at(bg::LINE_ALLOWANCE, draw(ALLOWANCES))];
        let account = [at(bg::CREDIT_TRANSFER, 0)];
        let place = match draw(9) {
            // Demanded by the means of payment where no account stands.
            7 | 8 => slot(bt::PAYMENT_ACCOUNT_IDENTIFIER, &account),
            0 => slot(bt::INVOICE_NUMBER, &[]),
            1 | 2 => slot(bt::ITEM_NAME, &line),
            3 | 4 => slot(bt::INVOICED_QUANTITY, &line),
            5 => slot(bt::INVOICE_LINE_ALLOWANCE_AMOUNT, &allowance),
            _ => slot(bt::INVOICE_LINE_ALLOWANCE_REASON, &allowance),
        };
        let place = match draw(5) {
            // One set aside, wherever it is.
            0 if !held.read.is_empty() => {
                let aside: Vec<&Slot> = held.read.keys().collect();
                aside[draw(aside.len())].clone()
            }
            _ => place,
        };
        let mut place = named(held, &place);
        // One to be added has no identifier yet.
        if draw(3) == 0 && !held.numbering.stands(&slot_within(&place)) {
            for each in &mut place.within {
                each.id = None;
            }
        }
        let _refused = match draw(8) {
            0 | 1 => {
                let group = place.within.get(draw(place.within.len())).copied();
                let Some(last) = group else { return };
                let at = place.within.iter().position(|each| *each == last);
                let group = NamedGroup {
                    group: last.group,
                    within: place.within[..=at.unwrap_or_default()].to_vec(),
                };
                recorded_as(held, |held| {
                    edit::discard_at(held, &group).map(Did::Discarded)
                })
            }
            2 => recorded_as(held, |held| {
                let quantity = NamedPlace {
                    term: bt::INVOICED_QUANTITY,
                    within: place.within.iter().take(1).copied().collect(),
                };
                edit::add_all_at(held, &[place, quantity]).map(Did::Added)
            }),
            other => {
                let change = match other {
                    3 => Change::Remove,
                    4 => Change::Restore,
                    5 => Change::Add,
                    6 => set(""),
                    _ => set(&format!("{}", count % 3)),
                };
                recorded_as(held, |held| {
                    edit::apply_at(held, &place, change).map(Did::Set)
                })
            }
        };
    }

    /// Lines and allowances within them, added, changed, deleted at any
    /// place and brought back, with single steps undone and done again in
    /// between, all by chance: the draft always holds what the steps that
    /// stand made, each at the occurrence it was made in; no count has a gap;
    /// and all undone, it is as it was read, done again as it was last.
    #[test]
    fn any_occurrence_deleted_and_any_step_undone_leave_what_the_others_made() {
        let mut deleted = 0;
        for seed in 0..RUNS {
            let mut draw = drawn(seed);
            let mut held = lines_read();
            let first = held.clone();
            for count in 0..CHANGES {
                match draw(4) {
                    0 => {
                        let ids = undoable(&held);
                        if let Some((id, _)) = ids.get(draw(ids.len())) {
                            assert!(!super::undo(&mut held, &[*id]).is_empty());
                        }
                    }
                    1 => {
                        let ids = redoable(&held);
                        if let Some((id, _)) = ids.get(draw(ids.len())) {
                            assert!(!super::redo(&mut held, &[*id]).is_empty());
                        }
                    }
                    _ => change_by_chance(&mut held, &mut draw, count),
                }
                let at = format!("run {seed}, change {count}");
                assert!(without_a_gap(&held), "{at}");
                assert!(is_made_by_its_steps(&first, &held), "{at}");
                let kept = held.read.iter();
                let mut kept =
                    kept.flat_map(|(slot, read)| read.iter().map(move |each| (slot, each)));
                assert!(kept.all(|(slot, each)| slot.within == each.within), "{at}");
            }
            let steps = held.history.done.iter();
            deleted += steps
                .filter(|step| matches!(step.did, Did::Discarded(_)))
                .count();
            let last = all(&held);
            let steps = std::iter::from_fn(|| undo(&mut held).then_some(())).count();
            assert!(
                Content::of(&first).same_as(&Content::of(&held)),
                "run {seed}"
            );
            assert!(!held.unsaved(), "run {seed}");
            for _ in 0..steps {
                assert!(redo(&mut held));
            }
            assert!(last.1.same_as(&Content::of(&held)), "run {seed}");
        }
        assert!(deleted > 0, "no run left a group deleted");
    }

    /// Three lines read, the first and the last with an allowance.
    fn lines_read() -> Held {
        let line = |index| at(bg::LINE, index);
        let allowance = |index| [line(index), at(bg::LINE_ALLOWANCE, 0)];
        let entries = vec![
            read(bt::INVOICE_NUMBER, &[], "RE-1"),
            read(bt::ITEM_NAME, &[line(0)], "First"),
            read(bt::INVOICE_LINE_ALLOWANCE_AMOUNT, &allowance(0), "1"),
            read(bt::ITEM_NAME, &[line(1)], "Second"),
            read(bt::INVOICED_QUANTITY, &[line(1)], "2"),
            read(bt::ITEM_NAME, &[line(2)], "Third"),
            read(bt::INVOICE_LINE_ALLOWANCE_AMOUNT, &allowance(2), "3"),
        ];
        Held::read_from(
            "invoice.pdf".to_owned(),
            Arc::default(),
            Vec::new(),
            Draft { entries },
        )
    }

    /// Lines added and typed in, any of them undone: the others close up.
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
            assert!(!super::undo(&mut held, &[id]).is_empty());
            assert!(without_a_gap(&held), "step {id}");
        }
    }

    /// Changes drawn by chance, undone and done again in between: going all
    /// the way back meets the draft as it was read, whatever was done.
    #[test]
    fn any_run_of_changes_leads_back_to_the_draft_as_it_was_read() {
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
                    4 => recorded(&mut held, Did::Discarded(line_at(1)), |held| {
                        edit::discard(held, &line_at(1))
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
