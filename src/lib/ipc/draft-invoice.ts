// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { invoke } from '@tauri-apps/api/core';

import type { DraftOutcome } from './bindings/DraftOutcome.ts';

// Name of the command as registered by the application core.
const DRAFT_INVOICE_COMMAND = 'draft_invoice';

/**
 * Lets the user choose a PDF and reads the invoice on its pages. The
 * application core opens the file dialog and holds what it reads; no path
 * passes through the interface.
 */
export function draftInvoice(): Promise<DraftOutcome> {
  return invoke<DraftOutcome>(DRAFT_INVOICE_COMMAND);
}
