// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The history of a draft: every change made of it, in an order, with a
//! marker between them, while the draft is open.
//!
//! The draft is what its base becomes when the steps before the marker are
//! made of it, in their order, but those suppressed. The base is the draft
//! as it stood before the first step kept: as it was read, or as the oldest
//! steps over the limit left it. A step keeps what was asked for ([`Input`]),
//! not what came of it, so that it can be made again after the steps before
//! it changed: moved, suppressed, rolled back or deleted. It is made again
//! by the same functions that made it the first time.
//!
//! What a step touched is looked at before and after it ([`record`]), for
//! any kind of change alike: the places, the profile, the tax law and the
//! occurrences that came or went. Each is named by the identifiers of its
//! occurrences, not by their indexes, so that it stays the same whatever
//! comes before it. The steps that change the same as one deleted, or that
//! cannot be made without it, go with it ([`dependents`]). Which those are is
//! found by a trial of the steps ([`trial`]).
//!
//! Every action on the history can be taken back and done again ([`back`],
//! [`on`]): a change recorded, the marker moved, a step moved, suppressed or
//! deleted, the history cleared, a step named, put into a folder or taken out
//! of it (`folders`).
//!
//! | The steps                                | The draft                         |
//! |------------------------------------------|-----------------------------------|
//! | none                                     | its base                          |
//! | all before the marker                    | the base with every step made     |
//! | some behind the marker                   | those are not made, kept faint    |
//! | one suppressed                           | not made, the others are          |
//! | one whose place does not exist where it  | not made and marked; nothing else |
//! | stands now                               | is lost                           |
//! | a new change, the marker before the end  | it goes in at the marker, the     |
//! |                                          | marker after it, those behind it  |
//! |                                          | stay behind it                    |
//! | over the limit                           | the oldest goes into the base     |
//!
//! The draft file keeps the history with the draft (`saved_history`): its
//! base, its steps and the marker. The actions that can be taken back, and
//! what is worked out of the steps, belong to the open draft alone.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use doc2einvoice_model::{Draft, Entry, Occurrence};
use doc2einvoice_validation::Profile;

use super::edit::{self, Change, EditError, GroupAt, NamedGroup, NamedPlace, Slot};
use super::folders::{FOLDERS_LIMIT, Folder, FolderId, GroupRefusal, Layout, name_of};
use super::legal::TaxLawChoice;
use super::numbering::{self, Named, Numbering, OccurrenceId, Renumbered, Uncounted};
use super::session::Held;

/// The most steps kept: the oldest goes into the base for each one more.
/// Far more than anyone goes back through, and no more than a draft edited
/// all day needs.
pub const STEPS_LIMIT: usize = 1_000;

/// The largest identifier of the next step a draft file is read with: more
/// steps than are ever made, and far from the end of the numbers, so that
/// one more can always be counted.
pub const LARGEST_STEP_ID: StepId = 1 << 48;

/// The most actions on the history kept to be taken back.
pub const ACTIONS_LIMIT: usize = 1_000;

/// How many steps lie between two states kept on the way: the draft is made
/// again from the last one kept before the first step that changed, not from
/// the base, so that undoing the newest of many steps makes a few again, not
/// all.
const CHECKPOINT_EVERY: usize = 32;

/// What a step did, as the interface names it, at the places as they are
/// counted now.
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
    /// Whether the paths are those of its places: one for each, through the
    /// same groups.
    pub(super) fn stands_at(&self, paths: &[Path]) -> bool {
        let withins = withins(self);
        withins.len() == paths.len()
            && withins.iter().zip(paths).all(|(within, path)| {
                let groups = path.iter().map(|(group, _)| *group);
                within.iter().map(|at| at.group).eq(groups)
            })
    }

    /// The occurrences each of its places stands in, in the order its input
    /// names them.
    fn withins_mut(&mut self) -> Vec<&mut Vec<Occurrence>> {
        match self {
            Self::Set(slot) | Self::Emptied(slot) | Self::Removed(slot) | Self::Restored(slot) => {
                vec![&mut slot.within]
            }
            Self::Added(slots) => slots.iter_mut().map(|slot| &mut slot.within).collect(),
            Self::Discarded(group) => vec![&mut group.within],
            Self::Standard | Self::TaxLaw => Vec::new(),
        }
    }

    /// Names its places as they are counted from now on.
    fn rename(&mut self, renumbered: &Renumbered) {
        for within in self.withins_mut() {
            renumbered.rename(within);
        }
    }
}

/// What was asked of a draft: kept with a step, to make it again. Each is
/// made by the function the interface's request is made by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    /// A change at a place ([`edit::apply_at`]).
    Change {
        /// The place.
        place: NamedPlace,
        /// What is done there.
        change: Change,
    },
    /// Places added together ([`edit::add_all_at`]).
    Add(Vec<NamedPlace>),
    /// A group discarded whole ([`edit::discard_at`]).
    Discard(NamedGroup),
    /// The draft written for a profile ([`Held::write_for`]).
    Profile(Profile),
    /// The draft checked by a tax law ([`Held::check_by`]).
    TaxLaw(TaxLawChoice),
}

impl Input {
    /// Makes it of the draft and tells what was done; changes nothing where
    /// it is refused.
    ///
    /// # Errors
    ///
    /// Returns why it was refused.
    pub fn make(&self, held: &mut Held) -> Result<Did, EditError> {
        match self {
            Self::Change { place, change } => {
                let did: fn(Slot) -> Did = match change {
                    Change::Set { text, .. } if text.is_empty() => Did::Emptied,
                    Change::Set { .. } => Did::Set,
                    Change::Remove => Did::Removed,
                    Change::Restore => Did::Restored,
                    Change::Add => |slot| Did::Added(vec![slot]),
                };
                edit::apply_at(held, place, change.clone()).map(did)
            }
            Self::Add(places) => edit::add_all_at(held, places).map(Did::Added),
            Self::Discard(group) => edit::discard_at(held, group).map(Did::Discarded),
            Self::Profile(profile) => {
                held.write_for(*profile);
                Ok(Did::Standard)
            }
            Self::TaxLaw(choice) => {
                held.check_by(*choice);
                Ok(Did::TaxLaw)
            }
        }
    }

    /// The places it names by their paths, in their order; an occurrence
    /// without an identifier, as none a step keeps, by its index.
    pub(super) fn paths(&self) -> Vec<Path> {
        match self {
            Self::Change { place, .. } => vec![place.path()],
            Self::Add(places) => places.iter().map(NamedPlace::path).collect(),
            Self::Discard(group) => vec![numbering::path_named(&group.within)],
            Self::Profile(_) | Self::TaxLaw(_) => Vec::new(),
        }
    }

    /// The occurrences it names, each with the occurrences around it.
    fn named_mut(&mut self) -> Vec<&mut Vec<Named>> {
        match self {
            Self::Change { place, .. } => vec![&mut place.within],
            Self::Add(places) => places.iter_mut().map(|place| &mut place.within).collect(),
            Self::Discard(group) => vec![&mut group.within],
            Self::Profile(_) | Self::TaxLaw(_) => Vec::new(),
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

    /// What stands there, in its order.
    fn values(&self) -> impl ExactSizeIterator<Item = &Entry> {
        self.entries.iter().map(|(_, entry)| entry)
    }

    /// Whether the place is shown for what it holds: a value, or that the
    /// user added it.
    fn stands(&self) -> bool {
        self.added || !self.entries.is_empty()
    }

    /// Whether both say the same of the place, wherever among the values of
    /// the other places its own stand: those move as others come and go. Where
    /// an e-invoice states a value is not looked at either
    /// ([`Entry::says_same_as`]).
    fn same_as(&self, other: &Self) -> bool {
        let read_same = match (&self.read, &other.read) {
            (Some(one), Some(another)) => say_same(one.iter(), another.iter()),
            (None, None) => true,
            _ => false,
        };
        read_same && self.added == other.added && say_same(self.values(), other.values())
    }
}

/// Whether both hold the same values in the same order.
fn say_same<'a>(
    one: impl ExactSizeIterator<Item = &'a Entry>,
    another: impl ExactSizeIterator<Item = &'a Entry>,
) -> bool {
    one.len() == another.len() && one.zip(another).all(|(one, other)| one.says_same_as(other))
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
    /// | only where an e-invoice states a value         | yes  |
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

/// A place by the identifiers of its occurrences: the same place whatever
/// their indexes are.
pub type Path = numbering::IdPath;

/// What names a step in the history of its draft.
pub type StepId = u64;

/// The step that makes each occurrence, of those a step made.
type Makers<'a> = BTreeMap<&'a [(u16, OccurrenceId)], StepId>;

/// A change made of a draft, kept to be made again.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    /// What names it.
    pub id: StepId,
    /// What was asked for, each occurrence named by its identifier.
    pub input: Input,
    /// What it did when it was made last, at the places as they are
    /// counted now.
    pub did: Did,
    /// The places of what it did by their paths, in the same order: found by
    /// them again however the occurrences are counted.
    pub(super) at: Vec<Path>,
    /// Whether it is left out of the draft though it stands before the
    /// marker.
    pub suppressed: bool,
    /// The name the user gave it; none where it is named by what it did.
    pub name: Option<String>,
    /// The innermost folder it lies in; none for one outside every folder.
    pub folder: Option<FolderId>,
    /// What it touched: each place by its path, with the values found there
    /// before and left there after it (the first of each, as text).
    pub(super) touched: Vec<Touched>,
    /// Whether it changed the profile, the tax law.
    pub(super) profile: bool,
    pub(super) law: bool,
    /// The occurrences that came with it or went, by their paths.
    pub(super) occurrences: BTreeSet<Path>,
    /// The occurrences it made: given again when it is made again.
    pub(super) made: BTreeSet<Path>,
    /// The occurrences another step made that it makes in that one's stead
    /// where they are not there: it was revised while they were not. Kept
    /// apart from those it made, as one of these is no sign that it brought
    /// another back.
    pub(super) stands_in: BTreeSet<Path>,
    /// Those it made when it was made last: of all it ever made, and of those
    /// it stands in for, the ones that are there by it. Read only of a trial
    /// ([`trial`]), which makes every step anew.
    pub(super) gives: BTreeSet<Path>,
}

/// A place a step touched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Touched {
    pub(super) term: u16,
    pub(super) path: Path,
    /// The first value there before the step, and after it.
    pub(super) before: Option<String>,
    pub(super) after: Option<String>,
}

impl Step {
    /// Whether two are the same step asking for the same, in the same
    /// occurrences, also those they make in another step's stead: made of one
    /// draft, they leave the same. What they did, whether they are suppressed,
    /// how they are named and in which folder they lie is not compared.
    fn asks_as(&self, other: &Self) -> bool {
        self.id == other.id && self.input == other.input && self.stands_in == other.stands_in
    }

    /// Names what a step did at the places as they are counted now
    /// ([`Numbering::told`]).
    fn tell(step: &mut Arc<Self>, numbering: &Numbering, uncounted: &Uncounted) {
        let now: Vec<Vec<Occurrence>> = step
            .at
            .iter()
            .map(|at| {
                let told = numbering.told(at, uncounted).into_iter();
                told.map(|(at, _)| at).collect()
            })
            .collect();
        if withins(&step.did) != now {
            let step = Arc::make_mut(step);
            for (within, now) in step.did.withins_mut().into_iter().zip(now) {
                *within = now;
            }
        }
    }

    /// The places it touched, by their paths, in their order.
    pub fn places(&self) -> impl Iterator<Item = (u16, &Path)> {
        self.touched
            .iter()
            .map(|touched| (touched.term, &touched.path))
    }

    /// The places of what it did, by their paths.
    #[must_use]
    pub fn at(&self) -> &[Path] {
        &self.at
    }

    /// Every path it names occurrences by.
    fn named(&self) -> impl Iterator<Item = &Path> {
        self.at
            .iter()
            .chain(self.touched.iter().map(|touched| &touched.path))
            .chain(&self.made)
            .chain(&self.stands_in)
            .chain(&self.occurrences)
    }

    /// What it touched at its own place; none for one without a place.
    fn own_place(&self) -> Option<&Touched> {
        let (Did::Set(slot) | Did::Emptied(slot) | Did::Removed(slot) | Did::Restored(slot)) =
            &self.did
        else {
            return None;
        };
        let path = self.at.first()?;
        self.touched
            .iter()
            .find(|touched| touched.term == slot.term && touched.path == *path)
    }

    /// Takes its own place among those it touched, where it is not among them
    /// yet: as where it changed nothing there, or stands in another occurrence
    /// than when it was made first. By the draft before it and after it.
    fn touch_own_place(&mut self, before: &Held, after: &Held) {
        let (Did::Set(slot) | Did::Emptied(slot) | Did::Removed(slot) | Did::Restored(slot)) =
            &self.did
        else {
            return;
        };
        if self.own_place().is_some() {
            return;
        }
        let Some(path) = self.at.first() else {
            return;
        };
        let own = Touched {
            term: slot.term,
            path: path.clone(),
            before: first_value(before, slot.term, path),
            after: first_value(after, slot.term, path),
        };
        self.touched.insert(0, own);
    }

    /// The first value that stood at its own place after it was made last;
    /// none where none did, or it has no place of its own.
    fn value_at_its_place(&self) -> Option<&str> {
        self.own_place()
            .and_then(|touched| touched.after.as_deref())
    }

    /// The value the step set, as a draft writes it; none for a step of
    /// another kind. It is that of the last time it was made: one behind the
    /// marker, suppressed or not made where it stands keeps it.
    #[must_use]
    pub fn value(&self) -> Option<&str> {
        match &self.did {
            Did::Set(_) => self.value_at_its_place(),
            _ => None,
        }
    }

    /// The value that stood at the place before the step set or emptied it,
    /// as the steps before it left it the last time it was made.
    #[must_use]
    pub fn value_before(&self) -> Option<&str> {
        self.own_place()
            .or_else(|| self.touched.first())
            .and_then(|touched| touched.before.as_deref())
    }

    /// Whether both change the same: a later one of them goes where the earlier
    /// one is deleted, though it could be made without that.
    ///
    /// | The two steps                                    | Change the same |
    /// |--------------------------------------------------|-----------------|
    /// | touch the same place                             | yes             |
    /// | both change the profile, or both the tax law     | yes             |
    /// | touch different places                           | no              |
    /// | a place and the profile or the tax law           | no              |
    fn changes_same_as(&self, other: &Self, makers: &Makers<'_>) -> bool {
        (self.profile && other.profile)
            || (self.law && other.law)
            || self.touches(makers).any(|one| {
                other
                    .touches(makers)
                    .any(|another| one.term == another.term && one.path == another.path)
            })
    }

    /// Whether one of two steps brings or takes an occurrence the other stands
    /// in. It is asked only of a step that cannot be made as the steps are, so
    /// that a trial tells nothing of it ([`dependents`]).
    ///
    /// Several steps may have made one occurrence: one in the stead of another
    /// that was not made, or one that brought it back only for as long as it
    /// was gone. It counts for the one that makes it, given by `makers`
    /// ([`History::makers`]), and for no other:
    ///
    /// | The step                                         | An occurrence it   |
    /// |                                                  | made, or stands in |
    /// |                                                  | for, counts        |
    /// |--------------------------------------------------|--------------------|
    /// | makes it                                         | yes                |
    /// | does not, another makes it                       | no                 |
    /// | does not, nor does any other                     | yes                |
    fn rests_with(&self, other: &Self, makers: &Makers<'_>) -> bool {
        self.carries(other, makers) || other.carries(self, makers)
    }

    /// Whether an occurrence it made, or stands in for, is there by another
    /// step now.
    fn left_to_another(&self, named: &[(u16, OccurrenceId)], makers: &Makers<'_>) -> bool {
        (self.made.contains(named) || self.stands_in.contains(named))
            && makers.get(named).is_some_and(|maker| *maker != self.id)
    }

    /// The places it touches: its own, and those that came or went with it,
    /// but for those in an occurrence left to another step.
    fn touches<'a>(&'a self, makers: &'a Makers<'_>) -> impl Iterator<Item = &'a Touched> {
        self.touched.iter().filter(|touched| {
            self.at.contains(&touched.path)
                || !(1..=touched.path.len())
                    .any(|length| self.left_to_another(&touched.path[..length], makers))
        })
    }

    /// Whether the other step touches a place in an occurrence this one
    /// brings or takes, or stands at one there that it left as it was.
    fn carries(&self, other: &Self, makers: &Makers<'_>) -> bool {
        self.occurrences
            .iter()
            .filter(|named| !self.left_to_another(named, makers))
            .any(|named| {
                let touched = other.touches(makers).map(|touched| &touched.path);
                other
                    .at
                    .iter()
                    .chain(touched)
                    .any(|path| path.starts_with(named))
            })
    }
}

/// The draft as the steps find it: everything a step can change.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct State {
    pub(super) draft: Draft,
    pub(super) read: BTreeMap<Slot, Vec<Entry>>,
    pub(super) added: BTreeSet<Slot>,
    pub(super) profile: Profile,
    pub(super) tax_law: TaxLawChoice,
    pub(super) tax_law_unread: Option<String>,
    pub(super) law_kept: Option<String>,
    pub(super) numbering: Numbering,
}

impl State {
    fn of(held: &Held) -> Self {
        Self {
            draft: held.draft.clone(),
            read: held.read.clone(),
            added: held.added.clone(),
            profile: held.profile,
            tax_law: held.tax_law,
            tax_law_unread: held.tax_law_unread.clone(),
            law_kept: held.law_kept.clone(),
            numbering: held.numbering.clone(),
        }
    }

    /// Every value of the draft, and every one set aside.
    fn values_mut(&mut self) -> impl Iterator<Item = &mut Entry> {
        let standing = self.draft.entries.iter_mut();
        standing.chain(self.read.values_mut().flatten())
    }

    fn put(&self, held: &mut Held) {
        held.draft.clone_from(&self.draft);
        held.read.clone_from(&self.read);
        held.added.clone_from(&self.added);
        held.profile = self.profile;
        held.tax_law = self.tax_law;
        held.tax_law_unread.clone_from(&self.tax_law_unread);
        held.law_kept.clone_from(&self.law_kept);
        held.numbering.clone_from(&self.numbering);
    }
}

/// How the steps of a history stood at a moment, and the draft before the
/// first of them ([`History::steps_now`]).
#[derive(Debug, Clone, PartialEq)]
pub struct StepsNow {
    order: Order,
}

/// What a draft file keeps of a history ([`History::kept`]).
#[derive(Debug, Clone, Copy)]
pub(super) struct Kept<'a> {
    /// The draft before the first step kept.
    pub(super) base: &'a State,
    /// The steps in their order.
    pub(super) steps: &'a [Arc<Step>],
    /// The number of steps before the marker.
    pub(super) marker: usize,
    /// The folders the steps lie in.
    pub(super) folders: &'a [Folder],
    /// The identifier of the next step.
    pub(super) next: StepId,
}

/// The base, the steps and where the marker stands: what an action on the
/// history changes, and what taking it back puts back.
#[derive(Debug, Clone, PartialEq, Default)]
struct Order {
    /// The draft before the first step kept; none while no step was made.
    base: Option<Arc<State>>,
    steps: Vec<Arc<Step>>,
    marker: usize,
    /// The folders the steps lie in.
    folders: Vec<Folder>,
}

impl Order {
    /// The folders, with the one each step lies in.
    fn layout(&self) -> Layout {
        Layout {
            folders: self.folders.clone(),
            places: self.steps.iter().map(|step| step.folder).collect(),
        }
    }

    /// Lays the steps out as given.
    fn lay_out(&mut self, layout: Layout) {
        for (step, folder) in self.steps.iter_mut().zip(layout.places) {
            if step.folder != folder {
                Arc::make_mut(step).folder = folder;
            }
        }
        self.folders = layout.folders;
    }

    /// Takes the folders without a step away.
    fn prune(&mut self) {
        if self.folders.is_empty() {
            return;
        }
        let mut layout = self.layout();
        layout.prune();
        self.folders = layout.folders;
    }
}

/// An action on the history, as the interface names it.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// A change was made: the step it made.
    Changed(Arc<Step>),
    /// The marker was moved.
    Moved,
    /// A step was put at another place.
    Reordered(StepId),
    /// Steps were suppressed, or no longer.
    Suppressed(Vec<StepId>),
    /// Steps were deleted.
    Deleted(Vec<StepId>),
    /// Every step was deleted, the draft left as it was.
    Cleared,
    /// A step was named.
    Renamed(StepId),
    /// Steps were put into a new folder.
    Grouped(FolderId),
    /// A folder was named.
    FolderRenamed(FolderId),
    /// A folder was taken away, its steps left.
    Ungrouped(FolderId),
}

/// An action that can be taken back, with what stood before it.
#[derive(Debug, Clone, PartialEq)]
struct Taken {
    action: Action,
    before: Order,
}

/// The history of a draft. A copy of a draft shares its steps.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct History {
    order: Order,
    /// The steps that could not be made where they stand, and why.
    failed: BTreeMap<StepId, EditError>,
    /// The draft as it stood after the steps before each place kept, every
    /// [`CHECKPOINT_EVERY`] steps, with the steps that failed before it;
    /// those from the first step that changed on are dropped.
    kept: BTreeMap<usize, (Arc<State>, BTreeMap<StepId, EditError>)>,
    /// The actions that can be taken back, the last at the end.
    back: Vec<Taken>,
    /// The actions taken back, to be done again, the last taken back at the
    /// end.
    on: Vec<Taken>,
    /// The order as it stood when the marker began to move, while it moves:
    /// a drag or a play is taken back as one action once it ends.
    moving: Option<Order>,
    /// The step being revised, while its field is edited ([`revise`]).
    revising: Option<Revising>,
    /// The identifier of the next step.
    next: StepId,
    /// Whether the steps suppressed are tried where they stand, each without
    /// leaving anything, and marked as failed where they cannot be made. Only
    /// of a copy ([`trial`]).
    trying: bool,
}

/// A step being revised: while its field is edited the marker stands just
/// behind it, as a state of the view; where it stood before it goes back to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Revising {
    id: StepId,
    back_to: usize,
}

impl History {
    /// The steps in their order.
    #[must_use]
    pub fn steps(&self) -> &[Arc<Step>] {
        &self.order.steps
    }

    /// The folders the steps lie in, in the order they were made.
    #[must_use]
    pub fn folders(&self) -> &[Folder] {
        &self.order.folders
    }

    /// Where the marker stands: the number of steps before it.
    #[must_use]
    pub const fn marker(&self) -> usize {
        self.order.marker
    }

    /// Whether there is an action to take back, and one to do again.
    #[must_use]
    pub fn can_go(&self) -> (bool, bool) {
        (
            !self.back.is_empty()
                || self
                    .moving
                    .as_ref()
                    .is_some_and(|before| !same_order(before, &self.order)),
            !self.on.is_empty(),
        )
    }

