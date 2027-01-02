// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What is said around the export of the e-invoice of a draft: what is worth a
// look before it, and why it was not written.

import type { Message } from '#lib/file/summary.ts';
import type { MessageKey } from '#lib/i18n/translate.ts';
import type { ExportOutcome } from '#lib/ipc/bindings/ExportOutcome.ts';
import type { GapView } from '#lib/ipc/bindings/GapView.ts';
import type { InvoiceCheck } from '#lib/ipc/bindings/InvoiceCheck.ts';
import type { InvoiceDraft } from '#lib/ipc/bindings/InvoiceDraft.ts';
import type { RuleNote } from '#lib/ipc/bindings/RuleNote.ts';
import type { SyntaxKind } from '#lib/ipc/bindings/SyntaxKind.ts';

/** The draft an export is asked for, with what is worth a look before it. */
export interface ExportAsked {
  /** What the core holds the draft by. */
  readonly draft: number;
  /** The revision the user compares, the only one exported. */
  readonly revision: number;
  readonly lookAt: readonly Message[];
  /** Whether it was made from an e-invoice, which may have been sent. */
  readonly ofInvoice: boolean;
}

/** The two syntaxes, in the order they are offered. */
export const SYNTAXES: readonly SyntaxKind[] = ['ubl', 'cii'];

/** Kinds of values worth a look, each by the text for one and for several. */
const LOOK_AT = {
  attached: ['export.lookAt.attachedOne', 'export.lookAt.attached'],
  test: ['export.lookAt.test', 'export.lookAt.test'],
  grouping: ['export.lookAt.groupingOne', 'export.lookAt.grouping'],
  derived: ['export.lookAt.derivedOne', 'export.lookAt.derived'],
  model: ['export.lookAt.suggestedOne', 'export.lookAt.suggested'],
  adjusted: ['export.lookAt.adjustedOne', 'export.lookAt.adjusted'],
  differs: ['export.lookAt.differsOne', 'export.lookAt.differs'],
  pages: ['export.lookAt.pagesOne', 'export.lookAt.pages'],
} as const satisfies Record<string, readonly [MessageKey, MessageKey]>;

/**
 * What of a draft is worth a look before it is exported, by kind and number:
 * what of its e-invoice it lacks, and the values that are not as they were
 * printed.
 *
 * | The values                                  | Named               |
 * | ------------------------------------------- | ------------------- |
 * | files of the e-invoice that are not         | missing             |
 * | exported                                    |                     |
 * | a test, as the e-invoice says               | that it was one     |
 * | lines of the e-invoice that sum up others   | their number        |
 * | calculated from others of the page          | calculated          |
 * | suggested                                   | suggested           |
 * | written with another sign than printed      | with another sign   |
 * | amounts that differ from what their parts   | differing           |
 * | make                                        |                     |
 * | that the pages show otherwise than the      | differing from the  |
 * | e-invoice                                   | PDF                 |
 * | read as printed, or entered by the user     | not                 |
 */
export function worthALook(draft: InvoiceDraft): Message[] {
  const entries = draft.slots.flatMap((slot) => slot.entries);
  const source = draft.madeFromInvoice;
  const counts: Record<keyof typeof LOOK_AT, number> = {
    attached: source?.attachments.length ?? 0,
    test: source?.test === true ? 1 : 0,
    grouping: source?.groupingLines.length ?? 0,
    derived: entries.filter((entry) => entry.origin === 'derived').length,
    model: entries.filter((entry) => entry.origin === 'model').length,
    adjusted: draft.slots.filter((slot) => slot.adjustment !== null).length,
    differs: draft.slots.reduce((sum, slot) => sum + slot.hints.length, 0),
    pages: draft.slots.filter((slot) => slot.pageDifference !== null).length,
  };
  return (Object.keys(LOOK_AT) as (keyof typeof LOOK_AT)[])
    .filter((kind) => counts[kind] > 0)
    .map((kind) => {
      const [one, several] = LOOK_AT[kind];
      const count = counts[kind];
      return count === 1 ? { name: one } : { name: several, values: { count } };
    });
}

