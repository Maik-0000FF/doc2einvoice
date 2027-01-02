// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { invoke } from '@tauri-apps/api/core';

import type { EditOutcome } from './bindings/EditOutcome.ts';
import type { EntryScheme } from './bindings/EntryScheme.ts';
import type { GroupOccurrence } from './bindings/GroupOccurrence.ts';
import type { GroupPlace } from './bindings/GroupPlace.ts';
import type { PlaceAt } from './bindings/PlaceAt.ts';
import type { ProfileKind } from './bindings/ProfileKind.ts';
import type { TaxLawChoiceView } from './bindings/TaxLawChoiceView.ts';

// Names of the commands as registered by the application core.
export const ADD_DRAFT_PLACES_COMMAND = 'add_draft_places';
export const DISCARD_DRAFT_GROUP_COMMAND = 'discard_draft_group';
export const SET_DRAFT_VALUE_COMMAND = 'set_draft_value';
export const REMOVE_DRAFT_VALUE_COMMAND = 'remove_draft_value';
export const RESTORE_DRAFT_VALUE_COMMAND = 'restore_draft_value';
export const SET_DRAFT_PROFILE_COMMAND = 'set_draft_profile';
export const SET_DRAFT_TAX_LAW_COMMAND = 'set_draft_tax_law';
export const HISTORY_BACK_COMMAND = 'history_back';
export const HISTORY_ON_COMMAND = 'history_on';
export const HISTORY_SEEK_COMMAND = 'history_seek';
export const HISTORY_SUPPRESS_COMMAND = 'history_suppress';
export const HISTORY_TAKE_ALONE_COMMAND = 'history_take_alone';
export const HISTORY_APPLY_COMMAND = 'history_apply';
export const HISTORY_DELETE_COMMAND = 'history_delete';
export const HISTORY_CLEAR_COMMAND = 'history_clear';
export const HISTORY_REORDER_COMMAND = 'history_reorder';
export const HISTORY_RENAME_COMMAND = 'history_rename';
export const HISTORY_GROUP_COMMAND = 'history_group';
export const HISTORY_RENAME_FOLDER_COMMAND = 'history_rename_folder';
export const HISTORY_UNGROUP_COMMAND = 'history_ungroup';
export const HISTORY_REVISE_COMMAND = 'history_revise';
export const HISTORY_DEPENDENTS_COMMAND = 'history_dependents';

/**
 * A place of a draft: the draft, the number of the business term and the
 * occurrences of the groups it stands in, exactly as the draft named them.
 */
export interface DraftPlace {
  readonly draft: number;
  readonly term: number;
  readonly within: readonly GroupOccurrence[];
}

/** Sets the value of the user at a place: it takes the place of what stood there. */
export function setDraftValue(
  place: DraftPlace,
  text: string,
  scheme: EntryScheme | null,
): Promise<EditOutcome> {
  return invoke<EditOutcome>(SET_DRAFT_VALUE_COMMAND, { ...place, text, scheme });
}

/** Removes what stands at a place: the value does not belong into the invoice. */
export function removeDraftValue(place: DraftPlace): Promise<EditOutcome> {
  return invoke<EditOutcome>(REMOVE_DRAFT_VALUE_COMMAND, { ...place });
}

/** Brings back what was read at a place. */
export function restoreDraftValue(place: DraftPlace): Promise<EditOutcome> {
  return invoke<EditOutcome>(RESTORE_DRAFT_VALUE_COMMAND, { ...place });
}

/**
 * Adds places to the draft, empty, for the user to fill: one field, or those
 * a group begins with, which are one change.
 */
export function addDraftPlaces(draft: number, places: readonly PlaceAt[]): Promise<EditOutcome> {
  return invoke<EditOutcome>(ADD_DRAFT_PLACES_COMMAND, { draft, places });
}

/** Takes the last action on the history of the draft back. */
export function historyBack(draft: number): Promise<EditOutcome> {
  return invoke<EditOutcome>(HISTORY_BACK_COMMAND, { draft });
}

/** Does the last action on the history of the draft taken back again. */
export function historyOn(draft: number): Promise<EditOutcome> {
  return invoke<EditOutcome>(HISTORY_ON_COMMAND, { draft });
}

/**
 * Moves the marker of the history of the draft to a place among its steps;
 * `moving` while it is dragged or played, so that the whole movement is
 * taken back as one action.
 */
