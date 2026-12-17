// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! How the occurrences of a repeatable group are counted while a draft is
//! open: which one is the first, the second, and so on, and which are gone.
//!
//! A draft names an occurrence by its index alone. An occurrence that comes
//! to hold nothing any more, deleted whole or field by field, leaves no gap:
//! the later ones move up, with everything in them, and it goes behind the
//! last. What was read in it stays set aside there, under an index no other
//! has. So each occurrence is the same one throughout, whatever its index:
//! it has an identifier of its own, given once and never again.
//!
//! | What happens                                 | The count                      |
//! |----------------------------------------------|--------------------------------|
//! | an occurrence comes to hold nothing          | it goes behind the last, the   |
//! |                                              | later ones move up             |
//! | it holds something again, by undoing         | it stands where its identifier |
//! |                                              | says, the later ones move down |
//! | one is added, by an index behind the last    | a new one, the last, holding   |
//! |                                              | nothing that was read before   |
//! | what was read in one that is gone is brought | a new one, the last, has all   |
//! | back by choice                               | that is set aside for it       |
//! | an index without anything before one that    | stays: a line that was not     |
//! | stands, in the draft as it was read          | read is named as missing       |
//! | such an index is filled, and that undone     | it is without anything again   |
//!
//! Everything that names an occurrence moves with it: the values, those set
//! aside, the places added, and the steps of the history. So a step made
//! before others were deleted is undone at the place it was made at.
//!
//! The count belongs to the open draft: a draft file holds the indexes alone.

use std::collections::{BTreeMap, BTreeSet};
use std::mem;

use doc2einvoice_model::Occurrence;

use super::edit::{EditError, Slot};
use super::history::Content;
use super::session::Held;

/// What tells an occurrence from every other of its group, within the same
/// occurrences around it, as long as the draft is open.
pub type OccurrenceId = usize;

/// An occurrence as it is named from outside: by its index, and by its
/// identifier where it has one; one to be added has none yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Named {
    /// The number of the business group.
    pub group: u16,
    /// Its index when it was named; its identifier goes before it.
    pub index: usize,
    /// Its identifier.
    pub id: Option<OccurrenceId>,
}

impl From<Occurrence> for Named {
    fn from(Occurrence { group, index }: Occurrence) -> Self {
        Self {
            group,
            index,
            id: None,
        }
    }
}

/// The occurrences counted together: those of one group within the same
/// occurrences around them.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Counted {
    around: Vec<Occurrence>,
    group: u16,
}

impl Counted {
    /// The occurrence of the index given, with those around it.
    fn at(&self, index: usize) -> Vec<Occurrence> {
        let last = Occurrence {
            group: self.group,
            index,
        };
        [self.around.as_slice(), &[last]].concat()
    }
}

/// An occurrence among those counted together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Member {
    id: OccurrenceId,
    /// It holds nothing and stands behind the last.
    gone: bool,
}

/// The occurrences counted together got other indexes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Renumbered {
    counted: Counted,
    /// The new index of each, by its old one.
    to: Vec<usize>,
}

impl Renumbered {
    /// Whether it concerns a place.
    #[must_use]
    pub fn concerns(&self, within: &[Occurrence]) -> bool {
        let depth = self.counted.around.len();
        within.starts_with(&self.counted.around)
            && within
                .get(depth)
                .is_some_and(|at| at.group == self.counted.group && self.to.get(at.index).is_some())
    }

    /// Names a place as it is named from now on.
    pub fn rename(&self, within: &mut [Occurrence]) {
        if self.concerns(within)
            && let Some(at) = within.get_mut(self.counted.around.len())
            && let Some(index) = self.to.get(at.index)
        {
            at.index = *index;
        }
    }
}

/// The count of the occurrences of a draft. What it does not name yet is
/// counted by its index alone.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Numbering {
    /// Those that stand first, in the order of their identifiers, then those
    /// gone, in the same order. The index of each is its position.
    members: BTreeMap<Counted, Vec<Member>>,
    /// What got other indexes since the change at hand began.
    renumbered: Vec<Renumbered>,
}

