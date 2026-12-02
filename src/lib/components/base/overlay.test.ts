// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import { placeOver } from './overlay.ts';

describe('placeOver', () => {
  const window = { width: 800, height: 600 };
  const gap = 4;
  const box = (left: number, top: number, width: number, height: number) => ({
    left,
    top,
    width,
    height,
  });

  it.each([
    ['below where it fits', box(10, 100, 50, 20), 100, 40, { left: 10, top: 124, above: false }],
    [
      'above where below is short',
      box(10, 540, 50, 20),
      100,
      40,
      { left: 10, top: 496, above: true },
    ],
    [
      'on the side with more room',
      box(10, 20, 50, 20),
      100,
      700,
      { left: 10, top: 44, above: false },
    ],
    [
      'moved left at the right edge',
      box(750, 100, 40, 20),
      100,
      40,
      { left: 700, top: 124, above: false },
    ],
    [
      'never past the left edge',
      box(-20, 100, 40, 20),
      100,
      40,
      { left: 0, top: 124, above: false },
    ],
    ['wider than the window', box(10, 100, 40, 20), 900, 40, { left: 0, top: 124, above: false }],
  ])('stands %s', (_case, control, width, height, placed) => {
    expect(placeOver(control, { width, height }, gap, window)).toEqual(placed);
  });
});

describe('placeOver at a point', () => {
  const WINDOW = { width: 800, height: 600 };
  const ROW = { left: 10, top: 100, width: 600, height: 20 };
  const HINT = { width: 100, height: 40 };

  it('stands at the point on a wide anchor', () => {
    expect(placeOver(ROW, HINT, 4, WINDOW, { at: 300 })).toEqual({
      left: 300,
      top: 124,
      above: false,
    });
  });

  it('moves left where it would reach past the window', () => {
    expect(placeOver(ROW, HINT, 4, WINDOW, { at: 750 }).left).toBe(700);
  });
});

describe('placeOver at the end of its anchor', () => {
  const WINDOW = { width: 800, height: 600 };
  const MENU = { width: 200, height: 40 };

  it('meets the right edge of its anchor', () => {
    expect(
      placeOver({ left: 600, top: 100, width: 40, height: 20 }, MENU, 4, WINDOW, 'end'),
    ).toEqual({ left: 440, top: 124, above: false });
  });

  it('never reaches past the left edge of the window', () => {
    expect(
      placeOver({ left: 20, top: 100, width: 40, height: 20 }, MENU, 4, WINDOW, 'end').left,
    ).toBe(0);
  });
});
