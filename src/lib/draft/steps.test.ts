// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import type { GroupStep } from '#lib/ipc/bindings/GroupStep.ts';
import type { StepView } from '#lib/ipc/bindings/StepView.ts';

import { itemsOf } from '#lib/components/base/menu.ts';

import { historyEntries, shortValue, type StepNames, stepSubject } from './steps.ts';

const NAMES: StepNames = {
  term: (identifier) => `<${identifier}>`,
  section: (step) =>
    step.index === null
      ? step.groupIdentifier
      : `${step.groupIdentifier} #${String(step.index + 1)}`,
};

const LINE: GroupStep = { group: 25, groupIdentifier: 'BG-25', index: 1, id: 1 };
const ITEM: GroupStep = { group: 31, groupIdentifier: 'BG-31', index: null, id: null };
const SELLER: GroupStep = { group: 4, groupIdentifier: 'BG-4', index: null, id: null };

function step(part: Partial<StepView>): StepView {
  return { id: 1, with: [], kind: 'set', place: null, path: [], term: null, value: null, ...part };
}

const term = (identifier: string): StepView['term'] => ({ identifier, dataType: 'text' });

// The table of stepSubject (steps.ts), row by row.
describe('stepSubject', () => {
  it.each<[string, Partial<StepView>, string]>([
    ['a field of the invoice', { term: term('BT-1') }, '<BT-1>'],
    ['a field of a group that stands once', { term: term('BT-27'), path: [SELLER] }, '<BT-27>'],
    [
      'a field deep in an occurrence',
      { term: term('BT-153'), path: [LINE, ITEM] },
      '<BT-153>, BG-25 #2',
    ],
    ['a group added', { kind: 'added', path: [LINE] }, 'BG-25 #2'],
    [
      'a group added in an occurrence',
      {
        kind: 'added',
        path: [LINE, { group: 31, groupIdentifier: 'BG-31', index: null, id: null }],
      },
      'BG-31, BG-25 #2',
    ],
    ['an occurrence deleted', { kind: 'discarded', path: [LINE] }, 'BG-25 #2'],
    ['the whole draft', { kind: 'standard' }, ''],
  ])('%s', (_case, part, named) => {
    expect(stepSubject(step(part), NAMES)).toBe(named);
  });
});

// The table of shortValue (steps.ts), row by row.
describe('shortValue', () => {
  it.each([
    ['short', 'RE-1', 'RE-1'],
    ['long', 'a'.repeat(40), `${'a'.repeat(32)}…`],
    ['cut after a space', `${'a'.repeat(31)} bcd`, `${'a'.repeat(31)}…`],
    ['over several lines', 'one\n  two', 'one two'],
  ])('%s', (_case, value, shown) => {
    expect(shortValue(value)).toBe(shown);
  });
});

// The table of historyEntries (steps.ts), row by row.
describe('historyEntries', () => {
  const say = (key: string, values?: Readonly<Record<string, unknown>>): string =>
    values === undefined ? key : `${key} ${String(values['step'])} ${String(values['count'])}`;

  it('has no entry at all where there is no change', () => {
    expect(historyEntries('undo', [], say)).toEqual([]);
  });

  it('lists the changes under a heading, with their values and what they take along', () => {
    const entries = historyEntries(
      'undo',
      [
        { id: 3, name: 'Third', value: 'RE-3', takes: [] },
        { id: 2, name: 'Second', value: undefined, takes: [3] },
        { id: 1, name: 'First', value: undefined, takes: [3, 2] },
      ],
      say,
    );
    expect(entries[0]).toEqual({ kind: 'heading', label: 'app.undoList' });
    expect(itemsOf(entries).map(({ id, label, note, takes }) => [id, label, note, takes])).toEqual([
      [3, 'Third', 'RE-3', []],
      [2, 'draft.step.withOne Second 1', undefined, [3]],
      [1, 'draft.step.withMore First 2', undefined, [3, 2]],
    ]);
  });
});