    /// Which step makes each occurrence, of those a step made, among the steps
    /// before the place given; to be asked of a trial ([`trial`]).
    fn makers(&self, before: usize) -> Makers<'_> {
        self.order.steps[..before.min(self.order.steps.len())]
            .iter()
            .filter(|step| !step.suppressed && !self.has_failed(step.id))
            .flat_map(|step| step.gives.iter().map(|path| (path.as_slice(), step.id)))
            .collect()
    }

    /// Whether a step could not be made where it stands.
    #[must_use]
    pub fn has_failed(&self, id: StepId) -> bool {
        self.failed.contains_key(&id)
    }

    /// Why a step could not be made where it stands; none where it was made.
    #[must_use]
    pub fn failure(&self, id: StepId) -> Option<EditError> {
        self.failed.get(&id).copied()
    }

    /// How the steps stand now, to be told apart later from how they stand
    /// then ([`History::stands_as`]).
    #[must_use]
    pub fn steps_now(&self) -> StepsNow {
        StepsNow {
            order: Order {
                base: self.order.base.clone(),
                steps: self.order.steps.clone(),
                marker: self.marker_kept(),
                folders: self.order.folders.clone(),
            },
        }
    }

    /// Whether a step is being revised ([`revise`]).
    #[must_use]
    pub const fn is_revising(&self) -> bool {
        self.revising.is_some()
    }

    /// The step being revised, if one is.
    #[must_use]
    pub fn step_revised(&self) -> Option<StepId> {
        self.revising.map(|revising| revising.id)
    }

    /// Where the marker stands for what is kept of the history: while a step
    /// is revised, where it goes back to once that ends, not where the view
    /// shows it.
    fn marker_kept(&self) -> usize {
        self.revising.map_or(self.order.marker, |revising| {
            revising.back_to.min(self.order.steps.len())
        })
    }

    /// Whether the steps stand as they stood, as a draft file would keep
    /// them: the same steps, also those behind the marker, in the same order,
    /// each asking for the same and suppressed or not as then, and the marker
    /// at the same place. What a step did is not compared: making it again
    /// may name its places anew, and it is still the same step. A step behind
    /// the marker goes into the file with what it set, so it counts as much as
    /// one before it.
    ///
    /// | Since then                                   | Stands as then |
    /// |----------------------------------------------|----------------|
    /// | nothing                                      | yes            |
    /// | a step moved, suppressed or deleted, also    | no             |
    /// | one behind the marker                        |                |
    /// | moved back, or suppressed and let again      | yes            |
    /// | a step changed in place, whatever it makes   | no             |
    /// | a change made                                | no             |
    /// | a change made and undone: the step goes      | yes            |
    /// | with the action                              |                |
    /// | the history cleared                          | no             |
    /// | a step or a folder named, a folder made or   | no             |
    /// | taken away, a step put into one or out of it |                |
    /// | the marker moved                             | no             |
    /// | the marker moved, and moved back             | yes            |
    /// | a step taken up to be revised, the marker   | yes            |
    /// | moved for the view alone                     |                |
    /// | the same steps, others over the limit gone   | no             |
    /// | into the base before them                    |                |
    #[must_use]
    pub fn stands_as(&self, then: &StepsNow) -> bool {
        let same_base = match (&self.order.base, &then.order.base) {
            (Some(one), Some(other)) => Arc::ptr_eq(one, other) || one == other,
            (None, None) => true,
            _ => false,
        };
        let (now, then) = (&self.order.steps, &then.order);
        // Without a step the draft is its base, which its values tell.
        (same_base || now.is_empty())
            && self.marker_kept() == then.marker
            && now.len() == then.steps.len()
            && self.order.folders == then.folders
            && now.iter().zip(&then.steps).all(|(one, other)| {
                one.asks_as(other)
                    && one.suppressed == other.suppressed
                    && one.name == other.name
                    && one.folder == other.folder
            })
    }

    /// What a draft file keeps of the history: its base, its steps in their
    /// order, where the marker stands, and the identifier of the next step;
    /// none while it has no step, also once all were deleted: the base, with
    /// what stood before, is then not written either. What is worked out of
    /// them, and the actions that can be taken back, belong to the open draft
    /// alone.
    #[must_use]
    pub(super) fn kept(&self) -> Option<Kept<'_>> {
        if self.order.steps.is_empty() {
            return None;
        }
        self.order.base.as_deref().map(|base| Kept {
            base,
            steps: &self.order.steps,
            marker: self.marker_kept(),
            folders: &self.order.folders,
            next: self.next,
        })
    }

    /// A history as a draft file kept it, not made of a draft yet
    /// ([`take_up`]); none where the parts cannot be one.
    ///
    /// | The parts                                      | The history    |
    /// |------------------------------------------------|----------------|
    /// | at most [`STEPS_LIMIT`] steps, each identifier | of them        |
    /// | once and before the next, the marker among the |                |
    /// | steps                                          |                |
    /// | more steps than kept                           | none           |
    /// | an identifier twice, or not before the next    | none           |
    /// | the marker behind the last step                | none           |
    /// | the next identifier past [`LARGEST_STEP_ID`]   | none: it could |
    /// |                                                | not be counted |
    /// |                                                | on             |
    /// | folders that cannot be, or named by an         | without any    |
    /// | identifier not before the next                 | folder: none   |
    /// |                                                | changes a      |
    /// |                                                | value          |
    #[must_use]
    pub(super) fn of_kept(
        base: State,
        steps: Vec<Step>,
        marker: usize,
        folders: Vec<Folder>,
        next: StepId,
    ) -> Option<Self> {
        let ids: BTreeSet<StepId> = steps.iter().map(|step| step.id).collect();
        if steps.len() > STEPS_LIMIT
            || ids.len() != steps.len()
            || ids.last().is_some_and(|id| *id >= next)
            || marker > steps.len()
            || next > LARGEST_STEP_ID
        {
            return None;
        }
        let mut order = Order {
            base: Some(Arc::new(base)),
            steps: steps.into_iter().map(Arc::new).collect(),
            marker,
            folders,
        };
        if !order.layout().is_sound() || order.folders.iter().any(|folder| folder.id >= next) {
            let places = vec![None; order.steps.len()];
            order.lay_out(Layout {
                folders: Vec::new(),
                places,
            });
        }
        Some(Self {
            order,
            next,
            ..Self::default()
        })
    }

    /// Names what every step did at the places as they are counted now: what
    /// the interface is told of a step is named by indexes, and another step
    /// made, not made any more or made again counts the occurrences anew,
    /// also for the steps before it and behind the marker.
    fn tell_places(&mut self, numbering: &Numbering) {
        let uncounted = self.uncounted(numbering);
        for step in &mut self.order.steps {
            Step::tell(step, numbering, &uncounted);
        }
    }

    /// The occurrences its steps stand in that are not counted now.
    #[must_use]
    pub fn uncounted(&self, numbering: &Numbering) -> Uncounted {
        self.uncounted_with(numbering, std::iter::empty())
    }

    /// The same with those of other paths, as of a step not among its own any
    /// more.
    #[must_use]
    pub fn uncounted_with<'a>(
        &'a self,
        numbering: &Numbering,
        others: impl Iterator<Item = &'a Path>,
    ) -> Uncounted {
        let own = self.order.steps.iter().flat_map(|step| &step.at);
        numbering.uncounted(own.chain(others))
    }

    /// Keeps the identifiers every step names an occurrence by, made or not,
    /// from being given to an occurrence another step makes.
    fn keep_given(&self, numbering: &mut Numbering) {
        numbering.keep_given(self.order.steps.iter().flat_map(|step| step.named()));
    }

    fn take(&mut self, action: Action) {
        self.settle_moving();
        self.revising = None;
        self.back.push(Taken {
            action,
            before: self.order.clone(),
        });
        if self.back.len() > ACTIONS_LIMIT {
            self.back.remove(0);
        }
        self.on.clear();
    }

    /// Ends a movement of the marker: one action, taken back to where it
    /// began, where it moved the marker at all.
    fn settle_moving(&mut self) {
        let Some(before) = self.moving.take() else {
            return;
        };
        if !same_order(&before, &self.order) {
            self.back.push(Taken {
                action: Action::Moved,
                before,
            });
            if self.back.len() > ACTIONS_LIMIT {
                self.back.remove(0);
            }
            self.on.clear();
        }
    }
}

/// The places named in what a step did, in the order its input names them.
fn withins(did: &Did) -> Vec<Vec<Occurrence>> {
    match did {
        Did::Set(slot) | Did::Emptied(slot) | Did::Removed(slot) | Did::Restored(slot) => {
            vec![slot.within.clone()]
        }
        Did::Added(slots) => slots.iter().map(|slot| slot.within.clone()).collect(),
        Did::Discarded(group) => vec![group.within.clone()],
        Did::Standard | Did::TaxLaw => Vec::new(),
    }
}

/// The input as a step keeps it: each occurrence by its identifier.
///
/// | An occurrence as it was named                 | Kept by the identifier      |
/// |-----------------------------------------------|-----------------------------|
/// | by its identifier, counted before             | it had                      |
/// | by its index, standing before                 | it had                      |
/// | by its index behind the last, one gone that   | of the one gone, as that is |
/// | the change brought back (what was set aside   | what is brought back again  |
/// | there is not there any more)                  |                             |
/// | by its index behind the last, anything else   | it got: a new one           |
/// | not counted before                            | it got                      |
fn resolved(mut input: Input, did: &Did, before: &Held, after: &Held) -> Input {
    let aside = |held: &Held, path: &[(u16, OccurrenceId)]| {
        held.read
            .keys()
            .any(|slot| held.numbering.path_of(&slot.within).starts_with(path))
    };
    for (named, within) in input.named_mut().into_iter().zip(withins(did)) {
        let had = before.numbering.named_ids(named);
        let got = after.numbering.ids_also_gone(&within);
        let mut path: Path = Vec::new();
        let mut kept = Vec::with_capacity(named.len());
        for ((each, had), (at, got)) in named.iter().zip(had).zip(within.iter().zip(got)) {
            let id = match had {
                Some((id, false)) => id,
                Some((id, true)) => {
                    let gone: Path = path.iter().copied().chain([(each.group, id)]).collect();
                    if aside(before, &gone) && !aside(after, &gone) {
                        id
                    } else {
                        got
                    }
                }
                None => got,
            };
            path.push((each.group, id));
            kept.push(Named {
                group: each.group,
                index: at.index,
                id: Some(id),
            });
        }
        *named = kept;
    }
    input
}

/// Makes a change and puts the count in order as a step does, naming what
/// stood before as the change names it; returns what it did and what stood
/// before, or changes nothing where it is refused.
fn made(
    held: &mut Held,
    make: impl FnOnce(&mut Held) -> Result<Did, EditError>,
) -> Result<Changed, EditError> {
    numbering::begin(held);
    let whole = held.clone();
    let mut did = match make(held) {
        Ok(did) => did,
        Err(error) => {
            *held = whole;
            return Err(error);
        }
    };
    let mut before = Content::of(&whole);
    let made_ready = held.numbering.renumbered().to_vec();
    for renumbered in &made_ready {
        before.rename(renumbered);
    }
    numbering::settle(held, &before.occurrences());
    for renumbered in &held.numbering.renumbered()[made_ready.len()..] {
        before.rename(renumbered);
        did.rename(renumbered);
    }
    Ok(Changed {
        did,
        before,
        whole,
        left: false,
    })
}

/// A change just made of a draft.
struct Changed {
    /// What it did.
    did: Did,
    /// What the draft held before it, its places as they are counted after
    /// it.
    before: Content,
    /// The draft before it, as it was counted then.
    whole: Held,
    /// Whether it found all as it asks for, and changed nothing.
    left: bool,
}

impl Changed {
    /// The places of what was done, by their paths. Where nothing was to be
    /// changed, those asked for: their occurrences may not be counted.
    fn places(&self, numbering: &Numbering, input: &Input) -> Vec<Path> {
        if self.left {
            return input.paths();
        }
        withins(&self.did)
            .iter()
            .map(|within| numbering.path_of(within))
            .collect()
    }
}

/// Makes a change of a draft and keeps it as a step at the marker, the
/// marker after it.
///
/// | The change                              | The history                        |
/// |-----------------------------------------|------------------------------------|
/// | changes the draft                       | one step more, at the marker,      |
/// |                                         | whatever number of places it       |
/// |                                         | changed; those behind the marker   |
/// |                                         | stay behind it                     |
/// | leaves it as it was (a value set again) | as it was; a step being revised    |
/// |                                         | still is, where the view shows the |
/// |                                         | value too; where it shows that of  |
/// |                                         | an earlier step, it is left, so    |
/// |                                         | that the value is seen             |
/// | is refused                              | as it was, the draft as well; a    |
/// |                                         | step being revised still is        |
/// | is one step over the limit              | the oldest goes into the base, and |
/// |                                         | what could be taken back with it   |
///
/// # Errors
///
/// Returns why the change was refused.
pub fn record(held: &mut Held, input: Input) -> Result<(), EditError> {
    if let Some((at, change)) = revising_change(held, &input) {
        return revise_in_place(held, at, change);
    }
    if !held.history.is_revising() {
        return record_elsewhere(held, input).map(|_| ());
    }
    // A change elsewhere while a step is revised ends the revising first: the
    // marker goes back, so that the change follows every step made. One
    // refused, or that changes nothing also in the view, leaves the revising.
    let whole = held.clone();
    let shown_as = held.numbering.revised().cloned();
    let asked = input.clone();
    revised(held);
    let mut input = input;
    if let Some(path) = shown_as {
        name_anew(held, &mut input, &path);
    }
    let recorded = record_elsewhere(held, input);
    let stays = match recorded {
        Ok(true) => false,
        Ok(false) => leaves_as_is(&whole, &asked),
        Err(_) => true,
    };
    if stays {
        *held = whole;
    }
    recorded.map(|_| ())
}

/// Whether a change would leave a draft as it is.
fn leaves_as_is(held: &Held, input: &Input) -> bool {
    let mut tried = held.clone();
    made(&mut tried, |held| input.make(held))
        .is_ok_and(|made| made.before.same_as(&Content::of(&tried)))
}

/// Makes a change and keeps it as a step of its own, no step being revised.
/// Returns whether it changed the draft, and so became a step.
fn record_elsewhere(held: &mut Held, input: Input) -> Result<bool, EditError> {
    let made = made(held, |held| input.make(held))?;
    if made.before.same_as(&Content::of(held)) {
        // A value set again went to the end of all: no step tells of it, so
        // that it stays where the steps find it.
        held.draft.entries = made.whole.draft.entries;
        return Ok(false);
    }
    let input = resolved(input, &made.did, &made.whole, held);
    let mut step = step_of(held, held.history.next, input, &made);
    let history = &mut held.history;
    // Put between two steps of a folder, it lies in that folder.
    if !history.order.folders.is_empty() {
        step.folder = history.order.layout().between(history.order.marker);
    }
    let step = Arc::new(step);
    history.next += 1;
    history
        .order
        .base
        .get_or_insert_with(|| Arc::new(State::of(&made.whole)));
    history.take(Action::Changed(Arc::clone(&step)));
    let marker = history.order.marker.min(history.order.steps.len());
    // The states kept from here on hold other steps now.
    history.kept.retain(|at, _| *at <= marker);
    history.order.steps.insert(marker, step);
    history.order.marker = marker + 1;
    if history.order.steps.len() > STEPS_LIMIT {
        fold_oldest(held);
    }
    held.history.tell_places(&held.numbering);
    held.history.keep_given(&mut held.numbering);
    Ok(true)
}

/// Names an occurrence that was demanded, and shown as that of the step being
/// revised, by the identifier the next one gets, as the revising is left: a
/// change of another place in it makes one of its own.
///
/// | The occurrence, the revising left            | Named by                  |
/// |----------------------------------------------|---------------------------|
/// | is counted, as a later step made it          | its identifier            |
/// | is not counted                               | the one the next one gets |
fn name_anew(held: &Held, input: &mut Input, path: &Path) {
    for named in input.named_mut() {
        let same = named
            .iter()
            .zip(path)
            .take_while(|(each, at)| (each.group, each.id) == (at.0, Some(at.1)))
            .count();
        let Some(depth) = (0..same).find(|depth| !held.numbering.counts_path(&path[..=*depth]))
        else {
            continue;
        };
        let ids = held
            .numbering
            .ids_of(&held.numbering.within_of(&path[..same]));
        for (each, id) in named[depth..same].iter_mut().zip(&ids[depth..]) {
            each.id = Some(*id);
        }
    }
}

/// A change just made of the draft as a step under the identifier given:
/// what it touched, by the draft before it and as it stands now.
fn step_of(held: &Held, id: StepId, input: Input, made: &Changed) -> Step {
    let Changed {
        did, before, whole, ..
    } = made;
    let after = Content::of(held);
    let numbering = &held.numbering;
    let touched = before
        .changed_places(&after)
        .map(|slot| {
            let first = |content: &Content| {
                content
                    .at(slot)
                    .entries
                    .first()
                    .map(|(_, entry)| entry.text.clone())
            };
            Touched {
                term: slot.term,
                path: numbering.path_of(&slot.within),
                before: first(before),
                after: first(&after),
            }
        })
        .collect();
    let (stood, stands) = (before.occurrences(), after.occurrences());
    let occurrences = stood
        .symmetric_difference(&stands)
        .map(|within| numbering.path_of(within))
        .collect();
    Step {
        id,
        at: made.places(numbering, &input),
        input,
        did: did.clone(),
        suppressed: false,
        name: None,
        folder: None,
        touched,
        profile: before.profile != after.profile,
        law: before.law != after.law,
        occurrences,
        made: given_since(numbering, whole),
        gives: given_since(numbering, whole),
        stands_in: BTreeSet::new(),
    }
}

/// The occurrences counted now that a draft did not count.
fn given_since(numbering: &Numbering, before: &Held) -> BTreeSet<Path> {
    let counted = numbering::paths(&before.numbering);
    numbering::paths(numbering)
        .difference(&counted)
        .cloned()
        .collect()
}

/// Puts the oldest step into the base: made of it where it stands before the
/// marker and is not suppressed. One behind the marker, the marker at the
/// first place, goes without a trace, as nothing of it is made.
///
/// | What was kept                                | Afterwards                    |
/// |----------------------------------------------|-------------------------------|
/// | an action whose steps begin with the oldest, | kept, the oldest left out     |
/// | made or not made as the base takes it        |                               |
/// | any other action, also one from before the   | gone: it was made of another  |
/// | history was cleared, and every one that goes | base                          |
/// | back further                                 |                               |
/// | a state kept after the steps up to a place   | kept one place earlier        |
/// | the oldest among the steps that failed       | no longer named there         |
fn fold_oldest(held: &mut Held) {
    let Some(base) = held.history.order.base.clone() else {
        return;
    };
    let history = &mut held.history;
    let oldest = history.order.steps.remove(0);
    history.order.prune();
    let made = history.order.marker > 0 && !oldest.suppressed;
    if history.order.marker > 0 {
        history.order.marker -= 1;
    }
    if made {
        let mut on_base = held.clone();
        on_base.history = History::default();
        base.put(&mut on_base);
        let _failed = make_again(&mut on_base, &oldest);
        held.history.order.base = Some(Arc::new(State::of(&on_base)));
    }
    let history = &mut held.history;
    let folded = history.order.base.clone();
    // An order the base can stand for: of the same base, the oldest first, made
    // as it is now.
    let shifted = |order: &mut Order| {
        let same_base = order
            .base
            .as_ref()
            .is_some_and(|other| Arc::ptr_eq(other, &base));
        let fits = same_base
            && order.steps.first().is_some_and(|first| {
                first.asks_as(&oldest) && (order.marker > 0 && !first.suppressed) == made
            });
        if fits {
            order.base.clone_from(&folded);
            order.steps.remove(0);
            order.marker = order.marker.saturating_sub(1);
            order.prune();
        }
        fits
    };
    for taken in [&mut history.back, &mut history.on] {
        // Each is gone through from the one taken last: one that does not fit
        // goes with all beyond it.
        let mut from = 0;
        for (at, each) in taken.iter_mut().enumerate().rev() {
            if !shifted(&mut each.before) {
                from = at + 1;
                break;
            }
        }
        taken.drain(..from);
    }
    history.kept = std::mem::take(&mut history.kept)
        .into_iter()
        .filter(|(at, _)| *at > 1)
        .map(|(at, (state, mut failed))| {
            failed.remove(&oldest.id);
            (at - 1, (state, failed))
        })
        .collect();
    history.failed.remove(&oldest.id);
}

/// Makes a step again, as it was asked for, on the draft as it stands: the
/// occurrences it makes get the identifiers it gave them the first time,
/// those it names and those it makes on the way, as one brought back.
fn make_again(held: &mut Held, step: &Step) -> Result<Made, EditError> {
    let before = first_values(held, &step.touched);
    // What was read somewhere stays the same: brought back there once, it
    // has to stand there again.
    let brought = matches!(step.did, Did::Restored(_)) && step.value_at_its_place().is_some();
    let changed = made_as(held, &step.input, &step.made, &step.stands_in, brought)?;
    let at = changed.places(&held.numbering, &step.input);
    let after = first_values(held, &step.touched);
    Ok(Made {
        gave: given_since(&held.numbering, &changed.whole),
        did: changed.did,
        at,
        before,
        after,
        whole: changed.whole,
    })
}

/// Makes what was asked for of the draft as it stands, each occurrence named
/// by its identifier; those it makes get the identifiers they had the first
/// time: those in `own`, or, made in the stead of another step, those in
/// `stands_in`. `valued` as for [`make_or_leave`].
fn made_as(
    held: &mut Held,
    input: &Input,
    own: &BTreeSet<Path>,
    stands_in: &BTreeSet<Path>,
    valued: bool,
) -> Result<Changed, EditError> {
    let mut ready = input.clone();
    for named in ready.named_mut() {
        *named = held
            .numbering
            .again(named, |path| own.contains(path) || stands_in.contains(path))
            .ok_or(EditError::Gone)?;
    }
    let counted = numbering::paths(&held.numbering);
    let mut left = false;
    let mut made = made(held, |held| {
        let did = make_or_leave(held, input, &ready, own, valued)?;
        left = did.is_none();
        Ok(did.unwrap_or_else(|| left_as_is(held, input)))
    })?;
    made.left = left;
    let renamed = held.numbering.renumbered().len();
    // One made in another step's stead goes before one brought back in place
    // of it: that is made only where the other is there and gone, so that its
    // identifier is not wanted any more.
    let wanted: Vec<&Path> = stands_in.iter().chain(own).collect();
    given_again(held, &counted, &wanted, &mut made.did);
    for renumbered in &held.numbering.renumbered()[renamed..] {
        made.before.rename(renumbered);
    }
    Ok(made)
}

/// Makes what a step asks for, `ready` naming its occurrences as they are
/// counted; none where the draft is as it asks already. Such a step is made
/// all the same, and changes nothing: the steps before it may have changed
/// since it was asked for, or it was revised to what stands without it.
///
/// Its occurrence is looked for by its identifier alone: at the index it had,
/// another may stand now.
///
/// | The step                                     | The draft before | Made        |
/// |----------------------------------------------|------------------|-------------|
/// | brings back what was read                    | holds it there   | yes, as is  |
/// | the same, a value stood there after it       | holds none, none | no: refused |
/// | (`valued`)                                   | set aside either |             |
/// | the same, none was read there                | holds none       | yes, as is  |
/// | removes a place                              | has nothing      | yes, as is  |
/// |                                              | there            |             |
/// | either, in an occurrence that is gone        | any              | no: refused |
/// | brings back a value of an occurrence the     | has it gone,     | yes, as is  |
/// | step brought back                            | with none set    |             |
/// |                                              | aside there      |             |
/// | sets or empties a place of an occurrence the | has it gone      | yes, that   |
/// | step brought back                            |                  | brought back|
/// |                                              |                  | whole first |
/// | removes such a place                         | has it gone      | yes, as is  |
/// | anything else                                | any              | as asked    |
fn make_or_leave(
    held: &mut Held,
    input: &Input,
    ready: &Input,
    own: &BTreeSet<Path>,
    valued: bool,
) -> Result<Option<Did>, EditError> {
    let (Input::Change { place: asked, .. }, Input::Change { place, change }) = (input, ready)
    else {
        return ready.make(held).map(Some);
    };
    let path = asked.path();
    let gone = held.numbering.is_gone(&path);
    let brings = gone && brought_back(&path, own);
    match change {
        Change::Set { text, .. } if brings => {
            let did = if text.is_empty() {
                Did::Emptied
            } else {
                Did::Set
            };
            edit::apply_brought_back(held, place, change.clone())
                .map(did)
                .map(Some)
        }
        Change::Remove if brings => Ok(None),
        Change::Remove | Change::Restore => {
            let whole = held.clone();
            ready.make(held).map(Some).or_else(|error| {
                // What was made ready for it goes again.
                *held = whole;
                let slot = Slot {
                    term: asked.term,
                    within: held.numbering.within_of(&path),
                };
                let nothing =
                    matches!(error, EditError::NothingThere | EditError::NothingToRestore);
                let stands = || held.draft.entries.iter().any(|entry| slot.holds(entry));
                if nothing && (!gone || brings) && (!valued || stands()) {
                    Ok(None)
                } else {
                    Err(error)
                }
            })
        }
        Change::Set { .. } | Change::Add => ready.make(held).map(Some),
    }
}

/// What a step did that found all as it asks for: at its places as they are
/// counted, one not counted at the index it would get.
fn left_as_is(held: &Held, input: &Input) -> Did {
    let Input::Change { place, change } = input else {
        return Did::Added(Vec::new());
    };
    let slot = Slot {
        term: place.term,
        within: held.numbering.within_of(&place.path()),
    };
    match change {
        Change::Restore => Did::Restored(slot),
        _ => Did::Removed(slot),
    }
}

/// Whether a step that made the occurrences given as its own brought back the
/// one a path leads into as a new one: it made another beside it.
fn brought_back(path: &[(u16, OccurrenceId)], own: &BTreeSet<Path>) -> bool {
    (0..path.len()).any(|depth| {
        !own.contains(&path[..=depth])
            && own.iter().any(|made| {
                made.len() == depth + 1
                    && made[..depth] == path[..depth]
                    && made[depth].0 == path[depth].0
            })
    })
}

/// What a step did when it was made again, with the values it found at the
/// places it touched and those it left there.
struct Made {
    did: Did,
    /// The occurrences the count did not have before it.
    gave: BTreeSet<Path>,
    /// The draft before it.
    whole: Held,
    at: Vec<Path>,
    before: Vec<Option<String>>,
    after: Vec<Option<String>>,
}

/// The first value at each place touched, as the draft stands, as text.
fn first_values(held: &Held, touched: &[Touched]) -> Vec<Option<String>> {
    touched
        .iter()
        .map(|place| first_value(held, place.term, &place.path))
        .collect()
}

/// The first value at a place, as text; none in an occurrence not counted.
fn first_value(held: &Held, term: u16, path: &Path) -> Option<String> {
    if !held.numbering.counts_path(path) {
        return None;
    }
    let within = held.numbering.within_of(path);
    held.draft
        .entries
        .iter()
        .find(|entry| entry.term == term && entry.within == within)
        .map(|entry| entry.text.clone())
}

/// Gives the occurrences a step made again the identifiers it gave them the
/// first time, from the outermost on: each made now, which the count did not
/// have before (`counted`), takes one the step made that the count does not
/// have, within the same occurrences around it, in the order of both.
fn given_again(held: &mut Held, counted: &BTreeSet<Path>, made: &[&Path], did: &mut Did) {
    let deepest = made.iter().map(|path| path.len()).max().unwrap_or_default();
    for depth in 1..=deepest {
        let now = numbering::paths(&held.numbering);
        let fresh: Vec<&Path> = now
            .iter()
            .filter(|path| path.len() == depth && !counted.contains(*path) && !made.contains(path))
            .collect();
        let mut wanted: Vec<&Path> = made
            .iter()
            .copied()
            .filter(|path| path.len() == depth && !now.contains(*path))
            .collect();
        for path in fresh {
            let around = &path[..depth - 1];
            let Some(at) = wanted.iter().position(|each| &each[..depth - 1] == around) else {
                continue;
            };
            let id = wanted.remove(at)[depth - 1].1;
            let within = held.numbering.within_of(path);
            let renamed = held.numbering.renumbered().len();
            numbering::identify(held, &within, id);
            for renumbered in &held.numbering.renumbered()[renamed..] {
                did.rename(renumbered);
            }
        }
    }
}

