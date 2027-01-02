// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import type { DraftEntry } from '#lib/ipc/bindings/DraftEntry.ts';
import type { DraftSlot } from '#lib/ipc/bindings/DraftSlot.ts';

import { removalNotes } from './questions.ts';

function entry(origin: DraftEntry['origin']): DraftEntry {
  return {
    number: 1,
    term: null,
    within: [],
    text: 'x',
    scheme: null,
    origin,
    location: null,
    stated: false,
  };
}

function slot(part: Partial<DraftSlot>): DraftSlot {
  return {
    number: 1,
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

const said = (field: DraftSlot, demanded: boolean): string[] =>
  removalNotes(field, demanded).map((note) => `${note.key}${note.warns ? '!' : ''}`);

// The table of removalNotes (questions.ts), row by row.
describe('removalNotes', () => {
  it.each<[string, Partial<DraftSlot>, boolean, string[]]>([
    ['a value read', { entries: [entry('rule')] }, false, ['draft.remove.kept']],
    [
      'a value worked out from the page',
      { entries: [entry('derived')] },
      false,
      ['draft.remove.kept'],
    ],
    [
      'a value typed over one read',
      { entries: [entry('user')], read: [entry('rule')] },
      false,
      ['draft.remove.kept', 'draft.remove.lost'],
    ],
    [
      'a value typed where none was read',
      { entries: [entry('user')], read: [] },
      false,
      ['draft.remove.lost'],
    ],
    ['empty, nothing read', { added: true }, false, ['draft.remove.empty']],
    ['empty, a value read was removed', { read: [entry('rule')] }, false, ['draft.remove.kept']],
    [
      'a value read where its term cannot stand',
      { entries: [entry('rule')], settable: false },
      false,
      ['draft.remove.gone!'],
    ],
    [
      'a demanded value read',
      { entries: [entry('rule')] },
      true,
      ['draft.remove.required!', 'draft.remove.kept'],
    ],
    [
      'a demanded field that is empty',
      { added: true },
      true,
      ['draft.remove.required!', 'draft.remove.empty'],
    ],
  ])('%s', (_name, part, demanded, notes) => {
    expect(said(slot(part), demanded)).toEqual(notes);
  });
});
