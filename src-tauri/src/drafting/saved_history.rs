// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The history of a draft as its draft file keeps it (`history.json`): the
//! draft before the first step kept, every step in its order with what it
//! asked for and what it did, where the marker stands, and the identifier
//! the next step gets. What is worked out of them (the states kept on the
//! way, the steps that could not be made) is worked out again when the
//! draft is opened, and the actions that can be taken back belong to the
//! open draft alone.
//!
//! The entry has a version of its own, so that a history a later program
//! wrote is told from a damaged one. Either is left out, and the draft
//! opens with the values it was saved with.
//!
//! | The entry                                    | Read                      |
//! |----------------------------------------------|---------------------------|
//! | of this version, every part sound            | the history               |
//! | of a later version                           | left out: newer           |
//! | not of this form, or a part that cannot be   | left out: damaged         |
//! | (a place the standard does not let stand, a  |                           |
//! | count that cannot be, a step named twice, a  |                           |
//! | tax law this version does not know, an index |                           |
//! | or identifier too large to count on from)    |                           |
//! | folders of steps that cannot be              | the history, without any  |
//! |                                              | folder                    |

use std::collections::BTreeSet;

use doc2einvoice_model::{
    Draft, DraftSource, Occurrence, group_by_number, stands_at, term_by_number,
};
use serde::{Deserialize, Serialize};

use super::edit::{Change, GroupAt, NamedGroup, NamedPlace, Slot, group_stands};
use super::folders::{Folder, name_of};
use super::history::{Did, History, Input, Kept, State, Step, Touched};
use super::numbering::{CountedGroup, LARGEST_ID, Named, Numbering, can_be_counted};
use super::saved::{
    SavedEntry, SavedOccurrence, SavedRead, SavedScheme, SavedSlot, chosen_tax_law,
    into_occurrences, into_reads, is_sound, json_of, kept_law, known, occurrences_of, reads_of,
    saved_tax_law,
};
use crate::checking::outcome::ProfileKind;

/// The version of the entry written now.
pub const VERSION: u32 = 1;

/// Why the history a draft file kept was left out. The note of a backup keeps
/// it, so that it is still told of a draft recovered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HistoryDropped {
    /// It is not of the form this version writes, or a part of it cannot
    /// be.
    Damaged,
    /// A later program wrote it, in a version this one does not know.
    Newer {
        /// The version the entry states.
        version: u64,
    },
    /// It is larger than an entry is read.
    TooLarge,
    /// Made again, it did not end where the values saved stand: those win.
    Differs,
}

/// The entry written for a history of a draft made from `source`.
///
/// # Errors
///
/// Returns an error where it cannot be written as JSON.
pub(super) fn write(kept: &Kept<'_>, source: DraftSource) -> std::io::Result<Vec<u8>> {
    let saved = SavedHistory {
        version: VERSION,
        base: SavedBase::of(kept.base),
        steps: kept.steps.iter().map(|step| SavedStep::of(step)).collect(),
        marker: kept.marker,
        folders: (!kept.folders.is_empty()).then(|| {
            kept.folders
                .iter()
                .map(|folder| SavedFolder {
                    id: folder.id,
                    name: folder.name.clone(),
                    parent: folder.parent,
                })
                .collect()
        }),
        next: kept.next,
    };
    json_of(&saved, source)
}

/// The history an entry keeps, not made of the draft yet; why it is left
/// out where it cannot be taken.
///
/// | The entry                                  | Read                     |
/// |--------------------------------------------|--------------------------|
/// | of this version, every part sound          | the history              |
/// | stating any whole number past this version | newer                    |
/// | stating an earlier version, which none was  | damaged                  |
/// | written in                                 |                          |
/// | not JSON, or no whole number as version    | damaged                  |
/// | a part that cannot be                      | damaged                  |
/// | its places, with those of the base, more   | damaged: counting them   |
/// | occurrences than a draft file may count    | would take all memory    |
/// | of a draft read from pages, a value in it  | damaged                  |
/// | from an e-invoice                          |                          |
///
/// # Errors
///
/// Returns [`HistoryDropped::Newer`] for an entry of a later version, and
/// [`HistoryDropped::Damaged`] for one that cannot be taken.
pub(super) fn read(bytes: &[u8], source: DraftSource) -> Result<History, HistoryDropped> {
    let stated: Versioned = serde_json::from_slice(bytes).map_err(|_| HistoryDropped::Damaged)?;
    if stated.version > u64::from(VERSION) {
        return Err(HistoryDropped::Newer {
            version: stated.version,
        });
    }
    if stated.version != u64::from(VERSION) {
        return Err(HistoryDropped::Damaged);
    }
    let saved: SavedHistory = serde_json::from_slice(bytes).map_err(|_| HistoryDropped::Damaged)?;
    let base = saved
        .base
        .into_state(source)
        .ok_or(HistoryDropped::Damaged)?;
    let steps = saved
        .steps
        .into_iter()
        .map(SavedStep::into_step)
        .collect::<Option<Vec<_>>>()
        .ok_or(HistoryDropped::Damaged)?;
    let places = places_named(&base, &steps);
    if !can_be_counted(places.iter().map(Vec::as_slice)) {
        return Err(HistoryDropped::Damaged);
    }
    let folders = saved
        .folders
        .unwrap_or_default()
        .into_iter()
        .map(|folder| Folder {
            id: folder.id,
            name: folder.name,
            parent: folder.parent,
        })
        .collect();
    History::of_kept(base, steps, saved.marker, folders, saved.next).ok_or(HistoryDropped::Damaged)
}

/// Every place the base and the steps name, by the indexes of its
/// occurrences: what making the steps may count.
fn places_named(base: &State, steps: &[Step]) -> Vec<Vec<Occurrence>> {
    let by_index = |within: &[Named]| -> Vec<Occurrence> {
        within
            .iter()
            .map(|named| Occurrence {
                group: named.group,
                index: named.index,
            })
            .collect()
    };
    let mut places: Vec<Vec<Occurrence>> = base
        .draft
        .entries
        .iter()
        .map(|entry| entry.within.clone())
        .chain(base.read.keys().map(|slot| slot.within.clone()))
        .chain(base.added.iter().map(|slot| slot.within.clone()))
        .collect();
    for step in steps {
        match &step.input {
            Input::Change { place, .. } => places.push(by_index(&place.within)),
            Input::Add(added) => places.extend(added.iter().map(|place| by_index(&place.within))),
            Input::Discard(group) => places.push(by_index(&group.within)),
            Input::Profile(_) | Input::TaxLaw(_) => {}
        }
        match &step.did {
            Did::Set(slot) | Did::Emptied(slot) | Did::Removed(slot) | Did::Restored(slot) => {
                places.push(slot.within.clone());
            }
            Did::Added(slots) => places.extend(slots.iter().map(|slot| slot.within.clone())),
            Did::Discarded(group) => places.push(group.within.clone()),
            Did::Standard | Did::TaxLaw => {}
        }
    }
    places
}

