// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The tables of problemsOf, sourceOf, countBySource and statusTone
// (problems.ts), row by row.

import { describe, expect, it } from 'vitest';

import type { DraftSlot } from '#lib/ipc/bindings/DraftSlot.ts';
import type { GroupProblem } from '#lib/ipc/bindings/GroupProblem.ts';
import type { InvoiceDraft } from '#lib/ipc/bindings/InvoiceDraft.ts';

import { countBySource, type DraftStatus, problemsOf, sourceOf, statusTone } from './problems.ts';
import { keyOf } from './slots.ts';

function slot(number: number, problems: DraftSlot['problems']): DraftSlot {
  return {
    number,
    term: { identifier: `BT-${String(number)}`, dataType: 'text' },
    within: [],
    path: [],
    settable: true,
    entries: [],
    read: null,
    added: false,
    problems,
    adjustment: null,
    offered: false,
    demandedBy: [],
  };
}

const GAP: GroupProblem = { groupIdentifier: 'BG-25', within: [], kind: 'gap' };

function draft(slots: DraftSlot[], groupProblems: GroupProblem[] = []): InvoiceDraft {
  return {
    id: 7,
    revision: 0,
    fileName: 'invoice.pdf',
    profile: 'en16931',
    conversion: 'incomplete',
    slots,
    discardable: [],
    kept: [],
    groupProblems,
    pages: [],
    pagesDrawable: true,
    unsaved: false,
    savedName: null,
    readOnly: false,
    taxLaw: {
      choice: { kind: 'automatic' },
      detected: { kind: 'country', country: 'DE', found: 'sellerCountry' },
      check: { kind: 'checked', country: 'DE' },
      countries: [{ country: 'DE', held: true }],
    },
  };
}

/** The problems written out: what each concerns, and the problem. */
const shape = (of: InvoiceDraft): string[] =>
  problemsOf(of).map((each) =>
    each.target.kind === 'field'
      ? `${each.target.key} ${each.problem}`
      : `group ${String(each.target.index)} ${each.problem}`,
  );

describe('problemsOf', () => {
  it('has none without a draft, or where nothing is wrong', () => {
    expect(problemsOf(undefined)).toEqual([]);
    expect(problemsOf(draft([slot(1, [])]))).toEqual([]);
  });

  it('lists each problem of a field at it, in the order of the form', () => {
    const first = slot(1, ['missing']);
    const second = slot(27, ['missing', 'schemeMissing']);
    expect(shape(draft([first, second]))).toEqual([
      `${keyOf(first)} missing`,
      `${keyOf(second)} missing`,
      `${keyOf(second)} schemeMissing`,
    ]);
  });

  it('lists the problems of the groups after those of the fields', () => {
    const first = slot(1, ['missing']);
    expect(shape(draft([first], [GAP, { ...GAP, kind: 'missing' }]))).toEqual([
      `${keyOf(first)} missing`,
      'group 0 gap',
      'group 1 missing',
    ]);
  });
});

// The table of statusTone (problems.ts), row by row.
describe('statusTone', () => {
  const status = (part: Partial<DraftStatus>): DraftStatus => ({
    text: '',
    problems: [],
    missing: 0,
    errors: 0,
    lawNotice: undefined,
    conversion: 'incomplete',
    ...part,
  });

  it('is red where the draft could not be checked, or a value is wrong', () => {
    expect(statusTone(status({ conversion: 'failed' }))).toBe('danger');
    expect(statusTone(status({ errors: 1, missing: 3 }))).toBe('danger');
  });

  it('is yellow where values are lacking, or the draft is no invoice yet', () => {
    expect(statusTone(status({ missing: 2 }))).toBe('warning');
    expect(statusTone(status({ conversion: 'incomplete' }))).toBe('warning');
  });

  it('is green only where the draft becomes an invoice', () => {
    expect(statusTone(status({ conversion: 'complete' }))).toBe('success');
    expect(statusTone(status({ conversion: 'complete', missing: 1 }))).toBe('warning');
  });
});

// The tables of sourceOf and countBySource (problems.ts), row by row.
describe('sourceOf and countBySource', () => {
  it('take only a value tax law asks for as a problem of tax law', () => {
    expect(sourceOf('missingByLaw')).toBe('taxLaw');
    expect(sourceOf('missing')).toBe('standard');
    expect(sourceOf('gap')).toBe('standard');
    expect(sourceOf('unknownCode')).toBe('standard');
  });

  it('count none of either without problems', () => {
    expect(countBySource([])).toEqual({ standard: 0, taxLaw: 0 });
  });

  it('count those of the standard alone where tax law asks for nothing', () => {
    const problems = problemsOf(draft([slot(1, ['missing', 'blank'])], [GAP]));
    expect(countBySource(problems)).toEqual({ standard: 3, taxLaw: 0 });
  });

  it('count each problem by its source, of fields and of groups', () => {
    const problems = problemsOf(
      draft([slot(1, ['missing', 'missingByLaw']), slot(37, ['missingByLaw'])], [GAP]),
    );
    expect(countBySource(problems)).toEqual({ standard: 2, taxLaw: 2 });
  });
});
