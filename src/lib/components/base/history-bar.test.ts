// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The places of the parts of the bar of the history, row by row of their
// tables (history-bar.ts), with the measures of the model.

import { describe, expect, it } from 'vitest';

import CircleDot from '@lucide/svelte/icons/circle-dot';

import {
  canGroup,
  chosenAfter,
  dropAt,
  dropChangesNothing,
  dropLine,
  edgePull,
  edgeRoll,
  grabWidth,
  type HistoryFolderShown,
  type HistoryGeometry,
  historyItems,
  type HistoryPlaces,
  type HistoryStepShown,
  markerMiddle,
  nextPlace,
  placeHistory,
  slotAt,
  transportSlot,
} from './history-bar.ts';

const STEP = 28;
const GEOMETRY: HistoryGeometry = {
  step: STEP,
  pitch: 32,
  gutter: 16,
  tray: 4,
  marker: 12,
  grab: 4,
  grabEnd: 18,
};

// Steps in the folders given, null for none.
const stepsIn = (...folders: (number | null)[]): HistoryStepShown[] =>
  folders.map((folder, at) => ({
    id: at + 1,
    icon: CircleDot,
    hint: { text: '' },
    struck: false,
    failed: false,
    lit: false,
    folder,
  }));
const FOLDER: HistoryFolderShown = { id: 9, name: 'Lines', parent: null };
const WITHIN: HistoryFolderShown = { id: 8, name: 'First', parent: 9 };
// How wide the tile of a folder is drawn.
const WIDE = 100;
const WIDTHS = new Map([
  [9, WIDE],
  [8, WIDE],
]);

const placed = (
  steps: HistoryStepShown[],
  folders: HistoryFolderShown[] = [],
  open: number[] = [],
): HistoryPlaces => placeHistory(historyItems(steps, folders, new Set(open)), WIDTHS, GEOMETRY);

const PLAIN = placed(stepsIn(null, null, null));
// A step, then two in a folder.
const FOLDED = placed(stepsIn(null, 9, 9), [FOLDER]);
const OPEN = placed(stepsIn(null, 9, 9), [FOLDER], [9]);

describe('historyItems', () => {
  const drawn = (steps: HistoryStepShown[], open: number[]): string[] =>
    historyItems(steps, [FOLDER, WITHIN], new Set(open)).map((item) =>
      item.kind === 'step'
        ? String(item.at)
        : `${String(item.id)}[${String(item.first)},${String(item.end)})`,
    );

  // The table of the function, row by row, a folder within another among them.
  it('shows a folder folded alone, and one open with what it holds', () => {
    const steps = stepsIn(null, 9, 8, 8, null);
    expect(drawn(steps, [])).toEqual(['0', '9[1,4)', '4']);
    expect(drawn(steps, [8])).toEqual(['0', '9[1,4)', '4']);
    expect(drawn(steps, [9])).toEqual(['0', '9[1,4)', '1', '8[2,4)', '4']);
    expect(drawn(steps, [9, 8])).toEqual(['0', '9[1,4)', '1', '8[2,4)', '2', '3', '4']);
    expect(drawn(stepsIn(null, 7), [])).toEqual(['0', '1']);
  });
});

describe('placeHistory', () => {
  it('places steps alone every pitch, the marker in the gaps and clear of the ends', () => {
    expect(PLAIN.items.map(({ start }) => start)).toEqual([16, 48, 80]);
    expect([...PLAIN.slots]).toEqual([
      [0, 6],
      [1, 46],
      [2, 78],
      [3, 118],
    ]);
    expect(PLAIN.width).toBe(128);
    const none = placed([]);
    expect([none.width, markerMiddle(0, none)]).toEqual([16, 6]);
  });

  it('places a folder folded as one wide tile, the slots in it hidden', () => {
    expect(FOLDED.items.map(({ start, width }) => [start, width])).toEqual([
      [16, STEP],
      [48, WIDE],
    ]);
    expect([...FOLDED.slots.keys()]).toEqual([0, 1, 3]);
    expect(FOLDED.trays).toEqual([]);
    expect(markerMiddle(2, FOLDED)).toBe(markerMiddle(3, FOLDED));
  });

  it('places what an open folder holds on its ground, the marker outside it', () => {
    expect(OPEN.items.map(({ start }) => start)).toEqual([16, 52, 156, 188]);
    expect(OPEN.trays).toEqual([{ id: 9, start: 48, end: 220, depth: 0, reach: 4 }]);
    expect(OPEN.targets).toEqual([
      { slot: 0, into: null, x: 6 },
      { slot: 1, into: null, x: 46 },
      { slot: 1, into: 9, x: 154 },
      { slot: 2, into: 9, x: 186 },
      { slot: 3, into: 9, x: 218 },
      { slot: 3, into: null, x: 230 },
    ]);
    expect([...OPEN.slots]).toEqual([
      [0, 6],
      [1, 46],
      [2, 186],
      [3, 230],
    ]);
  });

  it('ends the grounds of folders within one another one after the other', () => {
    const both = placed(stepsIn(9, 8), [FOLDER, WITHIN], [9, 8]);
    const [outer, inner] = both.trays;
    expect(outer?.depth).toBe(0);
    expect(inner?.depth).toBe(1);
    expect([outer?.reach, inner?.reach]).toEqual([4, 3]);
    expect((outer?.end ?? 0) - (inner?.end ?? 0)).toBe(4);
    expect(both.targets.filter(({ slot }) => slot === 2).map(({ into }) => into)).toEqual([
      8,
      9,
      null,
    ]);
    // The marker stands outside both.
    expect(both.slots.get(2)).toBe(both.targets.at(-1)?.x);
  });

  it('keeps the marker hidden in a folder within an open one right after that folder', () => {
    const within = placed(stepsIn(8, 8), [FOLDER, WITHIN], [9]);
    const folder = within.items[1];
    expect(markerMiddle(1, within)).toBe((folder?.start ?? 0) + (folder?.width ?? 0) + 2);
  });
});