/// The version an entry states, read before the rest.
#[derive(Debug, Deserialize)]
struct Versioned {
    version: u64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedHistory {
    version: u32,
    base: SavedBase,
    steps: Vec<SavedStep>,
    marker: usize,
    /// None in a history without any, or of a form this program does not know.
    #[serde(
        default,
        deserialize_with = "known",
        skip_serializing_if = "Option::is_none"
    )]
    folders: Option<Vec<SavedFolder>>,
    next: u64,
}

/// A folder of steps; folders that cannot be are left out alone, as they
/// change no value.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedFolder {
    id: u64,
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    parent: Option<u64>,
}

/// The draft before the first step kept.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedBase {
    entries: Vec<SavedEntry>,
    read: Vec<SavedRead>,
    added: Vec<SavedSlot>,
    profile: ProfileKind,
    tax_law: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    law_kept: Option<String>,
    numbering: Vec<SavedCounted>,
}

/// The occurrences of one group counted together.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedCounted {
    around: Vec<SavedOccurrence>,
    group: u16,
    members: Vec<SavedMember>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedMember {
    id: usize,
    gone: bool,
}

/// An occurrence and those around it, each by its group and identifier.
type SavedPath = Vec<SavedLink>;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedLink {
    group: u16,
    id: usize,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedStep {
    id: u64,
    input: SavedInput,
    did: SavedDid,
    /// None in a history of a program before it was kept: its places are then
    /// those the step asks for.
    #[serde(default)]
    at: Option<Vec<SavedPath>>,
    suppressed: bool,
    /// The name and the folder change no value: of a form this program does not
    /// know, they are left out alone.
    #[serde(
        default,
        deserialize_with = "known",
        skip_serializing_if = "Option::is_none"
    )]
    name: Option<String>,
    #[serde(
        default,
        deserialize_with = "known",
        skip_serializing_if = "Option::is_none"
    )]
    folder: Option<u64>,
    touched: Vec<SavedTouched>,
    profile: bool,
    law: bool,
    occurrences: Vec<SavedPath>,
    made: Vec<SavedPath>,
    #[serde(default)]
    stands_in: Vec<SavedPath>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedTouched {
    term: u16,
    path: SavedPath,
    before: Option<String>,
    after: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
enum SavedInput {
    Change {
        place: SavedNamedPlace,
        change: SavedChange,
    },
    Add {
        places: Vec<SavedNamedPlace>,
    },
    Discard {
        group: SavedNamedGroup,
    },
    Profile {
        profile: ProfileKind,
    },
    #[serde(rename_all = "camelCase")]
    TaxLaw {
        tax_law: String,
    },
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
enum SavedChange {
    Set {
        text: String,
        scheme: Option<SavedScheme>,
    },
    Remove,
    Restore,
    Add,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedNamed {
    group: u16,
    index: usize,
    id: Option<usize>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedNamedPlace {
    term: u16,
    within: Vec<SavedNamed>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedNamedGroup {
    group: u16,
    within: Vec<SavedNamed>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
enum SavedDid {
    Set { place: SavedSlot },
    Emptied { place: SavedSlot },
    Removed { place: SavedSlot },
    Restored { place: SavedSlot },
    Added { places: Vec<SavedSlot> },
    Discarded { group: SavedGroupAt },
    Standard,
    TaxLaw,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedGroupAt {
    group: u16,
    within: Vec<SavedOccurrence>,
}

impl SavedBase {
    fn of(state: &State) -> Self {
        Self {
            entries: state.draft.entries.iter().map(SavedEntry::of).collect(),
            read: reads_of(&state.read),
            added: state.added.iter().map(SavedSlot::of).collect(),
            profile: state.profile.into(),
            tax_law: saved_tax_law(state.tax_law, state.tax_law_unread.as_deref()),
            law_kept: state.law_kept.clone(),
            numbering: state
                .numbering
                .groups()
                .into_iter()
                .map(|counted| SavedCounted {
                    around: occurrences_of(&counted.around),
                    group: counted.group,
                    members: counted
                        .members
                        .into_iter()
                        .map(|(id, gone)| SavedMember { id, gone })
                        .collect(),
                })
                .collect(),
        }
    }

    /// The draft it keeps; none where it is not sound, as a draft file
    /// must be ([`is_sound`]), or its count cannot be.
    fn into_state(self, source: DraftSource) -> Option<State> {
        let draft = Draft {
            entries: self
                .entries
                .into_iter()
                .map(SavedEntry::into_entry)
                .collect(),
        };
        let read = into_reads(self.read);
        let added = self.added.into_iter().map(SavedSlot::into_slot).collect();
        if !is_sound(&draft, &read, &added, source) {
            return None;
        }
        let numbering = Numbering::of_groups(
            self.numbering
                .into_iter()
                .map(|counted| CountedGroup {
                    around: into_occurrences(counted.around),
                    group: counted.group,
                    members: counted
                        .members
                        .into_iter()
                        .map(|member| (member.id, member.gone))
                        .collect(),
                })
                .collect(),
        )?;
        // The count must be that of the base: a step behind the marker made
        // later by another would otherwise reach another line than it did.
        let standing = draft
            .entries
            .iter()
            .map(|entry| entry.within.as_slice())
            .chain(added.iter().map(|slot: &Slot| slot.within.as_slice()));
        let set_aside = read.keys().map(|slot| slot.within.as_slice());
        if !numbering.fits(standing, set_aside) {
            return None;
        }
        let (tax_law, tax_law_unread) = chosen_tax_law(&self.tax_law);
        Some(State {
            draft,
            read,
            added,
            profile: self.profile.into(),
            tax_law,
            tax_law_unread,
            law_kept: kept_law(self.law_kept),
            numbering,
        })
    }
}

fn path_of(path: &[(u16, usize)]) -> SavedPath {
    path.iter()
        .map(|(group, id)| SavedLink {
            group: *group,
            id: *id,
        })
        .collect()
}

fn into_path(path: SavedPath) -> Vec<(u16, usize)> {
    path.into_iter().map(|link| (link.group, link.id)).collect()
}

fn named_of(within: &[Named]) -> Vec<SavedNamed> {
    within
        .iter()
        .map(|named| SavedNamed {
            group: named.group,
            index: named.index,
            id: named.id,
        })
        .collect()
}

fn into_named(within: Vec<SavedNamed>) -> Vec<Named> {
    within
        .into_iter()
        .map(|named| Named {
            group: named.group,
            index: named.index,
            id: named.id,
        })
        .collect()
}

impl SavedNamedPlace {
    fn of(place: &NamedPlace) -> Self {
        Self {
            term: place.term,
            within: named_of(&place.within),
        }
    }

    fn into_place(self) -> NamedPlace {
        NamedPlace {
            term: self.term,
            within: into_named(self.within),
        }
    }
}

impl SavedNamedGroup {
    fn of(group: &NamedGroup) -> Self {
        Self {
            group: group.group,
            within: named_of(&group.within),
        }
    }

    fn into_group(self) -> NamedGroup {
        NamedGroup {
            group: self.group,
            within: into_named(self.within),
        }
    }
}

impl SavedInput {
    fn of(input: &Input) -> Self {
        match input {
            Input::Change { place, change } => Self::Change {
                place: SavedNamedPlace::of(place),
                change: match change {
                    Change::Set { text, scheme } => SavedChange::Set {
                        text: text.clone(),
                        scheme: scheme.as_ref().map(SavedScheme::of),
                    },
                    Change::Remove => SavedChange::Remove,
                    Change::Restore => SavedChange::Restore,
                    Change::Add => SavedChange::Add,
                },
            },
            Input::Add(places) => Self::Add {
                places: places.iter().map(SavedNamedPlace::of).collect(),
            },
            Input::Discard(group) => Self::Discard {
                group: SavedNamedGroup::of(group),
            },
            Input::Profile(profile) => Self::Profile {
                profile: (*profile).into(),
            },
            Input::TaxLaw(choice) => Self::TaxLaw {
                tax_law: saved_tax_law(*choice, None),
            },
        }
    }

    /// What it asked for; none for a tax law this version does not know,
    /// which no step can choose.
    fn into_input(self) -> Option<Input> {
        Some(match self {
            Self::Change { place, change } => Input::Change {
                place: place.into_place(),
                change: match change {
                    SavedChange::Set { text, scheme } => Change::Set {
                        text,
                        scheme: scheme.map(SavedScheme::into_scheme),
                    },
                    SavedChange::Remove => Change::Remove,
                    SavedChange::Restore => Change::Restore,
                    SavedChange::Add => Change::Add,
                },
            },
            Self::Add { places } => Input::Add(
                places
                    .into_iter()
                    .map(SavedNamedPlace::into_place)
                    .collect(),
            ),
            Self::Discard { group } => Input::Discard(group.into_group()),
            Self::Profile { profile } => Input::Profile(profile.into()),
            Self::TaxLaw { tax_law } => {
                // Only a name this version writes itself: a draft file
                // takes another as automatic, a step would choose wrongly.
                let (choice, _) = chosen_tax_law(&tax_law);
                if saved_tax_law(choice, None) != tax_law {
                    return None;
                }
                Input::TaxLaw(choice)
            }
        })
    }
}

// Whether a part of a step read from a file can be: the file comes from
// outside, and a step behind the marker or suppressed is not made when the
// draft is opened, so nothing would catch it before it is made later.
//
// | The part                               | Sound                          |
// |----------------------------------------|--------------------------------|
// | a place where the standard lets it     | yes                            |
// | stand, its indexes and identifiers at  |                                |
// | most LARGEST_ID                        |                                |
// | a term or group the standard does not  | no                             |
// | know, or a place it does not let stand |                                |
// | an index or identifier past LARGEST_ID | no: one more could not be      |
// |                                        | counted                        |
// | a path of groups the standard knows,   | yes                            |
// | its identifiers at most LARGEST_ID     |                                |
// | a path naming a group it does not know | no                             |

/// Whether indexes are small enough to count on from.
fn counted_on(within: &[Occurrence]) -> bool {
    within.iter().all(|at| at.index <= LARGEST_ID)
}

/// Whether a place stands where the standard lets it, and can be counted on
/// from.
fn placed(slot: &Slot) -> bool {
    counted_on(&slot.within) && stands_at(slot.term, &slot.within).is_ok()
}

/// Whether occurrences named from outside can be counted on from.
fn named_on(within: &[Named]) -> bool {
    within
        .iter()
        .all(|named| named.index <= LARGEST_ID && named.id.is_none_or(|id| id <= LARGEST_ID))
}

/// Whether a place named from outside stands where the standard lets it, by
/// its indexes, and can be counted on from.
fn named_placed(place: &NamedPlace) -> bool {
    let within: Vec<Occurrence> = place
        .within
        .iter()
        .map(|named| Occurrence {
            group: named.group,
            index: named.index,
        })
        .collect();
    named_on(&place.within) && stands_at(place.term, &within).is_ok()
}

/// Whether a path names groups the standard knows, by identifiers that can
/// be counted on from.
fn path_on(path: &[(u16, usize)]) -> bool {
    path.iter()
        .all(|(group, id)| *id <= LARGEST_ID && group_by_number(*group).is_some())
}

/// Whether what a step did is of the kind it asked for, as the interface
/// names the step by what it did.
///
/// | Asked for          | Did, as it can                                   |
/// |--------------------|--------------------------------------------------|
/// | a change at a      | set, emptied, removed, restored, or added        |
/// | place              |                                                  |
/// | places added       | added                                            |
/// | a group discarded  | discarded                                        |
/// | a profile          | another standard                                 |
/// | a tax law          | another tax law                                  |
/// | any other pair     | none: damaged                                    |
fn did_fits(input: &Input, did: &Did) -> bool {
    matches!(
        (input, did),
        (
            Input::Change { .. },
            Did::Set(_) | Did::Emptied(_) | Did::Removed(_) | Did::Restored(_) | Did::Added(_)
        ) | (Input::Add(_), Did::Added(_))
            | (Input::Discard(_), Did::Discarded(_))
            | (Input::Profile(_), Did::Standard)
            | (Input::TaxLaw(_), Did::TaxLaw)
    )
}

/// Whether what a step asked for can be: every place it names.
fn asked_soundly(input: &Input) -> bool {
    match input {
        Input::Change { place, .. } => named_placed(place),
        Input::Add(places) => places.iter().all(named_placed),
        Input::Discard(group) => {
            group_stands(group.group, group.within.iter().map(|named| named.group))
                && named_on(&group.within)
        }
        Input::Profile(_) | Input::TaxLaw(_) => true,
    }
}

impl SavedDid {
    fn of(did: &Did) -> Self {
        match did {
            Did::Set(slot) => Self::Set {
                place: SavedSlot::of(slot),
            },
            Did::Emptied(slot) => Self::Emptied {
                place: SavedSlot::of(slot),
            },
            Did::Removed(slot) => Self::Removed {
                place: SavedSlot::of(slot),
            },
            Did::Restored(slot) => Self::Restored {
                place: SavedSlot::of(slot),
            },
            Did::Added(slots) => Self::Added {
                places: slots.iter().map(SavedSlot::of).collect(),
            },
            Did::Discarded(group) => Self::Discarded {
                group: SavedGroupAt {
                    group: group.group,
                    within: occurrences_of(&group.within),
                },
            },
            Did::Standard => Self::Standard,
            Did::TaxLaw => Self::TaxLaw,
        }
    }

    /// What it did; none where a place or group it names cannot be, as the
    /// interface names the step by it.
    fn into_did(self) -> Option<Did> {
        let slot = |place: SavedSlot| Some(place.into_slot()).filter(placed);
        Some(match self {
            Self::Set { place } => Did::Set(slot(place)?),
            Self::Emptied { place } => Did::Emptied(slot(place)?),
            Self::Removed { place } => Did::Removed(slot(place)?),
            Self::Restored { place } => Did::Restored(slot(place)?),
            Self::Added { places } => {
                Did::Added(places.into_iter().map(slot).collect::<Option<Vec<_>>>()?)
            }
            Self::Discarded { group } => {
                let within = into_occurrences(group.within);
                if !group_stands(group.group, within.iter().map(|at| at.group))
                    || !counted_on(&within)
                {
                    return None;
                }
                Did::Discarded(GroupAt {
                    group: group.group,
                    within,
                })
            }
            Self::Standard => Did::Standard,
            Self::TaxLaw => Did::TaxLaw,
        })
    }
}

impl SavedStep {
    fn of(step: &Step) -> Self {
        Self {
            id: step.id,
            input: SavedInput::of(&step.input),
            did: SavedDid::of(&step.did),
            at: Some(step.at.iter().map(|path| path_of(path)).collect()),
            suppressed: step.suppressed,
            name: step.name.clone(),
            folder: step.folder,
            touched: step
                .touched
                .iter()
                .map(|touched| SavedTouched {
                    term: touched.term,
                    path: path_of(&touched.path),
                    before: touched.before.clone(),
                    after: touched.after.clone(),
                })
                .collect(),
            profile: step.profile,
            law: step.law,
            occurrences: step.occurrences.iter().map(|path| path_of(path)).collect(),
            made: step.made.iter().map(|path| path_of(path)).collect(),
            stands_in: step.stands_in.iter().map(|path| path_of(path)).collect(),
        }
    }

    /// The step; none where a part of it cannot be.
    fn into_step(self) -> Option<Step> {
        let input = self.input.into_input().filter(asked_soundly)?;
        let did = self.did.into_did().filter(|did| did_fits(&input, did))?;
        let at: Vec<Vec<(u16, usize)>> = match self.at {
            Some(at) => at.into_iter().map(into_path).collect(),
            None => input.paths(),
        };
        let at_sound = at.iter().all(|path| path_on(path)) && did.stands_at(&at);
        let touched: Vec<Touched> = self
            .touched
            .into_iter()
            .map(|touched| Touched {
                term: touched.term,
                path: into_path(touched.path),
                before: touched.before,
                after: touched.after,
            })
            .collect();
        let occurrences: BTreeSet<Vec<(u16, usize)>> =
            self.occurrences.into_iter().map(into_path).collect();
        let made: BTreeSet<Vec<(u16, usize)>> = self.made.into_iter().map(into_path).collect();
        let stands_in: BTreeSet<Vec<(u16, usize)>> =
            self.stands_in.into_iter().map(into_path).collect();
        let paths_sound = touched
            .iter()
            .all(|place| term_by_number(place.term).is_some() && path_on(&place.path))
            && occurrences
                .iter()
                .chain(&made)
                .chain(&stands_in)
                .all(|path| path_on(path));
        (paths_sound && at_sound).then_some(Step {
            id: self.id,
            at,
            input,
            did,
            suppressed: self.suppressed,
            name: self.name.as_deref().and_then(name_of),
            folder: self.folder,
            touched,
            profile: self.profile,
            law: self.law,
            occurrences,
            gives: BTreeSet::new(),
            made,
            stands_in,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use doc2einvoice_model::{Draft, DraftSource, Entry, Occurrence, Origin, bg, bt};
    use doc2einvoice_validation::Profile;

    use super::{HistoryDropped, VERSION, read, write};
    use crate::drafting::conversion::tests::least;
    use crate::drafting::conversion::{Converted, judge};
    use crate::drafting::edit::{Change, GroupAt, NamedGroup, NamedPlace, Slot};
    use crate::drafting::history::{self, Content, History, Input, STEPS_LIMIT, record};
    use crate::drafting::legal::TaxLawChoice;
    use crate::drafting::numbering::OCCURRENCES_LIMIT;
    use crate::drafting::session::Held;
    use crate::drafting::taken_up;

    fn line(index: usize) -> Vec<Occurrence> {
        vec![Occurrence {
            group: bg::LINE,
            index,
        }]
    }

    fn slot(term: u16, within: Vec<Occurrence>) -> Slot {
        Slot { term, within }
    }

    fn set(held: &mut Held, place: &Slot, text: &str) {
        let input = Input::Change {
            place: NamedPlace::from(place.clone()),
            change: Change::Set {
                text: text.to_owned(),
                scheme: None,
            },
        };
        assert_eq!(record(held, input), Ok(()));
    }

    fn recorded(held: &mut Held, input: Input) {
        assert_eq!(record(held, input), Ok(()));
    }

    /// A draft of two lines, read as a reader leaves it.
    fn read_draft() -> Held {
        let entry = |term, within: Vec<Occurrence>, text: &str| {
            Entry::new(term, text, Origin::Rule).in_occurrences(within)
        };
        Held::read_from(
            "invoice.pdf".to_owned(),
            Arc::default(),
            Vec::new(),
            Draft {
                entries: vec![
                    entry(bt::INVOICE_NUMBER, Vec::new(), "RE-1"),
                    entry(bt::BUYER_NAME, Vec::new(), "Buyer"),
                    entry(bt::ITEM_NAME, line(0), "First"),
                    entry(bt::ITEM_NAME, line(1), "Second"),
                ],
            },
        )
    }

    /// A draft with a step of every kind, one suppressed, and the marker
    /// before the last: a line discarded, so that the occurrences are counted
    /// otherwise than by their indexes.
    fn edited() -> Held {
        let mut held = read_draft();
        let number = slot(bt::INVOICE_NUMBER, Vec::new());
        set(&mut held, &number, "RE-2");
        recorded(
            &mut held,
            Input::Discard(NamedGroup::from(GroupAt {
                group: bg::LINE,
                within: line(0),
            })),
        );
        recorded(
            &mut held,
            Input::Add(vec![NamedPlace::from(slot(bt::ITEM_NAME, line(1)))]),
        );
        set(&mut held, &slot(bt::ITEM_NAME, line(1)), "Third");
        recorded(
            &mut held,
            Input::Change {
                place: NamedPlace::from(slot(bt::BUYER_NAME, Vec::new())),
                change: Change::Remove,
            },
        );
        recorded(&mut held, Input::Profile(Profile::XRechnung));
        recorded(&mut held, Input::TaxLaw(TaxLawChoice::Unchecked));
        set(&mut held, &number, "RE-3");
        let suppressed = held.history.steps()[4].id;
        history::suppress(&mut held, &[suppressed], true);
        let before_last = held.history.steps().len() - 1;
        history::seek(&mut held, before_last, false);
        held
    }

    /// The draft as a draft file opens it: its values as saved, a count of
    /// its own, and no history yet.
    fn opened(held: &Held) -> Held {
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
        opened
    }

    fn written(held: &Held) -> Vec<u8> {
        let Some(kept) = held.history.kept() else {
            unreachable!("the draft of the test has a history");
        };
        let Ok(bytes) = write(&kept, DraftSource::Pages) else {
            unreachable!("a history is written");
        };
        bytes
    }

    /// What the steps are, as the interface lists them.
    fn listed(history: &History) -> Vec<(u64, bool)> {
        history
            .steps()
            .iter()
            .map(|step| (step.id, step.suppressed))
            .collect()
    }

    // The table of the module: of this version, every part sound.
    #[test]
    fn a_history_written_is_taken_up_as_it_was() {
        let held = edited();
        let mut again = opened(&held);
        let Ok(history) = read(&written(&held), DraftSource::Pages) else {
            unreachable!("the history is read");
        };
        assert_eq!(taken_up(&mut again, history), Ok(()));
        assert_eq!(listed(&again.history), listed(&held.history));
        assert_eq!(again.history.marker(), held.history.marker());
        assert!(Content::of(&again).same_as(&Content::of(&held)));
        // Each step is made again from the base, as it was made first.
        for at in [0, again.history.steps().len()] {
            history::seek(&mut again, at, false);
            let mut first = held.clone();
            history::seek(&mut first, at, false);
            assert!(Content::of(&again).same_as(&Content::of(&first)));
        }
    }

    // The table of taken_up: made again otherwise than the values saved.
    #[test]
    fn a_history_that_ends_elsewhere_is_left_out_and_the_values_saved_win() {
        let held = edited();
        let mut changed = opened(&held);
        changed.draft.entries.push(Entry::new(
            bt::BUYER_REFERENCE,
            "Not made by a step",
            Origin::User,
        ));
        let saved = Content::of(&changed);
        let Ok(history) = read(&written(&held), DraftSource::Pages) else {
            unreachable!("the history is read");
        };
        assert_eq!(
            taken_up(&mut changed, history),
            Err(HistoryDropped::Differs)
        );
        assert!(Content::of(&changed).same_as(&saved));
        assert!(changed.history.kept().is_none());
    }

    // The table of the module: of a later version, and not of this form.
    #[test]
    fn a_history_of_a_later_version_or_another_form_is_left_out() {
        // Any whole number past this version, also one past those of 32 bits.
        for version in [u64::from(VERSION) + 1, u64::from(u32::MAX) + 1] {
            let later = format!(r#"{{"version": {version}, "whatever": true}}"#);
            assert_eq!(
                read(later.as_bytes(), DraftSource::Pages).err(),
                Some(HistoryDropped::Newer { version })
            );
        }
        assert_eq!(
            read(b"not json", DraftSource::Pages).err(),
            Some(HistoryDropped::Damaged)
        );
        // An earlier version, in which none was written.
        assert_eq!(
            read_changed(|value| value["version"] = 0.into()),
            Some(HistoryDropped::Damaged)
        );
        assert_eq!(
            read(br#"{"version": 1}"#, DraftSource::Pages).err(),
            Some(HistoryDropped::Damaged)
        );
    }

    /// The history of the test, as JSON, changed by `change`, read again.
    fn read_changed(change: impl FnOnce(&mut serde_json::Value)) -> Option<HistoryDropped> {
        let Ok(mut value) = serde_json::from_slice::<serde_json::Value>(&written(&edited())) else {
            unreachable!("the history is JSON");
        };
        change(&mut value);
        let Ok(bytes) = serde_json::to_vec(&value) else {
            unreachable!("the history is written again");
        };
        read(&bytes, DraftSource::Pages).err()
    }

    // The table of the module: a part that cannot be, of its order or base.
    #[test]
    fn a_history_whose_order_or_base_cannot_be_is_left_out_as_damaged() {
        let damaged = Some(HistoryDropped::Damaged);
        // A line the base names counted as gone: the first, before one that
        // stands, and the last, which only the draft shows to stand.
        for member in [0, 1] {
            assert_eq!(
                read_changed(|value| {
                    let lines = &mut value["base"]["numbering"][0];
                    assert_eq!(lines["group"], bg::LINE);
                    assert_eq!(lines["members"].as_array().map(Vec::len), Some(2));
                    lines["members"][member]["gone"] = true.into();
                }),
                damaged
            );
        }
        // Allowances counted within a line that is counted, and within one
        // that is not.
        for (index, dropped) in [(1, None), (2, damaged)] {
            assert_eq!(
                read_changed(|value| {
                    if let Some(groups) = value["base"]["numbering"].as_array_mut() {
                        groups.push(serde_json::json!({
                            "around": [{"group": bg::LINE, "index": index}],
                            "group": bg::LINE_ALLOWANCE,
                            "members": [{"id": 0, "gone": true}],
                        }));
                    }
                }),
                dropped
            );
        }
        // No occurrence counted at all.
        assert_eq!(
            read_changed(|value| value["base"]["numbering"] = serde_json::json!([])),
            damaged
        );
        assert_eq!(read_changed(|_| {}), None);
        // A step named twice.
        assert_eq!(
            read_changed(|value| value["steps"][1]["id"] = value["steps"][0]["id"].clone()),
            damaged
        );
        // The marker behind the last step.
        assert_eq!(read_changed(|value| value["marker"] = 99.into()), damaged);
        // An identifier not before the next.
        assert_eq!(read_changed(|value| value["next"] = 0.into()), damaged);
        // A place in the base the standard does not let stand.
        assert_eq!(
            read_changed(|value| value["base"]["entries"][0]["term"] = 9999.into()),
            damaged
        );
        // A count with an identifier twice.
        assert_eq!(
            read_changed(|value| {
                let members = &mut value["base"]["numbering"][0]["members"];
                members[1]["id"] = members[0]["id"].clone();
            }),
            damaged
        );
        // The next step past the largest that can be counted on from.
        assert_eq!(
            read_changed(|value| value["next"] = u64::MAX.into()),
            damaged
        );
    }

    // The table of the module: a part that cannot be, of a step or the count.
    #[test]
    fn a_history_with_a_step_or_count_that_cannot_be_is_left_out_as_damaged() {
        let damaged = Some(HistoryDropped::Damaged);
        // A step behind the marker asking at a term the standard does not
        // know, or at an index too large to count on from.
        assert_eq!(
            read_changed(|value| value["steps"][7]["input"]["place"]["term"] = 9999.into()),
            damaged
        );
        assert_eq!(
            read_changed(|value| {
                value["steps"][7]["input"]["place"]["within"] =
                    serde_json::json!([{"group": bg::LINE, "index": usize::MAX, "id": null}]);
            }),
            damaged
        );
        // A path with an identifier too large to count on from.
        assert_eq!(
            read_changed(|value| {
                value["steps"][2]["made"] =
                    serde_json::json!([[{"group": bg::LINE, "id": usize::MAX}]]);
            }),
            damaged
        );
        // A change of the profile told as a value set: the bar would name it
        // by the place.
        assert_eq!(
            read_changed(|value| {
                for step in value["steps"].as_array_mut().into_iter().flatten() {
                    if step["input"]["kind"] == "profile" {
                        step["did"] = serde_json::json!({
                            "kind": "set",
                            "place": {"term": bt::INVOICE_NUMBER, "within": []},
                        });
                    }
                }
            }),
            damaged
        );
        // A value from an e-invoice in the draft of a page.
        assert_eq!(
            read_changed(|value| {
                value["base"]["entries"][0]["origin"] = "invoice".into();
            }),
            damaged
        );
        // More members in the count than a draft file may count.
        assert_eq!(
            read_changed(|value| {
                let many: Vec<serde_json::Value> = (0..=OCCURRENCES_LIMIT)
                    .map(|id| serde_json::json!({"id": id, "gone": false}))
                    .collect();
                value["base"]["numbering"][0]["members"] = many.into();
            }),
            damaged
        );
        // A group discarded where it cannot stand: a line without its own
        // occurrence.
        assert_eq!(
            read_changed(|value| {
                for step in value["steps"].as_array_mut().into_iter().flatten() {
                    if step["input"]["kind"] == "discard" {
                        step["input"]["group"]["within"] = serde_json::json!([]);
                    }
                }
            }),
            damaged
        );
        // A step before the marker at an index far behind the last: making
        // it would count more occurrences than a draft file may.
        assert_eq!(
            read_changed(|value| {
                value["steps"][0]["input"]["place"]["within"] = serde_json::json!([{"group": bg::LINE, "index": OCCURRENCES_LIMIT + 1, "id": null}]);
                value["steps"][0]["input"]["place"]["term"] = bt::ITEM_NAME.into();
            }),
            damaged
        );
        // A count around a group the standard does not know, or at an index
        // too large to count on from.
        assert_eq!(
            read_changed(|value| {
                value["base"]["numbering"][0]["around"] =
                    serde_json::json!([{"group": 9999, "index": 0}]);
            }),
            damaged
        );
        assert_eq!(
            read_changed(|value| {
                value["base"]["numbering"][0]["around"] =
                    serde_json::json!([{"group": bg::LINE, "index": usize::MAX}]);
            }),
            damaged
        );
        // A path naming a group the standard does not know.
        assert_eq!(
            read_changed(|value| {
                value["steps"][2]["made"] = serde_json::json!([[{"group": 9999, "id": 0}]]);
            }),
            damaged
        );
        // A tax law this version does not know.
        assert_eq!(
            read_changed(|value| {
                for step in value["steps"].as_array_mut().into_iter().flatten() {
                    if step["input"]["kind"] == "taxLaw" {
                        step["input"]["taxLaw"] = "later-law".into();
                    }
                }
            }),
            damaged
        );
    }

    // The paths of the places of a step: they lead where the step says it did
    // something, and may be missing.
    #[test]
    fn a_step_is_read_only_with_paths_to_its_places() {
        let damaged = Some(HistoryDropped::Damaged);
        // A place of a step by no path, or by one through another group.
        for at in [
            serde_json::json!([]),
            serde_json::json!([[{"group": bg::VAT_BREAKDOWN, "id": 0}]]),
        ] {
            assert_eq!(read_changed(|value| value["steps"][0]["at"] = at), damaged);
        }
        // Without its paths, as a program before they were kept wrote it: at
        // the places it asks for.
        assert_eq!(
            read_changed(|value| {
                for step in value["steps"].as_array_mut().into_iter().flatten() {
                    if let Some(step) = step.as_object_mut() {
                        step.remove("at");
                        step.remove("standsIn");
                    }
                }
            }),
            None
        );
    }

    // Names and folders are kept with the history. Those that cannot be are
    // left out alone: the steps and every value stay.
    #[test]
    fn names_and_folders_are_kept_and_only_they_are_left_out_where_they_cannot_be() {
        type Laid = Vec<(Option<String>, Option<u64>)>;
        let mut held = edited();
        let ids: Vec<u64> = held.history.steps().iter().map(|step| step.id).collect();
        history::rename(&mut held, ids[0], "First");
        let Ok(folder) = history::group(&mut held, &ids[..2], "Folder 1") else {
            unreachable!("the steps follow one another")
        };
        let laid = |history: &History| -> Laid {
            let steps = history.steps().iter();
            steps.map(|step| (step.name.clone(), step.folder)).collect()
        };
        let read_as = |change: &dyn Fn(&mut serde_json::Value)| {
            let Ok(mut value) = serde_json::from_slice::<serde_json::Value>(&written(&held)) else {
                unreachable!("the entry is JSON")
            };
            change(&mut value);
            let Ok(history) = read(value.to_string().as_bytes(), DraftSource::Pages) else {
                unreachable!("the history is read")
            };
            (laid(&history), history.folders().to_vec())
        };
        let kept = read_as(&|_| ());
        assert_eq!(kept, (laid(&held.history), held.history.folders().to_vec()));
        assert_eq!(kept.0[1], (None, Some(folder)));

        let changes: [&dyn Fn(&mut serde_json::Value); 8] = [
            // Of another form: text for a number, a number for text, no list.
            &|value| value["folders"][0]["id"] = serde_json::json!("one"),
            &|value| value["folders"][0]["name"] = serde_json::json!(7),
            &|value| value["folders"] = serde_json::json!({"id": 1}),
            &|value| {
                for step in value["steps"].as_array_mut().into_iter().flatten() {
                    step["folder"] = serde_json::json!("one");
                }
            },
            &|value| value["folders"][0]["parent"] = serde_json::json!(folder),
            &|value| value["folders"][0]["name"] = serde_json::json!(" "),
            &|value| value["folders"] = serde_json::json!([]),
            &|value| value["folders"][0]["id"] = serde_json::json!(value["next"].clone()),
        ];
        for change in changes {
            let (steps, folders) = read_as(change);
            assert!(folders.is_empty());
            assert!(steps.iter().all(|(_, folder)| folder.is_none()));
            assert_eq!(steps[0].0.as_deref(), Some("First"));
        }
        for name in [serde_json::json!("  "), serde_json::json!(7)] {
            let unnamed = read_as(&|value| value["steps"][0]["name"] = name.clone());
            assert_eq!(unnamed.0[0], (None, Some(folder)));
        }
    }

    // The values of a history never reach the invoice. A draft that becomes
    // one has a line discarded, a step suppressed and one behind the marker:
    // what was read, discarded, suppressed and undone stands only in the
    // history and beside the draft, the invoice holds the number set before
    // the marker. What the conversion makes, from which every invoice is
    // written, is the same with the history as without it.
    #[test]
    fn what_a_history_holds_never_reaches_the_invoice() {
        let mut entries = least();
        entries.push(
            Entry::new(bt::ITEM_NAME, "LINE-DISCARDED", Origin::Rule).in_occurrences(line(1)),
        );
        let mut held = Held::read_from(
            "invoice.pdf".to_owned(),
            Arc::default(),
            Vec::new(),
            Draft { entries },
        );
        let number = slot(bt::INVOICE_NUMBER, Vec::new());
        recorded(
            &mut held,
            Input::Discard(NamedGroup::from(GroupAt {
                group: bg::LINE,
                within: line(1),
            })),
        );
        for text in ["RE-KEPT", "RE-SUPPRESSED", "RE-UNDONE"] {
            set(&mut held, &number, text);
        }
        let suppressed = held.history.steps()[2].id;
        history::suppress(&mut held, &[suppressed], true);
        history::seek(&mut held, 3, false);
        let mut taken = opened(&held);
        let Ok(history) = read(&written(&held), DraftSource::Pages) else {
            unreachable!("the history is read");
        };
        assert_eq!(taken_up(&mut taken, history), Ok(()));
        let judged = judge(&taken);
        let Converted::Invoice(_) = judged.converted() else {
            unreachable!("the draft of the test becomes an invoice");
        };
        assert_eq!(judged.converted(), judge(&opened(&held)).converted());
        let made = format!("{:?}", judged.converted());
        assert!(made.contains("RE-KEPT"));
        for left_out in [
            "RE-2026-001",
            "LINE-DISCARDED",
            "RE-SUPPRESSED",
            "RE-UNDONE",
        ] {
            assert!(!made.contains(left_out), "{left_out}");
        }
    }

    // The table of Numbering::fits: empty ones standing behind the last the
    // draft names. The second line was not read, and stays standing without
    // anything once the third is removed; the same of the allowances of the
    // first line, of which none is named any more. The steps that removed them
    // go into the base over the limit.
    #[test]
    fn a_history_whose_base_ends_in_an_empty_line_is_taken_up() {
        let allowance = |index| {
            let mut within = line(0);
            within.push(Occurrence {
                group: bg::LINE_ALLOWANCE,
                index,
            });
            within
        };
        let last = slot(bt::ITEM_NAME, line(2));
        let inner = slot(bt::INVOICE_LINE_ALLOWANCE_AMOUNT, allowance(1));
        let entry = |place: &Slot, text: &str| {
            Entry::new(place.term, text, Origin::Rule).in_occurrences(place.within.clone())
        };
        let mut held = Held::read_from(
            "invoice.pdf".to_owned(),
            Arc::default(),
            Vec::new(),
            Draft {
                entries: vec![
                    entry(&slot(bt::ITEM_NAME, line(0)), "First"),
                    entry(&last, "Third"),
                    entry(&inner, "1.00"),
                ],
            },
        );
        for place in [last, inner] {
            recorded(
                &mut held,
                Input::Change {
                    place: NamedPlace::from(place),
                    change: Change::Remove,
                },
            );
        }
        let number = slot(bt::INVOICE_NUMBER, Vec::new());
        for step in 0..STEPS_LIMIT {
            set(&mut held, &number, &format!("RE-{step}"));
        }
        assert_eq!(held.history.steps().len(), STEPS_LIMIT);
        let mut again = opened(&held);
        let Ok(history) = read(&written(&held), DraftSource::Pages) else {
            unreachable!("the history is read");
        };
        assert_eq!(taken_up(&mut again, history), Ok(()));
    }

    // The table of Held::unsaved: a step moved, moved back, and one behind
    // the marker deleted.
    #[test]
    fn a_step_moved_is_unsaved_and_moved_back_is_not() {
        let mut held = edited().with_nothing_unsaved();
        assert!(!held.unsaved());
        let first = held.history.steps()[0].id;
        history::reorder(&mut held, first, 2, true, None);
        assert!(held.unsaved());
        history::reorder(&mut held, first, 0, true, None);
        assert!(!held.unsaved());
        // A step behind the marker deleted: the values stand as they were,
        // but what it set leaves the file only once it is saved.
        let behind = held.history.steps()[held.history.marker()].id;
        history::delete(&mut held, &[behind]);
        assert!(held.unsaved());
    }

    // The table of History::kept: a history whose every step was deleted
    // keeps nothing, not even its base with what stood before.
    #[test]
    fn a_history_without_a_step_is_not_written() {
        let mut held = edited();
        let all: Vec<u64> = held.history.steps().iter().map(|step| step.id).collect();
        history::delete(&mut held, &all);
        assert!(held.history.steps().is_empty());
        assert!(held.history.kept().is_none());
    }

    // The table of taken_up: the same values, but another country whose law
    // was found last.
    #[test]
    fn a_history_that_finds_another_country_is_left_out() {
        let held = edited();
        let mut other = opened(&held);
        other.law_kept = Some("FR".to_owned());
        let Ok(history) = read(&written(&held), DraftSource::Pages) else {
            unreachable!("the history is read");
        };
        assert_eq!(taken_up(&mut other, history), Err(HistoryDropped::Differs));
        assert_eq!(other.law_kept.as_deref(), Some("FR"));
    }

    // The table of History::stands_as: a step taken up to be revised moves
    // the marker for the view alone. Saved or backed up then, the file keeps
    // the marker where it goes back to, and the values with every step made.
    #[test]
    fn a_draft_saved_while_a_step_is_revised_keeps_its_marker() {
        let mut held = edited().with_nothing_unsaved();
        let marker = held.history.marker();
        let first = held.history.steps()[0].id;
        history::revise(&mut held, first);
        assert!(held.history.is_revising());
        assert!(!held.unsaved());
        assert_ne!(held.history.marker(), marker);
        let saved = crate::drafting::saved_of(&held, true);
        assert_eq!(saved.history.kept().map(|kept| kept.marker), Some(marker));
        assert_eq!(saved.draft, edited().draft);
        assert!(held.history.stands_as(&edited().history.steps_now()));
    }

    // The table of Held::unsaved, the rows of a step revised: nothing
    // changed, its field changed, and changed back again.
    #[test]
    fn a_step_revised_is_unsaved_only_while_it_asks_for_something_else() {
        let mut held = edited().with_nothing_unsaved();
        let first = held.history.steps()[0].id;
        history::revise(&mut held, first);
        assert!(!held.unsaved());
        let number = slot(bt::INVOICE_NUMBER, Vec::new());
        set(&mut held, &number, "RE-9");
        assert!(held.history.is_revising());
        assert!(held.unsaved());
        set(&mut held, &number, "RE-2");
        assert!(held.history.is_revising());
        assert!(!held.unsaved());
    }

    /// Three lines, the name of the second set and then the first discarded:
    /// the lines are counted otherwise behind the first step than at the
    /// marker.
    fn renumbered() -> Held {
        let mut held = read_draft();
        held.draft
            .entries
            .push(Entry::new(bt::ITEM_NAME, "Third", Origin::Rule).in_occurrences(line(2)));
        set(&mut held, &slot(bt::ITEM_NAME, line(1)), "Changed");
        recorded(
            &mut held,
            Input::Discard(NamedGroup::from(GroupAt {
                group: bg::LINE,
                within: line(0),
            })),
        );
        held
    }

    // The revising left with nothing changed, and with the field changed and
    // back again, the marker moved for the view or just behind the step from
    // the first: the draft holds what it held, at the same indexes.
    #[test]
    fn a_draft_comes_back_to_the_indexes_it_had_when_a_revising_is_left() {
        for marker in [2, 1] {
            for changed_and_back in [false, true] {
                let mut held = renumbered();
                history::seek(&mut held, marker, false);
                let began = Content::of(&held);
                let step = held.history.steps()[0].id;
                history::revise(&mut held, step);
                if changed_and_back {
                    let second = slot(bt::ITEM_NAME, line(1));
                    set(&mut held, &second, "Another");
                    set(&mut held, &second, "Changed");
                }
                history::revised(&mut held);
                assert!(!held.history.is_revising());
                assert!(Content::of(&held).same_as(&began));
            }
        }
    }

    // The value of the step revised removed, the line behind moves up in the
    // view. Taken back, the draft holds what it held when the revising began,
    // at the same indexes.
    #[test]
    fn a_line_removed_while_a_step_is_revised_comes_back_at_its_index() {
        let mut held = renumbered();
        let began = Content::of(&held);
        let step = held.history.steps()[0].id;
        history::revise(&mut held, step);
        recorded(
            &mut held,
            Input::Change {
                place: NamedPlace::from(slot(bt::ITEM_NAME, line(1))),
                change: Change::Remove,
            },
        );
        assert!(held.history.is_revising());
        history::back(&mut held);
        assert!(!held.history.is_revising());
        assert!(Content::of(&held).same_as(&began));
    }

    // A step that brought a line back as a new one, behind the marker when
    // the draft is saved: opened again, it still tells the new line, not the
    // one that is gone.
    #[test]
    fn a_step_behind_the_marker_tells_the_line_it_brought_back() {
        let mut held = read_draft();
        recorded(
            &mut held,
            Input::Discard(NamedGroup::from(GroupAt {
                group: bg::LINE,
                within: line(0),
            })),
        );
        let mut gone = NamedPlace::from(slot(bt::ITEM_NAME, line(1)));
        gone.within[0].id = Some(0);
        recorded(
            &mut held,
            Input::Change {
                place: gone,
                change: Change::Restore,
            },
        );
        let place = held.history.steps()[1].at.clone();
        assert_eq!(place, [vec![(bg::LINE, 2)]]);
        history::seek(&mut held, 1, false);
        let mut again = opened(&held);
        let Ok(history) = read(&written(&held), DraftSource::Pages) else {
            unreachable!("the history is read");
        };
        assert_eq!(taken_up(&mut again, history), Ok(()));
        assert_eq!(again.history.steps()[1].at, place);
        assert_eq!(again.history.steps()[1].did, held.history.steps()[1].did);
    }
}