/// Takes up a history a draft file kept ([`History::of_kept`]): the draft is
/// made again of its base by every step before the marker, as it is after
/// any action on the history.
pub(super) fn take_up(held: &mut Held, history: History) {
    held.history = history;
    replay(held, 0);
}

/// Lets the values of a draft saved and those its history begins with name the
/// same places of the e-invoice, each value those of the other: `held` is the
/// draft the history was taken up for ([`take_up`]), which says the same as the
/// one `saved`. Without it a place damaged in one part of a file would be gone
/// once a step is undone, and then from the file.
///
/// | The draft saved | The history  | Both name            |
/// |-----------------|--------------|----------------------|
/// | a place         | the same     | it                   |
/// | a place         | another, or  | that of the draft    |
/// |                 | none         |                      |
/// | none            | a place      | that of the history  |
///
/// A value the draft does not hold any more, as one of a line taken out, keeps
/// the place the history names.
pub(super) fn share_places(held: &mut Held, saved: &mut Held) {
    let alike = values_in_order(held)
        .iter()
        .zip(values_in_order(saved))
        .all(|(one, other)| one.stated_at == other.stated_at);
    let Some(base) = held.history.order.base.clone().filter(|_| !alike) else {
        return;
    };
    // Each value the history begins with is named by its number, and looked up
    // where the steps leave it: they count the lines otherwise.
    let mut numbered = State::clone(&base);
    let mut places = Vec::new();
    for (number, value) in numbered.values_mut().enumerate() {
        places.push(value.stated_at.replace(number.to_string().into()));
    }
    begin_with(held, numbered);
    for (value, as_saved) in values_in_order(held).iter().zip(values_in_order(saved)) {
        let number = value.stated_at.as_deref().and_then(|at| at.parse().ok());
        let Some(place) = number.and_then(|at: usize| places.get_mut(at)) else {
            continue;
        };
        if as_saved.stated_at.is_some() {
            place.clone_from(&as_saved.stated_at);
        } else {
            as_saved.stated_at.clone_from(place);
        }
    }
    let mut named = State::clone(&base);
    for (value, place) in named.values_mut().zip(places) {
        value.stated_at = place;
    }
    begin_with(held, named);
}

/// The values of a draft and those set aside, in an order that is the same for
/// two drafts that say the same ([`Content::same_as`]).
fn values_in_order(held: &mut Held) -> Vec<&mut Entry> {
    let mut values: Vec<&mut Entry> = held.draft.entries.iter_mut().collect();
    values.sort_by_cached_key(|entry| slot_of(entry));
    values.extend(held.read.values_mut().flatten());
    values
}

/// Makes the draft again of its steps and another base, of the same values.
fn begin_with(held: &mut Held, base: State) {
    held.history.order.base = Some(Arc::new(base));
    held.history.kept.clear();
    replay(held, 0);
}

/// Makes the draft again: every step before the marker, in its order, but
/// those suppressed; one that cannot be made is marked. One suppressed that
/// is being revised is made for the view, as its field shows what it sets. It
/// starts from the last state kept at or before `from`, the first place whose
/// step changed, or from the base.
///
/// | The steps                                | Made again from                 |
/// |------------------------------------------|---------------------------------|
/// | changed from the first on                | the base                        |
/// | changed from a place after a state kept  | that state                      |
/// | changed only behind the marker           | the last state kept before it   |
fn replay(held: &mut Held, from: usize) {
    let Some(base) = held.history.order.base.clone() else {
        return;
    };
    let mut history = std::mem::take(&mut held.history);
    let marker = history.order.marker.min(history.order.steps.len());
    let start = from.min(marker);
    history.kept.retain(|at, _| *at <= start);
    let (begin, failed) = if let Some((at, (state, failed))) = history.kept.last_key_value() {
        state.put(held);
        (*at, failed.clone())
    } else {
        base.put(held);
        (0, BTreeMap::new())
    };
    history.keep_given(&mut held.numbering);
    history.failed = failed;
    let revised = history.step_revised();
    for at in begin..marker {
        // None where one is kept less than the distance before: the states
        // moved by the oldest folded into the base stand off the multiples.
        let near = at.saturating_sub(CHECKPOINT_EVERY - 1)..=at;
        if at > 0 && at % CHECKPOINT_EVERY == 0 && history.kept.range(near).next().is_none() {
            history
                .kept
                .insert(at, (Arc::new(State::of(held)), history.failed.clone()));
        }
        let step = Arc::clone(&history.order.steps[at]);
        if step.suppressed && revised != Some(step.id) {
            if history.trying
                && let Err(error) = make_again(&mut held.clone(), &step)
            {
                history.failed.insert(step.id, error);
            }
            continue;
        }
        match make_again(held, &step) {
            Ok(Made {
                did,
                gave,
                at: places,
                before,
                after,
                whole,
            }) => {
                // What it found and left is as the steps before it are now.
                let step = Arc::make_mut(&mut history.order.steps[at]);
                step.did = did;
                step.at = places;
                // One that brings back what was gone only now, as the steps
                // before it changed, made that occurrence from now on.
                step.occurrences.extend(gave.iter().cloned());
                step.gives.clone_from(&gave);
                step.made.extend(
                    gave.into_iter()
                        .filter(|path| !step.stands_in.contains(path)),
                );
                for ((touched, before), after) in step.touched.iter_mut().zip(before).zip(after) {
                    touched.before = before;
                    touched.after = after;
                }
                step.touch_own_place(&whole, held);
            }
            Err(error) => {
                history.failed.insert(step.id, error);
            }
        }
    }
    history.tell_places(&held.numbering);
    history.keep_given(&mut held.numbering);
    let revised = history
        .order
        .steps
        .iter()
        .find(|step| Some(step.id) == revised);
    held.numbering
        .show_revised(revised.and_then(|step| step.at.first()));
    held.history = history;
    held.count_change();
}

/// Whether two orders put the same steps the same way around the same
/// marker, on the same base. What a step did is not compared: a replay may have
/// made it anew with other values, and the order is still the one it was.
fn same_order(one: &Order, other: &Order) -> bool {
    first_change(one, other) == usize::MAX
}

/// The first place at which two orders of the steps differ: a step, what it
/// asks for ([`Step::asks_as`]), its suppression or the marker; none where
/// they are the same.
///
/// | The orders                                   | The first place             |
/// |----------------------------------------------|-----------------------------|
/// | the same                                     | none                        |
/// | of another base, as one was cleared          | the first of all            |
/// | another step, or one suppressed in one alone | that step                   |
/// | a step revised, under its own identifier     | that step                   |
/// | the marker elsewhere                         | the marker nearer the start |
/// | several of these                             | the first of them           |
fn first_change(one: &Order, other: &Order) -> usize {
    let same_base = match (&one.base, &other.base) {
        (Some(one), Some(other)) => Arc::ptr_eq(one, other),
        (one, other) => one.is_none() && other.is_none(),
    };
    if !same_base {
        return 0;
    }
    let differs =
        one.steps.iter().zip(&other.steps).position(|(a, b)| {
            !Arc::ptr_eq(a, b) && (a.suppressed != b.suppressed || !a.asks_as(b))
        });
    let shorter = one.steps.len().min(other.steps.len());
    let steps = differs.unwrap_or(if one.steps.len() == other.steps.len() {
        usize::MAX
    } else {
        shorter
    });
    let marker = if one.marker == other.marker {
        usize::MAX
    } else {
        one.marker.min(other.marker)
    };
    steps.min(marker)
}

/// Moves the marker before the step of the place given, counted from the
/// first (0) to after the last; the draft is made again. While `moving`, as
/// while the marker is dragged or the history plays, nothing is taken yet:
/// the movement is one action, taken once it ends, back to where it began.
///
/// | The place                 | The marker                              |
/// |---------------------------|-----------------------------------------|
/// | where it is               | stays                                   |
/// | before the first, 0       | there: the base                         |
/// | between two steps         | there                                   |
/// | after the last, or beyond | after the last                          |
///
/// | Moving                    | Taken                                   |
/// |---------------------------|-----------------------------------------|
/// | yes                       | nothing yet                             |
/// | no, after moving          | one action for the whole movement, if   |
/// |                           | the marker stands elsewhere than before |
/// | no, alone                 | one action, if the marker moved         |
pub fn seek(held: &mut Held, slot: usize, moving: bool) {
    // A step being revised is left first, as for every action on the
    // history: the slot asked for counts from where the marker stood.
    revised(held);
    let history = &mut held.history;
    let to = slot.min(history.order.steps.len());
    if history.moving.is_none() {
        history.moving = Some(history.order.clone());
    }
    if to != history.order.marker {
        let from = to.min(history.order.marker);
        history.order.marker = to;
        replay(held, from);
    }
    if !moving {
        held.history.settle_moving();
    }
}

/// Puts a step at another place, counted as for [`seek`] among the steps as
/// they stand; `before` tells whether it goes before the marker where the
/// place is the marker's own.
///
/// | The step dropped                          | Afterwards                  |
/// |-------------------------------------------|-----------------------------|
/// | before the marker                         | it is made, at its place;   |
/// |                                           | the others keep their side  |
/// | behind the marker                         | it is not made; the others  |
/// |                                           | keep their side             |
/// | at the marker, `before`                   | made                        |
/// | at the marker, not `before`               | not made                    |
/// | at its own place, in the same folder      | as it was; nothing is taken |
/// | not in the history                        | as it was; nothing is taken |
///
/// `into` names the folder it is put into, none for outside every folder. At
/// the edge of a folder a step may lie in it or beside it; elsewhere the
/// steps around it leave no choice.
///
/// | The slot                                  | The folder of the step      |
/// |-------------------------------------------|-----------------------------|
/// | in the middle of a folder                 | that one, whatever is named |
/// | at the edge of the folder named, or the   | the one named               |
/// | one it alone was in                       |                             |
/// | anywhere else                             | the one around the slot     |
pub fn reorder(held: &mut Held, id: StepId, slot: usize, before: bool, into: Option<FolderId>) {
    // A step being revised is left first: the marker goes back to where it
    // stood, as for every action on the history.
    revised(held);
    let order = &held.history.order;
    let Some(from) = order.steps.iter().position(|step| step.id == id) else {
        return;
    };
    let mut steps = order.steps.clone();
    let mut marker = order.marker;
    let step = steps.remove(from);
    if from < marker {
        marker -= 1;
    }
    let to = if slot > from { slot - 1 } else { slot }.min(steps.len());
    steps.insert(to, step);
    // Dropped before the marker it is made, behind it not; at the marker
    // itself, the side it was dropped on decides.
    if to < marker || (to == marker && before) {
        marker += 1;
    }
    let marker = marker.min(steps.len());
    let mut next = Order {
        base: order.base.clone(),
        steps,
        marker,
        folders: order.folders.clone(),
    };
    if !next.folders.is_empty() {
        let mut layout = next.layout();
        layout.places[to] = into.filter(|into| next.folders.iter().any(|each| each.id == *into));
        if layout.split().is_some() {
            layout.places.remove(to);
            let around = layout.between(to);
            layout.places.insert(to, around);
        }
        layout.prune();
        next.lay_out(layout);
    }
    if next == *order {
        return;
    }
    let order = next;
    let changed = first_change(&held.history.order, &order);
    held.history.take(Action::Reordered(id));
    held.history.order = order;
    replay(held, changed);
}

/// Suppresses the steps named, or takes the suppression back; the draft is
/// made again. One not in the history is left out; none at all changes
/// nothing.
pub fn suppress(held: &mut Held, ids: &[StepId], suppressed: bool) {
    revised(held);
    let order = &held.history.order;
    let concerned: Vec<StepId> = order
        .steps
        .iter()
        .filter(|step| ids.contains(&step.id) && step.suppressed != suppressed)
        .map(|step| step.id)
        .collect();
    if concerned.is_empty() {
        return;
    }
    held.history.take(Action::Suppressed(concerned.clone()));
    let mut from = usize::MAX;
    for (at, step) in held.history.order.steps.iter_mut().enumerate() {
        if concerned.contains(&step.id) {
            Arc::make_mut(step).suppressed = suppressed;
            from = from.min(at);
        }
    }
    replay(held, from);
}

/// The draft with its steps changed by `change`, all of them before the
/// marker and every one made anew: what is asked of it does not hang on where
/// the marker stands, nor on what was made last. One suppressed is tried where
/// it stands. The steps that cannot be made are marked as failed.
fn trial(held: &Held, change: impl FnOnce(&mut Vec<Arc<Step>>)) -> Held {
    let mut held = held.clone();
    held.history.revising = None;
    held.history.trying = true;
    change(&mut held.history.order.steps);
    held.history.order.marker = held.history.order.steps.len();
    replay(&mut held, 0);
    held
}

/// Makes every step no longer suppressed.
fn let_all_again(steps: &mut [Arc<Step>]) {
    for step in steps.iter_mut().filter(|step| step.suppressed) {
        Arc::make_mut(step).suppressed = false;
    }
}

/// The steps that go with those named where they are deleted, in their order,
/// without those named. Whether one can still be made is found by a trial of
/// all steps, wherever the marker stands ([`trial`]); what keeps an occurrence
/// there is not to be told by the steps one by one.
///
/// | A later step                               | Goes along                   |
/// |--------------------------------------------|------------------------------|
/// | changes the same as one that goes          | yes                          |
/// | cannot be made any more without those that | yes                          |
/// | go                                         |                              |
/// | the same, itself suppressed: as the steps  | yes                          |
/// | are, or with every one made again          |                              |
/// | can be made neither before nor after       | where it stands in an        |
/// |                                            | occurrence of one that goes  |
/// |                                            | ([`Step::rests_with`])       |
/// | any other                                  | no                           |
#[must_use]
pub fn dependents(held: &Held, ids: &[StepId]) -> Vec<StepId> {
    // As the steps are, and with every one made: one suppressed may need
    // another suppressed one, and is made only together with it.
    let trials = |going: &[StepId]| {
        let left = |steps: &mut Vec<Arc<Step>>| steps.retain(|step| !going.contains(&step.id));
        let all = held.history.order.steps.iter().any(|step| step.suppressed);
        (
            trial(held, left),
            all.then(|| {
                trial(held, |steps| {
                    left(steps);
                    let_all_again(steps);
                })
            }),
        )
    };
    let fails = |(as_is, all): &(Held, Option<Held>), step: &Step| {
        let with_all = all.as_ref().filter(|_| step.suppressed);
        (
            as_is.history.has_failed(step.id),
            with_all.is_none_or(|all| all.history.has_failed(step.id)),
        )
    };
    let before = trials(&[]);
    let steps = &before.0.history.order.steps;
    let makers = before.0.history.makers(steps.len());
    let mut going = ids.to_vec();
    loop {
        let known = going.len();
        for (at, step) in steps.iter().enumerate() {
            let never = fails(&before, step) == (true, true);
            // One that makes its occurrence only after it is of no use to it.
            let makers_before = never.then(|| before.0.history.makers(at));
            let rests = |earlier: &Arc<Step>| {
                going.contains(&earlier.id)
                    && (earlier.changes_same_as(step, &makers)
                        || makers_before
                            .as_ref()
                            .is_some_and(|makers| earlier.rests_with(step, makers)))
            };
            if !going.contains(&step.id) && steps[..at].iter().any(rests) {
                going.push(step.id);
            }
        }
        let after = trials(&going);
        for step in steps {
            let ((was, was_with_all), (is, is_with_all)) =
                (fails(&before, step), fails(&after, step));
            if !going.contains(&step.id) && ((is && !was) || (is_with_all && !was_with_all)) {
                going.push(step.id);
            }
        }
        if going.len() == known {
            break;
        }
    }
    steps
        .iter()
        .map(|step| step.id)
        .filter(|id| going.contains(id) && !ids.contains(id))
        .collect()
}

/// Takes one step back alone, or makes one taken back so again, as one
/// action: taken back, the steps that rest on it are suppressed with it; made
/// again, no other suppressed one is.
///
/// | The step                                  | Suppressed, or no longer    |
/// |-------------------------------------------|-----------------------------|
/// | taken back, others rest on it             | it and those                |
/// | taken back, none rests on it              | it alone                    |
/// | made again                                | it alone; marked as failed  |
/// |                                           | where it cannot be made     |
/// |                                           | without suppressed ones     |
/// | not in the history                        | nothing                     |
pub fn take_alone(held: &mut Held, id: StepId, back: bool) {
    if !held.history.order.steps.iter().any(|step| step.id == id) {
        return;
    }
    let mut ids = vec![id];
    if back {
        ids.extend(dependents(held, &ids));
    }
    suppress(held, &ids, back);
}

/// Applies a step: no longer suppressed, and before the marker, both as one
/// action. No other step is unsuppressed with it; those between the marker and
/// it are made as the marker passes them.
///
/// | The step                             | Afterwards                          |
/// |--------------------------------------|-------------------------------------|
/// | behind the marker                    | the marker just behind it           |
/// | before the marker                    | the marker where it is              |
/// | suppressed                           | no longer                           |
/// | cannot be made there, as without a   | marked as failed, with the reason   |
/// | suppressed one                       | ([`History::failure`])              |
/// | neither suppressed nor behind the    | as it was; nothing is taken         |
/// | marker, or not in the history        |                                     |
pub fn apply(held: &mut Held, id: StepId) {
    revised(held);
    held.history.settle_moving();
    let order = &held.history.order;
    let Some(at) = order.steps.iter().position(|step| step.id == id) else {
        return;
    };
    let suppressed = order.steps[at].suppressed;
    let marker = order.marker.max(at + 1);
    if !suppressed && marker == order.marker {
        return;
    }
    let from = at.min(order.marker);
    held.history.take(if suppressed {
        Action::Suppressed(vec![id])
    } else {
        Action::Moved
    });
    let order = &mut held.history.order;
    Arc::make_mut(&mut order.steps[at]).suppressed = false;
    order.marker = marker;
    replay(held, from);
}

/// Deletes the steps named; the draft is made again. Those that rest on
/// them are not deleted with them unless they are named too: ask for them
/// with [`dependents`] first. None of the history changes nothing.
pub fn delete(held: &mut Held, ids: &[StepId]) {
    revised(held);
    let order = &held.history.order;
    let gone_before = order.steps[..order.marker.min(order.steps.len())]
        .iter()
        .filter(|step| ids.contains(&step.id))
        .count();
    let deleted: Vec<StepId> = order
        .steps
        .iter()
        .filter(|step| ids.contains(&step.id))
        .map(|step| step.id)
        .collect();
    if deleted.is_empty() {
        return;
    }
    let from = order
        .steps
        .iter()
        .position(|step| ids.contains(&step.id))
        .unwrap_or(usize::MAX);
    held.history.take(Action::Deleted(deleted));
    let order = &mut held.history.order;
    order.steps.retain(|step| !ids.contains(&step.id));
    order.marker -= gone_before;
    order.prune();
    replay(held, from);
}

/// Deletes every step and leaves the draft as it is: what the steps made of it
/// is its base from now on. One action, taken back to the steps, their base
/// and the marker as they were.
///
/// | The history                          | Afterwards                          |
/// |--------------------------------------|-------------------------------------|
/// | steps made                           | gone, their values stand            |
/// | steps suppressed, failed or behind   | gone, their values with them        |
/// | the marker                           |                                     |
/// | a step revised                       | the revising left first             |
/// | without a step                       | as it was; nothing is taken         |
pub fn clear(held: &mut Held) {
    revised(held);
    if held.history.order.steps.is_empty() {
        return;
    }
    held.history.take(Action::Cleared);
    let base = Some(Arc::new(State::of(held)));
    let history = &mut held.history;
    history.order = Order {
        base,
        ..Order::default()
    };
    history.failed.clear();
    history.kept.clear();
    held.count_change();
}

/// Lays the steps out anew by one action, where `change` changes anything: the
/// draft stays as it is.
fn laid_out(held: &mut Held, action: Action, change: impl FnOnce(&mut Order)) {
    let mut order = held.history.order.clone();
    change(&mut order);
    if order == held.history.order {
        return;
    }
    held.history.take(action);
    held.history.order = order;
    held.count_change();
}

/// Names a step, as one action.
///
/// | The name                              | Afterwards                         |
/// |---------------------------------------|------------------------------------|
/// | any text                              | its name, without the space around |
/// |                                       | it, cut at the limit               |
/// | nothing, or only space                | none: it is named by what it did   |
/// | the one it has, or no such step       | as it was; nothing is taken        |
pub fn rename(held: &mut Held, id: StepId, name: &str) {
    revised(held);
    laid_out(held, Action::Renamed(id), |order| {
        if let Some(step) = order.steps.iter_mut().find(|step| step.id == id) {
            Arc::make_mut(step).name = name_of(name);
        }
    });
}

/// Puts the steps named into a new folder of the name given, as one action.
/// Returns its identifier.
///
/// # Errors
///
/// Returns why not ([`Layout::group`]); a name of nothing but space makes none
/// either, as steps that are apart.
pub fn group(held: &mut Held, ids: &[StepId], name: &str) -> Result<FolderId, GroupRefusal> {
    revised(held);
    let history = &held.history;
    let chosen: Vec<usize> = (history.order.steps.iter().enumerate())
        .filter(|(_, step)| ids.contains(&step.id))
        .map(|(at, _)| at)
        .collect();
    let folder = history.next;
    let mut layout = history.order.layout();
    let name = name_of(name).filter(|_| layout.folders.len() < FOLDERS_LIMIT);
    layout.group(folder, name.ok_or(GroupRefusal::Apart)?, &chosen)?;
    held.history.next += 1;
    laid_out(held, Action::Grouped(folder), |order| order.lay_out(layout));
    Ok(folder)
}

/// Names a folder, as one action; a name of nothing but space changes nothing.
pub fn rename_folder(held: &mut Held, id: FolderId, name: &str) {
    revised(held);
    laid_out(held, Action::FolderRenamed(id), |order| {
        let folder = order.folders.iter_mut().find(|folder| folder.id == id);
        if let (Some(folder), Some(name)) = (folder, name_of(name)) {
            folder.name = name;
        }
    });
}

/// Takes a folder away and leaves its steps where they stand, as one action.
pub fn ungroup(held: &mut Held, id: FolderId) {
    revised(held);
    laid_out(held, Action::Ungrouped(id), |order| {
        let mut layout = order.layout();
        if layout.ungroup(id) {
            order.lay_out(layout);
        }
    });
}

/// Where the step being revised stands, and what it is to ask for now, if a
/// change is one at its place; none where the change is one of its own, which
/// ends the revising.
///
/// | Revising, the change                        | The step                    |
/// |---------------------------------------------|-----------------------------|
/// | at the place the step set, emptied, removed | asks for it                 |
/// | or brought back, whatever its index was     |                             |
/// | when the step was made                      |                             |
/// | that adds the place alone, not shown now,   | sets it empty: shown, and   |
/// | as after removing it                        | what was read set aside     |
/// | that adds the place, shown already          | asks for what it did        |
/// | at another place, or of another kind        | none                        |
/// | nothing is revised                          | none                        |
fn revising_change(held: &Held, input: &Input) -> Option<(usize, Change)> {
    let revising = held.history.revising?;
    let steps = &held.history.order.steps;
    let at = steps.iter().position(|step| step.id == revising.id)?;
    let step = &steps[at];
    let Input::Change { place: own, change } = &step.input else {
        return None;
    };
    let (Did::Set(slot) | Did::Emptied(slot) | Did::Removed(slot) | Did::Restored(slot)) =
        &step.did
    else {
        return None;
    };
    let (place, asked) = match input {
        Input::Change { place, change } => (place, change),
        Input::Add(places) => match places.as_slice() {
            [only] => (only, &Change::Add),
            _ => return None,
        },
        Input::Discard(_) | Input::Profile(_) | Input::TaxLaw(_) => return None,
    };
    if place.term != own.term || !held.numbering.names(&place.within, step.at.first()?) {
        return None;
    }
    let shown =
        || held.added.contains(slot) || held.draft.entries.iter().any(|entry| slot.holds(entry));
    let asked = match asked {
        Change::Add if shown() => change.clone(),
        Change::Add => Change::Set {
            text: String::new(),
            scheme: None,
        },
        other => other.clone(),
    };
    Some((at, asked))
}

