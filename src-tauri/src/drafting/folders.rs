// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The folders of the history of a draft: how its steps are put together to
//! be looked at. They change nothing of what the steps make.
//!
//! A folder holds steps that follow one another, and other folders among
//! them. One that holds no step any more is gone.
//!
//! | Done to the steps                        | The folders                     |
//! |------------------------------------------|---------------------------------|
//! | one goes in between two of a folder      | it goes into that folder        |
//! | one goes in at the edge of a folder      | it stays outside, unless it is  |
//! |                                          | put into it                     |
//! | one is moved or deleted                  | it leaves its folder            |
//! | the last of a folder leaves it           | the folder is gone              |

use std::collections::{BTreeMap, BTreeSet};

use super::history::STEPS_LIMIT;

/// What names a folder in its history; counted with the steps, so that none
/// is given twice.
pub type FolderId = u64;

/// The longest name of a folder or a step, in characters.
pub const NAME_LIMIT: usize = 128;

/// The most folders of a history: as many as steps are kept, far more than
/// anyone makes.
pub const FOLDERS_LIMIT: usize = STEPS_LIMIT;

/// A folder of steps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    /// What names it.
    pub id: FolderId,
    /// Its name, as the user reads it.
    pub name: String,
    /// The folder it lies in; none for one that lies in no other.
    pub parent: Option<FolderId>,
}

/// Why steps were not put into a new folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupRefusal {
    /// They do not follow one another, or there are none.
    Apart,
    /// The steps left in another folder would not follow one another.
    Splits(FolderId),
}

/// A name as it is kept: without the space around it, none where nothing is
/// left, cut at [`NAME_LIMIT`].
#[must_use]
pub fn name_of(text: &str) -> Option<String> {
    let name: String = text.trim().chars().take(NAME_LIMIT).collect();
    let name = name.trim_end();
    (!name.is_empty()).then(|| name.to_owned())
}

/// The folders of a history, with the folder each step lies in, in the order
/// of the steps.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Layout {
    /// The folders, in the order they were made.
    pub folders: Vec<Folder>,
    /// The innermost folder of each step; none for one outside.
    pub places: Vec<Option<FolderId>>,
}

/// The steps of a folder: the first, the last, and how many there are.
type Run = (usize, usize, usize);

impl Layout {
    /// The folders around a place, the innermost first; one met a second time
    /// ends it, as a damaged file may name a loop.
    fn around(&self, place: Option<FolderId>) -> Vec<FolderId> {
        let parents: BTreeMap<FolderId, Option<FolderId>> = self.parents();
        around(&parents, place)
    }

    fn parents(&self) -> BTreeMap<FolderId, Option<FolderId>> {
        self.folders
            .iter()
            .map(|folder| (folder.id, folder.parent))
            .collect()
    }

    /// The steps of each folder, those of the folders in it among them.
    fn runs(&self) -> BTreeMap<FolderId, Run> {
        let parents = self.parents();
        let mut runs: BTreeMap<FolderId, Run> = BTreeMap::new();
        for (at, place) in self.places.iter().enumerate() {
            for folder in around(&parents, *place) {
                let run = runs.entry(folder).or_insert((at, at, 0));
                *run = (run.0, at, run.2 + 1);
            }
        }
        runs
    }

    /// The first folder whose steps do not follow one another.
    #[must_use]
    pub fn split(&self) -> Option<FolderId> {
        let runs = self.runs();
        self.folders.iter().map(|folder| folder.id).find(|id| {
            runs.get(id)
                .is_some_and(|(first, last, count)| last - first + 1 != *count)
        })
    }

    /// The innermost folder that holds the steps on both sides of a slot: a
    /// step put there lies in it.
    #[must_use]
    pub fn between(&self, slot: usize) -> Option<FolderId> {
        let before = slot
            .checked_sub(1)
            .and_then(|at| self.places.get(at))
            .copied()
            .flatten();
        let after = self.around(self.places.get(slot).copied().flatten());
        self.around(before)
            .into_iter()
            .find(|folder| after.contains(folder))
    }