/** The names a text about a gap takes: of a term, and of a syntax. */
export interface GapNames {
  readonly term: (identifier: string) => string;
  readonly syntax: (syntax: SyntaxKind) => string;
}

/** The syntax that is not this one. */
export function otherSyntax(syntax: SyntaxKind): SyntaxKind {
  return syntax === 'ubl' ? 'cii' : 'ubl';
}

/** Why a syntax cannot express the invoice of a draft. */
export function gapMessage(gap: GapView, syntax: SyntaxKind, names: GapNames): Message {
  const format = names.syntax(syntax);
  switch (gap.reason) {
    case 'needs':
      return {
        name: 'export.gap.needs',
        values: { given: names.term(gap.given), needed: names.term(gap.needed), format },
      };
    case 'lacks':
      return { name: 'export.gap.lacks', values: { needed: names.term(gap.needed), format } };
    case 'cardNetwork':
      return { name: 'export.gap.cardNetwork', values: { format } };
    case 'severalPrecedingInvoices':
      return { name: 'export.gap.severalPrecedingInvoices', values: { format } };
    case 'noteLikeSubject':
      return { name: 'export.gap.noteLikeSubject', values: { format } };
    case 'noteSubject':
      return { name: 'export.gap.noteSubject', values: { format } };
    case 'vatTotals':
    case 'vatTotalAlone':
      return {
        name: `export.gap.${gap.reason}`,
        values: { total: names.term(gap.total), accounting: names.term(gap.accounting), format },
      };
  }
}

/** What an export that wrote nothing says, sentence by sentence. */
export type ExportFailure = Exclude<
  ExportOutcome,
  { readonly kind: 'exported' | 'cancelled' | 'closed' }
>;

/**
 * Why an export wrote nothing, sentence by sentence.
 *
 * | It ended with                          | Said                                 |
 * | -------------------------------------- | ------------------------------------ |
 * | a draft changed since it was asked for | that, and to begin again             |
 * | a draft that becomes no invoice        | that the form says what it lacks     |
 * | what the syntax cannot express         | what, and what to do: the other      |
 * |                                        | syntax where that can, else the draft |
 * | an invoice that fails the check        | that; its rules are listed below     |
 * | a file that is there already           | that none is written over            |
 * | a file that could not be written       | that                                 |
 * | a failure of the program               | that                                 |
 */
export function failureMessages(
  failure: ExportFailure,
  syntax: SyntaxKind,
  names: GapNames,
): Message[] {
  switch (failure.kind) {
    case 'changed':
      return [{ name: 'export.changed' }];
    case 'noInvoice':
      return [{ name: 'app.unavailable.noInvoice' }];
    case 'notExpressible':
      return [
        gapMessage(failure.gap, syntax, names),
        failure.otherCan
          ? { name: 'export.gap.tryOther', values: { other: names.syntax(otherSyntax(syntax)) } }
          : { name: 'export.gap.changeDraft' },
      ];
    case 'rejected':
      return [{ name: 'export.rejected' }];
    case 'exists':
      return [{ name: 'export.exists', values: { name: failure.name } }];
    case 'unwritable':
      return [{ name: 'export.unwritable' }];
    case 'internal':
      return [{ name: 'export.internal' }];
  }
}

/** The rules a check says are broken, those of the XML Schema first, in one list. */
export function brokenRules(check: InvoiceCheck): RuleNote[] {
  return [
    ...check.schemaFindings.map(({ code, message, location }): RuleNote => ({
      ruleId: code,
      severity: 'fatal',
      message,
      location,
      evaluationError: null,
    })),
    ...check.ruleSets.flatMap((set) => set.findings),
  ];
}
