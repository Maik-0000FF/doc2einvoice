// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { invoke } from '@tauri-apps/api/core';

import type { BackupEntry } from './bindings/BackupEntry.ts';
import type { DraftOutcome } from './bindings/DraftOutcome.ts';
import type { HoldsInvoiceDraft } from './bindings/HoldsInvoiceDraft.ts';
import type { OpenElsewhereAnswer } from './bindings/OpenElsewhereAnswer.ts';
import type { SaveOutcome } from './bindings/SaveOutcome.ts';
import type { UntakenList } from './bindings/UntakenList.ts';
import type { DraftPlace } from './edit-draft.ts';

/** A draft file another window holds, as the core names it and its holder. */
export type OpenElsewhere = Extract<DraftOutcome, { kind: 'openElsewhere' }>;

/** A PDF an e-invoice is embedded in, as the core names it. */
export type HoldsInvoice = Extract<DraftOutcome, { kind: 'holdsInvoice' }>;

/** What the user wants of such a PDF. */
export type HoldsInvoiceAnswer = 'check' | HoldsInvoiceDraft;

// Names of the commands as registered by the application core.
export const DRAFT_INVOICE_COMMAND = 'draft_invoice';
export const SAVE_DRAFT_COMMAND = 'save_draft';
export const BACKUPS_LEFT_COMMAND = 'backups_left';
export const RECOVER_BACKUP_COMMAND = 'recover_backup';
export const DISCARD_BACKUP_COMMAND = 'discard_backup';
export const CLOSE_DRAFT_COMMAND = 'close_draft';
export const RELEASE_DOCUMENTS_COMMAND = 'release_documents';
export const ANSWER_OPEN_ELSEWHERE_COMMAND = 'answer_open_elsewhere';
export const DRAFT_ASKED_COMMAND = 'draft_asked';
export const DRAFT_CHECKED_COMMAND = 'draft_checked';
export const DRAFT_UNTAKEN_COMMAND = 'draft_untaken';
export const DRAFT_STATED_PLACE_COMMAND = 'draft_stated_place';

/**
 * Lets the user choose a PDF and reads the invoice on its pages. The
 * application core opens the file dialog and holds what it reads; no path
 * passes through the interface.
 */
export function draftInvoice(): Promise<DraftOutcome> {
  return invoke<DraftOutcome>(DRAFT_INVOICE_COMMAND);
}

/** How a draft is to be saved, with what the user answered so far. */
export interface SaveAsked {
  /** To a file the user chooses. */
  readonly choose: boolean;
  /** Over its draft file, whatever that loses. */
  readonly overwrite: boolean;
  /** With its history or without; null while the user was not asked. */
  readonly withHistory: boolean | null;
}

/**
 * Saves the draft named to its draft file, or, where it has none or `choose`
 * asks for another, to a file the user chooses in a dialog of the core.
 * Where its draft file was changed elsewhere since, nothing is written
 * unless `overwrite` says to write over it; nor where that file keeps a
 * history that was not taken up. `withHistory` says whether the history goes
 * into the file; without it the settings do, or it is asked first. A draft
 * opened read-only is always saved to a file the user chooses, offered as
 * `copyName`.
 */
export function saveDraft(
  draft: number,
  { choose, overwrite, withHistory }: SaveAsked,
  copyName: string | null = null,
): Promise<SaveOutcome> {
  return invoke<SaveOutcome>(SAVE_DRAFT_COMMAND, {
    draft,
    choose,
    overwrite,
    withHistory,
    copyName,
  });
}

/**
 * Opens the draft file asked about as `asked`, another window holding it,
 * as the user answered: read-only, all the same, or not at all.
 */
export function answerOpenElsewhere(
  asked: number,
  answer: OpenElsewhereAnswer,
): Promise<DraftOutcome> {
  return invoke<DraftOutcome>(ANSWER_OPEN_ELSEWHERE_COMMAND, { asked, answer });
}

/**
 * Makes a draft of the PDF asked about as `asked`, of the e-invoice embedded in
 * it or of its printed text, or lets the core forget it. One refused can be
 * answered again.
 */
export function draftAsked(asked: number, answer: HoldsInvoiceDraft): Promise<DraftOutcome> {
  return invoke<DraftOutcome>(DRAFT_ASKED_COMMAND, { asked, answer });
}

/** Makes a draft of the e-invoice of the check named, as it was checked. */
export function draftChecked(check: number): Promise<DraftOutcome> {
  return invoke<DraftOutcome>(DRAFT_CHECKED_COMMAND, { check });
}

/** What of the e-invoice the draft named was made from is not in the draft. */
export function draftUntaken(draft: number): Promise<UntakenList> {
  return invoke<UntakenList>(DRAFT_UNTAKEN_COMMAND, { draft });
}

/**
 * Where the e-invoice a draft was made from states a value read at a place,
 * which is told by its order among those read there; null where it states none.
 */
export function draftStatedPlace(place: DraftPlace, value: number): Promise<string | null> {
  return invoke<string | null>(DRAFT_STATED_PLACE_COMMAND, { ...place, value });
}

/** The backups left by programs that ended without removing them, the newest first. */
export function backupsLeft(): Promise<BackupEntry[]> {
  return invoke<BackupEntry[]>(BACKUPS_LEFT_COMMAND);
}

/** Takes up the draft a backup left behind holds, beside the drafts held. */
export function recoverBackup(id: string): Promise<DraftOutcome> {
  return invoke<DraftOutcome>(RECOVER_BACKUP_COMMAND, { id });
}

/** Removes a backup left behind without taking it up. */
export function discardBackup(id: string): Promise<void> {
  return invoke<undefined>(DISCARD_BACKUP_COMMAND, { id });
}

/** Lets go of the draft named in the core: its tab was closed. */
export function closeDraft(draft: number): Promise<void> {
  return invoke<undefined>(CLOSE_DRAFT_COMMAND, { draft });
}

/**
 * Tells the core that the window holds no document, drafts and checks
 * alike, as it does when it starts: the core lets go of all it still holds
 * from a window loaded before, keeping their backups.
 */
export function releaseDocuments(): Promise<void> {
  return invoke<undefined>(RELEASE_DOCUMENTS_COMMAND);
}
