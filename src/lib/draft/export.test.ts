// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import { LOCALES } from '#lib/i18n/locale.ts';
import { MESSAGES } from '#lib/i18n/translate.ts';
import type { DraftEntry } from '#lib/ipc/bindings/DraftEntry.ts';
import type { DraftSlot } from '#lib/ipc/bindings/DraftSlot.ts';
import type { GapView } from '#lib/ipc/bindings/GapView.ts';
import type { InvoiceCheck } from '#lib/ipc/bindings/InvoiceCheck.ts';
import type { InvoiceDraft } from '#lib/ipc/bindings/InvoiceDraft.ts';

import {
  brokenRules,
  type ExportFailure,
  failureMessages,
  gapMessage,
  type GapNames,
  worthALook,
} from './export.ts';

const NAMES: GapNames = {
  term: (identifier) => `<${identifier}>`,
  syntax: (syntax) => syntax.toUpperCase(),
};

const CHECK: InvoiceCheck = {
  fileName: 'invoice.xml',
  embedded: false,
  draftable: true,
  syntax: 'cii',
  profile: 'en16931',
  specificationIdentifier: null,
  ruleCoverage: 'applied',
  conforms: false,
  schemaFindings: [{ code: 'cvc-1', message: 'An element is missing.', location: '/Invoice' }],
  ruleSets: [
    {
      publication: { title: '', version: null, published: '', license: null, source: '' },
      findings: [
        {
          ruleId: 'BR-CO-15',
          severity: 'fatal',
          message: 'The total differs.',
          location: '/Invoice',
          evaluationError: null,
        },
      ],
    },
  ],
};

const GAPS: readonly GapView[] = [
  { reason: 'needs', given: 'BT-14', needed: 'BT-13' },
  { reason: 'lacks', needed: 'BT-110' },
  { reason: 'cardNetwork' },
  { reason: 'severalPrecedingInvoices' },
  { reason: 'noteLikeSubject' },
  { reason: 'noteSubject' },
  { reason: 'vatTotals', total: 'BT-110', accounting: 'BT-111' },
  { reason: 'vatTotalAlone', total: 'BT-110', accounting: 'BT-111' },
];

const FAILURES: readonly ExportFailure[] = [
  { kind: 'changed' },
  { kind: 'noInvoice' },
  ...GAPS.flatMap((gap): ExportFailure[] => [
    { kind: 'notExpressible', gap, otherCan: true },
    { kind: 'notExpressible', gap, otherCan: false },
  ]),
  { kind: 'rejected', check: CHECK },
  { kind: 'exists', name: 'invoice.xml' },
  { kind: 'unwritable' },
  { kind: 'internal' },
];

const placeholders = (text: string): Set<string> =>
  new Set([...text.matchAll(/\{(\w+)\}/gu)].map((match) => match[1] ?? ''));

/** A draft of slots with the values given, only what is looked at of each. */
function draftOf(
  slots: {
    origins?: DraftEntry['origin'][];
    adjusted?: boolean;
    hints?: number;
    onPage?: boolean;
  }[],
  madeFromInvoice: InvoiceDraft['madeFromInvoice'] = null,
): InvoiceDraft {
  return {
    madeFromInvoice,
    slots: slots.map(({ origins = [], adjusted = false, hints = 0, onPage = false }) => ({
      entries: origins.map((origin) => ({ origin })),
      adjustment: adjusted ? {} : null,
      hints: Array.from({ length: hints }, () => ({})),
      pageDifference: onPage ? {} : null,
    })) as unknown as DraftSlot[],
  } as InvoiceDraft;
}

// The table of worthALook, row by row.
describe('worthALook', () => {
  it('names the values the page does not print as they stand, by their number', () => {
    expect(worthALook(draftOf([{ origins: ['rule', 'user'] }]))).toEqual([]);
    expect(
      worthALook(
        draftOf([
          { origins: ['derived'] },
          { origins: ['derived', 'model'], hints: 1 },
          { origins: ['rule'], adjusted: true },
        ]),
      ),
    ).toEqual([
      { name: 'export.lookAt.derived', values: { count: 2 } },
      { name: 'export.lookAt.suggestedOne' },
      { name: 'export.lookAt.adjustedOne' },
      { name: 'export.lookAt.differsOne' },
    ]);
  });

  it('tells what the pages show otherwise from amounts that differ when recalculated', () => {
    expect(worthALook(draftOf([{ hints: 1, onPage: true }, { onPage: true }]))).toEqual([
      { name: 'export.lookAt.differsOne' },
      { name: 'export.lookAt.pages', values: { count: 2 } },
    ]);
    expect(worthALook(draftOf([{ onPage: true }]))).toEqual([{ name: 'export.lookAt.pagesOne' }]);
  });

  it('names first what the export lacks of the e-invoice of the draft', () => {
    const source = {
      attachments: ['a.pdf', 'b.pdf'],
      documentFiles: [],
      others: 3,
      specification: null,
      test: true,
      groupingLines: ['1'],
    };
    expect(worthALook(draftOf([{ origins: ['derived'] }], source))).toEqual([
      { name: 'export.lookAt.attached', values: { count: 2 } },
      { name: 'export.lookAt.test' },
      { name: 'export.lookAt.groupingOne' },
      { name: 'export.lookAt.derivedOne' },
    ]);
  });
});

describe('failureMessages', () => {
  it.each(FAILURES)('gives every text of $kind the values it asks for', (failure) => {
    for (const { name, values } of failureMessages(failure, 'ubl', NAMES)) {
      for (const locale of LOCALES) {
        expect(placeholders(MESSAGES[locale][name]), `${locale} ${name}`).toEqual(
          new Set(Object.keys(values ?? {})),
        );
      }
    }
  });

  it('names the other format only where that leads to a file', () => {
    const gap: GapView = { reason: 'needs', given: 'BT-14', needed: 'BT-13' };
    expect(failureMessages({ kind: 'notExpressible', gap, otherCan: true }, 'ubl', NAMES)).toEqual([
      {
        name: 'export.gap.needs',
        values: { given: '<BT-14>', needed: '<BT-13>', format: 'UBL' },
      },
      { name: 'export.gap.tryOther', values: { other: 'CII' } },
    ]);
    expect(
      failureMessages({ kind: 'notExpressible', gap, otherCan: false }, 'cii', NAMES)[1],
    ).toEqual({ name: 'export.gap.changeDraft' });
  });
});

it('says each gap in a text of its own', () => {
  const keys = GAPS.map((gap) => gapMessage(gap, 'ubl', NAMES).name);
  expect(new Set(keys).size).toBe(GAPS.length);
});

it('lists what the schema says before the rules', () => {
  expect(brokenRules(CHECK).map((rule) => rule.ruleId)).toEqual(['cvc-1', 'BR-CO-15']);
});
