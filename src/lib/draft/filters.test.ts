// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import type { DraftEntry } from '#lib/ipc/bindings/DraftEntry.ts';
import type { DraftSlot } from '#lib/ipc/bindings/DraftSlot.ts';

import {
  countWith,
  type FilterContext,
  type FormFilter,
  filtersInForce,
  hiddenProblems,
  keeps,
  NO_FILTER,
} from './filters.ts';

function value(page: number | null): DraftEntry {
  return {
    number: 1,
    term: null,
    within: [],
    text: 'x',
    scheme: null,
    origin: page === null ? 'user' : 'rule',
    location: page === null ? null : { page, left: 1, top: 2, right: 3, bottom: 4 },
    stated: false,
  };
}

function slot(number: number, part: Partial<DraftSlot> = {}): DraftSlot {
  return {
    number,
    term: null,
    within: [],
    path: [],
    settable: true,
    entries: [],
    read: null,
    added: false,
    problems: [],
    adjustment: null,
    hints: [],
    pageDifference: null,
    offered: false,
    demandedBy: [],
    removal: 'deletes',
    requirement: 'optional',
    requiredByLaw: [],
    ...part,
  };
}

const ON_0 = slot(1, { entries: [value(0)] });
const ON_1 = slot(2, { entries: [value(1)] });
const TYPED_READ_ON_1 = slot(3, { entries: [value(null)], read: [value(1)] });
const MISSING = slot(4, { problems: ['missing'] });
const TYPED_ONLY = slot(5, { entries: [value(null)], read: [] });
const ADDED = slot(6, { added: true });
const ADDED_AND_FILLED = slot(7, { added: true, entries: [value(null)], read: [] });

const CONTEXT: FilterContext = {
  visiblePage: 1,
  hasProblem: (each) => each.problems.length > 0,
};
const HIDDEN: FilterContext = { ...CONTEXT, visiblePage: undefined };

const PAGE_1: FormFilter = { ...NO_FILTER, page: { kind: 'page', page: 1 } };
const PROBLEMS: FormFilter = { ...NO_FILTER, problems: true };
const CHANGED: FormFilter = { ...NO_FILTER, changed: true };
const REQUIRED: FormFilter = { ...NO_FILTER, required: true };
const DEMANDED = slot(8, { entries: [value(0)], requirement: 'required' });
const VISIBLE: FormFilter = { ...NO_FILTER, page: { kind: 'visible' } };

describe('keeps', () => {
  it.each<[string, FormFilter, DraftSlot, FilterContext, boolean]>([
    ['no filter', NO_FILTER, MISSING, CONTEXT, true],
    ['page 1, read there', PAGE_1, ON_1, CONTEXT, true],
    ['page 1, typed, read there before', PAGE_1, TYPED_READ_ON_1, CONTEXT, true],
    ['page 1, read on page 0', PAGE_1, ON_0, CONTEXT, false],
    ['page 1, missing', PAGE_1, MISSING, CONTEXT, false],
    ['page 1, typed only', PAGE_1, TYPED_ONLY, CONTEXT, false],
    ['the visible page', VISIBLE, ON_1, CONTEXT, true],
    ['the visible page, elsewhere', VISIBLE, ON_0, CONTEXT, false],
    ['the visible page, the PDF hidden', VISIBLE, ON_0, HIDDEN, true],
    ['only problems, one', PROBLEMS, MISSING, CONTEXT, true],
    ['only problems, none', PROBLEMS, ON_0, CONTEXT, false],
    ['only changed, changed', CHANGED, TYPED_READ_ON_1, CONTEXT, true],
    ['only changed, as read', CHANGED, ON_0, CONTEXT, false],
    ['only required, demanded', REQUIRED, DEMANDED, CONTEXT, true],
    ['only required, demanded by nothing', REQUIRED, ON_0, CONTEXT, false],
    [
      'page 1 and problems, a problem without page',
      { ...PAGE_1, problems: true },
      MISSING,
      CONTEXT,
      false,
    ],
    ['page 1, added and empty', PAGE_1, ADDED, CONTEXT, true],
    ['only problems, added and empty', PROBLEMS, ADDED, CONTEXT, true],
    ['only changed, added and empty', CHANGED, ADDED, CONTEXT, true],
    ['page 1, added and filled', PAGE_1, ADDED_AND_FILLED, CONTEXT, false],
  ])('%s', (_name, filter, place, context, kept) => {
    expect(keeps(place, filter, context)).toBe(kept);
  });
});

describe('countWith', () => {
  const ALL = [ON_0, ON_1, TYPED_READ_ON_1, MISSING, TYPED_ONLY];

  it('counts a choice together with the filters in force', () => {
    expect(countWith(ALL, NO_FILTER, { problems: true }, CONTEXT)).toBe(1);
    expect(countWith(ALL, PAGE_1, { problems: true }, CONTEXT)).toBe(0);
    expect(countWith(ALL, PROBLEMS, { page: { kind: 'page', page: 1 } }, CONTEXT)).toBe(0);
    expect(countWith(ALL, CHANGED, { page: { kind: 'page', page: 1 } }, CONTEXT)).toBe(1);
  });

  it('counts the problems the filters hide', () => {
    expect(hiddenProblems(ALL, NO_FILTER, CONTEXT)).toBe(0);
    expect(hiddenProblems(ALL, PAGE_1, CONTEXT)).toBe(1);
  });
});

describe('filtersInForce', () => {
  it('counts each filter in force once', () => {
    expect(filtersInForce(NO_FILTER)).toBe(0);
    expect(filtersInForce({ ...PAGE_1, problems: true, changed: true, required: true })).toBe(4);
  });
});