    /// Takes the folders without a step away.
    pub fn prune(&mut self) {
        let runs = self.runs();
        self.folders.retain(|folder| runs.contains_key(&folder.id));
    }

    /// Puts the steps at the places given into a new folder. It lies in the
    /// innermost folder that holds them all; a folder all of whose steps are
    /// among them goes into it whole.
    ///
    /// | The steps                               | Afterwards                      |
    /// |-----------------------------------------|---------------------------------|
    /// | follow one another                      | in the new folder               |
    /// | all of a folder, and others beside it   | that folder in the new one      |
    /// | exactly those of a folder               | the new folder in that one      |
    /// | some at the edge of a folder, and others| out of that one, in the new one |
    /// | beside it                               |                                 |
    /// | do not follow one another, or none      | refused: apart                  |
    /// | some in the middle of a folder, and     | refused: that folder would be   |
    /// | others beside it                        | split                           |
    ///
    /// # Errors
    ///
    /// Returns why not; nothing is changed then.
    pub fn group(
        &mut self,
        id: FolderId,
        name: String,
        chosen: &[usize],
    ) -> Result<(), GroupRefusal> {
        let chosen: BTreeSet<usize> = chosen
            .iter()
            .copied()
            .filter(|at| *at < self.places.len())
            .collect();
        let (Some(first), Some(last)) = (chosen.first(), chosen.last()) else {
            return Err(GroupRefusal::Apart);
        };
        if last - first + 1 != chosen.len() {
            return Err(GroupRefusal::Apart);
        }
        let shared = chosen
            .iter()
            .map(|at| self.around(self.places[*at]))
            .reduce(|shared, own| {
                shared
                    .into_iter()
                    .filter(|folder| own.contains(folder))
                    .collect()
            })
            .unwrap_or_default();
        let parent = shared.first().copied();
        let runs = self.runs();
        // Those that go into it whole: below the parent, with every step chosen.
        let whole: BTreeSet<FolderId> = runs
            .iter()
            .filter(|(folder, (start, end, _))| {
                !shared.contains(folder) && chosen.contains(start) && chosen.contains(end)
            })
            .map(|(folder, _)| *folder)
            .collect();
        let mut next = self.clone();
        for folder in &mut next.folders {
            let nested = folder.parent.is_some_and(|parent| whole.contains(&parent));
            if whole.contains(&folder.id) && !nested {
                folder.parent = Some(id);
            }
        }
        for at in &chosen {
            let place = &mut next.places[*at];
            if place.is_none_or(|place| !whole.contains(&place)) {
                *place = Some(id);
            }
        }
        next.folders.push(Folder { id, name, parent });
        next.prune();
        if let Some(split) = next.split() {
            return Err(GroupRefusal::Splits(split));
        }
        *self = next;
        Ok(())
    }

    /// Takes a folder away and leaves what it holds where it lay. Returns
    /// whether there was one.
    pub fn ungroup(&mut self, id: FolderId) -> bool {
        let Some(at) = self.folders.iter().position(|folder| folder.id == id) else {
            return false;
        };
        let parent = self.folders.remove(at).parent;
        for folder in &mut self.folders {
            if folder.parent == Some(id) {
                folder.parent = parent;
            }
        }
        for place in &mut self.places {
            if *place == Some(id) {
                *place = parent;
            }
        }
        true
    }

    /// Whether the parts read from a file can be the folders of a history.
    ///
    /// | The folders                                  | Sound |
    /// |----------------------------------------------|-------|
    /// | each named once, with a name, in one that is | yes   |
    /// | there or in none, with steps in a row        |       |
    /// | none                                         | yes   |
    /// | one named twice, or without a name           | no    |
    /// | one in another that is not there, in itself, | no    |
    /// | or in a loop of them                         |       |
    /// | a step in one that is not there              | no    |
    /// | one without a step, or with steps apart      | no    |
    /// | more than [`FOLDERS_LIMIT`]: asked first, as  | no    |
    /// | going through them all could take minutes    |       |
    #[must_use]
    pub fn is_sound(&self) -> bool {
        if self.folders.len() > FOLDERS_LIMIT {
            return false;
        }
        let parents = self.parents();
        let ends = |folder: &Folder| {
            around(&parents, Some(folder.id))
                .last()
                .is_some_and(|outermost| parents.get(outermost) == Some(&None))
        };
        parents.len() == self.folders.len()
            && self
                .folders
                .iter()
                .all(|folder| name_of(&folder.name).as_ref() == Some(&folder.name) && ends(folder))
            && self
                .places
                .iter()
                .flatten()
                .all(|place| parents.contains_key(place))
            && self.runs().len() == self.folders.len()
            && self.split().is_none()
    }
}

