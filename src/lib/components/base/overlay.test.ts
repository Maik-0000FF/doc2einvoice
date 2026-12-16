// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import {
  type Align,
  inSight,
  placeBeside,
  placeOver,
  roomierSide,
  type ScreenBox,
} from './overlay.ts';

// The table of placeOver (overlay.ts), row by row.
describe('placeOver', () => {
  const WINDOW = { width: 800, height: 600 };
  const GAP = 4;
  const box = (left: number, top: number, width: number, height: number) => ({
    left,
    top,
    width,
    height,
  });

  it.each<
    [
      string,
      ReturnType<typeof box>,
      number,
      number,
      Align,
      { width: number; height: number },
      object,
    ]
  >([
    [
      'below where it fits',
      box(10, 100, 50, 20),
      100,
      40,
      'start',
      WINDOW,
      { left: 10, top: 124, height: 40, above: false },
    ],
    [
      'above where below is short',
      box(10, 540, 50, 20),
      100,
      40,
      'start',
      WINDOW,
      { left: 10, top: 496, height: 40, above: true },
    ],
    [
      'below, cut to the room, where it fits nowhere',
      box(10, 20, 50, 20),
      100,
      700,
      'start',
      WINDOW,
      { left: 10, top: 44, height: 556, above: false },
    ],
    [
      'above, cut to the room, where it fits nowhere',
      box(10, 560, 50, 20),
      100,
      700,
      'start',
      WINDOW,
      { left: 10, top: 0, height: 556, above: true },
    ],
    [
      'below where the room is equal',
      box(10, 290, 50, 20),
      100,
      400,
      'start',
      WINDOW,
      { left: 10, top: 314, height: 286, above: false },
    ],
    [
      'with its anchor out of the window',
      box(10, 700, 50, 20),
      100,
      40,
      'start',
      WINDOW,
      { left: 10, top: 656, height: 40, above: true },
    ],
    [
      'nowhere high with no room on either side',
      box(10, 0, 50, 30),
      100,
      40,
      'start',
      { width: 800, height: 30 },
      { left: 10, top: 34, height: 0, above: false },
    ],
    [
      'moved left at the right edge',
      box(750, 100, 40, 20),
      100,
      40,
      'start',
      WINDOW,
      { left: 700, top: 124, height: 40, above: false },
    ],
    [
      'never past the left edge',
      box(-20, 100, 40, 20),
      100,
      40,
      'start',
      WINDOW,
      { left: 0, top: 124, height: 40, above: false },
    ],
    [
      'at the left where wider than the window',
      box(10, 100, 40, 20),
      900,
      40,
      'start',
      WINDOW,
      { left: 0, top: 124, height: 40, above: false },
    ],
    [
      'at the point on a wide anchor',
      box(10, 100, 600, 20),
      100,
      40,
      { at: 300 },
      WINDOW,
      { left: 300, top: 124, height: 40, above: false },
    ],
    [
      'moved left from a point near the edge',
      box(10, 100, 600, 20),
      100,
      40,
      { at: 750 },
      WINDOW,
      { left: 700, top: 124, height: 40, above: false },
    ],
    [
      'with its right edge on that of its anchor',
      box(600, 100, 40, 20),
      200,
      40,
      'end',
      WINDOW,
      { left: 440, top: 124, height: 40, above: false },
    ],
    [
      'at the end, never past the left edge',
      box(20, 100, 40, 20),
      200,
      40,
      'end',
      WINDOW,
      { left: 0, top: 124, height: 40, above: false },
    ],
  ])('stands %s', (_case, anchor, width, height, align, window, placed) => {
    expect(placeOver(anchor, { width, height }, GAP, window, align)).toEqual(placed);
  });
});

describe('inSight', () => {
  const WINDOW = { width: 800, height: 600 };
  const box = (left: number, top: number, width: number, height: number): ScreenBox => ({
    left,
    top,
    width,
    height,
  });
  const AREA = box(0, 50, 400, 300);

  it.each([
    ['within the window, no area around it', box(10, 100, 50, 20), [], true],
    ['within the area', box(10, 100, 50, 20), [AREA], true],
    ['half in the area', box(10, 40, 50, 20), [AREA], true],
    ['above the area', box(10, 20, 50, 20), [AREA], false],
    ['touching the area only', box(10, 30, 50, 20), [AREA], false],
    ['below the area', box(10, 360, 50, 20), [AREA], false],
    ['beside the area', box(420, 100, 50, 20), [AREA], false],
    [
      'within the outer area, out of the inner one',
      box(10, 100, 50, 20),
      [box(0, 0, 800, 600), box(0, 200, 400, 100)],
      false,
    ],
    ['below the window', box(10, 700, 50, 20), [], false],
    ['left of the window', box(-60, 100, 50, 20), [], false],
    ['that is a point in the area', box(10, 100, 0, 0), [AREA], true],
    ['that is a point above the area', box(10, 20, 0, 0), [AREA], false],
    ['of a document without layout', box(0, 0, 0, 0), [box(0, 0, 0, 0)], true],
  ] as const)('an anchor %s is seen: %s', (_, anchor, clips, seen) => {
    expect(inSight(anchor, clips, WINDOW)).toBe(seen);
  });
});

// The table of placeBeside (overlay.ts), row by row.
describe('placeBeside', () => {
  const WINDOW = { width: 800, height: 600 };
  const box = (left: number, top: number, width: number, height: number): ScreenBox => ({
    left,
    top,
    width,
    height,
  });

  it.each<[string, ScreenBox, { width: number; height: number }, object]>([
    [
      'on the right',
      box(100, 100, 200, 30),
      { width: 150, height: 200 },
      { left: 300, top: 100, height: 200 },
    ],
    [
      'on the left',
      box(500, 100, 200, 30),
      { width: 150, height: 200 },
      { left: 350, top: 100, height: 200 },
    ],
    [
      'moved in, fitting on neither side',
      box(300, 100, 400, 30),
      { width: 350, height: 200 },
      { left: 0, top: 100, height: 200 },
    ],
    [
      'moved up to the bottom of the window',
      box(100, 500, 200, 30),
      { width: 150, height: 200 },
      { left: 300, top: 400, height: 200 },
    ],
    [
      'cut to the window',
      box(100, 100, 200, 30),
      { width: 150, height: 700 },
      { left: 300, top: 0, height: 600 },
    ],
  ])('%s', (_name, anchor, overlay, placed) => {
    expect(placeBeside(anchor, overlay, WINDOW)).toEqual({ ...placed, above: false });
  });

  it('goes to the left first where it is told, as long as it fits there', () => {
    const size = { width: 150, height: 200 };
    expect(placeBeside(box(300, 100, 200, 30), size, WINDOW, 'left').left).toBe(150);
    expect(placeBeside(box(100, 100, 200, 30), size, WINDOW, 'left').left).toBe(300);
  });

  it.each([
    [100, 'right'],
    [300, 'right'],
    [500, 'left'],
  ] as const)('has more room beside an anchor at %i on the %s', (left, side) => {
    expect(roomierSide(box(left, 100, 200, 30), WINDOW)).toBe(side);
  });
});
