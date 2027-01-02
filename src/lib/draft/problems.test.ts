// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The tables of problemsOf, sourceOf, countByTone and statusTone
// (problems.ts), row by row.

import { describe, expect, it } from 'vitest';

import type { DraftSlot } from '#lib/ipc/bindings/DraftSlot.ts';
import type { GroupProblem } from '#lib/ipc/bindings/GroupProblem.ts';
import type { InvoiceDraft } from '#lib/ipc/bindings/InvoiceDraft.ts';

import {
  countByTone,
  countMessages,
  type DraftStatus,
  hintsOf,
  pageDifferencesOf,
  problemsOf,
  schemeTone,
  sourceOf,
  statusTone,
  valueTone,
} from './problems.ts';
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
    hints: [],
    pageDifference: null,
    offered: false,
    demandedBy: [],
    removal: 'deletes',
    requirement: 'optional',
    requiredByLaw: [],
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
    pdf: 'drawable',
    unsaved: false,
    history: { steps: [], marker: 0, folders: [], canBack: false, canOn: false },
    savedName: null,
    readOnly: false,
    historyNote: null,
    embeddedNote: null,
    madeFromInvoice: null,
    taxLaw: {
      choice: { kind: 'automatic' },
      detected: { kind: 'country', country: 'DE', found: 'sellerCountry' },
      seller: 'DE',
      kept: null,
      check: { kind: 'checked', country: 'DE' },
      automatic: { kind: 'checked', country: 'DE' },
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

// The tables of valueTone and schemeTone (problems.ts), row by row: BT-49
// has to name a scheme, BT-29 may, BT-158 has to and offers no choice.
describe('valueTone and schemeTone', () => {
  const CHOSEN = { identifier: 'EM', version: null };

  it.each([
    ['sound', 49, [], undefined],
    ['missing its value', 49, ['missing'], 'warning'],
    ['holding a wrong value', 49, ['blank'], 'danger'],
    ['a wrong value and a missing one', 49, ['missing', 'conflict'], 'danger'],
    ['its scheme missing, with a choice', 49, ['schemeMissing'], undefined],
    ['its scheme missing, without a choice', 158, ['schemeMissing'], 'danger'],
  ] as const)('frames the text: %s', (_case, number, problems, tone) => {
    expect(valueTone(slot(number, [...problems]))).toBe(tone);
  });

  it.each([
    ['a value whose scheme is missing', 49, ['schemeMissing'], null, 'danger'],
    ['a value whose scheme is wrong', 49, ['schemeBlank'], CHOSEN, 'danger'],
    ['value missing, no scheme chosen', 49, ['missing'], null, 'warning'],
    ['missing by law, no scheme chosen', 49, ['missingByLaw'], null, 'warning'],
    ['value missing, a scheme chosen', 49, ['missing'], CHOSEN, undefined],
    ['value missing, no scheme asked for', 29, ['missing'], null, undefined],
    ['empty, not asked for', 49, [], null, undefined],
    ['wrong in its text alone', 49, ['blank'], CHOSEN, undefined],
  ] as const)('frames the choice of the scheme: %s', (_case, number, problems, shown, tone) => {
    expect(schemeTone(slot(number, [...problems]), shown)).toBe(tone);
  });
});

// The table of statusTone (problems.ts), row by row.
describe('statusTone', () => {
  const status = (part: Partial<DraftStatus>): DraftStatus => ({
    text: '',
    problems: [],
    hints: undefined,
    pageDifferences: undefined,
    origins: [],
    missing: 0,
    errors: 0,
    lawNotice: undefined,
    lawToMend: false,
    conversion: 'incomplete',
    history: { undo: false, redo: false },
    historyLists: { undo: [], redo: [] },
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

  it('is yellow where no tax law is checked for a reason the user can mend', () => {
    expect(statusTone(status({ conversion: 'complete', lawToMend: true }))).toBe('warning');
  });
});

// The tables of sourceOf and countByTone (problems.ts), row by row.
describe('sourceOf and countByTone', () => {
  it('take only a value tax law asks for as a problem of tax law', () => {
    expect(sourceOf('missingByLaw')).toBe('taxLaw');
    expect(sourceOf('missing')).toBe('standard');
    expect(sourceOf('gap')).toBe('standard');
    expect(sourceOf('unknownCode')).toBe('standard');
  });

  it('count none without problems', () => {
    expect(countByTone([])).toEqual({ lacking: 0, wrong: 0 });
  });

  it('count values missing by the standard or by law, and occurrences missing, as lacking', () => {
    const problems = problemsOf(draft([slot(1, ['missing', 'missingByLaw'])], [GAP]));
    expect(countByTone(problems)).toEqual({ lacking: 3, wrong: 0 });
  });

  it('count each problem by its tone, of fields and of groups', () => {
    const problems = problemsOf(
      draft([slot(1, ['missing', 'blank']), slot(37, ['unknownCode'])], [GAP]),
    );
    expect(countByTone(problems)).toEqual({ lacking: 2, wrong: 2 });
  });
});

// The table of countMessages (problems.ts), row by row.
describe('countMessages', () => {
  it('says each count in the form for one or for more, only where there is one', () => {
    expect(countMessages(1, 0)).toEqual([{ name: 'app.problemsLackingOne', values: { count: 1 } }]);
    expect(countMessages(3, 0)).toEqual([{ name: 'app.problemsLacking', values: { count: 3 } }]);
    expect(countMessages(0, 1)).toEqual([{ name: 'app.problemsWrongOne', values: { count: 1 } }]);
    expect(countMessages(3, 2)).toEqual([
      { name: 'app.problemsLacking', values: { count: 3 } },
      { name: 'app.problemsWrong', values: { count: 2 } },
    ]);
    expect(countMessages(0, 0)).toEqual([]);
  });
});

describe('pageDifferencesOf', () => {
  it('finds each at its field, in the order of the form', () => {
    const pageDifference = { stated: 'RE-1', printed: 'RE-2', location: null };
    const first = { ...slot(1, []), pageDifference };
    const last = { ...slot(3, []), pageDifference };
    const found = pageDifferencesOf(draft([first, slot(2, []), last], []));
    expect(found.map((each) => each.target.key)).toEqual([keyOf(first), keyOf(last)]);
    expect(found[0]?.difference).toBe(pageDifference);
    expect(pageDifferencesOf(undefined)).toEqual([]);
  });
});

// The table of hintsOf (problems.ts), row by row.
describe('hintsOf', () => {
  const hint = {
    calculation: { kind: 'lineNetSum' },
    calculated: '15.00',
    written: '16.00',
  } as const;

  it('finds none without a draft or without hints', () => {
    expect(hintsOf(undefined)).toEqual([]);
    expect(hintsOf(draft([slot(1, [])], []))).toEqual([]);
  });

  it('finds each hint at its field, in the order of the form', () => {
    const first = { ...slot(1, []), hints: [hint] };
    const second = { ...slot(2, []), hints: [hint, hint] };
    expect(hintsOf(draft([first, second], [])).map((each) => each.target.key)).toEqual([
      keyOf(first),
      keyOf(second),
      keyOf(second),
    ]);
  });
});
