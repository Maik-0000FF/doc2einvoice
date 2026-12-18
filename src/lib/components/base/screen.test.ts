// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import { densityOf, evenGap, offTheTurn } from './screen.ts';

// The table of screen.ts, row by row, and a screen moved to meanwhile.
describe('densityOf', () => {
  it.each([
    ['nothing known of the screen', 2, undefined, 2],
    ['neither scaled nor larger', 1, { scale: 1, zoom: 1 }, 1],
    ['larger, the ratio holding both', 1.5, { scale: 1, zoom: 1.5 }, 1.5],
    ['larger, the ratio holding the scale', 1, { scale: 1, zoom: 1.5 }, 1.5],
    ['smaller, the ratio holding both', 1, { scale: 2, zoom: 0.5 }, 1],
    ['smaller, the ratio holding the scale', 2, { scale: 2, zoom: 0.5 }, 1],
    ['a scale between the whole ones, holding both', 1.65, { scale: 1.5, zoom: 1.1 }, 1.65],
  ])('%s', (_name, ratio, screen, density) => {
    expect(densityOf(ratio, screen)).toBeCloseTo(density);
  });
});

// The table of evenGap, row by row, and what it is for: boxes that all start
// at the same part of a pixel.
describe('evenGap', () => {
  it.each([
    [80, 3, 1, 3, 83],
    [102.5, 3, 1, 3.5, 106],
    [102.5, 3, 1.2, 3.328125, 127],
    [80, 3, 2, 3, 166],
  ])('%d wide, %d apart, density %d', (width, gap, density, even, onScreen) => {
    expect(evenGap(width, gap, density)).toBeCloseTo(even);
    expect((width + evenGap(width, gap, density)) * density).toBeCloseTo(onScreen, 1);
  });
});

// The table of offTheTurn, row by row.
describe('offTheTurn', () => {
  it.each([
    [10, 80, 1, 0],
    [10.5, 80, 1, 0.2],
    [10, 80.5, 1, 0.2],
    [10.2, 80.2, 1, 0.5],
  ])('left %d, %d wide, density %d', (left, width, density, moved) => {
    expect(offTheTurn(left, width, density)).toBeCloseTo(moved);
  });
});