/// The folders around a place by their parents, the innermost first; one that
/// is not there, or met a second time, ends it.
fn around(
    parents: &BTreeMap<FolderId, Option<FolderId>>,
    place: Option<FolderId>,
) -> Vec<FolderId> {
    let mut met = Vec::new();
    let mut seen = BTreeSet::new();
    let mut at = place;
    while let Some(id) = at.filter(|id| parents.contains_key(id)) {
        if !seen.insert(id) {
            break;
        }
        met.push(id);
        at = parents.get(&id).copied().flatten();
    }
    met
}

#[cfg(test)]
mod tests {
    use super::{FOLDERS_LIMIT, Folder, FolderId, GroupRefusal, Layout, NAME_LIMIT, name_of};

    fn folder(id: FolderId, parent: Option<FolderId>) -> Folder {
        Folder {
            id,
            name: format!("F{id}"),
            parent,
        }
    }

    /// Steps in the folders given, 0 for none; each folder with its parent.
    fn layout(folders: &[(FolderId, Option<FolderId>)], places: &[FolderId]) -> Layout {
        Layout {
            folders: folders
                .iter()
                .map(|(id, parent)| folder(*id, *parent))
                .collect(),
            places: places.iter().map(|id| (*id != 0).then_some(*id)).collect(),
        }
    }

    fn grouped(layout: &Layout, chosen: &[usize]) -> Result<Layout, GroupRefusal> {
        let mut next = layout.clone();
        next.group(9, "F9".to_owned(), chosen).map(|()| next)
    }

    // The table of `group`, row by row.
    #[test]
    fn steps_that_follow_one_another_go_into_a_new_folder() {
        let plain = layout(&[], &[0, 0, 0, 0]);
        assert_eq!(
            grouped(&plain, &[1, 2]),
            Ok(layout(&[(9, None)], &[0, 9, 9, 0]))
        );
        assert_eq!(
            grouped(&plain, &[2]),
            Ok(layout(&[(9, None)], &[0, 0, 9, 0]))
        );
        assert_eq!(grouped(&plain, &[1, 3]), Err(GroupRefusal::Apart));
        assert_eq!(grouped(&plain, &[]), Err(GroupRefusal::Apart));
        assert_eq!(grouped(&plain, &[7]), Err(GroupRefusal::Apart));

        let one = layout(&[(1, None)], &[0, 1, 1, 1, 0]);
        // Inside it, and exactly it.
        assert_eq!(
            grouped(&one, &[2]),
            Ok(layout(&[(1, None), (9, Some(1))], &[0, 1, 9, 1, 0]))
        );
        assert_eq!(
            grouped(&one, &[1, 2, 3]),
            Ok(layout(&[(1, None), (9, Some(1))], &[0, 9, 9, 9, 0]))
        );
        // The whole of it with one beside it, and its edge alone.
        assert_eq!(
            grouped(&one, &[0, 1, 2, 3]),
            Ok(layout(&[(1, Some(9)), (9, None)], &[9, 1, 1, 1, 0]))
        );
        assert_eq!(
            grouped(&one, &[3, 4]),
            Ok(layout(&[(1, None), (9, None)], &[0, 1, 1, 9, 9]))
        );
    }

