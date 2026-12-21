// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import type { GroupStep } from '#lib/ipc/bindings/GroupStep.ts';
import type { HistoryView } from '#lib/ipc/bindings/HistoryView.ts';
import type { StepView } from '#lib/ipc/bindings/StepView.ts';

import { markerAtKey, shortValue, type StepNames, stepsChanged, stepSubject } from './steps.ts';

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
  return {
    id: 1,
    kind: 'set',
    place: null,
    inStead: null,
    path: [],
    term: null,
    value: null,
    valueBefore: null,
    suppressed: false,
    failed: false,
    ...part,
  };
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

// The table of markerAtKey (steps.ts), row by row.
describe('markerAtKey', () => {
  it.each([
    [1, 'draft.history.markerAtOne'],
    [0, 'draft.history.markerAt'],
    [2, 'draft.history.markerAt'],
  ])('names %i changes', (count, key) => {
    expect(markerAtKey(count)).toBe(key);
  });
});

describe('stepsChanged', () => {
  const history = (marker: number, ...steps: Partial<StepView>[]): HistoryView => ({
    steps: steps.map(step),
    marker,
    canBack: true,
    canOn: false,
  });
  const changed = (before: HistoryView, after: HistoryView, moved?: number): number[] => [
    ...new Set(stepsChanged(before, after, moved).map(({ id }) => id)),
  ];

  // The table of the function, row by row.
  it('names the steps made now and not before, or the other way', () => {
    const three = history(3, { id: 1 }, { id: 2 }, { id: 3 });
    expect(changed(three, three)).toEqual([]);
    expect(changed(three, history(1, { id: 1 }, { id: 2 }, { id: 3 }))).toEqual([2, 3]);
    expect(changed(three, history(3, { id: 1 }, { id: 2, suppressed: true }, { id: 3 }))).toEqual([
      2,
    ]);
    expect(changed(three, history(2, { id: 1 }, { id: 3 }))).toEqual([2]);
    expect(changed(history(1, { id: 1 }), history(2, { id: 1 }, { id: 4 }))).toEqual([4]);
    // One behind the marker deleted held no value there.
    expect(changed(history(1, { id: 1 }, { id: 2 }), history(1, { id: 1 }))).toEqual([]);
    expect(changed(three, history(3, { id: 3 }, { id: 1 }, { id: 2 }), 3)).toEqual([3]);
  });
});
