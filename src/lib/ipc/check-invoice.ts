// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { invoke } from '@tauri-apps/api/core';

import type { CheckOutcome } from './bindings/CheckOutcome.ts';
import type { ProfileKind } from './bindings/ProfileKind.ts';

// Names of the commands as registered by the application core.
export const CHECK_INVOICE_COMMAND = 'check_invoice';
export const CHECK_INVOICE_AGAIN_COMMAND = 'check_invoice_again';
export const CHECK_ASKED_COMMAND = 'check_asked';
export const CLOSE_CHECK_COMMAND = 'close_check';

/**
 * Lets the user choose an invoice, an XML file or a PDF it is embedded in, and
 * checks it. The application core opens the file dialog; no path passes
 * through the interface.
 */
export function checkInvoice(): Promise<CheckOutcome> {
  return invoke<CheckOutcome>(CHECK_INVOICE_COMMAND);
}

/** Checks the e-invoice embedded in the PDF asked about as `asked`. */
export function checkAsked(asked: number): Promise<CheckOutcome> {
  return invoke<CheckOutcome>(CHECK_ASKED_COMMAND, { asked });
}

/** Checks the invoice of the check named again, as the given profile. */
export function checkInvoiceAgain(check: number, profile: ProfileKind): Promise<CheckOutcome> {
  return invoke<CheckOutcome>(CHECK_INVOICE_AGAIN_COMMAND, { check, profile });
}

/** Lets go of the check named in the core: its tab was closed. */
export function closeCheck(check: number): Promise<void> {
  return invoke<undefined>(CLOSE_CHECK_COMMAND, { check });
}