/// Makes the step being revised, at `at`, ask for another change at its
/// place: one action, taken back to the step as it was and the marker where
/// it stood before the revising. The change is made of the draft as it stood
/// before the step, not of what the step left, so that the step is the one it
/// would be had it been asked for so at first.
///
/// | The change                                   | The step                   |
/// |----------------------------------------------|----------------------------|
/// | another value                                | sets it, under its name,   |
/// |                                              | in the occurrences it made |
/// | what the draft shows with the step already   | as it was; nothing taken   |
/// | the same, the step failed                    | asks for it, once its      |
/// |                                              | place is there again       |
/// | what the draft held before the step          | asks for that, and changes |
/// |                                              | nothing                    |
/// | any, the step suppressed                     | asks for it, and stays     |
/// |                                              | suppressed                 |
/// | any, the step failed as its occurrence is    | makes that occurrence      |
/// | not made any more                            | itself, as that same one   |
/// | refused                                      | as it was, as the draft    |
///
/// # Errors
///
/// Returns why the change was refused.
fn revise_in_place(held: &mut Held, at: usize, change: Change) -> Result<(), EditError> {
    let shown = held.clone();
    let old = Arc::clone(&held.history.order.steps[at]);
    held.history.order.marker = at;
    replay(held, at);
    let step = match changed_step(held, &old, change) {
        Ok(step) => step,
        Err(error) => {
            *held = shown;
            return Err(error);
        }
    };
    // One that could not be made asks for the change from now on, also where
    // that shows nothing: it is made once its place is there again.
    let asks_anew = shown.history.has_failed(old.id) && step.input != old.input;
    if !asks_anew && Content::of(held).same_as(&Content::of(&shown)) {
        *held = shown;
        return Ok(());
    }
    let mut before = shown.history.order.clone();
    before.marker = shown.history.marker_kept();
    let step = Arc::new(step);
    let history = &mut held.history;
    history.back.push(Taken {
        action: Action::Changed(Arc::clone(&step)),
        before,
    });
    if history.back.len() > ACTIONS_LIMIT {
        history.back.remove(0);
    }
    history.on.clear();
    history.order.steps[at] = step;
    history.order.marker = at + 1;
    replay(held, at);
    Ok(())
}

/// The step `old` asking for another change at its place, made of the draft
/// as it stands before it. The place is named as the step named it, also
/// where that is an occurrence gone, which the step brought back as a new one.
///
/// The occurrences `old` made or that came or went with it stay its own, also
/// where the change makes none: the steps after it that stand in them rest on
/// it still, and find them again once it makes them.
fn changed_step(held: &mut Held, old: &Step, change: Change) -> Result<Step, EditError> {
    let Input::Change { place, .. } = &old.input else {
        return Err(EditError::NothingThere);
    };
    let input = Input::Change {
        place: place.clone(),
        change,
    };
    // One the step stood in that is not made any more it makes itself, by the
    // same identifier: made again by its own step, it is the same one.
    let path = place.path();
    let mut stands_in = old.stands_in.clone();
    stands_in.extend(
        (1..=path.len())
            .map(|depth| path[..depth].to_vec())
            .filter(|around| !old.made.contains(around) && !held.numbering.counts_path(around)),
    );
    let changed = made_as(held, &input, &old.made, &stands_in, false)?;
    let mut step = step_of(held, old.id, input, &changed);
    step.suppressed = old.suppressed;
    step.name.clone_from(&old.name);
    step.folder = old.folder;
    // Told before the step goes into an action, which names what it touched.
    step.touch_own_place(&changed.whole, held);
    step.made.retain(|path| !stands_in.contains(path));
    step.made.extend(old.made.iter().cloned());
    step.occurrences.extend(old.occurrences.iter().cloned());
    step.stands_in = stands_in;
    Ok(step)
}

/// Begins to revise a step: the marker goes just behind it, as a state of
/// the view, so that its field shows what it set and a new value takes its
/// place ([`record`]). No action is taken; one not in the history changes
/// nothing.
pub fn revise(held: &mut Held, id: StepId) {
    revised(held);
    held.history.settle_moving();
    let Some(at) = held
        .history
        .order
        .steps
        .iter()
        .position(|step| step.id == id)
    else {
        return;
    };
    let back_to = held.history.order.marker;
    held.history.revising = Some(Revising { id, back_to });
    let to = at + 1;
    let suppressed = held.history.order.steps[at].suppressed;
    if to != back_to || suppressed {
        held.history.order.marker = to;
        // One suppressed is made for the view: a state kept right behind it
        // was made without it.
        let from = if suppressed { at } else { to };
        replay(held, from.min(back_to));
    } else {
        let step = &held.history.order.steps[at];
        held.numbering.show_revised(step.at.first());
    }
}

/// Ends the revising of a step: the marker goes back to where it stood. A
/// step that stands behind it then is not made; whether it does the
/// interface tells from the history.
pub fn revised(held: &mut Held) {
    let Some(revising) = held.history.revising.take() else {
        return;
    };
    held.numbering.show_revised(None);
    let back_to = revising.back_to.min(held.history.order.steps.len());
    let now = held.history.order.marker;
    let steps = &held.history.order.steps;
    let suppressed = steps
        .iter()
        .position(|step| step.id == revising.id && step.suppressed);
    if back_to != now || suppressed.is_some() {
        held.history.order.marker = back_to;
        replay(held, back_to.min(suppressed.unwrap_or(now)));
    }
}

/// Takes the last action on the history back; returns it, or none where
/// there was none.
pub fn back(held: &mut Held) -> Option<Action> {
    go(held, |history| (&mut history.back, &mut history.on))
}

/// Does the last action taken back again; returns it, or none where there
/// was none.
pub fn on(held: &mut Held) -> Option<Action> {
    go(held, |history| (&mut history.on, &mut history.back))
}