    #[test]
    fn a_folder_within_goes_along_with_the_one_around_it() {
        let nested = layout(&[(1, None), (2, Some(1))], &[1, 2, 2, 0]);
        assert_eq!(
            grouped(&nested, &[0, 1, 2, 3]),
            Ok(layout(
                &[(1, Some(9)), (2, Some(1)), (9, None)],
                &[1, 2, 2, 9]
            ))
        );
        // The inner one whole, the outer one in part: only the inner goes.
        assert_eq!(
            grouped(&nested, &[1, 2, 3]),
            Ok(layout(&[(1, None), (2, Some(9)), (9, None)], &[1, 2, 2, 9]))
        );
    }

    #[test]
    fn no_choice_that_leaves_a_folder_apart_is_made() {
        // The steps of 1 lie around those of 2, which lies beside it: only a
        // damaged file has it so, and it stays as it is.
        let apart = layout(&[(1, None)], &[1, 0, 1]);
        assert_eq!(apart.split(), Some(1));
        assert_eq!(grouped(&apart, &[1]), Err(GroupRefusal::Splits(1)));
        assert!(!apart.is_sound());
    }

    #[test]
    fn a_folder_taken_away_leaves_what_it_held() {
        let mut nested = layout(&[(1, None), (2, Some(1)), (3, Some(2))], &[1, 2, 3, 0]);
        assert!(nested.ungroup(2));
        assert_eq!(nested, layout(&[(1, None), (3, Some(1))], &[1, 1, 3, 0]));
        assert!(!nested.ungroup(2));
    }

    #[test]
    fn a_slot_lies_in_the_folder_around_it() {
        let nested = layout(&[(1, None), (2, Some(1))], &[0, 1, 2, 2, 1, 0]);
        let between: Vec<_> = (0..=6).map(|slot| nested.between(slot)).collect();
        assert_eq!(between, [None, None, Some(1), Some(2), Some(1), None, None]);
    }

    #[test]
    fn a_folder_without_a_step_goes() {
        let mut left = layout(&[(1, None), (2, Some(1)), (3, None)], &[2, 0]);
        left.prune();
        assert_eq!(left, layout(&[(1, None), (2, Some(1))], &[2, 0]));
    }

    // The table of `is_sound`, row by row.
    #[test]
    fn only_folders_that_can_be_are_taken_from_a_file() {
        assert!(layout(&[], &[0, 0]).is_sound());
        assert!(layout(&[(1, None), (2, Some(1))], &[1, 2, 0]).is_sound());
        assert!(!layout(&[(1, None), (1, None)], &[1]).is_sound());
        assert!(!layout(&[(1, Some(7))], &[1]).is_sound());
        assert!(!layout(&[(1, Some(1))], &[1]).is_sound());
        assert!(!layout(&[(1, Some(2)), (2, Some(1))], &[1, 2]).is_sound());
        assert!(!layout(&[(1, None)], &[1, 5]).is_sound());
        assert!(!layout(&[(1, None)], &[0]).is_sound());
        assert!(!layout(&[(1, None)], &[1, 0, 1]).is_sound());
        // Each in the one before: as many as are kept, and one more.
        for (count, sound) in [(FOLDERS_LIMIT, true), (FOLDERS_LIMIT + 1, false)] {
            let nested: Vec<(FolderId, Option<FolderId>)> = (1..)
                .take(count)
                .map(|id: FolderId| (id, (id > 1).then(|| id - 1)))
                .collect();
            let innermost = nested.last().map_or(0, |(id, _)| *id);
            assert_eq!(layout(&nested, &[innermost]).is_sound(), sound, "{count}");
        }
        let mut unnamed = layout(&[(1, None)], &[1]);
        unnamed.folders[0].name = "  ".to_owned();
        assert!(!unnamed.is_sound());
    }

    #[test]
    fn a_name_is_kept_without_the_space_around_it() {
        assert_eq!(name_of("  Lines "), Some("Lines".to_owned()));
        assert_eq!(name_of("   "), None);
        assert_eq!(name_of(""), None);
        let long = "ä".repeat(NAME_LIMIT + 5);
        assert_eq!(
            name_of(&long).map(|name| name.chars().count()),
            Some(NAME_LIMIT)
        );
    }
}
