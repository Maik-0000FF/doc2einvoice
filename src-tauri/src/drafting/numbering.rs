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
//! | a place is demanded in a group that has none | shown as if one stood there,   |
//! |                                              | by the identifier it will have |
//! | an index without anything before one that    | stays: a line that was not     |
//! | stands, in the draft as it was read          | read is named as missing       |
//! | such an index is filled, and that undone     | it is without anything again   |
//!
//! The values, those set aside and the places added move with their
//! occurrence. The steps of the history name theirs by its identifier, and
//! find it whatever its index is: a step made before others were deleted is
//! undone at the place it was made at. No new occurrence gets an identifier a
//! step gave to one of its own ([`Numbering::keep_given`]), also while that
//! step is not made: each would take the other's for its own once both are.
//!
//! The count belongs to the open draft: a draft file holds the indexes alone,
//! and the count of the base of its history beside it, which the steps name
//! their occurrences by (`saved_history`).

use std::collections::{BTreeMap, BTreeSet};
use std::mem;

use doc2einvoice_model::{DraftSource, Occurrence, group_by_number};

use super::edit::{EditError, Slot, group_stands};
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

/// Occurrences named from outside by their identifiers; one without, as none
/// a step of the history keeps, by its index.
#[must_use]
pub fn path_named(named: &[Named]) -> IdPath {
    named
        .iter()
        .map(|each| (each.group, each.id.unwrap_or(each.index)))
        .collect()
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

/// The identifier the next occurrence of those counted together gets, by
/// them alone ([`Numbering::next_in`]): one past the largest given.
/// Identifiers are given once and never again, but not always in the order
/// the occurrences came: a change done again names the one it made, as it
/// made it.
///
/// | The identifiers given | The next |
/// |-----------------------|----------|
/// | none                  | 0        |
/// | 0, 1, 2               | 3        |
/// | 0, 4, 2               | 5        |
fn next_id(members: &[Member]) -> OccurrenceId {
    members
        .iter()
        .map(|member| member.id + 1)
        .max()
        .unwrap_or(0)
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

/// The largest identifier a count read from a draft file takes: far more
/// occurrences than a group ever has, and far from the end of the numbers,
/// so that the next one can always be given.
pub const LARGEST_ID: OccurrenceId = 1 << 30;

/// The occurrences of one group counted together, as a draft file keeps
/// them: the occurrences around them, the group, and each member by its
/// identifier with whether it is gone, in their order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountedGroup {
    /// The occurrences around them, outermost first.
    pub around: Vec<Occurrence>,
    /// The number of the business group.
    pub group: u16,
    /// Each by its identifier, with whether it is gone, in their order.
    pub members: Vec<(OccurrenceId, bool)>,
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
    /// The least identifier a new occurrence gets, by the path of those around
    /// it and its group: past every one a step of the history gave.
    given: BTreeMap<(IdPath, u16), OccurrenceId>,
    /// The occurrences the step being revised stands in, where they are not
    /// counted: a place demanded there is shown as the one of that step.
    revised: Option<IdPath>,
}

/// Occurrences by their groups and identifiers, the outermost first.
pub type IdPath = Vec<(u16, OccurrenceId)>;

/// The occurrences steps of the history stand in that are not counted now, by
/// the path of those around them and their group ([`Numbering::uncounted`]).
#[derive(Debug, Default)]
pub struct Uncounted(BTreeMap<(IdPath, u16), BTreeSet<OccurrenceId>>);

impl Uncounted {
    /// How many of those beside an occurrence have a lower identifier.
    fn before(&self, around: &[(u16, OccurrenceId)], group: u16, id: OccurrenceId) -> usize {
        self.0
            .get(&(around.to_vec(), group))
            .map_or(0, |ids| ids.range(..id).count())
    }
}

impl Numbering {
    /// Keeps the identifiers the steps of a history name occurrences by, given
    /// by their paths, from being given to another one: those they made, and
    /// those another step made, also where that step is deleted. The step that
    /// is left would take the other occurrence for the one it stood in.
    pub fn keep_given<'a>(&mut self, named: impl Iterator<Item = &'a IdPath>) {
        self.given.clear();
        for path in named {
            for (depth, (group, id)) in path.iter().enumerate() {
                let around = path[..depth].to_vec();
                let least = self.given.entry((around, *group)).or_default();
                *least = (*least).max(id + 1);
            }
        }
    }

    /// Those of the occurrences of the paths given that are not counted.
    #[must_use]
    pub fn uncounted<'a>(&self, paths: impl Iterator<Item = &'a IdPath>) -> Uncounted {
        let mut uncounted = Uncounted::default();
        for path in paths {
            let beside = self.beside_each(path);
            for (depth, ((group, id), members)) in path.iter().zip(beside).enumerate() {
                if members.iter().all(|member| member.id != *id) {
                    let around = path[..depth].to_vec();
                    uncounted.0.entry((around, *group)).or_default().insert(*id);
                }
            }
        }
        uncounted
    }

    /// The occurrences of a path as a step of the history is told at them. It
    /// is the table every step is told by; the identifiers are those of the
    /// path whatever the index is.
    ///
    /// | The occurrence                     | Its index, by which it is      | The number shown       |
    /// |                                    | told from all others           |                        |
    /// |------------------------------------|--------------------------------|------------------------|
    /// | stands                             | its own                        | its own                |
    /// | is gone                            | its own, behind those standing | that it would come      |
    /// |                                    |                                | back to                |
    /// | is not counted, as its step is not | behind all counted, in the     | that it would have if  |
    /// | made or was deleted                | order of the identifiers       | all of those were made |
    /// | within one not counted             | in the order of the            | the same               |
    /// |                                    | identifiers                    |                        |
    #[must_use]
    pub fn told(
        &self,
        path: &[(u16, OccurrenceId)],
        uncounted: &Uncounted,
    ) -> Vec<(Occurrence, usize)> {
        let beside = self.beside_each(path);
        path.iter()
            .zip(beside)
            .enumerate()
            .map(|(depth, ((group, id), members))| {
                let lower = members
                    .iter()
                    .filter(|member| !member.gone && member.id < *id)
                    .count();
                let found = members.iter().position(|member| member.id == *id);
                let (index, shown) = match found {
                    Some(index) if !members[index].gone => (index, index),
                    Some(index) => (index, lower),
                    None => {
                        let before = uncounted.before(&path[..depth], *group, *id);
                        (members.len() + before, lower + before)
                    }
                };
                let at = Occurrence {
                    group: *group,
                    index,
                };
                (at, shown)
            })
            .collect()
    }

    /// The place shown in the stead of one a step stands at, where that is in
    /// an occurrence not counted: where the invoice demands the group, its
    /// field is shown there empty, by the identifiers of the next one. None
    /// where the place itself is counted, standing or gone.
    #[must_use]
    pub fn in_stead_of(
        &self,
        path: &[(u16, OccurrenceId)],
    ) -> Option<Vec<(Occurrence, OccurrenceId)>> {
        if self.counts_path(path) {
            return None;
        }
        let within = self.within_of(path);
        let ids = self.ids_of(&within);
        Some(within.into_iter().zip(ids).collect())
    }

    /// Notes the occurrences the step being revised stands in, or that none is:
    /// where they are not counted, as the step that made them is not made or
    /// the step removes what it alone had set, the place demanded in their
    /// stead is the field of the step ([`Self::ids_of`]).
    pub fn show_revised(&mut self, path: Option<&IdPath>) {
        self.revised = path.filter(|path| !self.counts_path(path)).cloned();
    }

    /// The occurrences noted by [`Self::show_revised`].
    #[must_use]
    pub const fn revised(&self) -> Option<&IdPath> {
        self.revised.as_ref()
    }

    /// The identifier the next occurrence of a group gets within those around
    /// it: past the largest counted there, and past those given by a step.
    fn next_in(&self, around: &[Occurrence], group: u16) -> OccurrenceId {
        next_id(self.beside(around, group)).max(self.least_in(around, group))
    }

    fn least_in(&self, around: &[Occurrence], group: u16) -> OccurrenceId {
        if self.given.is_empty() {
            return 0;
        }
        let path = (self.path_of(around), group);
        self.given.get(&path).copied().unwrap_or_default()
    }

    /// Those counted together with each occurrence of a path. From one that is
    /// not counted on there are none within it: at the index it would get,
    /// another may stand.
    fn beside_each(&self, path: &[(u16, OccurrenceId)]) -> Vec<&[Member]> {
        let within = self.within_of(path);
        let mut counted = true;
        path.iter()
            .enumerate()
            .map(|(depth, (group, id))| {
                if !counted {
                    return &[][..];
                }
                let members = self.beside(&within[..depth], *group);
                counted = members.iter().any(|member| member.id == *id);
                members
            })
            .collect()
    }

    /// Whether a path leads into an occurrence that is counted and gone.
    #[must_use]
    pub fn is_gone(&self, path: &[(u16, OccurrenceId)]) -> bool {
        let beside = self.beside_each(path);
        path.iter()
            .zip(beside)
            .any(|((_, id), members)| members.iter().any(|member| member.id == *id && member.gone))
    }

    /// Whether every occurrence of a path is counted, also one gone.
    #[must_use]
    pub fn counts_path(&self, path: &[(u16, OccurrenceId)]) -> bool {
        let beside = self.beside_each(path);
        path.iter()
            .zip(beside)
            .all(|((_, id), members)| members.iter().any(|member| member.id == *id))
    }

    /// Whether a place named from outside is the one of a path.
    ///
    /// | The occurrence of the path  | Named by its | By that of     | By an identifier not   |
    /// |                             | identifier   | one counted    | counted yet, or by the |
    /// |                             |              |                | index alone            |
    /// |-----------------------------|--------------|----------------|------------------------|
    /// | stands                      | the same     | another        | the same at its index  |
    /// | is gone                     | the same     | another        | another: a new one     |
    /// |                             |              |                | comes where it was     |
    /// | is not counted, whatever    | the same     | another        | the same at the index  |
    /// | step made it                |              |                | a new one gets         |
    #[must_use]
    pub fn names(&self, named: &[Named], path: &[(u16, OccurrenceId)]) -> bool {
        let within = self.within_of(path);
        let beside = self.beside_each(path);
        named.len() == path.len()
            && named
                .iter()
                .zip(path)
                .enumerate()
                .all(|(depth, (each, at))| {
                    let members = beside[depth];
                    let counted = each
                        .id
                        .is_some_and(|id| members.iter().any(|member| member.id == id));
                    let gone = members
                        .iter()
                        .any(|member| member.id == at.1 && member.gone);
                    each.group == at.0
                        && (each.id == Some(at.1)
                            || (!counted && !gone && each.index == within[depth].index))
                })
    }

    /// The identifiers of the occurrences a place shown stands in, the
    /// outermost first.
    ///
    /// A place demanded in a group without an occurrence is shown before one
    /// is there: it has the identifier the next one gets, so that it is the
    /// same place once it is filled, and not one that is gone.
    ///
    /// | The occurrence                              | Its identifier        |
    /// |---------------------------------------------|-----------------------|
    /// | stands                                      | its own               |
    /// | holds nothing, the group never had one, and | 0, that of the first  |
    /// | no step names one                           |                       |
    /// | holds nothing, others of the group are gone | the next not given,   |
    /// | or named by a step, made or not             | past all of those     |
    /// | the next one, a step being revised stands   | that of the step's    |
    /// | in one not counted there                    |                       |
    /// | within one that holds nothing               | as of a group that    |
    /// |                                             | never had one         |
    #[must_use]
    pub fn ids_of(&self, within: &[Occurrence]) -> Vec<OccurrenceId> {
        let mut stands = true;
        let mut ids: IdPath = Vec::with_capacity(within.len());
        for (depth, at) in within.iter().enumerate() {
            // Behind those that stand; within one that holds nothing none do.
            let mut behind = at.index;
            let mut next = 0;
            if stands {
                let members = self.beside(&within[..depth], at.group);
                match members.get(at.index) {
                    Some(member) if !member.gone => {
                        ids.push((at.group, member.id));
                        continue;
                    }
                    _ => {
                        stands = false;
                        let standing = members.iter().filter(|member| !member.gone).count();
                        behind = at.index.saturating_sub(standing);
                        next = self.next_in(&within[..depth], at.group);
                    }
                }
            }
            let revised = self
                .revised
                .as_ref()
                .filter(|path| behind == 0 && path.starts_with(&ids))
                .and_then(|path| path.get(depth))
                .filter(|(group, _)| *group == at.group);
            ids.push((at.group, revised.map_or(next + behind, |(_, id)| *id)));
        }
        ids.into_iter().map(|(_, id)| id).collect()
    }

    /// Whether a place stands in occurrences none of which is gone.
    #[must_use]
    pub fn stands(&self, within: &[Occurrence]) -> bool {
        within.iter().enumerate().all(|(depth, at)| {
            let members = self.beside(&within[..depth], at.group);
            !members.get(at.index).is_some_and(|member| member.gone)
        })
    }

    /// The identifiers of the occurrences a place set aside or named by a step
    /// stands in, also where one is gone.
    #[must_use]
    pub fn ids_also_gone(&self, within: &[Occurrence]) -> Vec<OccurrenceId> {
        let depths = within.iter().enumerate();
        depths
            .map(|(depth, at)| {
                let members = self.beside(&within[..depth], at.group);
                members.get(at.index).map_or(at.index, |member| member.id)
            })
            .collect()
    }

    /// The occurrences a place stands in by the identifiers of each, the
    /// outermost first: the path of a place that stays the same whatever
    /// the index of its occurrences becomes.
    #[must_use]
    pub fn path_of(&self, within: &[Occurrence]) -> Vec<(u16, OccurrenceId)> {
        let ids = self.ids_also_gone(within);
        within.iter().map(|at| at.group).zip(ids).collect()
    }

    /// The occurrences of a path as they are counted now: each by the index
    /// of its identifier. One not counted, as one a step made that is not made
    /// now, is named by the index a new one would get, behind those that
    /// stand; those within it by the first index.
    ///
    /// | An occurrence of the path   | Its index                          |
    /// |-----------------------------|------------------------------------|
    /// | counted                     | that of its identifier             |
    /// | not counted                 | behind the last that stands        |
    /// | within one not counted      | 0                                  |
    #[must_use]
    pub fn within_of(&self, path: &[(u16, OccurrenceId)]) -> Vec<Occurrence> {
        let mut within: Vec<Occurrence> = Vec::with_capacity(path.len());
        let mut counted = true;
        for (group, id) in path {
            let members = self.beside(&within, *group);
            let found = members.iter().position(|member| member.id == *id);
            let index = match found {
                Some(index) if counted => index,
                _ if counted => {
                    counted = false;
                    members.iter().filter(|member| !member.gone).count()
                }
                _ => 0,
            };
            within.push(Occurrence {
                group: *group,
                index,
            });
        }
        within
    }

    /// Whether every occurrence a place stands in is counted, also one gone.
    #[must_use]
    pub fn counts(&self, within: &[Occurrence]) -> bool {
        within
            .iter()
            .enumerate()
            .all(|(depth, at)| at.index < self.beside(&within[..depth], at.group).len())
    }

    /// The identifiers of the occurrences a place is named by, as the count
    /// has them before a change, each with whether it was named by its index
    /// behind the last that stands: one named by its identifier where it is
    /// counted, one named by its index where that is counted; none for one
    /// not counted, which a change would make, and for those within it.
    #[must_use]
    pub fn named_ids(&self, named: &[Named]) -> Vec<Option<(OccurrenceId, bool)>> {
        let mut within: Vec<Occurrence> = Vec::new();
        let mut ids = Vec::with_capacity(named.len());
        let mut counted = true;
        for each in named {
            let members = self.beside(&within, each.group);
            let index = if counted {
                match each.id {
                    Some(id) => members.iter().position(|member| member.id == id),
                    None => (each.index < members.len()).then_some(each.index),
                }
            } else {
                None
            };
            if let Some(index) = index {
                let standing = members.iter().filter(|member| !member.gone).count();
                let behind = each.id.is_none() && index >= standing;
                ids.push(members.get(index).map(|member| (member.id, behind)));
                within.push(Occurrence {
                    group: each.group,
                    index,
                });
            } else {
                counted = false;
                ids.push(None);
            }
        }
        ids
    }

    /// A place a step named, made ready for the step to be made again: each
    /// occurrence by its identifier, as the step named it. One the count
    /// does not have yet, which the step itself made (`made` says so by its
    /// path), is named as the next one, those within it by their index.
    ///
    /// | An occurrence named                      | Made ready as                  |
    /// |------------------------------------------|--------------------------------|
    /// | counted, by its identifier               | that one                       |
    /// | not counted, made by the step            | the next one                   |
    /// | within one not counted                   | by its index alone             |
    /// | not counted, not made by the step        | none: the occurrence the step  |
    /// |                                          | was made in is not there       |
    /// | by its index alone                       | as it is                       |
    #[must_use]
    pub fn again(
        &self,
        named: &[Named],
        made: impl Fn(&[(u16, OccurrenceId)]) -> bool,
    ) -> Option<Vec<Named>> {
        let mut ready = Vec::with_capacity(named.len());
        let mut within: Vec<Occurrence> = Vec::new();
        let mut path: Vec<(u16, OccurrenceId)> = Vec::new();
        let mut new = false;
        for each in named {
            if let Some(id) = each.id {
                path.push((each.group, id));
            }
            if new {
                ready.push(Named { id: None, ..*each });
                continue;
            }
            let members = self.beside(&within, each.group);
            let known = each
                .id
                .and_then(|id| members.iter().position(|member| member.id == id));
            match (each.id, known) {
                (Some(_), None) if made(&path) => {
                    new = true;
                    ready.push(Named {
                        id: Some(self.next_in(&within, each.group)),
                        ..*each
                    });
                }
                (Some(_), None) => return None,
                (_, Some(index)) => {
                    ready.push(Named { index, ..*each });
                    within.push(Occurrence {
                        group: each.group,
                        index,
                    });
                }
                _ => {
                    ready.push(*each);
                    within.push(Occurrence {
                        group: each.group,
                        index: each.index,
                    });
                }
            }
        }
        Some(ready)
    }

    /// What got other indexes since the change at hand began.
    #[must_use]
    pub fn renumbered(&self) -> &[Renumbered] {
        &self.renumbered
    }

    /// The occurrences counted together, each group with its members in
    /// their order, as a draft file keeps them with the history of a draft.
    #[must_use]
    pub fn groups(&self) -> Vec<CountedGroup> {
        self.members
            .iter()
            .map(|(counted, members)| CountedGroup {
                around: counted.around.clone(),
                group: counted.group,
                members: members
                    .iter()
                    .map(|member| (member.id, member.gone))
                    .collect(),
            })
            .collect()
    }

    /// The count of the groups given, as a draft file keeps it; none where
    /// the groups cannot be a count.
    ///
    /// | The groups                                    | The count       |
    /// |-----------------------------------------------|-----------------|
    /// | each counted once, its identifiers unique,    | of them         |
    /// | those gone behind those that stand, every     |                 |
    /// | group known to the standard                   |                 |
    /// | a group counted twice                         | none            |
    /// | an identifier twice within a group            | none            |
    /// | one gone before one that stands               | none            |
    /// | more members, all groups together, than a      | none: counting  |
    /// | draft file may count                          | them would take |
    /// |                                               | all the time    |
    /// | a group, or one around it, the standard does  | none            |
    /// | not know                                      |                 |
    /// | an identifier, or an index around, past       | none: the next  |
    /// | [`LARGEST_ID`]                                | could not be    |
    /// |                                               | given           |
    #[must_use]
    pub fn of_groups(groups: Vec<CountedGroup>, source: DraftSource) -> Option<Self> {
        let mut members = BTreeMap::new();
        let mut counted_all: usize = 0;
        for CountedGroup {
            around,
            group,
            members: of_group,
        } in groups
        {
            let ids: BTreeSet<OccurrenceId> = of_group.iter().map(|(id, _)| *id).collect();
            let gone_before_standing = of_group.windows(2).any(|pair| pair[0].1 && !pair[1].1);
            counted_all = counted_all.saturating_add(of_group.len());
            let known = group_by_number(group).is_some()
                && around
                    .iter()
                    .all(|at| at.index <= LARGEST_ID && group_by_number(at.group).is_some());
            if !known
                || counted_all > most_occurrences(source)
                || ids.len() != of_group.len()
                || gone_before_standing
                || ids.last().is_some_and(|id| *id > LARGEST_ID)
            {
                return None;
            }
            let counted = Counted { around, group };
            let listed = of_group
                .into_iter()
                .map(|(id, gone)| Member { id, gone })
                .collect();
            if members.insert(counted, listed).is_some() {
                return None;
            }
        }
        Some(Self {
            members,
            ..Self::default()
        })
    }

    /// Whether the count fits a draft, as a count read from a draft file
    /// must fit the draft it is kept with: each occurrence the draft names is
    /// counted, those that stand as standing, and each group counted can stand
    /// where it is counted. One without anything that never went stays
    /// standing ([`settle`]), also once nothing stands behind it any more, so
    /// more may stand than the draft names.
    ///
    /// | The count                                      | Fits           |
    /// |------------------------------------------------|----------------|
    /// | as the draft names its occurrences, with gone  | yes            |
    /// | ones behind those it names                     |                |
    /// | an occurrence the draft names not counted      | no             |
    /// | one that stands in the draft, or one before    | no             |
    /// | it, counted as gone                            |                |
    /// | empty ones standing behind the last the draft  | yes            |
    /// | names                                          |                |
    /// | a group counted that holds nothing of the      | yes            |
    /// | draft, its members standing empty or gone      |                |
    /// | a group counted where it cannot stand          | no             |
    /// | a group counted within an occurrence that is   | no             |
    /// | not counted itself                             |                |
    #[must_use]
    pub fn fits<'a>(
        &self,
        standing: impl Iterator<Item = &'a [Occurrence]>,
        set_aside: impl Iterator<Item = &'a [Occurrence]>,
    ) -> bool {
        let mut counts = Counts::default();
        for within in standing {
            counts.add(within, true);
        }
        for within in set_aside {
            counts.add(within, false);
        }
        let named = counts.0.iter().all(|(counted, (all, stands))| {
            self.members.get(counted).is_some_and(|members| {
                members.len() >= *all
                    && members.iter().filter(|member| !member.gone).count() >= *stands
            })
        });
        let placed = self.members.keys().all(|counted| {
            let groups = counted.around.iter().map(|at| at.group);
            group_stands(counted.group, groups.chain([counted.group]))
                && self.counts(&counted.around)
        });
        named && placed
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

/// Every occurrence counted, also those gone, each by the identifiers of it
/// and of those around it.
#[must_use]
pub fn paths(numbering: &Numbering) -> BTreeSet<Vec<(u16, OccurrenceId)>> {
    numbering
        .members
        .iter()
        .flat_map(|(counted, members)| {
            let around = numbering.path_of(&counted.around);
            members.iter().map(move |member| {
                let mut path = around.clone();
                path.push((counted.group, member.id));
                path
            })
        })
        .collect()
}

/// Begins a change: counts every occurrence the draft names, and forgets what
/// was renumbered before.
pub fn begin(held: &mut Held) {
    cover(held);
    held.numbering.renumbered.clear();
}

/// The most occurrences a draft file read from pages may count, all groups
/// together. An invoice has far fewer; a damaged file could name one so far
/// behind the last that counting up to it would take all memory.
pub(super) const OCCURRENCES_LIMIT: usize = 100_000;

/// The same of a draft made from an e-invoice: one as large as is checked may
/// state several attributes for each of its tens of thousands of lines.
const INVOICE_OCCURRENCES_LIMIT: usize = 1_000_000;

/// The most occurrences the file of a draft may count that is made from
/// `source`.
pub(super) const fn most_occurrences(source: DraftSource) -> usize {
    match source {
        DraftSource::Pages => OCCURRENCES_LIMIT,
        DraftSource::Invoice => INVOICE_OCCURRENCES_LIMIT,
    }
}

/// Whether the occurrences named in a draft file can be counted.
///
/// | The file names                              | Can be counted |
/// |---------------------------------------------|----------------|
/// | the lines of an invoice, also with a gap    | yes            |
/// | an index as far behind as the limit         | no             |
/// | the largest index there is                  | no             |
/// | many groups, each far behind, that together | no             |
/// | go beyond the limit                         |                |
pub fn can_be_counted<'a>(
    named: impl Iterator<Item = &'a [Occurrence]>,
    source: DraftSource,
) -> bool {
    count_of(named) <= most_occurrences(source)
}