impl Numbering {
    /// The identifiers of the occurrences a place stands in, the outermost
    /// first; none for one that is not counted among those that stand.
    #[must_use]
    pub fn ids_of(&self, within: &[Occurrence]) -> Vec<Option<OccurrenceId>> {
        self.each(within, |member, at| match member {
            Some(member) => (!member.gone).then_some(member.id),
            None => Some(at.index),
        })
    }

    /// The same of a place that may stand in an occurrence that is gone.
    #[must_use]
    pub fn ids_also_gone(&self, within: &[Occurrence]) -> Vec<Option<OccurrenceId>> {
        self.each(within, |member, at| {
            Some(member.map_or(at.index, |member| member.id))
        })
    }

    /// The occurrences a place stands in as they are told to the user: one
    /// that is gone by the index it would have if it came back.
    #[must_use]
    pub fn shown(&self, within: &[Occurrence]) -> Vec<Occurrence> {
        let indexes = within.iter().enumerate().map(|(depth, at)| {
            let members = self.beside(&within[..depth], at.group);
            match members.get(at.index) {
                Some(gone) if gone.gone => members
                    .iter()
                    .filter(|each| !each.gone && each.id < gone.id)
                    .count(),
                _ => at.index,
            }
        });
        let groups = within.iter().map(|at| at.group);
        groups
            .zip(indexes)
            .map(|(group, index)| Occurrence { group, index })
            .collect()
    }

    /// What got other indexes since the change at hand began.
    #[must_use]
    pub fn renumbered(&self) -> &[Renumbered] {
        &self.renumbered
    }

    fn each<T>(
        &self,
        within: &[Occurrence],
        of: impl Fn(Option<&Member>, &Occurrence) -> T,
    ) -> Vec<T> {
        let depths = within.iter().enumerate();
        depths
            .map(|(depth, at)| of(self.beside(&within[..depth], at.group).get(at.index), at))
            .collect()
    }

    /// The occurrences of a group within those named.
    fn beside(&self, around: &[Occurrence], group: u16) -> &[Member] {
        let counted = Counted {
            around: around.to_vec(),
            group,
        };
        self.members.get(&counted).map_or(&[], Vec::as_slice)
    }
}

/// Begins a change: counts every occurrence the draft names, and forgets what
/// was renumbered before.
pub fn begin(held: &mut Held) {
    cover(held);
    held.numbering.renumbered.clear();
}

/// The occurrences that hold nothing though none of them went: an index
/// without anything in the draft as it was read.
#[must_use]
pub fn empty_ones(held: &Held, standing: &BTreeSet<Vec<Occurrence>>) -> BTreeSet<Vec<Occurrence>> {
    let mut empty = BTreeSet::new();
    for (counted, members) in &held.numbering.members {
        for (index, _) in members.iter().enumerate().filter(|(_, each)| !each.gone) {
            let named = counted.at(index);
            if !standing.contains(&named) {
                empty.insert(named);
            }
        }
    }
    empty
}

/// Counts every occurrence the draft names that is not counted yet. One
/// behind the last that holds something is gone already: what was read in it
/// was set aside in the draft file.
fn cover(held: &mut Held) {
    // How many are named, and how many up to the last that holds something.
    let mut named: BTreeMap<Counted, (usize, usize)> = BTreeMap::new();
    let mut count = |within: &[Occurrence], stands: bool| {
        for (depth, at) in within.iter().enumerate() {
            let counted = Counted {
                around: within[..depth].to_vec(),
                group: at.group,
            };
            let (all, standing) = named.entry(counted).or_default();
            *all = (*all).max(at.index + 1);
            if stands {
                *standing = (*standing).max(at.index + 1);
            }
        }
    };
    for entry in &held.draft.entries {
        count(&entry.within, true);
    }
    for slot in &held.added {
        count(&slot.within, true);
    }
    for slot in held.read.keys() {
        count(&slot.within, false);
    }
    for (counted, (all, standing)) in named {
        let members = held.numbering.members.entry(counted).or_default();
        for index in members.len()..all {
            members.push(Member {
                id: index,
                gone: index >= standing,
            });
        }
    }
}

/// What is done at a place named from outside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Meant {
    /// It is filled, or added to be filled.
    Filled,
    /// What was read there is brought back.
    BroughtBack,
    /// What stands there is taken out.
    TakenOut,
}