export function historySeek(draft: number, slot: number, moving: boolean): Promise<EditOutcome> {
  return invoke<EditOutcome>(HISTORY_SEEK_COMMAND, { draft, slot, moving });
}

/** Suppresses steps of the history of a draft, or takes the suppression back: one action. */
export function historySuppress(
  draft: number,
  steps: readonly number[],
  suppressed: boolean,
): Promise<EditOutcome> {
  return invoke<EditOutcome>(HISTORY_SUPPRESS_COMMAND, { draft, steps, suppressed });
}

/**
 * Takes one step of the history of a draft back alone, with those that rest
 * on it, or makes one taken back so again, without any other: one action.
 */
export function historyTakeAlone(draft: number, step: number, back: boolean): Promise<EditOutcome> {
  return invoke<EditOutcome>(HISTORY_TAKE_ALONE_COMMAND, { draft, step, back });
}

/**
 * Applies a step of the history of a draft: no longer suppressed, and before
 * the marker, without unsuppressing any other. One action.
 */
export function historyApply(draft: number, step: number): Promise<EditOutcome> {
  return invoke<EditOutcome>(HISTORY_APPLY_COMMAND, { draft, step });
}

/** Deletes steps of the history of a draft: one action. */
export function historyDelete(draft: number, steps: readonly number[]): Promise<EditOutcome> {
  return invoke<EditOutcome>(HISTORY_DELETE_COMMAND, { draft, steps });
}

/** Deletes every step of the history of a draft and leaves its values: one action. */
export function historyClear(draft: number): Promise<EditOutcome> {
  return invoke<EditOutcome>(HISTORY_CLEAR_COMMAND, { draft });
}

/**
 * Puts a step of the history of a draft at another place, into a folder or
 * outside all of them: one action.
 */
export function historyReorder(
  draft: number,
  step: number,
  slot: number,
  before: boolean,
  into: number | null,
): Promise<EditOutcome> {
  return invoke<EditOutcome>(HISTORY_REORDER_COMMAND, { draft, step, slot, before, into });
}

/** Names a step of the history of a draft; an empty name takes its name away. One action. */
export function historyRename(draft: number, step: number, name: string): Promise<EditOutcome> {
  return invoke<EditOutcome>(HISTORY_RENAME_COMMAND, { draft, step, name });
}

/** Puts steps of the history of a draft that follow one another into a new folder: one action. */
export function historyGroup(
  draft: number,
  steps: readonly number[],
  name: string,
): Promise<EditOutcome> {
  return invoke<EditOutcome>(HISTORY_GROUP_COMMAND, { draft, steps, name });
}

/** Names a folder of the history of a draft: one action. */
export function historyRenameFolder(
  draft: number,
  folder: number,
  name: string,
): Promise<EditOutcome> {
  return invoke<EditOutcome>(HISTORY_RENAME_FOLDER_COMMAND, { draft, folder, name });
}

/** Takes a folder of the history of a draft away and leaves its steps: one action. */
export function historyUngroup(draft: number, folder: number): Promise<EditOutcome> {
  return invoke<EditOutcome>(HISTORY_UNGROUP_COMMAND, { draft, folder });
}

/**
 * Begins to revise a step of the history of a draft, its field edited with
 * the marker behind it; ends it where none is named.
 */
export function historyRevise(draft: number, step: number | null): Promise<EditOutcome> {
  return invoke<EditOutcome>(HISTORY_REVISE_COMMAND, { draft, step });
}

/** The steps that rest on those named and would be deleted with them. */
export function historyDependents(draft: number, steps: readonly number[]): Promise<number[]> {
  return invoke<number[]>(HISTORY_DEPENDENTS_COMMAND, { draft, steps });
}

/** Discards a group of the draft whole, with everything in it. */
export function discardDraftGroup(draft: number, group: GroupPlace): Promise<EditOutcome> {
  return invoke<EditOutcome>(DISCARD_DRAFT_GROUP_COMMAND, { draft, group });
}

/** Writes the draft for another profile. */
export function setDraftProfile(draft: number, profile: ProfileKind): Promise<EditOutcome> {
  return invoke<EditOutcome>(SET_DRAFT_PROFILE_COMMAND, { draft, profile });
}

/** Checks the draft against another tax law. */
export function setDraftTaxLaw(draft: number, taxLaw: TaxLawChoiceView): Promise<EditOutcome> {
  return invoke<EditOutcome>(SET_DRAFT_TAX_LAW_COMMAND, { draft, taxLaw });
}
