// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import type { DraftEntry } from '#lib/ipc/bindings/DraftEntry.ts';
import type { EntryPlace } from '#lib/ipc/bindings/EntryPlace.ts';
import type { EntryScheme } from '#lib/ipc/bindings/EntryScheme.ts';
import type { InvoiceDraft } from '#lib/ipc/bindings/InvoiceDraft.ts';

import {
  answered,
  candidatesOf,
  failed,
  fieldText,
  occurrencesOf,
  originOf,
  pagesOf,
  schemeOf,
  type SlotRow,
  slotsOf,
} from './slots.ts';

const INVOICE_NUMBER = 1;
const ITEM_NAME = 153;
const LINE = 25;
const DRAFT = 7;
const OTHER_DRAFT = 8;

const ROUTING: EntryScheme = { identifier: '0088', version: null };
const OTHER_ROUTING: EntryScheme = { identifier: '0204', version: null };

function line(index: number): EntryPlace {
  return { occurrence: { group: LINE, index }, groupIdentifier: 'BG-25' };
}

function entry(part: Partial<DraftEntry>): DraftEntry {
  return {
    number: INVOICE_NUMBER,
    term: { identifier: 'BT-1', dataType: 'identifier' },
    within: [],
    text: 'RE-1',
    scheme: null,
    origin: 'rule',
    location: null,
    settable: true,
    ...part,
  };
}

function onPage(page: number): DraftEntry['location'] {
  return { page, left: 1, top: 2, right: 3, bottom: 4 };
}

function draft(entries: DraftEntry[]): InvoiceDraft {
  return { id: DRAFT, revision: 0, fileName: 'invoice.pdf', entries, pages: [] };
}

function row(part: Partial<SlotRow>): SlotRow {
  const [first] = slotsOf(draft([entry({})]));
  if (first === undefined) {
    throw new Error('one entry makes one row');
  }
  return { ...first, ...part };
}

describe('slotsOf', () => {
  it('makes a row for each place, in the order of the draft', () => {
    const number = entry({});
    const candidate = entry({ text: 'RE-7' });
    const firstItem = entry({ number: ITEM_NAME, within: [line(0)], text: 'A' });
    const secondItem = entry({ number: ITEM_NAME, within: [line(1)], text: 'B' });

    const rows = slotsOf(draft([number, firstItem, secondItem, candidate]));

    expect(rows.map((slot) => slot.entries)).toEqual([
      [number, candidate],
      [firstItem],
      [secondItem],
    ]);
    expect(new Set(rows.map((slot) => slot.key)).size).toBe(rows.length);
    expect(rows.every((slot) => slot.read === null && slot.problem === null)).toBe(true);
    expect(occurrencesOf(rows[1] ?? row({}))).toEqual([{ group: LINE, index: 0 }]);
  });

  it('takes over from its values whether a value can be set at a place', () => {
    const rows = slotsOf(
      draft([entry({}), entry({ number: ITEM_NAME, text: 'misplaced', settable: false })]),
    );

    expect(rows.map((slot) => slot.settable)).toEqual([true, false]);
  });

  it('makes no row of an empty draft', () => {
    expect(slotsOf(draft([]))).toEqual([]);
  });
});

describe('what a row shows', () => {
  const read = entry({ location: onPage(0) });
  const derived = entry({ text: 'RE-7', origin: 'derived', location: onPage(2) });
  const typed = entry({ text: 'RE-2', origin: 'user' });
  const emptied = entry({ text: '', origin: 'user' });

  // | Entries                         | Field   | Origin   | Pages | Candidates     |
  const table: [string, Partial<SlotRow>, string, string | null, string, DraftEntry[]][] = [
    ['one read', { entries: [read] }, 'RE-1', 'rule', '1', []],
    ['two read', { entries: [read, derived] }, '', null, '', [read, derived]],
    ['removed', { entries: [], read: [read] }, '', 'removed', '1', [read]],
    ['typed empty', { entries: [emptied], read: [read] }, '', 'user', '1', [read]],
    [
      'typed over two',
      { entries: [typed], read: [read, derived] },
      'RE-2',
      'user',
      '1, 3',
      [read, derived],
    ],
    ['typed where none', { entries: [typed], read: [] }, 'RE-2', 'user', '', []],
  ];

  it.each(table)('%s', (_, part, field, origin, pages, candidates) => {
    const slot = row(part);
    expect(fieldText(slot)).toBe(field);
    expect(originOf(slot)).toBe(origin);
    expect(pagesOf(slot)).toBe(pages);
    expect(candidatesOf(slot)).toEqual(candidates);
  });
});

describe('schemeOf', () => {
  const withScheme = entry({ scheme: ROUTING });
  const otherScheme = entry({ text: 'RE-7', scheme: OTHER_ROUTING });

  const table: [string, Partial<SlotRow>, EntryScheme | null][] = [
    ['one value with a scheme', { entries: [withScheme] }, ROUTING],
    ['one value without a scheme', { entries: [entry({})] }, null],
    [
      'typed over a value with a scheme',
      { entries: [entry({ origin: 'user' })], read: [withScheme] },
      null,
    ],
    ['removed, the read share a scheme', { entries: [], read: [withScheme, withScheme] }, ROUTING],
    ['several sharing a scheme', { entries: [withScheme, { ...withScheme, text: 'x' }] }, ROUTING],
    ['several differing in their schemes', { entries: [withScheme, otherScheme] }, null],
    ['nothing and nothing read', { entries: [], read: [] }, null],
  ];

  it.each(table)('%s', (_, part, scheme) => {
    expect(schemeOf(row(part))).toEqual(scheme);
  });
});

describe('answered', () => {
  const typed = entry({ text: 'RE-2', origin: 'user' });
  const read = entry({});

  it('takes over the place a change answers with', () => {
    const before = row({ revision: 1, problem: { name: 'draft.edit.refusal.internal' } });

    const after = answered(before, DRAFT, DRAFT, {
      kind: 'changed',
      slot: { revision: 2, entries: [typed], read: [read] },
    });

    expect(after).toEqual({
      ...before,
      entries: [typed],
      read: [read],
      revision: 2,
      problem: null,
    });
  });

  it('drops an answer whose revision is below the one of the row', () => {
    const before = row({ revision: 3 });

    const after = answered(before, DRAFT, DRAFT, {
      kind: 'changed',
      slot: { revision: 2, entries: [typed], read: [read] },
    });

    expect(after).toBe(before);
  });

  it('drops an answer for a draft that is no longer shown', () => {
    const before = row({});

    const after = answered(before, DRAFT, OTHER_DRAFT, {
      kind: 'changed',
      slot: { revision: 1, entries: [typed], read: [read] },
    });

    expect(after).toBe(before);
  });

  it('keeps the values and names why a change was refused', () => {
    const before = row({});

    const after = answered(before, DRAFT, DRAFT, {
      kind: 'refused',
      refusal: { reason: 'tooLong', limit: 10 },
    });

    expect(after.entries).toBe(before.entries);
    expect(after.problem).toEqual({ name: 'draft.edit.refusal.tooLong', values: { limit: 10 } });
  });

  it('passes over a superseded answer', () => {
    const before = row({});

    expect(answered(before, DRAFT, DRAFT, { kind: 'superseded' })).toBe(before);
  });

  it('names a change that could not be sent', () => {
    expect(failed(row({}), new Error('no core')).problem).toEqual({
      name: 'draft.edit.failed',
      values: { detail: 'Error: no core' },
    });
  });
});