/// The occurrences a place stands in now, one that is new or brought back
/// made ready as the last of its group.
///
/// | Named                                      | Filled      | Brought back   | Taken out   |
/// |--------------------------------------------|-------------|----------------|-------------|
/// | one that stands, by its identifier         | that one, whatever its index is now         |||
/// | one that is gone, by its identifier        | refused     | a new one, the | refused     |
/// |                                            |             | last, with all |             |
/// |                                            |             | set aside      |             |
/// | an identifier no occurrence has            | refused     | refused        | refused     |
/// | an index before or at the last             | that one                                     |||
/// | an index behind the last, how far behind   | a new one,  | as one gone,   | that index  |
/// | does not matter                            | the last    | or that index  |             |
///
/// # Errors
///
/// Returns [`EditError::Gone`] where the table says refused. What was made
/// ready for a change that is then refused, the caller takes back.
pub fn placed(
    held: &mut Held,
    named: &[Named],
    meant: Meant,
) -> Result<Vec<Occurrence>, EditError> {
    cover(held);
    let mut named = named.to_vec();
    let mut within: Vec<Occurrence> = Vec::new();
    for depth in 0..named.len() {
        let each = named[depth];
        let counted = Counted {
            around: within.clone(),
            group: each.group,
        };
        let members = held.numbering.beside(&counted.around, counted.group);
        let standing = members.iter().filter(|member| !member.gone).count();
        let counts = members.len();
        let index = match each.id {
            Some(id) => members
                .iter()
                .position(|member| member.id == id)
                .ok_or(EditError::Gone)?,
            None => each.index,
        };
        let index = if index < standing {
            index
        } else {
            match meant {
                Meant::Filled | Meant::TakenOut if each.id.is_some() => {
                    return Err(EditError::Gone);
                }
                Meant::Filled => {
                    insert(held, &counted, standing);
                    standing
                }
                Meant::BroughtBack if index < counts => {
                    // What is within keeps its index as it is handed over,
                    // not its identifier.
                    let inner = indexes(held, &within, &named[depth..])?;
                    for (each, at) in named[depth..].iter_mut().zip(inner) {
                        *each = Named::from(at);
                    }
                    insert(held, &counted, standing);
                    hand_over(held, &counted.at(index + 1), &counted.at(standing));
                    standing
                }
                Meant::BroughtBack | Meant::TakenOut => index,
            }
        };
        within.push(Occurrence {
            group: each.group,
            index,
        });
        // One just made ready has what was handed over to it.
        cover(held);
    }
    Ok(within)
}

/// The occurrences named as they are counted now, within those given: one by
/// its identifier where it has one.
fn indexes(
    held: &Held,
    around: &[Occurrence],
    named: &[Named],
) -> Result<Vec<Occurrence>, EditError> {
    let mut within = around.to_vec();
    for each in named {
        let members = held.numbering.beside(&within, each.group);
        let index = match each.id {
            Some(id) => members
                .iter()
                .position(|member| member.id == id)
                .ok_or(EditError::Gone)?,
            None => each.index,
        };
        within.push(Occurrence {
            group: each.group,
            index,
        });
    }
    Ok(within.split_off(around.len()))
}

/// Where a place named by the identifiers of its occurrences is set aside, if
/// one of them is gone and something was read there.
#[must_use]
pub fn set_aside_at(held: &Held, term: u16, named: &[Named]) -> Option<Slot> {
    let within = indexes(held, &[], named).ok()?;
    let gone = (0..named.len()).any(|depth| {
        let members = held.numbering.beside(&within[..depth], named[depth].group);
        named[depth].id.is_some()
            && members
                .get(within[depth].index)
                .is_some_and(|member| member.gone)
    });
    let slot = Slot { term, within };
    let read = held.read.get(&slot).is_some_and(|read| !read.is_empty());
    (gone && read).then_some(slot)
}

