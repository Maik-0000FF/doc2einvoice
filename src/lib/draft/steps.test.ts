// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import type { GroupStep } from '#lib/ipc/bindings/GroupStep.ts';
import type { HistoryView } from '#lib/ipc/bindings/HistoryView.ts';
import type { StepView } from '#lib/ipc/bindings/StepView.ts';

import {
  folderHintKey,
  freeFolderName,
  markerAtKey,
  shortChange,
  shortValue,
  type StepNames,
  stepsChanged,
  stepSubject,
} from './steps.ts';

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
    name: null,
    folder: null,
    kind: 'set',
    place: null,
    inStead: null,
    path: [],
    term: null,
    value: null,
    valueBefore: null,
    suppressed: false,
    failed: null,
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
    ['over several lines', 'one\n  two', 'one ↵ two'],
    ['another line break', 'one\r\ntwo\rthree', 'one ↵ two ↵ three'],
    ['a line break at its end', 'one\n', 'one ↵'],
    ['spaces without a break', 'one \t two', 'one two'],
  ])('%s', (_case, value, shown) => {
    expect(shortValue(value)).toBe(shown);
  });
});

// The table of shortChange (steps.ts), row by row.
describe('shortChange', () => {
  const DISCOUNT = '30 days\n#SKONTO#TAGE=14#PROZENT=2.00#';

  it.each([
    ['nothing before', undefined, 'a'.repeat(40), undefined, `${'a'.repeat(32)}…`],
    ['nothing after', 'one', undefined, 'one', undefined],
    ['differing at the start', 'one\ntwo', 'one two', 'one ↵ two', 'one two'],
    ['a line break added late', DISCOUNT, `${DISCOUNT}\n`, '…ROZENT=2.00#', '…ROZENT=2.00# ↵'],
    [
      'differing late, long after it',
      `${'a'.repeat(40)}b${'c'.repeat(40)}`,
      `${'a'.repeat(40)}d${'c'.repeat(40)}`,
      `…${'a'.repeat(12)}b${'c'.repeat(19)}…`,
      `…${'a'.repeat(12)}d${'c'.repeat(19)}…`,
    ],
    ['the same as shown', 'one  two', 'one two', 'one two', 'one two'],
  ])('%s', (_case, before, after, shownBefore, shownAfter) => {
    expect(shortChange(before, after)).toEqual({ before: shownBefore, after: shownAfter });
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

describe('folderHintKey', () => {
  it.each([
    [1, false, 'draft.history.folderFoldedOne'],
    [1, true, 'draft.history.folderOpenOne'],
    [2, false, 'draft.history.folderFolded'],
    [2, true, 'draft.history.folderOpen'],
  ] as const)('of %i steps, open: %s', (count, open, key) => {
    expect(folderHintKey(count, open)).toBe(key);
  });
});

// The table of freeFolderName (steps.ts), row by row.
describe('freeFolderName', () => {
  it.each([
    [[], 'Folder 1'],
    [['Folder 1', 'Lines'], 'Folder 3'],
    [['Folder 1', 'Folder 3'], 'Folder 4'],
  ])('beside %j', (names, free) => {
    const folders = names.map((name, id) => ({ id, name, parent: null }));
    expect(freeFolderName(folders, (number) => `Folder ${String(number)}`)).toBe(free);
  });
});

describe('stepsChanged', () => {
  const history = (marker: number, ...steps: Partial<StepView>[]): HistoryView => ({
    steps: steps.map(step),
    marker,
    folders: [],
    canBack: true,
    canOn: false,
  });
  const changed = (before: HistoryView, after: HistoryView): number[] => [
    ...new Set(stepsChanged(before, after).map(({ id }) => id)),
  ];
  const inOrder = (...ids: number[]): HistoryView =>
    history(ids.length, ...ids.map((id) => ({ id })));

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
    const failing = history(3, { id: 1 }, { id: 2, failed: { reason: 'gone' } }, { id: 3 });
    expect(changed(three, failing)).toEqual([2]);
    expect(changed(failing, three)).toEqual([2]);
  });

  // The table of `stepsMoved`, row by row, each also taken back.
  it.each<[string, number[], number[]]>([
    ['none where one goes', [1, 2, 4], [3]],
    ['one put further back', [4, 1, 2, 3], [4]],
    ['one put further on', [2, 3, 1, 4], [1]],
    ['two neighbours', [1, 3, 2, 4], [2, 3]],
    ['all in between in any other order', [4, 2, 3, 1], [1, 2, 3, 4]],
  ])('names the step moved: %s', (_, then, named) => {
    const was = inOrder(1, 2, 3, 4);
    expect(changed(was, inOrder(...then)).sort()).toEqual(named);
    expect(changed(inOrder(...then), was).sort()).toEqual(named);
  });

  // It is asked at every place the marker is dragged over: as many steps as
  // are kept, and far fewer looks at them than each at every other.
  it('looks at each step a few times only, however many there are', () => {
    const COUNT = 1000;
    const MOST_LOOKS = 20;
    let looks = 0;
    const counted = (marker: number): HistoryView => ({
      ...history(marker),
      steps: Array.from({ length: COUNT }, (_, id) =>
        Object.defineProperty(step({}), 'id', {
          get: () => {
            looks += 1;
            return id;
          },
        }),
      ),
    });
    expect(changed(counted(COUNT), counted(COUNT - 1))).toEqual([COUNT - 1]);
    expect(looks).toBeLessThan(COUNT * MOST_LOOKS);
  });
});
