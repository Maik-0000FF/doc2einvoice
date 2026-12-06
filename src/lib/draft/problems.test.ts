// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The table of problemsOf (problems.ts), row by row.

import { describe, expect, it } from 'vitest';

import type { DraftSlot } from '#lib/ipc/bindings/DraftSlot.ts';
import type { GroupProblem } from '#lib/ipc/bindings/GroupProblem.ts';
import type { InvoiceDraft } from '#lib/ipc/bindings/InvoiceDraft.ts';

import { problemsOf } from './problems.ts';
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
