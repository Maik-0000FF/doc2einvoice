// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import { type Align, placeOver } from './overlay.ts';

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