describe('slotAt', () => {
  it.each([
    ['before the first middle', -5, 0],
    ['nearest a middle', 80, 2],
    ['after the last middle', 500, 3],
  ])('%s', (_case, x, slot) => {
    expect(slotAt(x, 1, PLAIN)).toBe(slot);
  });

  it('never goes into a folder folded', () => {
    expect([60, 90, 140].map((x) => slotAt(x, 1, FOLDED))).toEqual([1, 1, 3]);
  });

  it('leaves a marker hidden in a folder folded where it is, at its own gap', () => {
    const own = markerMiddle(2, FOLDED);
    expect([own - 5, own, own + 9].map((x) => slotAt(x, 2, FOLDED))).toEqual([2, 2, 2]);
    expect(slotAt(46, 2, FOLDED)).toBe(1);
  });
});

describe('dropAt', () => {
  it.each([
    ['nearest a middle after the marker', 80, 1, 2, false],
    ['nearest a middle before the marker', 45, 3, 1, true],
    ["at the marker's own, left of it", 44, 1, 1, true],
    ["at the marker's own, right of it", 48, 1, 1, false],
  ])('%s', (_case, x, marker, slot, before) => {
    expect(dropAt(x, marker, PLAIN)).toMatchObject({ slot, before, into: null });
  });

  // The table of the function on folders, row by row.
  it.each([
    ['on a folder folded: before it', FOLDED, 140, { slot: 1, into: null }],
    ['on a folder open: into it at its start', OPEN, 60, { slot: 1, into: 9 }],
    ['before an open folder: outside', OPEN, 46, { slot: 1, into: null }],
    ['after the last step on its ground: into it', OPEN, 219, { slot: 3, into: 9 }],
    ['just past its ground: outside', OPEN, 221, { slot: 3, into: null }],
  ])('%s', (_case, places, x, drop) => {
    expect(dropAt(x, 3, places)).toMatchObject(drop);
  });
});

describe('grabWidth', () => {
  it('is the gap between two steps, and wider at the ends', () => {
    expect(grabWidth(1, 3, GEOMETRY)).toBe(4);
    expect(grabWidth(0, 3, GEOMETRY)).toBe(18);
    expect(grabWidth(3, 3, GEOMETRY)).toBe(18);
  });
});

describe('edgePull', () => {
  it.each([
    ['between the bands', 200, 0],
    ['half deep in the band at the start', 112, 0.5],
    ['at the start', 100, 1],
    ['past the start', 50, 1],
    ['half deep in the band at the end', 388, -0.5],
    ['past the end', 450, -1],
  ])('%s', (_case, at, pull) => {
    expect(edgePull(at, 100, 400, 24)).toBe(pull);
  });

  it('pulls nowhere without a band', () => {
    expect(edgePull(100, 100, 400, 0)).toBe(0);
  });
});

describe('edgeRoll', () => {
  it('rolls against the pull at the speed, a long pause counted short', () => {
    expect(edgeRoll(1, 600, 50, 100)).toBe(-30);
    expect(edgeRoll(-0.5, 600, 100, 100)).toBe(30);
    expect(edgeRoll(1, 600, 1000, 100)).toBe(-60);
    expect(edgeRoll(1, 600, -5, 100)).toBe(-0);
  });
});

describe('transportSlot', () => {
  it.each([
    ['first', 2, 0],
    ['back', 2, 1],
    ['back', 0, 0],
    ['on', 2, 3],
    ['on', 4, 4],
    ['last', 0, 4],
  ] as const)('%s from %i', (way, marker, slot) => {
    expect(transportSlot(way, marker, 4)).toBe(slot);
  });
});

