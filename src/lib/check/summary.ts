// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What the interface says about the result of a check: which text names a
// profile, a syntax, a severity or a refusal, and how many findings there are.
// The texts themselves are in the language files.

import {
  BYTES_PER_MEBIBYTE,
  fileRefusalMessage,
  isFileRefusal,
  type Message,
} from '#lib/file/summary.ts';
import type { MessageKey } from '#lib/i18n/translate.ts';
import type { InvoiceCheck } from '#lib/ipc/bindings/InvoiceCheck.ts';
import type { PartialProfileKind } from '#lib/ipc/bindings/PartialProfileKind.ts';
import type { ProfileKind } from '#lib/ipc/bindings/ProfileKind.ts';
import type { Refusal } from '#lib/ipc/bindings/Refusal.ts';
import type { SeverityKind } from '#lib/ipc/bindings/SeverityKind.ts';
import type { SyntaxKind } from '#lib/ipc/bindings/SyntaxKind.ts';

/** The text that names each profile. A profile without a text does not compile. */
export const PROFILE_KEYS: Readonly<Record<ProfileKind, MessageKey>> = {
  en16931: 'profile.en16931',
  xrechnung: 'profile.xrechnung',
};

/** Every profile an invoice can be checked as, in the order they are offered. */
export const PROFILES = Object.keys(PROFILE_KEYS) as readonly ProfileKind[];

/** The text that names each syntax. */
export const SYNTAX_KEYS: Readonly<Record<SyntaxKind, MessageKey>> = {
  ubl: 'syntax.ubl',
  cii: 'syntax.cii',
};

/** The text that names each severity. */
export const SEVERITY_KEYS: Readonly<Record<SeverityKind, MessageKey>> = {
  fatal: 'severity.fatal',
  warning: 'severity.warning',
  information: 'severity.information',
};

/** The tone a severity is named in: a fatal finding as a failure, a warning as one. */
export const SEVERITY_TONES: Readonly<Record<SeverityKind, 'danger' | 'warning' | 'text'>> = {
  fatal: 'danger',
  warning: 'warning',
  information: 'text',
};

/** How many rules of each severity the invoice does not satisfy. */
export function countBySeverity(check: InvoiceCheck): Record<SeverityKind, number> {
  const counts: Record<SeverityKind, number> = { fatal: 0, warning: 0, information: 0 };
  for (const ruleSet of check.ruleSets) {
    for (const finding of ruleSet.findings) {
      counts[finding.severity] += 1;
    }
  }
  return counts;
}

/** The names of the profiles that hold less than an invoice, as published. */
export const PARTIAL_PROFILE_NAMES: Readonly<Record<PartialProfileKind, string>> = {
  minimum: 'MINIMUM',
  basicWl: 'BASIC WL',
};

/** The text that tells the user why a file was not checked. */
export function refusalMessage(refusal: Refusal): Message {
  if (isFileRefusal(refusal)) {
    return fileRefusalMessage(refusal);
  }
  switch (refusal.reason) {
    case 'notUtf8':
      return { name: 'refusal.notUtf8' };
    case 'malformed':
      return { name: 'refusal.malformed', values: { detail: refusal.detail } };
    case 'tooDeeplyNested':
      return { name: 'refusal.tooDeeplyNested', values: { limit: refusal.limit } };
    case 'unsupportedDocument':
      return { name: 'refusal.unsupportedDocument', values: { element: refusal.element } };
    case 'lessThanInvoice':
      return {
        name: 'refusal.lessThanInvoice',
        values: { profile: PARTIAL_PROFILE_NAMES[refusal.profile] },
      };
    case 'zugferd1':
      return { name: 'refusal.zugferd1' };
    case 'noEmbeddedInvoice':
      return { name: 'refusal.noEmbeddedInvoice' };
    case 'severalInvoices':
      return { name: 'refusal.severalInvoices' };
    case 'embeddedDamaged':
      return { name: 'refusal.embeddedDamaged' };
    case 'embeddedTooLarge':
      return {
        name: 'refusal.embeddedTooLarge',
        values: { mebibytes: refusal.limitBytes / BYTES_PER_MEBIBYTE },
      };
    case 'encryptedPdf':
      return { name: 'draft.refusal.encrypted' };
    case 'damagedPdf':
      return { name: 'draft.refusal.notAPdf' };
    case 'nothingToCheck':
      return { name: 'refusal.nothingToCheck' };
    case 'internal':
      return { name: 'refusal.internal' };
  }
}
