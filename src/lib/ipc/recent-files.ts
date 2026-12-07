// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { invoke } from '@tauri-apps/api/core';

import type { CheckOutcome } from './bindings/CheckOutcome.ts';
import type { DraftOutcome } from './bindings/DraftOutcome.ts';
import type { RecentEntry } from './bindings/RecentEntry.ts';

// Names of the commands as registered by the application core.
export const RECENT_FILES_COMMAND = 'recent_files';
export const DRAFT_RECENT_COMMAND = 'draft_recent';
export const CHECK_RECENT_COMMAND = 'check_recent';
export const FORGET_RECENT_COMMAND = 'forget_recent';
export const FORGET_ALL_RECENT_COMMAND = 'forget_all_recent';
export const REVEAL_RECENT_COMMAND = 'reveal_recent';

/**
 * The files opened last, newest first. The application core keeps their
 * paths; the interface sees the name of a file and its folder, written short.
 */
export function fetchRecentFiles(): Promise<RecentEntry[]> {
  return invoke<RecentEntry[]>(RECENT_FILES_COMMAND);
}

/** Reads the PDF of an entry into a draft, without the file dialog. */
export function draftRecent(id: number): Promise<DraftOutcome> {
  return invoke<DraftOutcome>(DRAFT_RECENT_COMMAND, { id });
}

/** Checks the invoice of an entry, without the file dialog. */
export function checkRecent(id: number): Promise<CheckOutcome> {
  return invoke<CheckOutcome>(CHECK_RECENT_COMMAND, { id });
}

/** Takes an entry out of the list; resolves to the list after. */
export function forgetRecent(id: number): Promise<RecentEntry[]> {
  return invoke<RecentEntry[]>(FORGET_RECENT_COMMAND, { id });
}

/**
 * Shows the file of an entry in the file manager of the system; rejects if
 * that could not be done.
 */
export function revealRecent(id: number): Promise<void> {
  return invoke<undefined>(REVEAL_RECENT_COMMAND, { id });
}

/** Empties the list; resolves to the list after. */
export function forgetAllRecent(): Promise<RecentEntry[]> {
  return invoke<RecentEntry[]>(FORGET_ALL_RECENT_COMMAND);
}
