// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import type { InvoiceSourceView } from '#lib/ipc/bindings/InvoiceSourceView.ts';

import { hasUntaken, type NoteWords, sourceNote } from './source-note.ts';

const NOTHING: InvoiceSourceView = {
  attachments: [],
  documentFiles: [],
  others: 0,
  specification: null,
  test: false,
  groupingLines: [],
};

const WORDS: NoteWords = {
  together: (names) => names.join('+'),
  more: (count) => `${String(count)} more`,
};

const names = (source: Partial<InvoiceSourceView>): string[] | undefined =>
  sourceNote({ ...NOTHING, ...source }, WORDS)?.messages.map((message) => message.name);

// The table of sourceNote, row by row.
describe('what a draft says of its e-invoice', () => {
  it('says nothing where the draft holds all of it', () => {
    expect(sourceNote(NOTHING, WORDS)).toBeUndefined();
    expect(hasUntaken(NOTHING)).toBe(false);
  });

  it.each<[Partial<InvoiceSourceView>, string, string]>([
    [{ attachments: ['a.pdf'] }, 'draft.source.attachmentsOne', 'warning'],
    [{ attachments: ['a.pdf', 'b.pdf'] }, 'draft.source.attachments', 'warning'],
    [{ test: true }, 'draft.source.test', 'warning'],
    [{ groupingLines: ['1'] }, 'draft.source.groupingOne', 'warning'],
    [{ groupingLines: ['1', '2'] }, 'draft.source.grouping', 'warning'],
    [{ specification: 'urn:x' }, 'draft.source.specification', 'notice'],
    [{ others: 1 }, 'draft.source.othersOne', 'notice'],
    [{ others: 3 }, 'draft.source.others', 'notice'],
  ])('tells %o', (source, name, tone) => {
    const note = sourceNote({ ...NOTHING, ...source }, WORDS);
    expect(note?.messages.map((message) => message.name)).toEqual([name]);
    expect(note?.tone).toBe(tone);
  });

  it('puts the attached files first and the count last', () => {
    expect(
      names({
        others: 4,
        specification: 'urn:x',
        groupingLines: ['1'],
        test: true,
        attachments: ['a.pdf'],
      }),
    ).toEqual([
      'draft.source.attachmentsOne',
      'draft.source.test',
      'draft.source.groupingOne',
      'draft.source.specification',
      'draft.source.others',
    ]);
  });

  it('names a few and counts the others', () => {
    const attachments = ['a', 'b', 'c', 'd', 'e', 'f', 'g'];
    expect(sourceNote({ ...NOTHING, attachments }, WORDS)?.messages[0]?.values).toEqual({
      names: 'a+b+c+d+e+2 more',
      count: 7,
    });
  });

  it('has a list where values were left out', () => {
    expect(hasUntaken({ ...NOTHING, attachments: ['a'] })).toBe(true);
    expect(hasUntaken({ ...NOTHING, others: 1 })).toBe(true);
    expect(hasUntaken({ ...NOTHING, specification: 'urn:x' })).toBe(false);
  });
});
