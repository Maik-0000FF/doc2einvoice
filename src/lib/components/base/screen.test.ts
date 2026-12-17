// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import { densityOf } from './screen.ts';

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