/// Takes the last action of one side, puts the order it kept in place of the
/// one now, and keeps that on the other side: with the marker where it goes
/// back to while a step is revised, not where the view shows it. The step it
/// changed is told at the places as they are counted then. With no action on
/// that side a step being revised is left all the same.
fn go(
    held: &mut Held,
    sides: impl FnOnce(&mut History) -> (&mut Vec<Taken>, &mut Vec<Taken>),
) -> Option<Action> {
    held.history.settle_moving();
    let marker = held.history.marker_kept();
    let mut now = held.history.order.clone();
    let (from, to) = sides(&mut held.history);
    let Some(taken) = from.pop() else {
        revised(held);
        return None;
    };
    let changed = first_change(&now, &taken.before);
    now.marker = marker;
    to.push(Taken {
        action: taken.action.clone(),
        before: now,
    });
    held.history.revising = None;
    held.history.order = taken.before;
    replay(held, changed);
    let mut action = taken.action;
    if let Action::Changed(step) = &mut action {
        let at = step.at.clone();
        let uncounted = held.history.uncounted_with(&held.numbering, at.iter());
        Step::tell(step, &held.numbering, &uncounted);
    }
    Some(action)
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

/// The occurrences of repeatable groups a place stands in, the outer ones
/// first, each with those around it.
fn occurrences_of(slot: &Slot) -> impl Iterator<Item = &[Occurrence]> {
    (1..=slot.within.len()).map(|length| &slot.within[..length])
}
#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::Arc;

    use doc2einvoice_model::{Draft, Entry, Occurrence, Origin, Scheme, bg, bt};
    use doc2einvoice_validation::Profile;

    use super::{Content, Did, Input, STEPS_LIMIT, StepId, record};
    use crate::drafting::edit::{Change, EditError, GroupAt, NamedGroup, NamedPlace, Slot};
    use crate::drafting::folders::{FolderId, GroupRefusal};
    use crate::drafting::legal::TaxLawChoice;
    use crate::drafting::numbering::{self, Named};
    use crate::drafting::saved_history;
    use crate::drafting::session::Held;
    use crate::drafting::view::HistoryView;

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
        record(
            held,
            Input::Change {
                place: NamedPlace::from(slot.clone()),
                change,
            },
        )
    }

    /// Adds places together, as one step.
    fn add(held: &mut Held, places: &[Slot]) -> Result<(), EditError> {
        let places = places.iter().cloned().map(NamedPlace::from).collect();
        record(held, Input::Add(places))
    }

    /// Discards a group whole, as one step.
    fn discard(held: &mut Held, group: GroupAt) -> Result<(), EditError> {
        record(held, Input::Discard(NamedGroup::from(group)))
    }

    /// Takes the last action back; whether there was one.
    fn undo(held: &mut Held) -> bool {
        super::back(held).is_some()
    }

    /// Does the last action taken back again; whether there was one.
    fn redo(held: &mut Held) -> bool {
        super::on(held).is_some()
    }

    /// Whether an action taken back can be done again.
    fn redoable(held: &Held) -> bool {
        held.history.can_go().1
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
        let outcome = add(&mut held, &added);
        made(&mut held, outcome);
        let outcome = change(&mut held, &added[0], set("Second"));
        made(&mut held, outcome);
        let outcome = discard(&mut held, line_at(1));
        made(&mut held, outcome);
        let outcome = record(&mut held, Input::Profile(Profile::XRechnung));
        made(&mut held, outcome);
        let outcome = record(&mut held, Input::TaxLaw(TaxLawChoice::Unchecked));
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
        assert!(redoable(&held));
        assert_eq!(change(&mut held, &number, set("C")), Ok(()));
        assert!(!redoable(&held));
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
        add(held, &places)
    }

    // The table of `dependents`: the steps each takes along.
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
        let along: Vec<(StepId, Vec<StepId>)> = (0..6)
            .map(|id| (id, super::dependents(&held, &[id])))
            .collect();
        assert_eq!(
            along,
            [
                (0, vec![5]),
                (1, vec![]),
                // The second line goes with what was typed in it; the third
                // goes alone: the later lines move up.
                (2, vec![3]),
                (3, vec![]),
                (4, vec![]),
                (5, vec![]),
            ]
        );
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
        assert_eq!(super::dependents(&held, &[0]), [1, 2]);
        assert!(super::dependents(&held, &[1]).is_empty());
        let whole = all(&held);
        // Without the quantity nothing is in the second line: the third is
        // the second now, and each comes back to its place.
        super::suppress(&mut held, &[1], true);
        assert_eq!(lines(&held), [0, 1]);
        let third = slot(bt::ITEM_NAME, &[at(bg::LINE, 1)]);
        assert!(held.added.contains(&third));
        super::suppress(&mut held, &[1], false);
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
        let outcome = discard(&mut held, line_at(0));
        assert_eq!(outcome, Ok(()));
        assert_eq!(lines(&held), [1]);
        assert!(undo(&mut held));
        assert_eq!(all(&held), first);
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
        assert!(!differs(&|held| {
            held.draft.entries[1].stated_at = Some("/Invoice[1]".into());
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
    /// Just fewer steps than lie between two states kept.
    const MANY: usize = super::CHECKPOINT_EVERY - 4;
    /// Every so many runs begin with that many steps.
    const MANY_EACH: u64 = 4;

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

    /// What stands at each place, the place named by the identifiers of its
    /// occurrences: the same draft whatever index an occurrence that is gone
    /// has, as that depends on the occurrences counted before.
    /// A place by its term and path, with its values, what is set aside
    /// there and whether it was added.
    type Standing = (u16, super::Path, Vec<String>, Option<Vec<String>>, bool);

    fn by_identifiers(held: &Held) -> Vec<Standing> {
        let texts = |entries: &[Entry]| {
            entries
                .iter()
                .map(|each| {
                    format!(
                        "{each:?}",
                        each = Entry {
                            within: Vec::new(),
                            ..each.clone()
                        }
                    )
                })
                .collect::<Vec<_>>()
        };
        let content = Content::of(held);
        let mut places: Vec<_> = content
            .places
            .iter()
            .map(|(slot, state)| {
                let entries: Vec<Entry> = state
                    .entries
                    .iter()
                    .map(|(_, entry)| entry.clone())
                    .collect();
                (
                    slot.term,
                    held.numbering.path_of(&slot.within),
                    texts(&entries),
                    state.read.as_deref().map(texts),
                    state.added,
                )
            })
            .collect();
        places.sort();
        places
    }

    /// Whether the draft is what its base becomes with the steps made again
    /// from the first, each at the occurrence it was made in.
    fn is_made_by_its_steps(held: &Held) -> bool {
        let mut again = held.clone();
        super::replay(&mut again, 0);
        by_identifiers(&again) == by_identifiers(held)
            && again.profile == held.profile
            && again.tax_law == held.tax_law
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

    /// The field of a step as the interface shows it: at the occurrences the
    /// step stands in, or, where they are not counted, at those demanded in
    /// their stead.
    fn field_of(held: &Held, id: StepId) -> NamedPlace {
        let step = held.history.steps().iter().find(|step| step.id == id);
        let Some(Input::Change { place, .. }) = step.map(|step| &step.input) else {
            unreachable!("the step changed one place");
        };
        let path = step.and_then(|step| step.at.first());
        let within = path.map(|path| held.numbering.within_of(path));
        let within = within.unwrap_or_default();
        let ids = held.numbering.ids_of(&within);
        NamedPlace {
            term: place.term,
            within: within
                .into_iter()
                .zip(ids)
                .map(|(at, id)| Named {
                    id: Some(id),
                    ..Named::from(at)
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
                record(held, Input::Discard(group))
            }
            2 => {
                let quantity = NamedPlace {
                    term: bt::INVOICED_QUANTITY,
                    within: place.within.iter().take(1).copied().collect(),
                };
                record(held, Input::Add(vec![place, quantity]))
            }
            other => {
                let change = match other {
                    3 => Change::Remove,
                    4 => Change::Restore,
                    5 => Change::Add,
                    6 => set(""),
                    _ => set(&format!("{}", count % 3)),
                };
                record(held, Input::Change { place, change })
            }
        };
    }

    /// Whether each step that fails once one is deleted alone is named as
    /// resting on it.
    fn names_what_rests_on(held: &Held, id: StepId) {
        let mut without = held.clone();
        let along = super::dependents(&without, &[id]);
        super::seek(&mut without, 0, false);
        assert_eq!(
            super::dependents(&without, &[id]),
            along,
            "the marker first"
        );
        // Every step made: what fails without that one was named.
        super::seek(&mut without, held.history.steps().len(), false);
        assert_eq!(super::dependents(&without, &[id]), along, "the marker last");
        let failed = without.history.failed.clone();
        super::delete(&mut without, &[id]);
        let after = without.history.failed.keys();
        for step in after.filter(|step| !failed.contains_key(step)) {
            assert!(along.contains(step), "{step} rests on {id}: {along:?}");
        }
    }

    /// Whether a change refused, of a field of spaces, leaves the draft, the
    /// steps and the revising as they were.
    fn leaves_all_when_refused(held: &mut Held) {
        let state = |held: &Held| {
            let history = &held.history;
            let marker = history.marker();
            (
                by_identifiers(held),
                order(held),
                history.step_revised(),
                marker,
            )
        };
        let before = state(held);
        let name = slot(bt::BUYER_NAME, &[]);
        assert!(change(held, &name, set("  ")).is_err());
        assert_eq!(state(held), before);
    }

    /// Whether a step takes no others along after another value was set in it
    /// than before, once every step is made: also where it was revised while
    /// its line was not there. One that did not fail takes the same along as
    /// before, neither more nor fewer, suppressed or not.
    fn takes_no_more_along(before: &Held, after: &Held, id: StepId, failed: bool) {
        if !failed {
            let along = [before, after].map(|held| super::dependents(held, &[id]));
            assert_eq!(along[0], along[1]);
        }
        let along = |held: &Held| {
            let mut held = held.clone();
            let ids = order(&held);
            super::suppress(&mut held, &ids, false);
            super::seek(&mut held, ids.len(), false);
            let failed = held.history.has_failed(id);
            (!failed).then(|| super::dependents(&held, &[id]))
        };
        if let (Some(before), Some(after)) = (along(before), along(after)) {
            assert!(
                after.iter().all(|step| before.contains(step)),
                "{after:?}, {before:?}"
            );
        }
    }

    /// Revises a step at its place as the interface would: a value set or its
    /// field emptied is shown there, the step stays the one it is and is made,
    /// and taken back, the draft is as before. The revising is left, or goes
    /// on into the next change.
    fn revise_by_chance(
        held: &mut Held,
        draw: &mut impl FnMut(usize) -> usize,
        id: StepId,
        count: usize,
    ) {
        super::revised(held);
        let (first, saved) = (by_identifiers(held), held.clone().with_nothing_unsaved());
        super::revise(held, id);
        let steps = held.history.steps();
        let Some(step) = steps.iter().find(|step| step.id == id) else {
            return;
        };
        if !matches!(
            step.did,
            Did::Set(_) | Did::Emptied(_) | Did::Removed(_) | Did::Restored(_)
        ) {
            return;
        }
        // The interface shows no field in a line that is gone.
        if step.at.iter().any(|at| held.numbering.is_gone(at)) {
            return;
        }
        let actions = held.history.back.len();
        let ids = order(held);
        let own = match &step.input {
            Input::Change { change, .. } => change.clone(),
            _ => Change::Remove,
        };
        leaves_all_when_refused(held);
        let alone = saved.clone();
        let asked = match draw(7) {
            // What it asks for already, as typed again where it failed.
            6 if own != Change::Add => own.clone(),
            0 => Change::Remove,
            1 => Change::Restore,
            2 => set(""),
            _ => set(&format!("{}", 3 + count % 3)),
        };
        let place = field_of(held, id);
        // The field is the one the bar leads to by the step's identifiers.
        assert_eq!(place.path(), step_at(held, id));
        let input = Input::Change {
            place,
            change: asked.clone(),
        };
        let failed = held.history.has_failed(id);
        // The step takes any change, also one that failed.
        assert_eq!(record(held, input), Ok(()), "failed before: {failed}");
        if held.history.back.len() > actions {
            assert_eq!(order(held), ids, "no step comes with a revising");
            assert!(!held.history.has_failed(id));
            if let Change::Set { text, .. } = &asked {
                let steps = held.history.steps();
                let Some(Did::Set(slot) | Did::Emptied(slot)) = steps
                    .iter()
                    .find(|step| step.id == id)
                    .map(|step| &step.did)
                else {
                    unreachable!("the step sets what it was revised to");
                };
                let shown = texts(held, slot.term, &slot.within);
                let wanted: Vec<String> = Some(text.clone())
                    .into_iter()
                    .filter(|text| !text.is_empty())
                    .collect();
                assert_eq!(shown, wanted);
            }
            let mut undone = held.clone();
            assert!(undo(&mut undone));
            assert_eq!(by_identifiers(&undone), first);
            assert_eq!(undone.history.marker(), saved.history.marker());
            let mut left = held.clone();
            super::revised(&mut left);
            let mut again = undone.clone();
            assert!(redo(&mut again));
            assert_eq!(by_identifiers(&again), by_identifiers(&left));
            assert_eq!(again.history.marker(), left.history.marker());
            assert_eq!(left.history.marker(), saved.history.marker());
            if matches!((&own, &asked), (Change::Set { .. }, Change::Set { .. })) {
                takes_no_more_along(&alone, &left, id, failed);
            }
            undone.saved_content = saved.saved_content;
            undone.saved_steps = saved.saved_steps;
            assert!(!undone.unsaved());
        }
        if draw(2) == 0 {
            super::revised(held);
        }
    }

    /// The path of the place of a step.
    fn step_at(held: &Held, id: StepId) -> super::Path {
        let step = held.history.steps().iter().find(|step| step.id == id);
        step.and_then(|step| step.at.first().cloned())
            .unwrap_or_default()
    }

    /// Whether a change taken back or done again tells its own place among
    /// those it changed, so that what is typed there is dropped.
    fn tells_what_moved(moved: Option<super::Action>) -> bool {
        let Some(super::Action::Changed(step)) = moved else {
            return true;
        };
        let Input::Change { place, .. } = &step.input else {
            return true;
        };
        step.places()
            .any(|(term, path)| term == place.term && step.at.first() == Some(path))
    }

    /// Whether the bar tells the steps apart: each names its occurrences by
    /// their own identifiers, and two are told at one index only where they
    /// stand in the same occurrence.
    fn tells_steps_apart(held: &Held) -> bool {
        let mut told: Vec<(Vec<Occurrence>, super::Path)> = Vec::new();
        for step in held.history.steps() {
            for (within, path) in super::withins(&step.did).into_iter().zip(&step.at) {
                for length in 1..=path.len() {
                    told.push((within[..length].to_vec(), path[..length].to_vec()));
                }
            }
        }
        let view = HistoryView::of(&held.history, &held.numbering);
        let named = held
            .history
            .steps()
            .iter()
            .zip(&view.steps)
            .all(|(step, view)| {
                view.place.as_ref().is_none_or(|place| {
                    let path = NamedPlace::from(place.clone()).path();
                    step.at.first() == Some(&path)
                })
            });
        named
            && told.iter().all(|(within, path)| {
                told.iter()
                    .all(|(other, other_path)| (within == other) == (path == other_path))
            })
    }

    /// Whether every step tells the place it left its value at, and none lost
    /// it untold: where no step made after it rests on it, the draft holds
    /// there what a step set or brought back, or the step is marked as failed.
    fn tells_its_places(held: &Held) -> bool {
        let history = &held.history;
        let makers = history.makers(history.marker());
        let made: Vec<_> = history.steps()[..history.marker()]
            .iter()
            .filter(|step| !step.suppressed || history.step_revised() == Some(step.id))
            .filter(|step| !history.has_failed(step.id))
            .collect();
        made.iter().enumerate().all(|(at, step)| {
            let (Did::Set(slot) | Did::Restored(slot)) = &step.did else {
                return true;
            };
            let later = made[at + 1..].iter().any(|other| {
                step.changes_same_as(other, &makers) || step.rests_with(other, &makers)
            });
            let shown = texts(held, slot.term, &slot.within);
            later || shown.first().map(String::as_str) == step.value_at_its_place()
        })
    }

    /// Names a step, and puts steps into a folder or out of it, by chance: a run
    /// of steps into a new one, or any steps, which may be refused; a folder
    /// taken away, or a step moved into one.
    fn lay_out_by_chance(held: &mut Held, draw: &mut impl FnMut(usize) -> usize) {
        let steps = order(held);
        let any = |draw: &mut dyn FnMut(usize) -> usize| steps.get(draw(steps.len())).copied();
        let folders: Vec<FolderId> = held.history.folders().iter().map(|each| each.id).collect();
        match (draw(4), folders.get(draw(folders.len().max(1))).copied()) {
            (0, _) => {
                if let Some(id) = any(draw) {
                    super::rename(held, id, if draw(2) == 0 { "Named" } else { " " });
                }
            }
            (1, Some(id)) => super::ungroup(held, id),
            (2, Some(id)) => {
                if let Some(step) = any(draw) {
                    let (slot, before) = (draw(steps.len() + 1), draw(2) == 0);
                    super::reorder(held, step, slot, before, Some(id));
                }
            }
            _ => {
                let (first, count) = (draw(steps.len() + 1), draw(4));
                let chosen: Vec<StepId> = steps.iter().skip(first).take(count).copied().collect();
                let mut before = held.clone();
                if super::group(held, &chosen, "Folder").is_err() {
                    super::revised(&mut before);
                    assert_eq!(order(held), order(&before));
                    assert_eq!(held.history.folders(), before.history.folders());
                }
            }
        }
    }

    /// One action drawn by chance: a change, or one on the history.
    fn act_by_chance(held: &mut Held, draw: &mut impl FnMut(usize) -> usize, count: usize) {
        let steps: Vec<StepId> = held.history.steps().iter().map(|step| step.id).collect();
        let any = |draw: &mut dyn FnMut(usize) -> usize| steps.get(draw(steps.len())).copied();
        match draw(20) {
            18 | 19 => lay_out_by_chance(held, draw),
            17 => {
                // Not often, as nothing is left to act on after it.
                if draw(3) == 0 {
                    super::revised(held);
                    let before = by_identifiers(held);
                    super::clear(held);
                    assert_eq!(by_identifiers(held), before, "cleared");
                    assert!(held.history.steps().is_empty());
                }
            }
            16 => {
                if let Some(id) = any(draw) {
                    let before = held.history.steps().to_vec();
                    super::apply(held, id);
                    // The step alone is made again.
                    for (was, is) in before.iter().zip(held.history.steps()) {
                        assert!(is.id == id || was.suppressed == is.suppressed);
                    }
                    let history = &held.history;
                    let at = history.steps().iter().position(|step| step.id == id);
                    assert!(at.is_some_and(|at| at < history.marker()));
                    assert!(at.is_some_and(|at| !history.steps()[at].suppressed));
                }
            }
            12..=14 => {
                if let Some(id) = any(draw) {
                    revise_by_chance(held, draw, id, count);
                }
            }
            4 => {
                let slot = draw(steps.len() + 1);
                super::seek(held, slot, false);
            }
            5 => {
                if let Some(id) = any(draw) {
                    let (slot, before) = (draw(steps.len() + 1), draw(2) == 0);
                    super::reorder(held, id, slot, before, None);
                }
            }
            6 => {
                if let Some(id) = any(draw) {
                    super::suppress(held, &[id], draw(2) == 0);
                }
            }
            7 => {
                if let Some(id) = any(draw) {
                    let mut ids = vec![id];
                    ids.extend(super::dependents(held, &ids));
                    super::delete(held, &ids);
                }
            }
            8 => {
                let moved = super::back(held);
                assert!(tells_what_moved(moved));
            }
            9 => {
                let moved = super::on(held);
                assert!(tells_what_moved(moved));
            }
            15 => {
                // Alone: what rests on it is left, and fails.
                if let Some(id) = any(draw) {
                    super::delete(held, &[id]);
                }
            }
            0 => {
                if let Some(id) = any(draw) {
                    let mut ids = vec![id];
                    ids.extend(super::dependents(held, &ids));
                    super::suppress(held, &ids, true);
                }
            }
            1 => {
                if let Some(id) = any(draw) {
                    super::suppress(held, &[id], false);
                }
            }
            _ => change_by_chance(held, draw, count),
        }
    }

    /// Lines and allowances within them, added, changed, deleted at any
    /// place and brought back, with single steps undone and done again, the
    /// marker moved, steps moved, revised, suppressed and deleted, the history
    /// cleared, and actions taken back and done again in between, all by chance
    /// and of drafts that begin otherwise ([`starts`]): the draft always
    /// holds what its base becomes with the steps made again, each at the
    /// occurrence it was made in, and each step tells its place; no count has
    /// a gap; and all undone, it is as it was read, done again as it was last.
    #[test]
    fn any_occurrence_deleted_and_any_step_undone_leave_what_the_others_made() {
        let mut deleted = 0;
        for seed in 0..RUNS {
            let mut draw = drawn(seed);
            let starts = starts();
            let which = usize::try_from(seed / MANY_EACH).unwrap_or(0) % starts.len();
            let mut held = starts[which].clone();
            let first = held.clone();
            // Some runs go on where states of the draft are kept already.
            for count in 0..if seed % MANY_EACH == 0 { MANY } else { 0 } {
                let number = slot(bt::INVOICE_NUMBER, &[]);
                assert_eq!(
                    change(&mut held, &number, set(&format!("R{count}"))),
                    Ok(())
                );
            }
            for count in 0..CHANGES {
                act_by_chance(&mut held, &mut draw, count);
                let at = format!("run {seed}, change {count}");
                assert!(without_a_gap(&held), "gap, {at}");
                assert!(is_made_by_its_steps(&held), "{at}");
                assert!(tells_its_places(&held), "places, {at}");
                assert!(held.history.order.layout().is_sound(), "folders, {at}");
                assert!(tells_steps_apart(&held), "told apart, {at}");
                let steps = order(&held);
                if let Some(id) = steps.get(draw(steps.len())).copied() {
                    names_what_rests_on(&held, id);
                }
                let kept = held.read.iter();
                let mut kept =
                    kept.flat_map(|(slot, read)| read.iter().map(move |each| (slot, each)));
                assert!(kept.all(|(slot, each)| slot.within == each.within), "{at}");
            }
            let steps = held.history.steps().iter();
            deleted += steps
                .filter(|step| matches!(step.did, Did::Discarded(_)))
                .count();
            super::revised(&mut held);
            let last = by_identifiers(&held);
            let steps = std::iter::from_fn(|| undo(&mut held).then_some(())).count();
            assert!(
                Content::of(&first).same_as(&Content::of(&held)),
                "run {seed}"
            );
            assert!(!held.unsaved(), "run {seed}");
            for _ in 0..steps {
                assert!(redo(&mut held));
            }
            assert_eq!(by_identifiers(&held), last, "run {seed}");
        }
        assert!(deleted > 0, "no run left a group deleted");
    }

    /// The drafts the runs begin with: three lines, one line, none, and nothing
    /// read at all.
    fn starts() -> [Held; 4] {
        let of = |entries| {
            Held::read_from(
                "invoice.pdf".to_owned(),
                Arc::default(),
                Vec::new(),
                Draft { entries },
            )
        };
        [
            lines_read(),
            held(),
            of(vec![read(bt::INVOICE_NUMBER, &[], "RE-1")]),
            of(Vec::new()),
        ]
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

    /// Lines added and typed in, any of them suppressed with what rests on
    /// it: the others close up.
    #[test]
    fn no_step_suppressed_leaves_a_gap_between_the_lines() {
        const LINES: usize = 4;
        for chosen in 0..2 * LINES {
            let mut held = held();
            for index in 1..=LINES {
                assert_eq!(add_line(&mut held, index), Ok(()));
                let name = slot(bt::ITEM_NAME, &[at(bg::LINE, index)]);
                assert_eq!(change(&mut held, &name, set("Item")), Ok(()));
            }
            let steps = held.history.steps();
            let id = steps[steps.len() - 1 - chosen].id;
            let mut ids = vec![id];
            ids.extend(super::dependents(&held, &ids));
            super::suppress(&mut held, &ids, true);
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
                    4 => discard(&mut held, line_at(1)),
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
            let last = by_identifiers(&held);
            let steps = std::iter::from_fn(|| undo(&mut held).then_some(())).count();
            assert_eq!(all(&held), first, "run {seed}");
            assert!(!held.unsaved(), "run {seed}");
            for _ in 0..steps {
                assert!(redo(&mut held));
            }
            assert_eq!(by_identifiers(&held), last, "run {seed}");
        }
    }

    /// The texts that stand for a term, in their order.
    fn texts(held: &Held, term: u16, within: &[Occurrence]) -> Vec<String> {
        held.draft
            .entries
            .iter()
            .filter(|entry| entry.term == term && entry.within == within)
            .map(|entry| entry.text.clone())
            .collect()
    }

    /// The identifiers of the steps in their order.
    fn order(held: &Held) -> Vec<StepId> {
        held.history.steps().iter().map(|step| step.id).collect()
    }

    // The table of seek, row by row.
    #[test]
    fn the_marker_rolls_the_draft_back_and_on() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let mut held = held();
        assert_eq!(change(&mut held, &number, set("A")), Ok(()));
        assert_eq!(change(&mut held, &number, set("B")), Ok(()));
        super::seek(&mut held, 0, false);
        assert_eq!(texts(&held, bt::INVOICE_NUMBER, &[]), ["RE-1"]);
        // The values are those read, but the steps undone stand behind the
        // marker and would go into the draft file with what they set.
        assert!(held.unsaved());
        super::seek(&mut held, 1, false);
        assert_eq!(texts(&held, bt::INVOICE_NUMBER, &[]), ["A"]);
        super::seek(&mut held, 9, false);
        assert_eq!(held.history.marker(), 2);
        assert_eq!(texts(&held, bt::INVOICE_NUMBER, &[]), ["B"]);
        // Where it is already, nothing is taken.
        let taken = held.history.back.len();
        super::seek(&mut held, 2, false);
        assert_eq!(held.history.back.len(), taken);
    }

    #[test]
    fn a_new_change_goes_in_at_the_marker_and_those_behind_it_stay_behind() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let buyer = slot(bt::BUYER_NAME, &[]);
        let mut held = held();
        assert_eq!(change(&mut held, &number, set("A")), Ok(()));
        assert_eq!(change(&mut held, &number, set("B")), Ok(()));
        super::seek(&mut held, 1, false);
        assert_eq!(change(&mut held, &buyer, set("Buyer")), Ok(()));
        assert_eq!(order(&held), [0, 2, 1]);
        assert_eq!(held.history.marker(), 2);
        assert_eq!(texts(&held, bt::INVOICE_NUMBER, &[]), ["A"]);
        assert_eq!(texts(&held, bt::BUYER_NAME, &[]), ["Buyer"]);
        super::seek(&mut held, 3, false);
        assert_eq!(texts(&held, bt::INVOICE_NUMBER, &[]), ["B"]);
    }

    // The table of reorder, row by row.
    #[test]
    fn the_order_of_two_changes_of_one_field_decides_which_value_holds() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let mut held = held();
        assert_eq!(change(&mut held, &number, set("A")), Ok(()));
        assert_eq!(change(&mut held, &number, set("B")), Ok(()));
        super::reorder(&mut held, 1, 0, true, None);
        assert_eq!(order(&held), [1, 0]);
        assert_eq!(texts(&held, bt::INVOICE_NUMBER, &[]), ["A"]);
        // Dropped behind the marker, it is not made.
        super::reorder(&mut held, 0, 2, false, None);
        assert_eq!(order(&held), [1, 0]);
        assert_eq!(held.history.marker(), 1);
        assert_eq!(texts(&held, bt::INVOICE_NUMBER, &[]), ["B"]);
        // At its own place, or one not in the history: nothing is taken.
        let taken = held.history.back.len();
        super::reorder(&mut held, 1, 0, true, None);
        super::reorder(&mut held, 99, 0, true, None);
        assert_eq!(held.history.back.len(), taken);
    }

    /// A change moved before the line it was made in: its place does not
    /// exist there, so it is marked and not made, and comes back once it
    /// stands after the line again.
    #[test]
    fn a_change_whose_place_does_not_exist_where_it_stands_is_marked_and_nothing_is_lost() {
        let second = [at(bg::LINE, 1)];
        let name = slot(bt::ITEM_NAME, &second);
        let mut held = held();
        assert_eq!(add_line(&mut held, 1), Ok(()));
        assert_eq!(change(&mut held, &name, set("Second")), Ok(()));
        super::reorder(&mut held, 1, 0, true, None);
        assert!(held.history.has_failed(1));
        assert!(texts(&held, bt::ITEM_NAME, &second).is_empty());
        super::reorder(&mut held, 1, 2, true, None);
        assert!(!held.history.has_failed(1));
        assert_eq!(texts(&held, bt::ITEM_NAME, &second), ["Second"]);
    }

    /// Two lines added, then the steps that added them swapped: each change
    /// made in a line still finds its line, which keeps its place.
    #[test]
    fn a_line_stays_the_same_whatever_order_the_lines_are_added_in() {
        let name = |index| slot(bt::ITEM_NAME, &[at(bg::LINE, index)]);
        let mut held = held();
        assert_eq!(add_line(&mut held, 1), Ok(()));
        assert_eq!(add_line(&mut held, 2), Ok(()));
        assert_eq!(change(&mut held, &name(1), set("One")), Ok(()));
        assert_eq!(change(&mut held, &name(2), set("Two")), Ok(()));
        super::reorder(&mut held, 1, 0, true, None);
        assert_eq!(order(&held), [1, 0, 2, 3]);
        assert!(!held.history.has_failed(2) && !held.history.has_failed(3));
        assert_eq!(texts(&held, bt::ITEM_NAME, &[at(bg::LINE, 1)]), ["One"]);
        assert_eq!(texts(&held, bt::ITEM_NAME, &[at(bg::LINE, 2)]), ["Two"]);
    }

    // The table of suppress, row by row.
    #[test]
    fn a_step_suppressed_is_not_made_until_that_is_taken_back() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let buyer = slot(bt::BUYER_NAME, &[]);
        let mut held = held();
        assert_eq!(change(&mut held, &number, set("A")), Ok(()));
        assert_eq!(change(&mut held, &buyer, set("Buyer")), Ok(()));
        super::suppress(&mut held, &[0], true);
        assert_eq!(texts(&held, bt::INVOICE_NUMBER, &[]), ["RE-1"]);
        assert_eq!(texts(&held, bt::BUYER_NAME, &[]), ["Buyer"]);
        // Again, or of no step: nothing is taken.
        let taken = held.history.back.len();
        super::suppress(&mut held, &[0, 99], true);
        assert_eq!(held.history.back.len(), taken);
        super::suppress(&mut held, &[0], false);
        assert_eq!(texts(&held, bt::INVOICE_NUMBER, &[]), ["A"]);
    }

    // The tables of dependents and delete, row by row.
    #[test]
    fn a_step_deleted_takes_along_only_what_is_named_with_it() {
        let second = [at(bg::LINE, 1)];
        let mut held = held();
        let first = all(&held);
        assert_eq!(add_line(&mut held, 1), Ok(()));
        assert_eq!(
            change(&mut held, &slot(bt::ITEM_NAME, &second), set("Second")),
            Ok(())
        );
        assert_eq!(
            change(&mut held, &slot(bt::INVOICE_NUMBER, &[]), set("A")),
            Ok(())
        );
        assert_eq!(super::dependents(&held, &[0]), [1]);
        assert!(super::dependents(&held, &[2]).is_empty());
        let mut ids = vec![0];
        ids.extend(super::dependents(&held, &ids));
        super::delete(&mut held, &ids);
        assert_eq!(order(&held), [2]);
        assert_eq!(held.history.marker(), 1);
        assert_eq!(texts(&held, bt::INVOICE_NUMBER, &[]), ["A"]);
        super::delete(&mut held, &[2]);
        assert_eq!(all(&held), first);
        // None of the history: nothing is taken.
        let taken = held.history.back.len();
        super::delete(&mut held, &[99]);
        assert_eq!(held.history.back.len(), taken);
    }

    // The tables of back and on, row by row.
    #[test]
    fn every_action_on_the_history_is_taken_back_and_done_again() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let buyer = slot(bt::BUYER_NAME, &[]);
        let mut held = held();
        let mut states = vec![all(&held)];
        assert_eq!(change(&mut held, &number, set("A")), Ok(()));
        states.push(all(&held));
        assert_eq!(change(&mut held, &buyer, set("Buyer")), Ok(()));
        states.push(all(&held));
        super::seek(&mut held, 1, false);
        states.push(all(&held));
        super::reorder(&mut held, 1, 0, true, None);
        states.push(all(&held));
        super::suppress(&mut held, &[0], true);
        states.push(all(&held));
        super::delete(&mut held, &[1]);
        states.push(all(&held));
        for state in states.iter().rev().skip(1) {
            assert!(super::back(&mut held).is_some());
            assert_eq!(&all(&held), state);
        }
        assert!(super::back(&mut held).is_none());
        for state in states.iter().skip(1) {
            assert!(super::on(&mut held).is_some());
            assert_eq!(&all(&held), state);
        }
        assert!(super::on(&mut held).is_none());
    }

    /// How long a change takes where every step has to be made again: the
    /// first of the most steps kept moved, the marker in the middle. Run on
    /// demand with `--ignored` in a release build; the time is printed.
    #[test]
    #[ignore = "a measure, not a check: run on demand in a release build"]
    fn making_the_most_steps_again_is_quick() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let mut held = lines_read();
        for count in 0..STEPS_LIMIT {
            let place = if count % 2 == 0 {
                number.clone()
            } else {
                slot(bt::ITEM_NAME, &[at(bg::LINE, count % 3)])
            };
            assert_eq!(change(&mut held, &place, set(&count.to_string())), Ok(()));
        }
        super::seek(&mut held, STEPS_LIMIT / 2, false);
        let start = std::time::Instant::now();
        super::reorder(&mut held, 0, STEPS_LIMIT / 4, true, None);
        let took = start.elapsed();
        eprintln!("made again: {took:?} for {} steps", STEPS_LIMIT / 2);
    }

    /// How long asking what goes along takes with the most steps kept, half of
    /// them suppressed: asked before every deletion. Run on demand as the one
    /// above.
    #[test]
    #[ignore = "a measure, not a check: run on demand in a release build"]
    fn asking_what_goes_along_is_quick() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let mut held = lines_read();
        for count in 0..STEPS_LIMIT {
            let place = if count % 2 == 0 {
                number.clone()
            } else {
                slot(bt::ITEM_NAME, &[at(bg::LINE, count % 3)])
            };
            assert_eq!(change(&mut held, &place, set(&count.to_string())), Ok(()));
        }
        let half: Vec<StepId> = order(&held).into_iter().step_by(2).collect();
        super::suppress(&mut held, &half, true);
        let start = std::time::Instant::now();
        let along = super::dependents(&held, &half[..1]);
        eprintln!("asked: {:?}, {} go along", start.elapsed(), along.len());
    }

    /// Four changes, each of another field, the marker after the second.
    fn four_changes() -> Held {
        let mut held = held();
        for (term, text) in [
            (bt::INVOICE_NUMBER, "A"),
            (bt::BUYER_NAME, "B"),
            (bt::BUYER_REFERENCE, "C"),
            (bt::PROJECT_REFERENCE, "D"),
        ] {
            assert_eq!(change(&mut held, &slot(term, &[]), set(text)), Ok(()));
        }
        super::seek(&mut held, 2, false);
        held
    }

    /// A step moved past the marker leaves the others on their side: one
    /// dropped before the marker is made, the one that stood before it stays
    /// made; one taken from before the marker to the end is not made, and
    /// nothing behind the marker becomes made.
    #[test]
    fn a_step_moved_leaves_the_others_on_their_side_of_the_marker() {
        let mut held = four_changes();
        super::reorder(&mut held, 3, 0, false, None);
        assert_eq!(order(&held), [3, 0, 1, 2]);
        assert_eq!(held.history.marker(), 3);
        assert_eq!(texts(&held, bt::BUYER_NAME, &[]), ["B"]);
        assert!(texts(&held, bt::BUYER_REFERENCE, &[]).is_empty());

        let mut held = four_changes();
        super::reorder(&mut held, 0, 4, true, None);
        assert_eq!(order(&held), [1, 2, 3, 0]);
        assert_eq!(held.history.marker(), 1);
        assert_eq!(texts(&held, bt::INVOICE_NUMBER, &[]), ["RE-1"]);
        assert!(texts(&held, bt::BUYER_REFERENCE, &[]).is_empty());
    }

    /// Over the limit, the oldest step goes into the base, and what can be
    /// taken back stays: the last change taken back meets the draft before
    /// it.
    #[test]
    fn over_the_limit_what_can_be_taken_back_stays() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let mut held = held();
        for count in 0..=STEPS_LIMIT + 1 {
            assert_eq!(change(&mut held, &number, set(&count.to_string())), Ok(()));
        }
        assert_eq!(held.history.steps().len(), STEPS_LIMIT);
        assert!(held.history.back.len() > 1);
        assert!(super::back(&mut held).is_some());
        assert_eq!(
            texts(&held, bt::INVOICE_NUMBER, &[]),
            [STEPS_LIMIT.to_string()]
        );
        assert!(super::on(&mut held).is_some());
        assert_eq!(
            texts(&held, bt::INVOICE_NUMBER, &[]),
            [(STEPS_LIMIT + 1).to_string()]
        );
    }

    /// Two values of one field swapped: each step tells what it found as the
    /// steps before it left it now, not as they did when it was made.
    #[test]
    fn a_step_moved_tells_what_it_finds_where_it_stands_now() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let mut held = held();
        assert_eq!(change(&mut held, &number, set("A")), Ok(()));
        assert_eq!(change(&mut held, &number, set("B")), Ok(()));
        super::reorder(&mut held, 1, 0, true, None);
        let found = |held: &Held, id: StepId| {
            let steps = held.history.steps();
            let step = steps.iter().find(|step| step.id == id);
            step.and_then(|step| step.value_before().map(str::to_owned))
        };
        assert_eq!(found(&held, 1).as_deref(), Some("RE-1"));
        assert_eq!(found(&held, 0).as_deref(), Some("B"));
    }

    /// Changes over the limit, after each the marker moved a few steps back
    /// and on again: the states kept move a place earlier with every step
    /// folded into the base, and those made again near the marker do not
    /// pile up beside them.
    #[test]
    fn no_more_states_are_kept_than_one_for_each_stretch() {
        const BACK: usize = 5;
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let mut held = held();
        for count in 0..STEPS_LIMIT + 3 * super::CHECKPOINT_EVERY {
            assert_eq!(change(&mut held, &number, set(&count.to_string())), Ok(()));
            if count >= STEPS_LIMIT {
                let marker = held.history.marker();
                super::seek(&mut held, marker - BACK, false);
                super::seek(&mut held, marker, false);
            }
        }
        let kept = held.history.kept.len();
        assert!(
            kept <= STEPS_LIMIT / super::CHECKPOINT_EVERY + 1,
            "{kept} kept"
        );
    }

    // The table of seek, the part of moving, row by row.
    #[test]
    fn a_drag_of_the_marker_is_taken_back_as_one_action() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let mut held = held();
        for text in ["A", "B", "C", "D"] {
            assert_eq!(change(&mut held, &number, set(text)), Ok(()));
        }
        let taken = held.history.back.len();
        // Dragged over every place to the first, and let go there.
        for slot in (1..4).rev() {
            super::seek(&mut held, slot, true);
        }
        assert_eq!(held.history.back.len(), taken);
        assert!(held.history.can_go().0);
        super::seek(&mut held, 0, false);
        assert_eq!(held.history.back.len(), taken + 1);
        assert_eq!(texts(&held, bt::INVOICE_NUMBER, &[]), ["RE-1"]);
        assert!(undo(&mut held));
        assert_eq!(held.history.marker(), 4);
        assert_eq!(texts(&held, bt::INVOICE_NUMBER, &[]), ["D"]);
        // Let go where it began: nothing is taken.
        super::seek(&mut held, 2, true);
        super::seek(&mut held, 4, false);
        assert_eq!(held.history.back.len(), taken);
    }

    /// A drag not let go yet ends as one action before anything else is
    /// done: a change, or the last action taken back.
    #[test]
    fn a_movement_ends_before_the_next_action() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let buyer = slot(bt::BUYER_NAME, &[]);
        let mut held = held();
        assert_eq!(change(&mut held, &number, set("A")), Ok(()));
        assert_eq!(change(&mut held, &number, set("B")), Ok(()));
        super::seek(&mut held, 1, true);
        assert_eq!(change(&mut held, &buyer, set("Buyer")), Ok(()));
        assert!(undo(&mut held));
        assert!(undo(&mut held));
        assert_eq!(held.history.marker(), 2);
        assert_eq!(texts(&held, bt::INVOICE_NUMBER, &[]), ["B"]);
    }

    /// The country found last is the same after the steps are made again as
    /// it was when they were made one by one: each step made again counts as
    /// a change, and each change notes the country it leaves.
    #[test]
    fn the_country_found_last_is_the_same_after_a_replay() {
        let country = slot(bt::SELLER_COUNTRY_CODE, &[]);
        let mut held = held();
        assert_eq!(change(&mut held, &country, set("DE")), Ok(()));
        assert_eq!(change(&mut held, &country, set("AT")), Ok(()));
        assert_eq!(change(&mut held, &country, Change::Remove), Ok(()));
        assert_eq!(held.law_kept.as_deref(), Some("AT"));
        super::seek(&mut held, 0, false);
        super::seek(&mut held, 3, false);
        assert_eq!(held.law_kept.as_deref(), Some("AT"));
    }

    /// The country found last goes back with the change that named it, as
    /// every other part of the draft does.
    #[test]
    fn the_country_found_last_goes_back_with_its_change() {
        let country = slot(bt::SELLER_COUNTRY_CODE, &[]);
        let mut held = held();
        let before = held.law_kept.clone();
        assert_eq!(change(&mut held, &country, set("AT")), Ok(()));
        assert_eq!(held.law_kept.as_deref(), Some("AT"));
        assert!(undo(&mut held));
        assert_eq!(held.law_kept, before);
        assert!(redo(&mut held));
        assert_eq!(held.law_kept.as_deref(), Some("AT"));
    }

    /// A step revised: a new value at its place takes its place under its
    /// name, as one action that takes it back; the marker goes back after.
    #[test]
    fn a_step_revised_takes_the_new_value_in_its_place() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let buyer = slot(bt::BUYER_NAME, &[]);
        let mut held = held();
        let read = texts(&held, bt::BUYER_NAME, &[]);
        assert_eq!(change(&mut held, &number, set("A")), Ok(()));
        assert_eq!(change(&mut held, &buyer, set("Buyer")), Ok(()));
        let first = held.history.order.steps[0].id;
        super::revise(&mut held, first);
        assert_eq!(held.history.marker(), 1);
        assert_eq!(texts(&held, bt::INVOICE_NUMBER, &[]), ["A"]);
        assert_eq!(texts(&held, bt::BUYER_NAME, &[]), read);
        assert_eq!(change(&mut held, &number, set("C")), Ok(()));
        super::revised(&mut held);
        assert_eq!(held.history.steps().len(), 2);
        assert_eq!(held.history.steps()[0].id, first);
        assert_eq!(held.history.marker(), 2);
        assert_eq!(texts(&held, bt::INVOICE_NUMBER, &[]), ["C"]);
        assert_eq!(texts(&held, bt::BUYER_NAME, &[]), ["Buyer"]);
        assert!(undo(&mut held));
        assert_eq!(held.history.marker(), 2);
        assert_eq!(texts(&held, bt::INVOICE_NUMBER, &[]), ["A"]);
    }

    /// A step behind the marker revised stays behind it, not made.
    #[test]
    fn a_step_behind_the_marker_revised_stays_behind_it() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let buyer = slot(bt::BUYER_NAME, &[]);
        let mut held = held();
        let read = texts(&held, bt::BUYER_NAME, &[]);
        assert_eq!(change(&mut held, &number, set("A")), Ok(()));
        assert_eq!(change(&mut held, &buyer, set("Buyer")), Ok(()));
        super::seek(&mut held, 1, false);
        let second = held.history.order.steps[1].id;
        super::revise(&mut held, second);
        assert_eq!(texts(&held, bt::BUYER_NAME, &[]), ["Buyer"]);
        assert_eq!(change(&mut held, &buyer, set("Other")), Ok(()));
        super::revised(&mut held);
        assert_eq!(held.history.marker(), 1);
        assert_eq!(texts(&held, bt::BUYER_NAME, &[]), read);
        super::seek(&mut held, 2, false);
        assert_eq!(texts(&held, bt::BUYER_NAME, &[]), ["Other"]);
    }

    /// A change of another place while the first of three steps is revised
    /// ends the revising first: the change follows every step, all of them
    /// made.
    #[test]
    fn a_change_elsewhere_while_revising_follows_every_step() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let buyer = slot(bt::BUYER_NAME, &[]);
        let note = slot(bt::BUYER_REFERENCE, &[]);
        let mut held = held();
        assert_eq!(change(&mut held, &number, set("A")), Ok(()));
        assert_eq!(change(&mut held, &buyer, set("Buyer")), Ok(()));
        assert_eq!(change(&mut held, &number, set("B")), Ok(()));
        let first = held.history.order.steps[0].id;
        super::revise(&mut held, first);
        assert_eq!(held.history.marker(), 1);
        assert_eq!(change(&mut held, &note, set("Ref")), Ok(()));
        assert_eq!(held.history.steps().len(), 4);
        assert_eq!(held.history.marker(), 4);
        assert_eq!(texts(&held, bt::INVOICE_NUMBER, &[]), ["B"]);
        assert_eq!(texts(&held, bt::BUYER_NAME, &[]), ["Buyer"]);
        assert_eq!(texts(&held, bt::BUYER_REFERENCE, &[]), ["Ref"]);
        super::revised(&mut held);
        assert_eq!(held.history.marker(), 4);
        assert!(undo(&mut held));
        assert_eq!(held.history.marker(), 3);
        assert_eq!(texts(&held, bt::INVOICE_NUMBER, &[]), ["B"]);
    }

    /// A step taken back alone takes those along that change the same field;
    /// made again alone, it brings none back it can be made without.
    #[test]
    fn a_step_taken_back_alone_takes_others_along_and_brings_back_none_unasked() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let buyer = slot(bt::BUYER_NAME, &[]);
        let mut held = held();
        assert_eq!(change(&mut held, &number, set("A")), Ok(()));
        assert_eq!(change(&mut held, &buyer, set("Buyer")), Ok(()));
        assert_eq!(change(&mut held, &number, set("B")), Ok(()));
        let ids: Vec<StepId> = held.history.steps().iter().map(|step| step.id).collect();
        super::take_alone(&mut held, ids[0], true);
        let suppressed = |held: &Held| -> Vec<bool> {
            held.history
                .steps()
                .iter()
                .map(|step| step.suppressed)
                .collect()
        };
        assert_eq!(suppressed(&held), [true, false, true]);
        super::take_alone(&mut held, ids[2], false);
        assert_eq!(suppressed(&held), [true, false, false]);
        assert_eq!(texts(&held, bt::INVOICE_NUMBER, &[]), ["B"]);
    }

    /// Suppressing while a step is revised leaves the revising first: the
    /// marker is back where it stood, the steps after the revised one made.
    #[test]
    fn an_action_on_the_history_while_revising_puts_the_marker_back() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let buyer = slot(bt::BUYER_NAME, &[]);
        let mut held = held();
        assert_eq!(change(&mut held, &number, set("A")), Ok(()));
        assert_eq!(change(&mut held, &buyer, set("Buyer")), Ok(()));
        assert_eq!(change(&mut held, &number, set("B")), Ok(()));
        let ids: Vec<StepId> = held.history.steps().iter().map(|step| step.id).collect();
        super::revise(&mut held, ids[0]);
        super::suppress(&mut held, &[ids[1]], true);
        assert_eq!(held.history.marker(), 3);
        assert_eq!(texts(&held, bt::INVOICE_NUMBER, &[]), ["B"]);
        super::revise(&mut held, ids[0]);
        super::delete(&mut held, &[ids[1]]);
        assert_eq!(held.history.marker(), 2);
        super::revise(&mut held, ids[0]);
        super::reorder(&mut held, ids[2], 0, true, None);
        assert_eq!(held.history.marker(), 2);
        assert_eq!(texts(&held, bt::INVOICE_NUMBER, &[]), ["A"]);
    }

    /// The marker moved while a step is revised goes where it is asked to,
    /// and stays there once the revising would have ended.
    #[test]
    fn the_marker_moved_while_revising_stays_where_it_was_moved() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let buyer = slot(bt::BUYER_NAME, &[]);
        let mut held = held();
        assert_eq!(change(&mut held, &number, set("A")), Ok(()));
        assert_eq!(change(&mut held, &buyer, set("Buyer")), Ok(()));
        assert_eq!(change(&mut held, &number, set("B")), Ok(()));
        let first = held.history.order.steps[0].id;
        super::revise(&mut held, first);
        super::seek(&mut held, 2, false);
        super::revised(&mut held);
        assert_eq!(held.history.marker(), 2);
        assert_eq!(texts(&held, bt::INVOICE_NUMBER, &[]), ["A"]);
    }

    /// A change of another place while a step is revised is a step of its
    /// own, and ends the revising.
    #[test]
    fn another_change_while_revising_is_a_step_of_its_own() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let buyer = slot(bt::BUYER_NAME, &[]);
        let mut held = held();
        assert_eq!(change(&mut held, &number, set("A")), Ok(()));
        let first = held.history.order.steps[0].id;
        super::revise(&mut held, first);
        assert_eq!(change(&mut held, &buyer, set("Buyer")), Ok(()));
        assert_eq!(held.history.steps().len(), 2);
        super::revised(&mut held);
        assert_eq!(held.history.marker(), 2);
    }

    /// A movement that ends where it began is no action, though the steps
    /// it passed were made anew on the way, with other values than they
    /// held before: two changes of one field put the other way around
    /// behind the marker still tell what they did in the order before.
    #[test]
    fn a_movement_back_to_its_start_is_no_action() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let mut held = held();
        assert_eq!(change(&mut held, &number, set("A")), Ok(()));
        assert_eq!(change(&mut held, &number, set("B")), Ok(()));
        super::seek(&mut held, 0, false);
        let second = held.history.order.steps[1].id;
        super::reorder(&mut held, second, 0, false, None);
        let stale = held.history.order.clone();
        let actions = held.history.back.len();
        super::seek(&mut held, 2, true);
        super::seek(&mut held, 0, false);
        assert_ne!(held.history.order, stale, "the steps were made anew");
        assert_eq!(held.history.back.len(), actions);
        assert_eq!(held.history.marker(), 0);
    }

    /// The table of `first_change`: a step revised, with a state of the draft
    /// kept behind it.
    #[test]
    fn a_step_revised_and_undone_has_its_old_value_however_many_follow() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let buyer = slot(bt::BUYER_NAME, &[]);
        let mut held = held();
        for step in 0..4 {
            assert_eq!(change(&mut held, &number, set(&format!("N{step}"))), Ok(()));
        }
        assert_eq!(change(&mut held, &buyer, set("A")), Ok(()));
        for step in 0..35 {
            assert_eq!(change(&mut held, &number, set(&format!("M{step}"))), Ok(()));
        }
        let id = held.history.order.steps[4].id;
        super::revise(&mut held, id);
        assert_eq!(change(&mut held, &buyer, set("B")), Ok(()));
        super::revised(&mut held);
        assert_eq!(texts(&held, bt::BUYER_NAME, &[]), ["B"]);
        assert!(undo(&mut held));
        assert_eq!(texts(&held, bt::BUYER_NAME, &[]), ["A"]);
    }

    /// The table of `revise_in_place`: another value, in the occurrence the
    /// step made.
    #[test]
    fn a_step_that_made_a_group_keeps_its_new_value() {
        let account = slot(
            bt::PAYMENT_ACCOUNT_IDENTIFIER,
            &[at(bg::CREDIT_TRANSFER, 0)],
        );
        let mut held = held();
        assert_eq!(change(&mut held, &account, set("DE1")), Ok(()));
        let id = held.history.order.steps[0].id;
        super::revise(&mut held, id);
        assert_eq!(change(&mut held, &account, set("DE2")), Ok(()));
        super::revised(&mut held);
        assert_eq!(
            (
                held.history.steps().len(),
                held.history.has_failed(id),
                texts(
                    &held,
                    bt::PAYMENT_ACCOUNT_IDENTIFIER,
                    &[at(bg::CREDIT_TRANSFER, 0)]
                )
            ),
            (1, false, vec!["DE2".to_owned()])
        );
    }

    /// A line before that of the first step discarded, that undone and done
    /// again: the first step tells its line at the index it has.
    #[test]
    fn a_step_tells_its_line_after_undo_and_redo() {
        let mut held = lines_read();
        let second = slot(bt::ITEM_NAME, &[at(bg::LINE, 1)]);
        assert_eq!(change(&mut held, &second, set("X")), Ok(()));
        assert_eq!(discard(&mut held, line_at(0)), Ok(()));
        let before = held.history.steps()[0].did.clone();
        assert!(undo(&mut held));
        assert!(redo(&mut held));
        assert_eq!(held.history.steps()[0].did, before);
    }

    /// The table of `revising_change`: whatever index the place had when the
    /// step was made, the state kept just behind it.
    #[test]
    fn a_step_just_before_a_state_kept_is_revised_in_place() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let second = slot(bt::ITEM_NAME, &[at(bg::LINE, 1)]);
        let mut held = lines_read();
        for step in 0..31 {
            assert_eq!(change(&mut held, &number, set(&format!("N{step}"))), Ok(()));
        }
        assert_eq!(change(&mut held, &second, set("X")), Ok(()));
        assert_eq!(change(&mut held, &number, set("L1")), Ok(()));
        assert!(undo(&mut held));
        assert!(redo(&mut held));
        assert_eq!(discard(&mut held, line_at(0)), Ok(()));
        let id = held.history.order.steps[31].id;
        super::revise(&mut held, id);
        assert_eq!(texts(&held, bt::ITEM_NAME, &[at(bg::LINE, 1)]), ["X"]);
        assert_eq!(change(&mut held, &second, set("Y")), Ok(()));
        assert_eq!(held.history.steps().len(), 34);
    }

    /// The table of `make_or_leave`: a step that brings back what stands there.
    #[test]
    fn a_step_revised_to_the_value_read_does_not_fail() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let mut held = held();
        assert_eq!(change(&mut held, &number, set("RE-2")), Ok(()));
        let id = held.history.order.steps[0].id;
        super::revise(&mut held, id);
        assert_eq!(change(&mut held, &number, Change::Restore), Ok(()));
        super::revised(&mut held);
        assert_eq!(texts(&held, bt::INVOICE_NUMBER, &[]), ["RE-1"]);
        assert!(!held.history.has_failed(id));
    }

    /// The table of `Held::unsaved`: a step revised, taken up anew and revised
    /// back.
    #[test]
    fn a_step_revised_back_to_what_was_saved_is_not_unsaved() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let mut held = held();
        assert_eq!(change(&mut held, &number, set("RE-2")), Ok(()));
        let mut held = held.with_nothing_unsaved();
        let id = held.history.order.steps[0].id;
        super::revise(&mut held, id);
        assert_eq!(change(&mut held, &number, set("RE-3")), Ok(()));
        super::revised(&mut held);
        super::revise(&mut held, id);
        assert_eq!(change(&mut held, &number, set("RE-2")), Ok(()));
        let within = held.unsaved();
        super::revised(&mut held);
        assert_eq!((within, held.unsaved()), (false, false));
    }

    /// The same, the step counted otherwise than when it was made, as another
    /// was moved before it.
    #[test]
    fn a_step_moved_and_revised_back_is_not_unsaved() {
        let second = slot(bt::ITEM_NAME, &[at(bg::LINE, 1)]);
        let mut held = lines_read();
        assert_eq!(change(&mut held, &second, set("X")), Ok(()));
        assert_eq!(discard(&mut held, line_at(0)), Ok(()));
        let ids: Vec<_> = held
            .history
            .order
            .steps
            .iter()
            .map(|step| step.id)
            .collect();
        super::reorder(&mut held, ids[1], 0, true, None);
        let mut held = held.with_nothing_unsaved();
        assert_eq!(texts(&held, bt::ITEM_NAME, &[at(bg::LINE, 0)]), ["X"]);
        super::revise(&mut held, ids[0]);
        let first = slot(bt::ITEM_NAME, &[at(bg::LINE, 0)]);
        assert_eq!(change(&mut held, &first, set("Y")), Ok(()));
        assert_eq!(change(&mut held, &first, set("X")), Ok(()));
        super::revised(&mut held);
        assert_eq!(texts(&held, bt::ITEM_NAME, &[at(bg::LINE, 0)]), ["X"]);
        assert!(!held.unsaved());
    }

    /// The table of `make_or_leave`: a step revised to remove what it alone had
    /// set, in no occurrence and in one it made itself, asks for nothing and
    /// is no step that failed; a value set again stands there again.
    #[test]
    fn a_step_revised_to_remove_its_own_value_does_not_fail() {
        let account = [at(bg::CREDIT_TRANSFER, 0)];
        for place in [
            slot(bt::BUYER_REFERENCE, &[]),
            slot(bt::PAYMENT_ACCOUNT_IDENTIFIER, &account),
        ] {
            let mut held = held();
            let first = by_identifiers(&held);
            assert_eq!(change(&mut held, &place, set("A")), Ok(()));
            let id = held.history.steps()[0].id;
            super::revise(&mut held, id);
            assert_eq!(change(&mut held, &place, Change::Remove), Ok(()));
            assert_eq!(by_identifiers(&held), first);
            assert!(!held.history.has_failed(id));
            assert_eq!(change(&mut held, &place, set("B")), Ok(()));
            super::revised(&mut held);
            assert_eq!(order(&held), [id]);
            assert_eq!(texts(&held, place.term, &place.within), ["B"]);
        }
    }

    /// The table of `fold_oldest`: the oldest step was revised, and goes into
    /// the base with its new value. The action that revised it was made of
    /// the old one, and cannot be taken back any more.
    #[test]
    fn a_step_revised_and_folded_into_the_base_is_not_taken_back() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let buyer = slot(bt::BUYER_NAME, &[]);
        let mut held = held();
        assert_eq!(change(&mut held, &buyer, set("A")), Ok(()));
        for step in 1..STEPS_LIMIT {
            assert_eq!(change(&mut held, &number, set(&format!("{step}"))), Ok(()));
        }
        let id = held.history.steps()[0].id;
        super::revise(&mut held, id);
        assert_eq!(change(&mut held, &buyer, set("B")), Ok(()));
        super::revised(&mut held);
        assert_eq!(change(&mut held, &number, set("last")), Ok(()));
        assert!(undo(&mut held));
        assert!(!undo(&mut held));
        assert_eq!(texts(&held, bt::BUYER_NAME, &[]), ["B"]);
        assert_eq!(held.history.steps().len(), STEPS_LIMIT - 1);
    }

    /// The table of `make_or_leave`: a step that brought back a value of a
    /// line gone, as a new line, is revised to another value: it stands in
    /// that new line, and the step stays the one it is.
    #[test]
    fn a_step_that_brought_a_line_back_is_revised_in_that_line() {
        let mut held = lines_read();
        assert_eq!(discard(&mut held, line_at(1)), Ok(()));
        let gone = held
            .read
            .keys()
            .find(|slot| slot.term == bt::ITEM_NAME && !held.numbering.stands(&slot.within))
            .cloned();
        let Some(gone) = gone else {
            unreachable!("the name of the line discarded is set aside");
        };
        let place = named(&held, &gone);
        let input = Input::Change {
            place,
            change: Change::Restore,
        };
        assert_eq!(record(&mut held, input), Ok(()));
        let last = slot(bt::ITEM_NAME, &[at(bg::LINE, 2)]);
        assert_eq!(texts(&held, last.term, &last.within), ["Second"]);
        let id = held.history.steps()[1].id;
        super::revise(&mut held, id);
        assert_eq!(change(&mut held, &last, set("Changed")), Ok(()));
        super::revised(&mut held);
        assert_eq!(held.history.steps().len(), 2);
        assert!(!held.history.has_failed(id));
        assert_eq!(texts(&held, last.term, &last.within), ["Changed"]);
        assert!(undo(&mut held));
        assert_eq!(texts(&held, last.term, &last.within), ["Second"]);
    }

    /// The table of `revising_change`: adding the place of the step revised,
    /// which is shown already, leaves its value and the step.
    #[test]
    fn a_place_added_while_its_step_is_revised_keeps_its_value() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let mut held = held();
        assert_eq!(change(&mut held, &number, set("A")), Ok(()));
        let id = held.history.steps()[0].id;
        super::revise(&mut held, id);
        assert_eq!(change(&mut held, &number, Change::Add), Ok(()));
        assert_eq!(order(&held), [id]);
        assert_eq!(texts(&held, number.term, &[]), ["A"]);
    }

    /// The table of `revising_change`: two lines added, the second moved before
    /// the first, and the value of the first removed while its step is revised.
    /// The line at its index is the other one now: a value typed there is a
    /// change of that line.
    #[test]
    fn a_step_whose_line_goes_never_takes_the_line_at_its_index() {
        let mut held = lines_read();
        let name = |index| slot(bt::ITEM_NAME, &[at(bg::LINE, index)]);
        assert_eq!(change(&mut held, &name(3), set("A")), Ok(()));
        assert_eq!(change(&mut held, &name(4), set("B")), Ok(()));
        let ids = order(&held);
        super::reorder(&mut held, ids[1], 0, true, None);
        super::revise(&mut held, ids[0]);
        let step = held.history.steps().iter().find(|step| step.id == ids[0]);
        let Some(Did::Set(place)) = step.map(|step| step.did.clone()) else {
            unreachable!("the step set a value");
        };
        assert_eq!(texts(&held, place.term, &place.within), ["A"]);
        assert_eq!(change(&mut held, &place, Change::Remove), Ok(()));
        let other = held.draft.entries.iter().find(|entry| entry.text == "B");
        let Some(other) = other.map(super::slot_of) else {
            unreachable!("the other line stands");
        };
        assert_eq!(change(&mut held, &other, set("B2")), Ok(()));
        super::revised(&mut held);
        let all: Vec<_> = held
            .draft
            .entries
            .iter()
            .map(|entry| entry.text.clone())
            .collect();
        assert!(!all.contains(&"B".to_owned()), "{all:?}");
    }

    /// The table of `make_or_leave`: removed where nothing stands, the group
    /// one that was gone and made anew by the step.
    #[test]
    fn a_value_set_in_a_group_made_anew_is_removed_while_revised() {
        let account = slot(
            bt::PAYMENT_ACCOUNT_IDENTIFIER,
            &[at(bg::CREDIT_TRANSFER, 0)],
        );
        let mut held = held();
        assert_eq!(change(&mut held, &account, set("DE1")), Ok(()));
        assert_eq!(change(&mut held, &account, Change::Remove), Ok(()));
        assert_eq!(change(&mut held, &account, set("DE2")), Ok(()));
        let id = order(&held)[2];
        super::revise(&mut held, id);
        assert_eq!(change(&mut held, &account, Change::Remove), Ok(()));
    }

    /// The table of `revise_in_place`: the line a step made does not come any
    /// more, and the steps in it still go where it is deleted.
    #[test]
    fn a_step_revised_to_make_no_line_keeps_what_rests_on_it() {
        let mut held = lines_read();
        let line = [at(bg::LINE, 3)];
        assert_eq!(
            change(&mut held, &slot(bt::ITEM_NAME, &line), set("A")),
            Ok(())
        );
        assert_eq!(
            change(&mut held, &slot(bt::INVOICED_QUANTITY, &line), set("5")),
            Ok(())
        );
        let ids = order(&held);
        let before = super::dependents(&held, &[ids[0]]);
        assert_eq!(before, [ids[1]]);
        super::revise(&mut held, ids[0]);
        assert_eq!(
            change(&mut held, &slot(bt::ITEM_NAME, &line), Change::Remove),
            Ok(())
        );
        super::revised(&mut held);
        assert_eq!(super::dependents(&held, &[ids[0]]), before);
    }

    /// A step revised, that taken back and done again before the revising is
    /// left: the marker stands where it stood before, not behind the step.
    #[test]
    fn a_revising_done_again_leaves_the_marker_behind_every_step() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let reference = slot(bt::BUYER_REFERENCE, &[]);
        let mut held = held();
        assert_eq!(change(&mut held, &number, set("A")), Ok(()));
        assert_eq!(change(&mut held, &reference, set("X")), Ok(()));
        let id = order(&held)[0];
        super::revise(&mut held, id);
        assert_eq!(change(&mut held, &number, set("B")), Ok(()));
        assert!(undo(&mut held));
        assert!(redo(&mut held));
        assert_eq!(
            (
                held.history.marker(),
                texts(&held, bt::BUYER_REFERENCE, &[])
            ),
            (2, vec!["X".to_owned()])
        );
    }

    /// The table of `Numbering::ids_of`: a line made while the step that
    /// made another is behind the marker is not that other.
    #[test]
    fn lines_made_by_two_steps_are_two_lines_whichever_was_made_first() {
        let mut held = lines_read();
        let fourth = slot(bt::ITEM_NAME, &[at(bg::LINE, 3)]);
        assert_eq!(change(&mut held, &fourth, set("A")), Ok(()));
        super::seek(&mut held, 0, false);
        assert_eq!(change(&mut held, &fourth, set("B")), Ok(()));
        super::seek(&mut held, 2, false);
        let all: Vec<_> = held
            .draft
            .entries
            .iter()
            .map(|entry| entry.text.clone())
            .collect();
        assert!(
            all.contains(&"A".to_owned()) && all.contains(&"B".to_owned()),
            "{all:?}"
        );
    }

    /// The table of `revise_in_place`: a step suppressed is shown as made
    /// while it is revised, and is suppressed again after it.
    #[test]
    fn a_step_suppressed_stays_so_when_it_is_revised() {
        let reference = slot(bt::BUYER_REFERENCE, &[]);
        let mut held = held();
        assert_eq!(change(&mut held, &reference, set("X")), Ok(()));
        let id = order(&held)[0];
        super::suppress(&mut held, &[id], true);
        super::revise(&mut held, id);
        assert_eq!(texts(&held, reference.term, &[]), ["X"]);
        assert_eq!(change(&mut held, &reference, set("Y")), Ok(()));
        assert_eq!(texts(&held, reference.term, &[]), ["Y"]);
        super::revised(&mut held);
        assert!(held.history.steps()[0].suppressed);
        assert!(texts(&held, reference.term, &[]).is_empty());
        super::suppress(&mut held, &[id], false);
        assert_eq!(texts(&held, reference.term, &[]), ["Y"]);
    }

    /// The table of `revise_in_place`: the step that made the group is
    /// suppressed; made again, both stand in the one group.
    #[test]
    fn a_step_whose_group_is_not_made_any_more_makes_it_once_revised() {
        let within = [at(bg::CREDIT_TRANSFER, 0)];
        let account = slot(bt::PAYMENT_ACCOUNT_IDENTIFIER, &within);
        let name = slot(bt::PAYMENT_ACCOUNT_NAME, &within);
        let mut held = held();
        assert_eq!(change(&mut held, &name, set("N")), Ok(()));
        assert_eq!(change(&mut held, &account, set("DE1")), Ok(()));
        let ids = order(&held);
        super::suppress(&mut held, &[ids[0]], true);
        assert!(
            held.history.has_failed(ids[1]),
            "step 2 fails without step 1"
        );
        super::revise(&mut held, ids[1]);
        let place = named(&held, &account);
        let outcome = record(
            &mut held,
            Input::Change {
                place,
                change: set("DE2"),
            },
        );
        assert_eq!(
            (
                outcome,
                texts(&held, account.term, &within),
                order(&held).len()
            ),
            (Ok(()), vec!["DE2".to_owned()], 2)
        );
        super::suppress(&mut held, &[ids[0]], false);
        assert_eq!(texts(&held, account.term, &within), ["DE2"]);
        assert_eq!(texts(&held, name.term, &within), ["N"]);
    }

    /// The table of `make_or_leave`: a line brought back by its name, that name
    /// revised: what else is set aside for the line is brought back in it still.
    #[test]
    fn a_step_that_brought_a_line_back_keeps_the_rest_of_it_when_revised() {
        let mut held = lines_read();
        assert_eq!(discard(&mut held, line_at(1)), Ok(()));
        let gone = held
            .read
            .keys()
            .find(|slot| slot.term == bt::ITEM_NAME && !held.numbering.stands(&slot.within))
            .cloned();
        let Some(gone) = gone else {
            unreachable!("the name of the line discarded is set aside");
        };
        let place = named(&held, &gone);
        let input = Input::Change {
            place,
            change: Change::Restore,
        };
        assert_eq!(record(&mut held, input), Ok(()));
        let line = [at(bg::LINE, 2)];
        let quantity = slot(bt::INVOICED_QUANTITY, &line);
        let place = named(&held, &quantity);
        let input = Input::Change {
            place,
            change: Change::Restore,
        };
        assert_eq!(record(&mut held, input), Ok(()));
        assert_eq!(texts(&held, quantity.term, &line), ["2"]);
        let ids = order(&held);
        super::revise(&mut held, ids[1]);
        assert_eq!(
            change(&mut held, &slot(bt::ITEM_NAME, &line), set("Changed")),
            Ok(())
        );
        super::revised(&mut held);
        assert_eq!(texts(&held, bt::ITEM_NAME, &line), ["Changed"]);
        assert_eq!(
            (
                texts(&held, quantity.term, &line),
                held.history.has_failed(ids[2])
            ),
            (vec!["2".to_owned()], false)
        );
    }

    /// Nothing is there to be done again while a step is revised.
    /// The revising is left as by any other action, the marker back.
    #[test]
    fn nothing_done_again_while_revising_puts_the_marker_back() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let reference = slot(bt::BUYER_REFERENCE, &[]);
        let mut held = held();
        assert_eq!(change(&mut held, &number, set("A")), Ok(()));
        assert_eq!(change(&mut held, &reference, set("X")), Ok(()));
        let first = order(&held)[0];
        super::revise(&mut held, first);
        assert_eq!(held.history.marker(), 1);
        assert!(!redo(&mut held));
        assert_eq!(held.history.marker(), 2);
        assert_eq!(texts(&held, reference.term, &[]), ["X"]);
    }

    /// The table of `revising_change`: a value removed and its place added
    /// again while its step is revised is the step still, set empty.
    #[test]
    fn a_place_removed_and_added_again_while_revised_is_the_same_step() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let mut held = held();
        assert_eq!(change(&mut held, &number, set("A")), Ok(()));
        let id = order(&held)[0];
        super::revise(&mut held, id);
        for asked in [
            Input::Add(vec![named(&held, &number)]),
            Input::Change {
                place: named(&held, &number),
                change: Change::Add,
            },
        ] {
            assert_eq!(change(&mut held, &number, Change::Remove), Ok(()));
            assert_eq!(record(&mut held, asked), Ok(()));
            assert_eq!(held.history.step_revised(), Some(id));
            assert_eq!(order(&held), [id]);
            assert!(texts(&held, number.term, &[]).is_empty());
            assert!(held.added.contains(&number));
        }
    }

    /// A step revised, that taken back and done again: the step told as
    /// changed names the line it stands in then.
    #[test]
    fn a_revising_taken_back_tells_the_line_of_its_step() {
        let mut held = lines_read();
        let second = slot(bt::ITEM_NAME, &[at(bg::LINE, 1)]);
        assert_eq!(change(&mut held, &second, set("X")), Ok(()));
        assert_eq!(discard(&mut held, line_at(0)), Ok(()));
        let id = order(&held)[0];
        super::revise(&mut held, id);
        assert_eq!(change(&mut held, &second, set("Y")), Ok(()));
        super::revised(&mut held);
        let first = slot(bt::ITEM_NAME, &[at(bg::LINE, 0)]);
        for moved in [super::back(&mut held), super::on(&mut held)] {
            let Some(super::Action::Changed(step)) = moved else {
                unreachable!("the revising is the last action");
            };
            assert_eq!(step.did, Did::Set(first.clone()));
        }
    }

    /// The name set aside for the line discarded, as the interface names it.
    fn name_gone(held: &Held) -> NamedPlace {
        let gone = held
            .read
            .keys()
            .find(|slot| slot.term == bt::ITEM_NAME && !held.numbering.stands(&slot.within));
        let Some(gone) = gone else {
            unreachable!("the name of the line discarded is set aside");
        };
        named(held, gone)
    }

    /// The table of `revising_change`: the line of the step revised is not
    /// made any more, and one that is gone stands at the index it would get.
    /// Bringing that one back is a step of its own.
    #[test]
    fn a_line_gone_brought_back_while_revising_is_no_change_of_the_step() {
        let mut held = lines_read();
        assert_eq!(discard(&mut held, line_at(1)), Ok(()));
        let new = slot(bt::ITEM_NAME, &[at(bg::LINE, 2)]);
        assert_eq!(change(&mut held, &new, set("New")), Ok(()));
        let id = order(&held)[1];
        super::revise(&mut held, id);
        assert_eq!(change(&mut held, &new, Change::Remove), Ok(()));
        let place = name_gone(&held);
        assert_eq!(place.within[0].index, 2);
        let input = Input::Change {
            place,
            change: Change::Restore,
        };
        assert_eq!(record(&mut held, input), Ok(()));
        assert_eq!(held.history.steps().len(), 3);
        assert_eq!(texts(&held, new.term, &new.within), ["Second"]);
    }

    /// The table of `make_or_leave`: a step that brought a value back, the
    /// line it stood in not brought back any more: nothing is there to bring
    /// back, and the step is marked, as its value is missing.
    #[test]
    fn a_value_brought_back_that_goes_missing_is_marked() {
        let mut held = lines_read();
        assert_eq!(discard(&mut held, line_at(1)), Ok(()));
        let input = Input::Change {
            place: name_gone(&held),
            change: Change::Restore,
        };
        assert_eq!(record(&mut held, input), Ok(()));
        let line = [at(bg::LINE, 2)];
        let quantity = slot(bt::INVOICED_QUANTITY, &line);
        assert_eq!(change(&mut held, &quantity, Change::Restore), Ok(()));
        let ids = order(&held);
        // Revised while its line is not there, the step makes it itself.
        super::suppress(&mut held, &[ids[1]], true);
        super::revise(&mut held, ids[2]);
        for asked in [set("7"), Change::Restore] {
            assert_eq!(change(&mut held, &quantity, asked), Ok(()));
        }
        super::revised(&mut held);
        assert!(!held.history.has_failed(ids[2]));
        super::suppress(&mut held, &[ids[1]], false);
        assert_eq!(texts(&held, quantity.term, &line), ["2"]);
        super::suppress(&mut held, &[ids[1]], true);
        assert!(held.history.has_failed(ids[2]));
    }

    /// The table of `make_or_leave`: the value removed stood in an allowance
    /// and a line the step made both, while a line that is gone, with an
    /// allowance of its own, stands at the index the new one would get.
    #[test]
    fn an_allowance_in_a_line_made_by_its_step_is_removed_while_revised() {
        let mut held = lines_read();
        assert_eq!(discard(&mut held, line_at(0)), Ok(()));
        let place = slot(
            bt::INVOICE_LINE_ALLOWANCE_AMOUNT,
            &[at(bg::LINE, 2), at(bg::LINE_ALLOWANCE, 0)],
        );
        let before = by_identifiers(&held);
        assert_eq!(change(&mut held, &place, set("7")), Ok(()));
        let id = order(&held)[1];
        super::revise(&mut held, id);
        assert_eq!(change(&mut held, &place, Change::Remove), Ok(()));
        super::revised(&mut held);
        assert_eq!(by_identifiers(&held), before);
        assert_eq!(held.history.steps().len(), 2);
        assert!(!held.history.has_failed(id));
    }

    /// The table of `make_or_leave`: a step revised to bring back what stood there
    /// brings its line back once that is discarded before it. The new line is
    /// the step's from then on: what is typed in it rests on the step.
    #[test]
    fn a_step_that_brings_its_line_back_only_when_made_again_made_it() {
        let mut held = lines_read();
        let second = slot(bt::ITEM_NAME, &[at(bg::LINE, 1)]);
        assert_eq!(change(&mut held, &second, set("X")), Ok(()));
        let id = order(&held)[0];
        super::revise(&mut held, id);
        assert_eq!(change(&mut held, &second, Change::Restore), Ok(()));
        super::revised(&mut held);
        assert_eq!(discard(&mut held, line_at(1)), Ok(()));
        let discarded = order(&held)[1];
        super::reorder(&mut held, discarded, 0, true, None);
        assert!(!held.history.has_failed(id));
        let line = [at(bg::LINE, 2)];
        assert_eq!(texts(&held, bt::ITEM_NAME, &line), ["Second"]);
        let quantity = slot(bt::INVOICED_QUANTITY, &line);
        assert_eq!(change(&mut held, &quantity, set("9")), Ok(()));
        let typed = order(&held)[2];
        assert_eq!(super::dependents(&held, &[id]), [typed]);
    }

    /// The table of `make_or_leave`: two steps bring one line back, and the
    /// first takes along all that is set aside for it. The second, revised to
    /// what was read, finds nothing: it is made, and its value goes.
    #[test]
    fn a_line_brought_back_twice_has_nothing_to_bring_back_the_second_time() {
        let mut held = lines_read();
        assert_eq!(discard(&mut held, line_at(1)), Ok(()));
        let gone = name_gone(&held);
        let mut quantity = gone.clone();
        quantity.term = bt::INVOICED_QUANTITY;
        for place in [gone, quantity] {
            let input = Input::Change {
                place,
                change: Change::Restore,
            };
            assert_eq!(record(&mut held, input), Ok(()));
            // The next one is asked for as if this one had not been made.
            super::seek(&mut held, 1, false);
        }
        let ids = order(&held);
        super::seek(&mut held, 3, false);
        assert_eq!(ids.len(), 3);
        let last = ids[2];
        assert!(held.history.has_failed(last));
        super::revise(&mut held, last);
        for asked in [set("7"), Change::Restore] {
            let place = field_of(&held, last);
            let input = Input::Change {
                place,
                change: asked,
            };
            assert_eq!(record(&mut held, input), Ok(()));
        }
        super::revised(&mut held);
        assert_eq!(order(&held), ids);
        assert!(!held.history.has_failed(last));
        assert!(without_a_gap(&held));
    }

    /// The place a step is told at now, as the interface names it.
    fn told(held: &Held, id: StepId) -> Slot {
        let step = held.history.steps().iter().find(|step| step.id == id);
        match step.map(|step| step.did.clone()) {
            Some(
                Did::Set(slot) | Did::Emptied(slot) | Did::Removed(slot) | Did::Restored(slot),
            ) => slot,
            other => unreachable!("a step with a place: {other:?}"),
        }
    }

    /// The table of `Numbering::names`: the group of the step revised is
    /// discarded before it. What is typed in the one demanded in its stead is a
    /// step of its own.
    #[test]
    fn a_field_where_the_group_of_the_step_is_gone_takes_a_change_of_its_own() {
        let within = [at(bg::CREDIT_TRANSFER, 0)];
        let account = slot(bt::PAYMENT_ACCOUNT_IDENTIFIER, &within);
        let name = slot(bt::PAYMENT_ACCOUNT_NAME, &within);
        let mut held = held();
        assert_eq!(change(&mut held, &account, set("DE1")), Ok(()));
        assert_eq!(change(&mut held, &name, set("N")), Ok(()));
        let group = GroupAt {
            group: bg::CREDIT_TRANSFER,
            within: within.to_vec(),
        };
        assert_eq!(discard(&mut held, group), Ok(()));
        let ids = order(&held);
        super::reorder(&mut held, ids[2], 1, true, None);
        assert_eq!(order(&held), [ids[0], ids[2], ids[1]]);
        super::revise(&mut held, ids[1]);
        let place = named(&held, &name);
        let input = Input::Change {
            place,
            change: set("M"),
        };
        assert_eq!(record(&mut held, input), Ok(()));
        assert_eq!(texts(&held, name.term, &within), ["M"]);
    }

    /// The table of `revise_in_place`: a step that failed asks for nothing
    /// there any more, though that shows nothing at first.
    #[test]
    fn a_step_that_failed_and_is_revised_to_remove_stays_so_once_it_is_made() {
        let within = [at(bg::CREDIT_TRANSFER, 0)];
        let account = slot(bt::PAYMENT_ACCOUNT_IDENTIFIER, &within);
        let name = slot(bt::PAYMENT_ACCOUNT_NAME, &within);
        let mut held = held();
        assert_eq!(change(&mut held, &name, set("N")), Ok(()));
        assert_eq!(change(&mut held, &account, set("DE1")), Ok(()));
        let ids = order(&held);
        super::suppress(&mut held, &[ids[0]], true);
        super::revise(&mut held, ids[1]);
        let place = named(&held, &account);
        let outcome = record(
            &mut held,
            Input::Change {
                place,
                change: Change::Remove,
            },
        );
        super::revised(&mut held);
        super::suppress(&mut held, &[ids[0]], false);
        assert_eq!(
            (outcome, texts(&held, account.term, &within)),
            (Ok(()), Vec::<String>::new())
        );
    }

    /// The table of `Numbering::told`: two lines, the steps that made them
    /// behind the marker.
    #[test]
    fn two_lines_not_made_are_told_apart() {
        let mut held = lines_read();
        let name = |index| slot(bt::ITEM_NAME, &[at(bg::LINE, index)]);
        assert_eq!(change(&mut held, &name(3), set("A")), Ok(()));
        assert_eq!(change(&mut held, &name(4), set("B")), Ok(()));
        let ids = order(&held);
        super::seek(&mut held, 0, false);
        assert_ne!(told(&held, ids[0]), told(&held, ids[1]));
    }

    /// The table of `revise_in_place`: a step suppressed is shown while it is
    /// revised, also with a state of the draft kept right behind it.
    #[test]
    fn a_suppressed_step_is_shown_while_revised_wherever_it_stands() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let reference = slot(bt::BUYER_REFERENCE, &[]);
        let mut empty = Vec::new();
        for ahead in 28..36 {
            let mut held = held();
            for count in 0..ahead {
                assert_eq!(
                    change(&mut held, &number, set(&format!("N{count}"))),
                    Ok(())
                );
            }
            assert_eq!(change(&mut held, &reference, set("X")), Ok(()));
            for count in 0..3 {
                assert_eq!(
                    change(&mut held, &number, set(&format!("M{count}"))),
                    Ok(())
                );
            }
            let id = order(&held)[ahead];
            super::suppress(&mut held, &[id], true);
            super::revise(&mut held, id);
            if texts(&held, reference.term, &[]) != ["X"] {
                empty.push(ahead);
            }
        }
        assert!(
            empty.is_empty(),
            "no value shown with so many steps before: {empty:?}"
        );
    }

    /// A step revised to what was read, that undone: its place is among those
    /// told, so that what is typed there is dropped.
    #[test]
    fn a_revising_undone_tells_its_place_where_it_changed_nothing() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let mut held = held();
        assert_eq!(change(&mut held, &number, set("X")), Ok(()));
        let id = order(&held)[0];
        super::revise(&mut held, id);
        assert_eq!(change(&mut held, &number, Change::Restore), Ok(()));
        super::revised(&mut held);
        let Some(super::Action::Changed(step)) = super::back(&mut held) else {
            unreachable!("the revising is the last action");
        };
        assert_eq!(texts(&held, number.term, &[]), ["X"]);
        assert!(
            step.touched
                .iter()
                .any(|touched| touched.term == number.term),
            "no place told"
        );
    }

    /// The table of `Numbering::told`: the line of the step is not made any
    /// more, and one that is gone is counted behind those that stand.
    #[test]
    fn a_step_without_its_line_is_not_told_at_one_that_is_gone() {
        let mut held = lines_read();
        assert_eq!(discard(&mut held, line_at(0)), Ok(()));
        let new = slot(bt::ITEM_NAME, &[at(bg::LINE, 2)]);
        assert_eq!(change(&mut held, &new, set("New")), Ok(()));
        let id = order(&held)[1];
        let own = held.numbering.path_of(&told(&held, id).within);
        super::revise(&mut held, id);
        assert_eq!(change(&mut held, &new, Change::Remove), Ok(()));
        let shown = numbering::counted(&held).ids_also_gone(&told(&held, id).within);
        assert_eq!(shown, own.iter().map(|(_, id)| *id).collect::<Vec<_>>());
    }

    /// The step that made a line is deleted alone, and one left still names it:
    /// a line made after is not that one, and does not take its quantity.
    #[test]
    fn the_line_of_a_step_deleted_is_not_given_to_another() {
        let mut held = lines_read();
        let line = [at(bg::LINE, 3)];
        assert_eq!(
            change(&mut held, &slot(bt::ITEM_NAME, &line), set("A")),
            Ok(())
        );
        assert_eq!(
            change(&mut held, &slot(bt::INVOICED_QUANTITY, &line), set("5")),
            Ok(())
        );
        let ids = order(&held);
        super::delete(&mut held, &[ids[0]]);
        super::seek(&mut held, 0, false);
        assert_eq!(
            change(&mut held, &slot(bt::ITEM_NAME, &line), set("B")),
            Ok(())
        );
        super::seek(&mut held, 2, false);
        assert_eq!(texts(&held, bt::ITEM_NAME, &line), ["B"]);
        assert_eq!(
            texts(&held, bt::INVOICED_QUANTITY, &line),
            Vec::<String>::new()
        );
    }

    /// The table of `make_or_leave`: a line discarded and brought back twice,
    /// the second time revised while the first is suppressed: it stands in for
    /// the line then, and brings it back again once the first is made.
    #[test]
    fn a_line_brought_back_twice_is_revised_whether_the_first_is_made_or_not() {
        for between in [false, true] {
            let mut held = lines_read();
            assert_eq!(discard(&mut held, line_at(1)), Ok(()));
            let restore = |held: &mut Held| {
                let gone = held
                    .read
                    .keys()
                    .rfind(|slot| {
                        slot.term == bt::ITEM_NAME && !held.numbering.stands(&slot.within)
                    })
                    .cloned();
                let Some(gone) = gone else {
                    unreachable!("a name is set aside");
                };
                let place = named(held, &gone);
                assert_eq!(
                    record(
                        held,
                        Input::Change {
                            place,
                            change: Change::Restore
                        }
                    ),
                    Ok(())
                );
            };
            restore(&mut held);
            assert_eq!(discard(&mut held, line_at(2)), Ok(()));
            restore(&mut held);
            let ids = order(&held);
            if between {
                super::suppress(&mut held, &[ids[1]], true);
            }
            super::revise(&mut held, ids[3]);
            let place = told(&held, ids[3]);
            assert_eq!(change(&mut held, &place, set("X")), Ok(()), "{between}");
            super::revised(&mut held);
            super::suppress(&mut held, &[ids[1]], false);
            assert!(
                !held.history.has_failed(ids[3]),
                "failed, suppressed in between: {between}"
            );
            assert!(
                held.draft.entries.iter().any(|entry| entry.text == "X"),
                "{between}"
            );
        }
    }

    /// A step revised to the value that stood there before it: what stood there
    /// is told as before.
    #[test]
    fn a_step_revised_to_the_value_before_it_tells_that_value() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let mut held = held();
        assert_eq!(change(&mut held, &number, set("A")), Ok(()));
        assert_eq!(change(&mut held, &number, set("B")), Ok(()));
        let id = order(&held)[1];
        super::revise(&mut held, id);
        assert_eq!(change(&mut held, &number, set("A")), Ok(()));
        super::revised(&mut held);
        assert_eq!(held.history.steps()[1].value_before(), Some("A"));
    }

    /// The table of `Numbering::ids_of`: the group of a step is not made any
    /// more, and an account is demanded in its stead. While the step is
    /// revised that is its field, under its own identifier; a change of
    /// another place there makes an account of its own.
    #[test]
    fn a_place_demanded_is_the_field_of_the_step_revised() {
        let within = [at(bg::CREDIT_TRANSFER, 0)];
        let account = slot(bt::PAYMENT_ACCOUNT_IDENTIFIER, &within);
        let name = slot(bt::PAYMENT_ACCOUNT_NAME, &within);
        for elsewhere in [false, true] {
            let mut held = held();
            assert_eq!(change(&mut held, &name, set("N")), Ok(()));
            assert_eq!(change(&mut held, &account, set("DE1")), Ok(()));
            let ids = order(&held);
            super::suppress(&mut held, &[ids[0]], true);
            assert_ne!(field_of(&held, ids[1]).path(), step_at(&held, ids[1]));
            super::revise(&mut held, ids[1]);
            let mut place = field_of(&held, ids[1]);
            assert_eq!(place.path(), step_at(&held, ids[1]));
            if elsewhere {
                place.term = name.term;
            }
            let input = Input::Change {
                place,
                change: set("New"),
            };
            assert_eq!(record(&mut held, input), Ok(()));
            let steps = if elsewhere { 3 } else { 2 };
            assert_eq!(held.history.steps().len(), steps);
            assert_eq!(held.history.is_revising(), !elsewhere);
            assert_eq!(held.history.has_failed(ids[1]), elsewhere);
            super::revised(&mut held);
            assert_eq!(
                field_of(&held, ids[1]).path() == step_at(&held, ids[1]),
                !elsewhere
            );
        }
    }

    /// The table of `first_change`: a step that failed is given the value it
    /// asks for already, and makes its group itself. That undone, it fails
    /// again, however many steps follow.
    #[test]
    fn a_failed_step_given_its_value_again_and_undone_fails_again() {
        let within = [at(bg::CREDIT_TRANSFER, 0)];
        let account = slot(bt::PAYMENT_ACCOUNT_IDENTIFIER, &within);
        let name = slot(bt::PAYMENT_ACCOUNT_NAME, &within);
        let mut wrong = Vec::new();
        for after in [0, 5, 31, 40] {
            let mut held = held();
            assert_eq!(change(&mut held, &account, set("DE1")), Ok(()));
            assert_eq!(change(&mut held, &name, set("N")), Ok(()));
            for count in 0..after {
                let number = slot(bt::INVOICE_NUMBER, &[]);
                assert_eq!(
                    change(&mut held, &number, set(&format!("R{count}"))),
                    Ok(())
                );
            }
            let ids = order(&held);
            super::suppress(&mut held, &[ids[0]], true);
            assert!(held.history.has_failed(ids[1]));
            super::revise(&mut held, ids[1]);
            let place = named(&held, &name);
            assert_eq!(
                record(
                    &mut held,
                    Input::Change {
                        place,
                        change: set("N")
                    }
                ),
                Ok(())
            );
            super::revised(&mut held);
            assert!(undo(&mut held));
            if !is_made_by_its_steps(&held) || !held.history.has_failed(ids[1]) {
                wrong.push((after, texts(&held, name.term, &within)));
            }
        }
        assert!(wrong.is_empty(), "steps after it, name shown: {wrong:?}");
    }

    /// A step revised while its line was not made, and that line made again:
    /// what else stands in the line rests on the step that made it.
    #[test]
    fn a_step_that_stood_in_for_its_line_takes_no_other_along() {
        let mut held = lines_read();
        let line = [at(bg::LINE, 3)];
        assert_eq!(
            change(&mut held, &slot(bt::ITEM_NAME, &line), set("A")),
            Ok(())
        );
        assert_eq!(
            change(&mut held, &slot(bt::INVOICED_QUANTITY, &line), set("5")),
            Ok(())
        );
        assert_eq!(
            change(&mut held, &slot(bt::ITEM_DESCRIPTION, &line), set("D")),
            Ok(())
        );
        let ids = order(&held);
        assert!(super::dependents(&held, &[ids[1]]).is_empty());
        super::suppress(&mut held, &[ids[0]], true);
        super::revise(&mut held, ids[1]);
        let quantity = slot(bt::INVOICED_QUANTITY, &line);
        let place = named(&held, &quantity);
        assert_eq!(
            record(
                &mut held,
                Input::Change {
                    place,
                    change: set("6")
                }
            ),
            Ok(())
        );
        super::revised(&mut held);
        super::suppress(&mut held, &[ids[0]], false);
        assert_eq!(texts(&held, quantity.term, &line), ["6"]);
        assert_eq!(super::dependents(&held, &[ids[1]]), Vec::<StepId>::new());
    }

    /// The account a suppressed step alone had set is demanded: the bar leads
    /// to that field.
    #[test]
    fn a_step_not_made_names_the_field_demanded_in_its_stead() {
        let within = [at(bg::CREDIT_TRANSFER, 0)];
        let account = slot(bt::PAYMENT_ACCOUNT_IDENTIFIER, &within);
        let mut held = held();
        assert_eq!(change(&mut held, &account, set("DE1")), Ok(()));
        let id = order(&held)[0];
        super::suppress(&mut held, &[id], true);
        let view = HistoryView::of(&held.history, &held.numbering);
        let field = view.steps[0]
            .in_stead
            .clone()
            .map(|place| NamedPlace::from(place).path());
        let demanded = held.numbering.ids_of(&within);
        assert_eq!(field, Some(vec![(bg::CREDIT_TRANSFER, demanded[0])]));
        assert_ne!(field, Some(step_at(&held, id)));
        // Made again, it is shown at its own.
        super::suppress(&mut held, &[id], false);
        let view = HistoryView::of(&held.history, &held.numbering);
        assert_eq!(view.steps[0].in_stead, None);
    }

    /// The table of `record`: a change of another place refused while a step
    /// is revised.
    #[test]
    fn a_change_elsewhere_that_is_refused_leaves_the_revising() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let reference = slot(bt::BUYER_REFERENCE, &[]);
        let mut held = held();
        assert_eq!(change(&mut held, &reference, set("X")), Ok(()));
        assert_eq!(change(&mut held, &reference, set("Y")), Ok(()));
        let id = order(&held)[0];
        super::revise(&mut held, id);
        assert!(change(&mut held, &number, set("  ")).is_err());
        assert_eq!(
            (held.history.step_revised(), held.history.marker()),
            (Some(id), 1)
        );
    }

    /// Two lines not made, the step of the second done again: it is told by
    /// the same number as in the bar.
    #[test]
    fn a_step_done_again_is_told_by_the_number_the_bar_gives() {
        let mut held = lines_read();
        let name = |index| slot(bt::ITEM_NAME, &[at(bg::LINE, index)]);
        assert_eq!(change(&mut held, &name(3), set("A")), Ok(()));
        assert_eq!(change(&mut held, &name(4), set("B")), Ok(()));
        let ids = order(&held);
        super::suppress(&mut held, &[ids[0]], true);
        super::revise(&mut held, ids[1]);
        assert_eq!(change(&mut held, &name(3), Change::Remove), Ok(()));
        super::revised(&mut held);
        assert!(undo(&mut held));
        let Some(super::Action::Changed(step)) = super::on(&mut held) else {
            unreachable!()
        };
        let bar = HistoryView::of(&held.history, &held.numbering);
        let moved = crate::drafting::view::MovedView::of(&step, &held.history, &held.numbering);
        assert_eq!(
            format!("{:?}", moved.step.path),
            format!("{:?}", bar.steps[1].path)
        );
    }

    /// A step that brought its line back while that was gone, and does not any
    /// more: the line it had made is there by the step that stands in for it.
    /// What rests on that one is named, and nothing on the other.
    #[test]
    fn a_line_counts_for_the_step_that_makes_it_now() {
        let mut held = lines_read();
        assert_eq!(discard(&mut held, line_at(1)), Ok(()));
        let input = Input::Change {
            place: name_gone(&held),
            change: Change::Restore,
        };
        assert_eq!(record(&mut held, input), Ok(()));
        let line = [at(bg::LINE, 2)];
        for (term, text) in [(bt::INVOICED_QUANTITY, "5"), (bt::ITEM_DESCRIPTION, "D")] {
            assert_eq!(change(&mut held, &slot(term, &line), set(text)), Ok(()));
        }
        let ids = order(&held);
        assert_eq!(super::dependents(&held, &[ids[1]]), [ids[2], ids[3]]);
        // The line stands as read without the discard: the name is brought
        // back there, and the quantity makes the line that was new.
        super::delete(&mut held, &[ids[0]]);
        super::revise(&mut held, ids[2]);
        let input = Input::Change {
            place: field_of(&held, ids[2]),
            change: set("6"),
        };
        assert_eq!(record(&mut held, input), Ok(()));
        super::revised(&mut held);
        assert_eq!(super::dependents(&held, &[ids[2]]), [ids[3]]);
        assert!(super::dependents(&held, &[ids[1]]).is_empty());
    }

    /// The table of `Step::rests_with`: places added together, one of them in
    /// an allowance that has it already. The step changes nothing there, and
    /// rests on the one that made the allowance all the same: without that, it
    /// cannot be made.
    #[test]
    fn a_step_rests_on_the_group_of_a_place_it_found_there() {
        let mut held = lines_read();
        let allowance = [at(bg::LINE, 1), at(bg::LINE_ALLOWANCE, 0)];
        let reason = slot(bt::INVOICE_LINE_ALLOWANCE_REASON, &allowance);
        assert_eq!(change(&mut held, &reason, set("R")), Ok(()));
        let places = [&reason, &slot(bt::ITEM_DESCRIPTION, &allowance[..1])]
            .map(|place| named(&held, place));
        assert_eq!(record(&mut held, Input::Add(places.to_vec())), Ok(()));
        let ids = order(&held);
        assert_eq!(super::dependents(&held, &[ids[0]]), [ids[1]]);
        super::delete(&mut held, &[ids[0]]);
        assert!(held.history.has_failed(ids[1]));
    }

    /// The table of `dependents`: a line stands by its name alone once its
    /// quantity is removed. What is typed in it then goes with the name, though
    /// that did not make the line and touches another field.
    #[test]
    fn a_step_in_a_line_kept_by_a_value_alone_goes_with_that_value() {
        let mut held = lines_read();
        let line = [at(bg::LINE, 3)];
        let quantity = slot(bt::INVOICED_QUANTITY, &line);
        assert_eq!(change(&mut held, &quantity, set("5")), Ok(()));
        let name = slot(bt::ITEM_NAME, &line);
        assert_eq!(change(&mut held, &name, set("A")), Ok(()));
        assert_eq!(change(&mut held, &quantity, Change::Remove), Ok(()));
        let description = slot(bt::ITEM_DESCRIPTION, &line);
        assert_eq!(change(&mut held, &description, set("D")), Ok(()));
        let ids = order(&held);
        assert_eq!(super::dependents(&held, &[ids[1]]), [ids[3]]);
        // As much where that is not made now: suppressed, or behind the marker.
        super::suppress(&mut held, &[ids[3]], true);
        assert_eq!(super::dependents(&held, &[ids[1]]), [ids[3]]);
        super::suppress(&mut held, &[ids[3]], false);
        super::seek(&mut held, 3, false);
        assert_eq!(super::dependents(&held, &[ids[1]]), [ids[3]]);
        // Both suppressed: it can be made again only together with the name.
        super::suppress(&mut held, &[ids[1], ids[3]], true);
        assert_eq!(super::dependents(&held, &[ids[1]]), [ids[3]]);
    }

    /// The table of `Step::rests_with` and that of `dependents`: a quantity revised
    /// while its line was not made stands in for the step that made it. What
    /// else stands in the line rests on the quantity only while that step does
    /// not make it, whether the quantity itself is made or not.
    #[test]
    fn a_line_made_in_the_stead_of_a_step_counts_only_while_that_does_not_make_it() {
        type Then = fn(&mut Held, StepId);
        let made: Then = |held, id| super::suppress(held, &[id], false);
        let suppressed: Then = |_, _| {};
        let deleted: Then = |held, id| super::delete(held, &[id]);
        let behind: Then = |held, id| {
            super::suppress(held, &[id], false);
            super::reorder(held, id, 3, false, None);
            super::seek(held, 2, false);
        };
        let rows: [(&str, Then, bool); 4] = [
            ("made", made, false),
            ("suppressed", suppressed, true),
            ("deleted", deleted, true),
            ("behind the marker", behind, true),
        ];
        let line = [at(bg::LINE, 3)];
        let quantity = slot(bt::INVOICED_QUANTITY, &line);
        for (row, then, rests) in rows {
            for quantity_made in [true, false] {
                let mut held = lines_read();
                let name = slot(bt::ITEM_NAME, &line);
                let description = slot(bt::ITEM_DESCRIPTION, &line);
                for (place, text) in [(&name, "A"), (&quantity, "5"), (&description, "D")] {
                    assert_eq!(change(&mut held, place, set(text)), Ok(()));
                }
                let ids = order(&held);
                assert!(super::dependents(&held, &[ids[1]]).is_empty());
                super::suppress(&mut held, &[ids[0]], true);
                super::revise(&mut held, ids[1]);
                let input = Input::Change {
                    place: field_of(&held, ids[1]),
                    change: set("6"),
                };
                assert_eq!(record(&mut held, input), Ok(()));
                super::revised(&mut held);
                then(&mut held, ids[0]);
                super::suppress(&mut held, &[ids[1]], !quantity_made);
                let along = super::dependents(&held, &[ids[1]]);
                assert_eq!(
                    along.contains(&ids[2]),
                    rests,
                    "{row}, made: {quantity_made}"
                );
            }
        }
    }

    /// The table of `apply`, row by row, and that each is one action.
    #[test]
    fn a_step_is_applied_by_one_action_wherever_it_stands() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let reference = slot(bt::BUYER_REFERENCE, &[]);
        let mut held = held();
        for (place, text) in [
            (&number, "A"),
            (&reference, "X"),
            (&number, "B"),
            (&number, "C"),
        ] {
            assert_eq!(change(&mut held, place, set(text)), Ok(()));
        }
        let ids = order(&held);
        super::suppress(&mut held, &[ids[0], ids[2]], true);
        super::seek(&mut held, 1, false);
        let (before, actions) = (by_identifiers(&held), held.history.back.len());
        // Suppressed and behind the marker; the first, suppressed as well and of
        // the same field, stays so.
        super::apply(&mut held, ids[2]);
        assert_eq!(held.history.marker(), 3);
        let suppressed: Vec<bool> = held
            .history
            .steps()
            .iter()
            .map(|step| step.suppressed)
            .collect();
        assert_eq!(suppressed, [true, false, false, false]);
        assert_eq!(texts(&held, number.term, &[]), ["B"]);
        assert_eq!(held.history.back.len(), actions + 1);
        assert!(undo(&mut held));
        assert_eq!(by_identifiers(&held), before);
        assert_eq!(held.history.marker(), 1);
        assert!(redo(&mut held));
        // Made already, or not in the history: nothing.
        for id in [ids[1], ids[2], 99] {
            super::apply(&mut held, id);
            assert_eq!(held.history.marker(), 3);
            assert_eq!(held.history.back.len(), actions + 1);
        }
        // Behind the marker alone.
        super::apply(&mut held, ids[3]);
        assert_eq!(held.history.marker(), 4);
        assert_eq!(texts(&held, number.term, &[]), ["C"]);
    }

    /// The line made in the stead of its step goes with the value: what stood in
    /// it is still named as resting on the step.
    #[test]
    fn a_step_standing_in_keeps_what_rests_on_it_when_its_value_goes() {
        let mut held = lines_read();
        let line = [at(bg::LINE, 3)];
        let quantity = slot(bt::INVOICED_QUANTITY, &line);
        assert_eq!(
            change(&mut held, &slot(bt::ITEM_NAME, &line), set("A")),
            Ok(())
        );
        assert_eq!(change(&mut held, &quantity, set("5")), Ok(()));
        assert_eq!(
            change(&mut held, &slot(bt::ITEM_DESCRIPTION, &line), set("D")),
            Ok(())
        );
        let ids = order(&held);
        super::suppress(&mut held, &[ids[0]], true);
        for asked in [set("6"), Change::Remove] {
            super::revise(&mut held, ids[1]);
            let place = named(&held, &quantity);
            assert_eq!(
                record(
                    &mut held,
                    Input::Change {
                        place,
                        change: asked
                    }
                ),
                Ok(())
            );
            super::revised(&mut held);
            assert_eq!(
                super::dependents(&held, &[ids[1]]),
                [ids[2]],
                "failed: {}",
                held.history.has_failed(ids[2])
            );
        }
    }

    /// The table of `History::stands_as`: a step deleted, the draft saved, the
    /// step brought back and then folded into the base: the steps are those
    /// saved, the draft before them is not.
    #[test]
    fn a_value_gone_into_the_base_since_saving_is_unsaved_while_revising() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let reference = slot(bt::BUYER_REFERENCE, &[]);
        let mut held = held();
        assert_eq!(change(&mut held, &reference, set("X")), Ok(()));
        for count in 1..super::STEPS_LIMIT {
            assert_eq!(
                change(&mut held, &number, set(&format!("N{count}"))),
                Ok(())
            );
        }
        let ids = order(&held);
        super::delete(&mut held, &[ids[0]]);
        let mut held = held.with_nothing_unsaved();
        assert!(!held.unsaved());
        assert!(super::back(&mut held).is_some());
        assert_eq!(change(&mut held, &number, set("Z")), Ok(()));
        assert!(super::back(&mut held).is_some());
        assert_eq!(texts(&held, reference.term, &[]), ["X"]);
        assert!(held.unsaved(), "before editing");
        let last = order(&held)[5];
        super::revise(&mut held, last);
        assert!(held.unsaved(), "while editing");
    }

    /// The table of `record`: a value set again in another field changes
    /// nothing, and leaves the step being revised.
    #[test]
    fn the_value_there_set_again_elsewhere_leaves_the_revising() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let reference = slot(bt::BUYER_REFERENCE, &[]);
        let mut held = held();
        assert_eq!(change(&mut held, &number, set("A")), Ok(()));
        assert_eq!(change(&mut held, &reference, set("Y")), Ok(()));
        assert_eq!(change(&mut held, &reference, set("Z")), Ok(()));
        let id = order(&held)[1];
        super::revise(&mut held, id);
        assert_eq!(change(&mut held, &number, set("A")), Ok(()));
        assert_eq!(order(&held).len(), 3);
        assert_eq!(
            (held.history.step_revised(), held.history.marker()),
            (Some(id), 2)
        );
    }

    /// A new line with a name, a quantity and a description, each a step.
    fn named_line(held: &mut Held) -> [Slot; 3] {
        let line = [at(bg::LINE, 3)];
        let slots = [bt::ITEM_NAME, bt::INVOICED_QUANTITY, bt::ITEM_DESCRIPTION]
            .map(|term| slot(term, &line));
        for (place, text) in slots.iter().zip(["A", "5", "D"]) {
            assert_eq!(change(held, place, set(text)), Ok(()));
        }
        slots
    }

    /// The same, the name suppressed and the quantity revised, so that it makes
    /// the line in the stead of the name.
    fn quantity_stood_in(held: &mut Held) -> Vec<StepId> {
        let slots = named_line(held);
        let ids = order(held);
        super::suppress(held, &[ids[0]], true);
        super::revise(held, ids[1]);
        let place = named(held, &slots[1]);
        assert_eq!(
            record(
                held,
                Input::Change {
                    place,
                    change: set("6")
                }
            ),
            Ok(())
        );
        super::revised(held);
        ids
    }

    /// The table of `take_alone`: a suppressed discard of the line a step
    /// stands in is not made again with it.
    #[test]
    fn a_step_made_again_leaves_the_discard_of_its_line_suppressed() {
        let mut held = lines_read();
        assert_eq!(discard(&mut held, line_at(1)), Ok(()));
        let first = order(&held)[0];
        super::suppress(&mut held, &[first], true);
        assert_eq!(
            change(
                &mut held,
                &slot(bt::ITEM_NAME, &[at(bg::LINE, 1)]),
                set("N")
            ),
            Ok(())
        );
        let id = order(&held)[1];
        super::suppress(&mut held, &[id], true);
        super::take_alone(&mut held, id, false);
        assert!(!held.history.has_failed(id), "the step fails");
        assert!(held.history.steps()[0].suppressed, "the discard is back");
    }

    /// The table of `dependents`: a quantity that stood in for its line takes no
    /// other along once the line is made by its own step, wherever the marker
    /// stands.
    #[test]
    fn what_goes_along_does_not_hang_on_the_marker() {
        let mut held = lines_read();
        let ids = quantity_stood_in(&mut held);
        super::suppress(&mut held, &[ids[0]], false);
        assert_eq!(
            super::dependents(&held, &[ids[1]]),
            Vec::<StepId>::new(),
            "at the end"
        );
        super::seek(&mut held, 0, false);
        assert_eq!(
            super::dependents(&held, &[ids[1]]),
            Vec::<StepId>::new(),
            "at the start"
        );
    }

    /// The table of `record`: a value set in another field while an earlier step
    /// is revised, which a later step sets already. The view shows the earlier
    /// one: the revising is left, so that the value is seen.
    #[test]
    fn a_value_a_later_step_sets_already_is_seen_when_set_elsewhere() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let reference = slot(bt::BUYER_REFERENCE, &[]);
        let mut held = held();
        for (place, text) in [(&number, "A"), (&reference, "Y"), (&number, "B")] {
            assert_eq!(change(&mut held, place, set(text)), Ok(()));
        }
        let id = order(&held)[1];
        super::revise(&mut held, id);
        assert_eq!(change(&mut held, &number, set("B")), Ok(()));
        assert_eq!(texts(&held, number.term, &[]), ["B"]);
    }

    /// The table of `dependents`: a description suppressed, in a line a quantity
    /// makes in the stead of the suppressed name. Without the quantity it could
    /// be made again only together with the name.
    #[test]
    fn a_suppressed_step_goes_with_the_one_that_makes_its_line_now() {
        let mut held = lines_read();
        let ids = quantity_stood_in(&mut held);
        super::suppress(&mut held, &[ids[2]], true);
        assert_eq!(super::dependents(&held, &[ids[1]]), [ids[2]]);
        assert!(super::dependents(&held, &[ids[0]]).is_empty());
    }

    /// The same applied from behind the marker.
    #[test]
    fn a_step_applied_leaves_the_discard_of_its_line_suppressed() {
        let mut held = lines_read();
        assert_eq!(discard(&mut held, line_at(1)), Ok(()));
        let first = order(&held)[0];
        super::suppress(&mut held, &[first], true);
        assert_eq!(
            change(
                &mut held,
                &slot(bt::ITEM_NAME, &[at(bg::LINE, 1)]),
                set("N")
            ),
            Ok(())
        );
        let id = order(&held)[1];
        super::seek(&mut held, 1, false);
        super::apply(&mut held, id);
        assert!(!held.history.has_failed(id), "the step fails");
        assert!(held.history.steps()[0].suppressed, "the discard is back");
    }

    /// A description applied whose line a quantity makes in the stead of the
    /// name: the suppressed name stays so, also after saving and opening.
    #[test]
    fn a_step_applied_makes_the_same_again_after_opening() {
        let mut held = lines_read();
        let ids = quantity_stood_in(&mut held);
        super::seek(&mut held, 1, false);
        let kept = held.history.kept();
        let bytes = kept.and_then(|kept| {
            saved_history::write(&kept, doc2einvoice_model::DraftSource::Pages).ok()
        });
        let Some(Ok(history)) =
            bytes.map(|bytes| saved_history::read(&bytes, doc2einvoice_model::DraftSource::Pages))
        else {
            unreachable!("the history is written and read");
        };
        let mut opened = Held::read_from(
            held.file_name.clone(),
            Arc::default(),
            Vec::new(),
            held.draft.clone(),
        );
        opened.read.clone_from(&held.read);
        opened.added.clone_from(&held.added);
        opened.profile = held.profile;
        opened.tax_law = held.tax_law;
        opened.tax_law_unread.clone_from(&held.tax_law_unread);
        opened.law_kept.clone_from(&held.law_kept);
        super::take_up(&mut opened, history);
        super::apply(&mut held, ids[2]);
        super::apply(&mut opened, ids[2]);
        assert!(held.history.steps()[0].suppressed, "not reopened");
        assert!(opened.history.steps()[0].suppressed, "reopened");
    }

    /// The table of `apply`: a step made already, a suppressed one of the same
    /// field before it.
    #[test]
    fn a_step_made_already_is_applied_without_a_change() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let mut held = held();
        for text in ["A", "B"] {
            assert_eq!(change(&mut held, &number, set(text)), Ok(()));
        }
        let ids = order(&held);
        super::suppress(&mut held, &[ids[0]], true);
        super::apply(&mut held, ids[1]);
        assert!(held.history.steps()[0].suppressed);
    }

    /// The table of `apply`: a step whose line a suppressed one makes is applied
    /// alone, and says why it cannot be made; so it is taken back and again alone.
    #[test]
    fn a_step_applied_without_the_one_it_needs_fails_and_tells_why() {
        let apply: fn(&mut Held, StepId) = super::apply;
        let again: fn(&mut Held, StepId) = |held, id| super::take_alone(held, id, false);
        for way in [apply, again] {
            let mut held = lines_read();
            let line = [at(bg::LINE, 3)];
            for (term, text) in [(bt::ITEM_NAME, "A"), (bt::ITEM_DESCRIPTION, "D")] {
                assert_eq!(change(&mut held, &slot(term, &line), set(text)), Ok(()));
            }
            let ids = order(&held);
            super::suppress(&mut held, &ids, true);
            way(&mut held, ids[1]);
            assert_eq!(held.history.failure(ids[1]), Some(EditError::Gone));
            let suppressed = held.history.steps().iter().map(|step| step.suppressed);
            assert_eq!(suppressed.collect::<Vec<_>>(), [true, false]);
            way(&mut held, ids[0]);
            assert_eq!(held.history.failure(ids[1]), None);
        }
    }

    /// The same for the discard of the last line, which only a suppressed step
    /// leaves another beside.
    #[test]
    fn a_discard_applied_of_the_last_line_tells_that_the_invoice_needs_it() {
        let mut held = held();
        assert_eq!(add_line(&mut held, 1), Ok(()));
        assert_eq!(discard(&mut held, line_at(0)), Ok(()));
        let ids = order(&held);
        super::suppress(&mut held, &ids, true);
        super::apply(&mut held, ids[1]);
        assert_eq!(held.history.failure(ids[1]), Some(EditError::StillDemanded));
    }

    /// The table of `clear`, row by row.
    #[test]
    fn clearing_the_history_keeps_the_values_and_is_one_action() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let reference = slot(bt::BUYER_REFERENCE, &[]);
        let mut held = held();
        super::clear(&mut held);
        assert_eq!(held.history.can_go(), (false, false), "without a step");
        for (place, text) in [
            (&number, "A"),
            (&number, "B"),
            (&reference, "X"),
            (&number, "C"),
        ] {
            assert_eq!(change(&mut held, place, set(text)), Ok(()));
        }
        let ids = order(&held);
        super::suppress(&mut held, &[ids[2]], true);
        super::seek(&mut held, 3, false);
        // Revised, the view shows the first; the draft is that of the marker.
        super::revise(&mut held, ids[0]);
        let mut held = held.with_nothing_unsaved();
        super::clear(&mut held);
        assert!(held.history.steps().is_empty());
        assert!(held.history.kept().is_none(), "nothing for the file");
        assert!(held.unsaved(), "the file still holds the steps");
        assert_eq!(texts(&held, number.term, &[]), ["B"]);
        assert!(texts(&held, reference.term, &[]).is_empty());
        // A change after it is undone to the values as they were cleared.
        assert_eq!(change(&mut held, &number, set("D")), Ok(()));
        assert!(undo(&mut held));
        assert_eq!(texts(&held, number.term, &[]), ["B"]);
        // Taken back: the steps, their base and the marker as they were.
        assert!(undo(&mut held));
        assert_eq!(order(&held), ids);
        assert_eq!(held.history.marker(), 3);
        super::seek(&mut held, 0, false);
        assert_eq!(texts(&held, number.term, &[]), ["RE-1"]);
        assert!(undo(&mut held));
        assert!(redo(&mut held));
        assert!(undo(&mut held));
        assert_eq!(texts(&held, number.term, &[]), ["B"]);
    }

    /// The names and the folder of each step, and the folders.
    type Laid = (Vec<(Option<String>, Option<FolderId>)>, Vec<FolderId>);
    fn laid(held: &Held) -> Laid {
        let steps = held.history.steps().iter();
        let folders = held.history.folders().iter();
        (
            steps.map(|step| (step.name.clone(), step.folder)).collect(),
            folders.map(|folder| folder.id).collect(),
        )
    }

    /// Steps are named and put into folders without any value changing, each by
    /// one action that is taken back; the draft is unsaved by it.
    #[test]
    fn names_and_folders_change_no_value_and_are_taken_back_one_by_one() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let mut held = held();
        for text in ["A", "B", "C", "D"] {
            assert_eq!(change(&mut held, &number, set(text)), Ok(()));
        }
        let mut held = held.with_nothing_unsaved();
        let ids = order(&held);
        let mut states = vec![laid(&held)];
        super::rename(&mut held, ids[1], " Corrected ");
        states.push(laid(&held));
        let Ok(folder) = super::group(&mut held, &ids[1..3], "Folder 1") else {
            unreachable!("the steps follow one another")
        };
        states.push(laid(&held));
        super::rename_folder(&mut held, folder, "Number");
        states.push(laid(&held));
        super::ungroup(&mut held, folder);
        states.push(laid(&held));
        assert_eq!(held.history.steps()[1].name.as_deref(), Some("Corrected"));
        assert_eq!(states[2].0[1].1, Some(folder));
        assert_eq!(states[4].1, Vec::<FolderId>::new());
        assert_eq!(texts(&held, number.term, &[]), ["D"]);
        for state in states.iter().rev().skip(1) {
            assert!(held.unsaved());
            assert!(undo(&mut held));
            assert_eq!(laid(&held), *state);
        }
        assert!(!held.unsaved(), "all taken back");
        // Nothing changed, nothing taken.
        let before = held.history.back.len();
        super::rename(&mut held, ids[0], "  ");
        super::rename_folder(&mut held, 77, "None");
        super::ungroup(&mut held, 77);
        assert_eq!(
            super::group(&mut held, &[ids[0], ids[2]], "Apart"),
            Err(GroupRefusal::Apart)
        );
        assert_eq!(held.history.back.len(), before);
    }

    /// A step revised keeps its name and its folder; a new one made between two
    /// of a folder goes into it, one at its end does not.
    #[test]
    fn a_new_step_goes_into_the_folder_around_the_marker() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let mut held = held();
        for text in ["A", "B", "C"] {
            assert_eq!(change(&mut held, &number, set(text)), Ok(()));
        }
        let ids = order(&held);
        let Ok(folder) = super::group(&mut held, &ids[0..2], "Folder 1") else {
            unreachable!("the steps follow one another")
        };
        super::rename(&mut held, ids[0], "First");
        super::revise(&mut held, ids[0]);
        assert_eq!(change(&mut held, &number, set("A2")), Ok(()));
        super::revised(&mut held);
        assert_eq!(laid(&held).0[0], (Some("First".to_owned()), Some(folder)));
        for (slot, folder) in [(1, Some(folder)), (3, None)] {
            super::seek(&mut held, slot, false);
            let text = slot.to_string();
            assert_eq!(change(&mut held, &number, set(&text)), Ok(()));
            assert_eq!(held.history.steps()[slot].folder, folder, "slot {slot}");
        }
    }

    // The table of `reorder` on folders, row by row.
    #[test]
    fn a_step_moved_goes_into_a_folder_or_leaves_it() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let mut held = held();
        for text in ["A", "B", "C", "D"] {
            assert_eq!(change(&mut held, &number, set(text)), Ok(()));
        }
        let ids = order(&held);
        let Ok(folder) = super::group(&mut held, &ids[1..3], "Folder 1") else {
            unreachable!("the steps follow one another")
        };
        let inside = Some(folder);
        for (step, slot, into, order_then, places) in [
            // Into the middle, whatever is named; to an edge, as named.
            (0, 2, None, [1, 0, 2, 3], [inside, inside, inside, None]),
            (3, 3, inside, [0, 1, 2, 3], [None, inside, inside, inside]),
            (0, 1, inside, [0, 1, 2, 3], [inside, inside, inside, None]),
            (3, 3, None, [0, 1, 2, 3], [None, inside, inside, None]),
            // Out of it at its edge, and far from it, whatever is named.
            (2, 3, None, [0, 1, 2, 3], [None, inside, None, None]),
            (2, 4, inside, [0, 1, 3, 2], [None, inside, None, None]),
        ] {
            let mut held = held.clone();
            super::reorder(&mut held, ids[step], slot, true, into);
            assert_eq!(
                order(&held),
                order_then.map(|at| ids[at]),
                "{step} to {slot}"
            );
            let laid: Vec<_> = held
                .history
                .steps()
                .iter()
                .map(|step| step.folder)
                .collect();
            assert_eq!(laid, places, "{step} to {slot}");
        }
        // The last one out, the folder is gone; taken back, it is there again.
        super::delete(&mut held, &[ids[1]]);
        super::reorder(&mut held, ids[2], 0, true, None);
        assert!(held.history.folders().is_empty());
        assert!(undo(&mut held));
        assert_eq!(laid(&held).1, [folder]);
    }

    /// The table of `fold_oldest`: what was cleared cannot be taken back once
    /// the oldest step after it went into the base, all later ones can.
    #[test]
    fn over_the_limit_a_history_cleared_does_not_come_back() {
        let number = slot(bt::INVOICE_NUMBER, &[]);
        let mut held = held();
        assert_eq!(change(&mut held, &number, set("before")), Ok(()));
        super::clear(&mut held);
        for count in 0..=STEPS_LIMIT {
            assert_eq!(change(&mut held, &number, set(&count.to_string())), Ok(()));
        }
        let undone = std::iter::from_fn(|| undo(&mut held).then_some(())).count();
        assert_eq!(undone, STEPS_LIMIT);
        assert_eq!(texts(&held, number.term, &[]), ["0"]);
        for _ in 0..undone {
            assert!(redo(&mut held));
        }
        assert_eq!(
            texts(&held, number.term, &[]),
            [STEPS_LIMIT.to_string().as_str()]
        );
    }
}