/// Puts a new occurrence at an index, those from there on one further.
fn insert(held: &mut Held, counted: &Counted, at: usize) {
    let count = held.numbering.beside(&counted.around, counted.group).len();
    let to = (0..count).map(|old| old + usize::from(old >= at)).collect();
    renumber(
        held,
        Renumbered {
            counted: counted.clone(),
            to,
        },
    );
    let members = held.numbering.members.entry(counted.clone()).or_default();
    let new = Member {
        id: count,
        gone: false,
    };
    members.insert(at.min(count), new);
}

/// Gives what is set aside in one occurrence to another.
fn hand_over(held: &mut Held, from: &[Occurrence], to: &[Occurrence]) {
    let (handed, left): (BTreeMap<Slot, _>, BTreeMap<Slot, _>) = mem::take(&mut held.read)
        .into_iter()
        .partition(|(slot, _)| slot.within.starts_with(from));
    held.read = left;
    for (mut slot, mut read) in handed {
        slot.within[..to.len()].copy_from_slice(to);
        for entry in &mut read {
            entry.within.clone_from(&slot.within);
        }
        held.read.insert(slot, read);
    }
}

/// Puts the count in order after a change: an occurrence that held something
/// in `stood` and holds nothing now goes behind the last, one that holds
/// something stands where its identifier says. Those in `empty` hold nothing
/// and stay all the same, as before they were filled.
pub fn settle(
    held: &mut Held,
    stood: &BTreeSet<Vec<Occurrence>>,
    empty: &BTreeSet<Vec<Occurrence>>,
) {
    cover(held);
    let stands = Content::of(held).occurrences();
    for (counted, members) in &mut held.numbering.members {
        for (index, member) in members.iter_mut().enumerate() {
            let named = counted.at(index);
            if stands.contains(&named) || empty.contains(&named) {
                member.gone = false;
            } else if stood.contains(&named) {
                member.gone = true;
            }
        }
    }
    // From the outermost on: those within are named by the ones around them.
    let deepest = held.numbering.members.keys().map(|each| each.around.len());
    let Some(deepest) = deepest.max() else {
        return;
    };
    for depth in 0..=deepest {
        let groups = held.numbering.members.keys();
        let groups: Vec<Counted> = groups
            .filter(|each| each.around.len() == depth)
            .cloned()
            .collect();
        for counted in groups {
            put_in_order(held, counted);
        }
    }
}

/// Puts those counted together in their order: those that stand, then those
/// gone, each by its identifier.
fn put_in_order(held: &mut Held, counted: Counted) {
    let Some(members) = held.numbering.members.get_mut(&counted) else {
        return;
    };
    let before = members.clone();
    members.sort_by_key(|member| (member.gone, member.id));
    if *members == before {
        return;
    }
    let mut to = vec![0; before.len()];
    for (new, member) in members.iter().enumerate() {
        let old = before.iter().position(|each| each.id == member.id);
        if let Some(index) = old.and_then(|old| to.get_mut(old)) {
            *index = new;
        }
    }
    renumber(held, Renumbered { counted, to });
}

