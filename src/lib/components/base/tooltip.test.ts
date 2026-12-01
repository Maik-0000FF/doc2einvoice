// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import { placeHint } from './tooltip.ts';

describe('placeHint', () => {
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
    expect(placeHint(control, { width, height }, gap, window)).toEqual(placed);
  });
});

describe('placeHint at the pointer', () => {
  const WINDOW = { width: 800, height: 600 };
  const ROW = { left: 10, top: 100, width: 600, height: 20 };
  const HINT = { width: 100, height: 40 };

  it('stands where the pointer is on a wide control', () => {
    expect(placeHint(ROW, HINT, 4, WINDOW, 300)).toEqual({ left: 300, top: 124, above: false });
  });

  it('moves left where it would reach past the window', () => {
    expect(placeHint(ROW, HINT, 4, WINDOW, 750).left).toBe(700);
  });
});
