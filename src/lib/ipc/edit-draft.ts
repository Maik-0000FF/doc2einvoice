// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { invoke } from '@tauri-apps/api/core';

import type { EditOutcome } from './bindings/EditOutcome.ts';
import type { EntryScheme } from './bindings/EntryScheme.ts';
import type { GroupOccurrence } from './bindings/GroupOccurrence.ts';
import type { PlaceAt } from './bindings/PlaceAt.ts';
import type { ProfileKind } from './bindings/ProfileKind.ts';
import type { TaxLawChoiceView } from './bindings/TaxLawChoiceView.ts';

// Names of the commands as registered by the application core.
export const ADD_DRAFT_PLACES_COMMAND = 'add_draft_places';
export const DISCARD_DRAFT_OCCURRENCE_COMMAND = 'discard_draft_occurrence';
export const SET_DRAFT_VALUE_COMMAND = 'set_draft_value';
export const REMOVE_DRAFT_VALUE_COMMAND = 'remove_draft_value';
export const RESTORE_DRAFT_VALUE_COMMAND = 'restore_draft_value';
export const SET_DRAFT_PROFILE_COMMAND = 'set_draft_profile';
export const SET_DRAFT_TAX_LAW_COMMAND = 'set_draft_tax_law';
export const UNDO_DRAFT_CHANGE_COMMAND = 'undo_draft_change';
export const REDO_DRAFT_CHANGE_COMMAND = 'redo_draft_change';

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

/** Undoes a change of the draft: the one named, with those resting on it, or the last. */
export function undoDraftChange(draft: number, step?: number): Promise<EditOutcome> {
  return invoke<EditOutcome>(UNDO_DRAFT_CHANGE_COMMAND, { draft, step: step ?? null });
}

/**
 * Does a change of the draft again: the one named, with those it rests on, or
 * the one undone last.
 */
export function redoDraftChange(draft: number, step?: number): Promise<EditOutcome> {
  return invoke<EditOutcome>(REDO_DRAFT_CHANGE_COMMAND, { draft, step: step ?? null });
}

/**
 * Discards the occurrence of a repeatable group that `within` names last,
 * after the occurrences of the groups it stands in: an invoice line added by
 * mistake, with everything in it.
 */
export function discardDraftOccurrence(
  draft: number,
  within: readonly GroupOccurrence[],
): Promise<EditOutcome> {
  return invoke<EditOutcome>(DISCARD_DRAFT_OCCURRENCE_COMMAND, { draft, within });
}

/** Writes the draft for another profile. */
export function setDraftProfile(draft: number, profile: ProfileKind): Promise<EditOutcome> {
  return invoke<EditOutcome>(SET_DRAFT_PROFILE_COMMAND, { draft, profile });
}

/** Checks the draft against another tax law. */
export function setDraftTaxLaw(draft: number, taxLaw: TaxLawChoiceView): Promise<EditOutcome> {
  return invoke<EditOutcome>(SET_DRAFT_TAX_LAW_COMMAND, { draft, taxLaw });
}