/// How many occurrences counting those named takes, all groups together.
pub(super) fn count_of<'a>(named: impl Iterator<Item = &'a [Occurrence]>) -> usize {
    let mut counts = Counts::default();
    for within in named {
        counts.add(within, true);
    }
    let all = counts.0.values().map(|(all, _)| *all);
    all.fold(0, usize::saturating_add)
}

/// How many occurrences are named of each group, and how many up to the last
/// that holds something.
#[derive(Default)]
struct Counts(BTreeMap<Counted, (usize, usize)>);

impl Counts {
    fn add(&mut self, within: &[Occurrence], stands: bool) {
        for (depth, at) in within.iter().enumerate() {
            let counted = Counted {
                around: within[..depth].to_vec(),
                group: at.group,
            };
            let (all, standing) = self.0.entry(counted).or_default();
            let count = at.index.saturating_add(1);
            *all = (*all).max(count);
            if stands {
                *standing = (*standing).max(count);
            }
        }
    }
}

/// The count of a draft with every occurrence it names. One not counted yet
/// behind the last that holds something is gone already: what was read in it
/// was set aside in the draft file.
#[must_use]
pub fn counted(held: &Held) -> Numbering {
    let mut counts = Counts::default();
    for entry in &held.draft.entries {
        counts.add(&entry.within, true);
    }
    for slot in &held.added {
        counts.add(&slot.within, true);
    }
    for slot in held.read.keys() {
        counts.add(&slot.within, false);
    }
    let mut numbering = held.numbering.clone();
    for (counted, (all, standing)) in counts.0 {
        let least = numbering.least_in(&counted.around, counted.group);
        let members = numbering.members.entry(counted).or_default();
        for index in members.len()..all {
            let id = next_id(members).max(least);
            members.push(Member {
                id,
                gone: index >= standing,
            });
        }
    }
    numbering
}

