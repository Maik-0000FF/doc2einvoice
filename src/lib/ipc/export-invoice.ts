// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { invoke } from '@tauri-apps/api/core';

import type { ExportOutcome } from './bindings/ExportOutcome.ts';
import type { SyntaxKind } from './bindings/SyntaxKind.ts';

// Names of the commands as registered by the application core.
export const EXPORT_INVOICE_COMMAND = 'export_invoice';
export const REVEAL_EXPORT_COMMAND = 'reveal_export';

/**
 * Writes the e-invoice the draft named becomes in a syntax, checks it, and
 * puts it into a new file the user chooses in a dialog of the core; nothing is
 * written where the check fails or a file is there already, or where the
 * draft is not at the revision given any more, the one the user compared.
 */
export function exportInvoice(
  draft: number,
  revision: number,
  syntax: SyntaxKind,
): Promise<ExportOutcome> {
  return invoke<ExportOutcome>(EXPORT_INVOICE_COMMAND, { draft, revision, syntax });
}

/** Shows the file exported last in the file manager; rejects where that fails. */
export function revealExport(): Promise<void> {
  return invoke<undefined>(REVEAL_EXPORT_COMMAND);
}