describe('chosenAfter', () => {
  const ORDER = [1, 2, 3, 4];
  const click = (id: number, toggle = false, range = false) => ({ id, toggle, range });
  it.each([
    ['alone', click(3), [1], 1, [3], 3],
    ['with Ctrl, not chosen', click(3, true), [1], 1, [1, 3], 3],
    ['with Ctrl, chosen', click(1, true), [1, 3], 1, [3], 1],
    ['with Shift', click(4, false, true), [2], 2, [2, 3, 4], 2],
    ['with Shift, backwards', click(1, false, true), [3], 3, [1, 2, 3], 3],
    ['with Shift and Ctrl', click(3, true, true), [1], 2, [1, 2, 3], 2],
    ['with Shift, nothing counted', click(2, false, true), [], undefined, [2], 2],
  ] as const)('%s', (_case, clicked, chosen, from, after, nextFrom) => {
    expect(chosenAfter(clicked, ORDER, chosen, from)).toEqual({ chosen: after, from: nextFrom });
  });
});

// The table of the function, row by row, each way.
describe('nextPlace', () => {
  const next = (
    places: HistoryPlaces,
    at: number,
    folder: number | null,
    way: 'back' | 'on',
    marker: number,
  ): [number, number | null, boolean] | undefined => {
    const drop = nextPlace(at, folder, way, marker, places);
    return drop === undefined ? undefined : [drop.slot, drop.into, drop.before];
  };

  it('goes past another step, and nowhere at an end', () => {
    expect(next(PLAIN, 0, null, 'on', 3)).toEqual([2, null, true]);
    expect(next(PLAIN, 2, null, 'back', 3)).toEqual([1, null, true]);
    expect(next(PLAIN, 0, null, 'back', 3)).toBeUndefined();
    expect(next(PLAIN, 2, null, 'on', 0)).toBeUndefined();
  });

  it('goes past the marker first, its place the same', () => {
    expect(next(PLAIN, 0, null, 'on', 1)).toEqual([1, null, false]);
    expect(next(PLAIN, 1, null, 'back', 1)).toEqual([1, null, true]);
    expect(next(PLAIN, 2, null, 'on', 3)).toEqual([3, null, false]);
  });

  it('goes past all of a folder folded, and into one open', () => {
    expect(next(FOLDED, 0, null, 'on', 3)).toEqual([3, null, true]);
    expect(next(OPEN, 0, null, 'on', 3)).toEqual([1, 9, true]);
  });

  it('goes out of its folder at the end of it, beside it', () => {
    expect(next(OPEN, 2, 9, 'on', 3)).toEqual([3, null, true]);
    expect(next(OPEN, 1, 9, 'back', 3)).toEqual([1, null, true]);
  });

  it('leaves a folder it was alone in', () => {
    const alone = placed(stepsIn(9), [FOLDER], [9]);
    expect(next(alone, 0, 9, 'on', 1)).toEqual([1, null, true]);
    expect(next(alone, 0, 9, 'back', 1)).toEqual([0, null, true]);
  });
});

describe('dropLine', () => {
  it('stands in the gap, or beside the marker on the side the step goes to', () => {
    const drop = { slot: 1, into: null, x: 46, before: true };
    expect(dropLine(drop, 118, GEOMETRY, 2)).toBe(46);
    expect(dropLine(drop, 46, GEOMETRY, 2)).toBe(46 - 8);
    expect(dropLine({ ...drop, before: false }, 46, GEOMETRY, 2)).toBe(46 + 8);
  });
});

describe('dropChangesNothing', () => {
  it.each([
    ['at its own place, made', 0, 0, false, 2, true],
    ['just after itself, made', 0, 1, false, 2, true],
    ['further on', 0, 3, false, 2, false],
    ['its place, but over to behind the marker', 1, 2, false, 2, false],
    ['its place, behind the marker, dropped before it', 2, 2, true, 2, false],
    ['its place, behind the marker, dropped behind it', 2, 2, false, 2, true],
  ] as const)('%s', (_case, at, slot, before, marker, nothing) => {
    expect(dropChangesNothing(at, null, { slot, before, into: null }, marker)).toBe(nothing);
  });

  it('is a change where the step leaves its folder, or goes into one', () => {
    const drop = { slot: 1, before: true, into: null };
    expect(dropChangesNothing(0, 9, drop, 2)).toBe(false);
    expect(dropChangesNothing(0, null, { ...drop, into: 9 }, 2)).toBe(false);
    expect(dropChangesNothing(0, 9, { ...drop, into: 9 }, 2)).toBe(true);
  });
});

describe('canGroup', () => {
  it.each([
    ['one', [2], true],
    ['some that follow one another, in any order', [3, 2], true],
    ['some apart', [1, 3], false],
    ['none', [], false],
    ['one that is not there', [7], false],
  ])('%s', (_case, chosen, can) => {
    expect(canGroup([1, 2, 3, 4], chosen)).toBe(can);
  });
});
