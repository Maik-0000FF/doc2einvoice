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