fn cover(held: &mut Held) {
    held.numbering = counted(held);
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
/// | the identifier the next one gets, as of a  | a new one,  | nothing there  | nothing     |
/// | place demanded where none stands           | the last    |                | there       |
/// | any other identifier no occurrence has     | refused     | refused        | refused     |
/// | an index before or at the last             | that one                                     |||
/// | an index behind the last, how far behind   | a new one,  | as one gone,   | that index  |
/// | does not matter                            | the last    | or that index  |             |
///
/// # Errors
///
/// Returns [`EditError::Gone`] where the table says refused, and
/// [`EditError::NothingThere`] where it says so. What was made ready for a
/// change that is then refused, the caller takes back.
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
        // Where the identifier named stands, if an occurrence has it.
        let known = each
            .id
            .and_then(|id| members.iter().position(|member| member.id == id));
        let next = each.id == Some(held.numbering.next_in(&counted.around, counted.group));
        let index = match (each.id, known) {
            (_, Some(index)) => index,
            (Some(_), None) if next && meant != Meant::Filled => {
                return Err(EditError::NothingThere);
            }
            (Some(_), None) if next => counts,
            (Some(_), None) => return Err(EditError::Gone),
            (None, None) => each.index,
        };
        let index = if index < standing {
            index
        } else {
            match meant {
                Meant::Filled | Meant::TakenOut if known.is_some() => {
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

/// Puts a new occurrence at an index, those from there on one further, with
/// the next identifier.
fn insert(held: &mut Held, counted: &Counted, at: usize) {
    let members = held.numbering.beside(&counted.around, counted.group);
    let count = members.len();
    let id = held.numbering.next_in(&counted.around, counted.group);
    let to = (0..count).map(|old| old + usize::from(old >= at)).collect();
    renumber(
        held,
        Renumbered {
            counted: counted.clone(),
            to,
        },
    );
    let members = held.numbering.members.entry(counted.clone()).or_default();
    let new = Member { id, gone: false };
    members.insert(at.min(count), new);
}

/// Gives the occurrence a place stands in, its innermost, the identifier a
/// change made it with, so that the change done again in another order finds
/// the occurrence it made, not the one made first. Those counted together
/// are put in the order of their identifiers again.
///
/// | The occurrence named                      | Afterwards                       |
/// |-------------------------------------------|----------------------------------|
/// | stands, the identifier no other has       | has it, put in order by it       |
/// | has that identifier already               | as it was                        |
/// | stands, another has the identifier        | as it was: refused               |
/// | is not counted                            | as it was: refused               |
/// | names no occurrence (`within` is empty)   | as it was: refused               |
///
/// Returns whether it has the identifier afterwards.
pub fn identify(held: &mut Held, within: &[Occurrence], id: OccurrenceId) -> bool {
    let Some((at, around)) = within.split_last() else {
        return false;
    };
    let counted = Counted {
        around: around.to_vec(),
        group: at.group,
    };
    let Some(members) = held.numbering.members.get_mut(&counted) else {
        return false;
    };
    let Some(own) = members.get(at.index).map(|member| member.id) else {
        return false;
    };
    if own == id {
        return true;
    }
    if members.iter().any(|member| member.id == id) {
        return false;
    }
    if let Some(member) = members.get_mut(at.index) {
        member.id = id;
    }
    put_in_order(held, counted);
    true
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
/// something stands where its identifier says. One that held nothing before
/// either, as an index without anything in the draft as it was read, stays.
pub fn settle(held: &mut Held, stood: &BTreeSet<Vec<Occurrence>>) {
    cover(held);
    let stands = Content::of(held).occurrences();
    for (counted, members) in &mut held.numbering.members {
        for (index, member) in members.iter_mut().enumerate() {
            let named = counted.at(index);
            if stands.contains(&named) {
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

/// Names every place of the draft as it is named from now on. Its history
/// names its places by identifiers.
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
    held.numbering.renumbered.push(renumbered);
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use doc2einvoice_model::{Draft, DraftSource, Entry, Occurrence, Origin, bg, bt};

    use super::{
        INVOICE_OCCURRENCES_LIMIT, Named, OCCURRENCES_LIMIT, Uncounted, can_be_counted, counted,
        identify,
    };
    use crate::drafting::edit::{Change, EditError, NamedGroup, NamedPlace, Slot};
    use crate::drafting::history::{Input, dependents, record, suppress};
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
        record(
            held,
            Input::Change {
                place: place.clone(),
                change,
            },
        )
    }

    fn delete(held: &mut Held, line: Named) -> Result<(), EditError> {
        let group = NamedGroup {
            group: bg::LINE,
            within: vec![line],
        };
        record(held, Input::Discard(group))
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
        suppress(&mut held, &[0], true);
        assert_eq!(names(&held), ["B", "C"]);
        suppress(&mut held, &[2], true);
        suppress(&mut held, &[1], true);
        assert_eq!(names(&held), ["A", "B", "C", "D"]);
        assert_eq!(aside(&held), []);
    }

    /// The identifier a line is given by a change done again in another
    /// order: it keeps it, the lines stand in the order of their
    /// identifiers, and the next new line gets one past the largest.
    #[test]
    fn a_line_takes_the_identifier_it_is_given() {
        let mut held = held();
        assert_eq!(change(&mut held, &name(new(4)), Change::Add), Ok(()));
        let fifth = [line(4)];
        assert!(identify(&mut held, &fifth, 9));
        assert_eq!(held.numbering.ids_of(&fifth), [9]);
        // One that has it already, one taken by another, one not counted.
        assert!(identify(&mut held, &fifth, 9));
        assert!(!identify(&mut held, &fifth, 2));
        assert!(!identify(&mut held, &[line(7)], 12));
        assert!(!identify(&mut held, &[], 12));
        assert_eq!(held.numbering.ids_of(&fifth), [9]);
        // The next new line gets one past the largest.
        assert_eq!(change(&mut held, &name(new(5)), Change::Add), Ok(()));
        assert_eq!(held.numbering.ids_of(&[line(5)]), [10]);
        // Given a smaller one than another line, it stands before it.
        let sixth = [line(5)];
        assert!(identify(&mut held, &sixth, 5));
        assert_eq!(held.numbering.ids_of(&[line(4)]), [5]);
        assert_eq!(held.numbering.ids_of(&[line(5)]), [9]);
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
        let outcome = record(&mut held, Input::Add(places.to_vec()));
        assert_eq!(outcome, Ok(()));
        let added: Vec<Slot> = held.added.iter().cloned().collect();
        assert!(added.iter().all(|slot| slot.within == [line(2)]));
        assert_eq!(added.len(), places.len());
        assert_eq!(aside(&held), [(3, "B".to_owned()), (4, "D".to_owned())]);
        // The lines deleted come back before it, where they were.
        suppress(&mut held, &[0], true);
        suppress(&mut held, &[1], true);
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
            let along = dependents(&held, &[0]);
            assert_eq!(along.len(), 1);
            suppress(&mut held, &[0, along[0]], true);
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
        let numbering = &held.numbering;
        let shown = |index| {
            let path = numbering.path_of(&[line(index)]);
            numbering.told(&path, &Uncounted::default())[0].1
        };
        assert_eq!([0, 1, 2, 3].map(shown), [0, 1, 1, 1]);
        // One shown where none stands is the next, none of those gone.
        let ids = |index| held.numbering.ids_of(&[line(index)])[0];
        assert_eq!([0, 1, 2].map(ids), [0, 3, 4]);
        assert_eq!(held.numbering.ids_also_gone(&[line(2)]), [1]);
        let stands = |index| held.numbering.stands(&[line(index)]);
        assert_eq!([0, 1, 2, 3].map(stands), [true, true, false, false]);
    }

    /// A place shown in a group that has no occurrence, as the account of a
    /// credit transfer, is filled by the identifier it was shown with, and is
    /// the same place from then on; also where one was deleted before.
    #[test]
    fn a_place_shown_where_none_stands_is_filled_as_it_was_named() {
        let account = [Occurrence {
            group: bg::CREDIT_TRANSFER,
            index: 0,
        }];
        let place = |held: &Held| NamedPlace {
            term: bt::PAYMENT_ACCOUNT_IDENTIFIER,
            within: vec![Named {
                id: Some(counted(held).ids_of(&account)[0]),
                ..Named::from(account[0])
            }],
        };
        let mut held = held();
        for expected in [0, 1] {
            let shown = place(&held);
            assert_eq!(shown.within[0].id, Some(expected));
            for nothing in [Change::Remove, Change::Restore] {
                assert_eq!(
                    change(&mut held, &shown, nothing),
                    Err(EditError::NothingThere)
                );
            }
            assert_eq!(change(&mut held, &shown, set("DE1")), Ok(()));
            assert_eq!(place(&held), shown);
            assert_eq!(change(&mut held, &shown, set("DE2")), Ok(()));
            let group = NamedGroup {
                group: bg::CREDIT_TRANSFER,
                within: shown.within,
            };
            let outcome = record(&mut held, Input::Discard(group));
            assert_eq!(outcome, Ok(()));
        }
    }

    // The table of can_be_counted, row by row.
    #[test]
    fn only_so_many_occurrences_can_be_counted() {
        let can = |indexes: &[usize]| {
            let named: Vec<[Occurrence; 1]> = indexes.iter().map(|index| [line(*index)]).collect();
            can_be_counted(
                named.iter().map(<[Occurrence; 1]>::as_slice),
                DraftSource::Pages,
            )
        };
        assert!(can(&[0, 1, 5]));
        assert!(can(&[OCCURRENCES_LIMIT - 1]));
        assert!(!can(&[OCCURRENCES_LIMIT]));
        assert!(!can(&[usize::MAX]));
        let many: Vec<[Occurrence; 2]> = (0..3)
            .map(|index| {
                let last = Occurrence {
                    group: bg::LINE_ALLOWANCE,
                    index: OCCURRENCES_LIMIT / 2,
                };
                [line(index), last]
            })
            .collect();
        assert!(!can_be_counted(
            many.iter().map(<[Occurrence; 2]>::as_slice),
            DraftSource::Pages
        ));
        // Of an e-invoice, more of them.
        let of_invoice = |index: usize| {
            can_be_counted(
                std::iter::once([line(index)].as_slice()),
                DraftSource::Invoice,
            )
        };
        assert!(of_invoice(OCCURRENCES_LIMIT));
        assert!(!of_invoice(INVOICE_OCCURRENCES_LIMIT));
    }
}