/// Names every place of the draft and of its history as it is named from now
/// on.
fn renumber(held: &mut Held, renumbered: Renumbered) {
    if renumbered.to.iter().copied().eq(0..renumbered.to.len()) {
        return;
    }
    for entry in &mut held.draft.entries {
        renumbered.rename(&mut entry.within);
    }
    held.read = mem::take(&mut held.read)
        .into_iter()
        .map(|(mut slot, mut read)| {
            renumbered.rename(&mut slot.within);
            for entry in &mut read {
                renumbered.rename(&mut entry.within);
            }
            (slot, read)
        })
        .collect();
    held.added = mem::take(&mut held.added)
        .into_iter()
        .map(|mut slot| {
            renumbered.rename(&mut slot.within);
            slot
        })
        .collect();
    held.numbering.members = mem::take(&mut held.numbering.members)
        .into_iter()
        .map(|(mut counted, members)| {
            renumbered.rename(&mut counted.around);
            (counted, members)
        })
        .collect();
    held.history.rename(&renumbered);
    held.numbering.renumbered.push(renumbered);
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use doc2einvoice_model::{Draft, Entry, Occurrence, Origin, bg, bt};

    use super::Named;
    use crate::drafting::edit::{
        Change, EditError, NamedGroup, NamedPlace, Slot, add_all_at, apply_at, discard_at,
    };
    use crate::drafting::history::{Did, recorded_as, undo};
    use crate::drafting::session::Held;

    fn line(index: usize) -> Occurrence {
        Occurrence {
            group: bg::LINE,
            index,
        }
    }

    /// Four lines read, each with its name.
    fn held() -> Held {
        let names = ["A", "B", "C", "D"].into_iter().enumerate();
        let entries = names
            .map(|(index, name)| {
                Entry::new(bt::ITEM_NAME, name, Origin::Rule).in_occurrences(vec![line(index)])
            })
            .collect();
        Held::read_from(
            "invoice.pdf".to_owned(),
            Arc::default(),
            Vec::new(),
            Draft { entries },
        )
    }

    /// The line of an identifier, as the interface names it.
    fn known(id: usize) -> Named {
        Named {
            id: Some(id),
            ..Named::from(line(id))
        }
    }

    /// The next line, which the draft does not have yet.
    fn new(index: usize) -> Named {
        Named::from(line(index))
    }

    fn name(line: Named) -> NamedPlace {
        NamedPlace {
            term: bt::ITEM_NAME,
            within: vec![line],
        }
    }

    fn set(text: &str) -> Change {
        Change::Set {
            text: text.to_owned(),
            scheme: None,
        }
    }

    fn change(held: &mut Held, place: &NamedPlace, change: Change) -> Result<(), EditError> {
        recorded_as(held, |held| apply_at(held, place, change).map(Did::Set))
    }

    fn delete(held: &mut Held, line: Named) -> Result<(), EditError> {
        let group = NamedGroup {
            group: bg::LINE,
            within: vec![line],
        };
        recorded_as(held, |held| discard_at(held, &group).map(Did::Discarded))
    }

    /// The names of the lines that stand, in their order; one added and
    /// empty as "-".
    fn names(held: &Held) -> Vec<String> {
        let mut names: Vec<(usize, String)> = Vec::new();
        for entry in &held.draft.entries {
            names.push((entry.within[0].index, entry.text.clone()));
        }
        for slot in &held.added {
            names.push((slot.within[0].index, "-".to_owned()));
        }
        names.sort();
        assert!(names.iter().map(|(index, _)| *index).eq(0..names.len()));
        names.into_iter().map(|(_, name)| name).collect()
    }

    /// What is set aside, by the index of its line.
    fn aside(held: &Held) -> Vec<(usize, String)> {
        let read = held.read.iter();
        read.flat_map(|(slot, read)| {
            let index = slot.within[0].index;
            read.iter().map(move |entry| (index, entry.text.clone()))
        })
        .collect()
    }

    #[test]
    fn the_later_lines_move_up_and_the_one_deleted_is_kept_behind_them() {
        let mut held = held();
        assert_eq!(delete(&mut held, known(1)), Ok(()));
        assert_eq!(names(&held), ["A", "C", "D"]);
        assert_eq!(aside(&held), [(3, "B".to_owned())]);
        // The first one as well, then what is now the last.
        assert_eq!(delete(&mut held, known(0)), Ok(()));
        assert_eq!(names(&held), ["C", "D"]);
        assert_eq!(delete(&mut held, known(3)), Ok(()));
        assert_eq!(names(&held), ["C"]);
        assert_eq!(delete(&mut held, known(2)), Err(EditError::StillDemanded));
        // Each comes back to its place, in whatever order.
        assert_eq!(undo(&mut held, &[0]).len(), 1);
        assert_eq!(names(&held), ["B", "C"]);
        assert_eq!(undo(&mut held, &[2]).len(), 1);
        assert_eq!(undo(&mut held, &[1]).len(), 1);
        assert_eq!(names(&held), ["A", "B", "C", "D"]);
        assert_eq!(aside(&held), []);
    }

    /// A change still on its way when a line is deleted reaches the line it
    /// was meant for, wherever that is by then, and no other.
    #[test]
    fn a_change_on_its_way_reaches_the_line_it_names() {
        let mut held = held();
        assert_eq!(delete(&mut held, known(1)), Ok(()));
        assert_eq!(change(&mut held, &name(known(3)), set("D2")), Ok(()));
        assert_eq!(names(&held), ["A", "C", "D2"]);
        // One for the line deleted reaches none.
        for late in [set("B2"), Change::Remove] {
            let before = held.clone();
            assert_eq!(
                change(&mut held, &name(known(1)), late),
                Err(EditError::Gone)
            );
            assert_eq!(held.draft, before.draft);
            assert_eq!(held.read, before.read);
        }
        assert_eq!(delete(&mut held, known(1)), Err(EditError::Gone));
        assert_eq!(
            change(&mut held, &name(known(9)), set("x")),
            Err(EditError::Gone)
        );
        // One that adds the fifth line, named before: it is the fourth.
        assert_eq!(change(&mut held, &name(new(4)), Change::Add), Ok(()));
        assert_eq!(names(&held), ["A", "C", "D2", "-"]);
    }

    #[test]
    fn a_new_line_starts_empty_whatever_was_deleted() {
        let mut held = held();
        assert_eq!(delete(&mut held, known(3)), Ok(()));
        assert_eq!(delete(&mut held, known(1)), Ok(()));
        let quantity = NamedPlace {
            term: bt::INVOICED_QUANTITY,
            within: vec![new(2)],
        };
        let places = [name(new(2)), quantity];
        let outcome = recorded_as(&mut held, |held| add_all_at(held, &places).map(Did::Added));
        assert_eq!(outcome, Ok(()));
        let added: Vec<Slot> = held.added.iter().cloned().collect();
        assert!(added.iter().all(|slot| slot.within == [line(2)]));
        assert_eq!(added.len(), places.len());
        assert_eq!(aside(&held), [(3, "B".to_owned()), (4, "D".to_owned())]);
        // The lines deleted come back before it, where they were.
        assert_eq!(undo(&mut held, &[0]).len(), 1);
        assert_eq!(undo(&mut held, &[1]).len(), 1);
        assert!(held.added.iter().all(|slot| slot.within == [line(4)]));
    }

    #[test]
    fn what_was_read_in_a_line_deleted_comes_back_as_the_last_line() {
        // Added by its name, empty, with what was read there to bring back,
        // or brought back at once.
        for (asked, expected) in [(Change::Add, "-"), (Change::Restore, "B")] {
            let mut held = held();
            assert_eq!(delete(&mut held, known(1)), Ok(()));
            assert_eq!(change(&mut held, &name(known(1)), asked), Ok(()));
            assert_eq!(names(&held), ["A", "C", "D", expected]);
            let last = Slot {
                term: bt::ITEM_NAME,
                within: vec![line(3)],
            };
            assert_eq!(held.read.contains_key(&last), expected == "-");
            // Deleting undone, it stands at its place again, and not twice.
            assert_eq!(undo(&mut held, &[0]).len(), 2);
            assert_eq!(names(&held), ["A", "B", "C", "D"]);
            assert_eq!(aside(&held), []);
        }
    }

    #[test]
    fn a_line_emptied_place_by_place_leaves_no_gap_either() {
        let mut held = held();
        assert_eq!(change(&mut held, &name(known(1)), Change::Remove), Ok(()));
        assert_eq!(names(&held), ["A", "C", "D"]);
        // A field emptied is shown still: its line stands.
        assert_eq!(change(&mut held, &name(known(2)), set("")), Ok(()));
        assert_eq!(names(&held), ["A", "-", "D"]);
    }

    /// A step names a line by the place it has now, and one that is gone by
    /// the place it would come back to.
    #[test]
    fn a_line_is_told_by_the_place_it_has_or_would_have() {
        let mut held = held();
        assert_eq!(delete(&mut held, known(1)), Ok(()));
        assert_eq!(delete(&mut held, known(2)), Ok(()));
        // A, D, then B and C, which are gone.
        let shown = |index| held.numbering.shown(&[line(index)])[0].index;
        assert_eq!([0, 1, 2, 3].map(shown), [0, 1, 1, 1]);
        let ids = |index| held.numbering.ids_of(&[line(index)])[0];
        assert_eq!([0, 1, 2, 3].map(ids), [Some(0), Some(3), None, None]);
        assert_eq!(held.numbering.ids_also_gone(&[line(2)]), [Some(1)]);
    }
}
