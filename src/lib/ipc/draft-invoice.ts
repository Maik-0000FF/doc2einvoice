// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { invoke } from '@tauri-apps/api/core';

import type { DraftOutcome } from './bindings/DraftOutcome.ts';
import type { SaveOutcome } from './bindings/SaveOutcome.ts';

// Names of the commands as registered by the application core.
const DRAFT_INVOICE_COMMAND = 'draft_invoice';
const SAVE_DRAFT_COMMAND = 'save_draft';

/**
 * Lets the user choose a PDF and reads the invoice on its pages. The
 * application core opens the file dialog and holds what it reads; no path
 * passes through the interface.
 */
export function draftInvoice(): Promise<DraftOutcome> {
  return invoke<DraftOutcome>(DRAFT_INVOICE_COMMAND);
}

/**
 * Saves the draft named to its draft file, or, where it has none or `choose`
 * asks for another, to a file the user chooses in a dialog of the core.
 */
export function saveDraft(draft: number, choose: boolean): Promise<SaveOutcome> {
  return invoke<SaveOutcome>(SAVE_DRAFT_COMMAND, { draft, choose });
}
