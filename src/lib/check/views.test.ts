// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { expect, it } from 'vitest';

import { shownView, splitOf } from './views.ts';

const LEAST = { across: { xml: 240, pdf: 240 }, down: { xml: 160, pdf: 160 } };
const GUTTER = 7;

// The table of splitOf, row by row.
it.each([
  [900, 400, 'across'],
  [480, 400, 'down'],
  [600, 600, 'down'],
  [500, 900, 'down'],
  [487, 300, 'across'],
  [300, 320, undefined],
  [486, 326, undefined],
  [0, 0, 'down'],
] as const)('splits %i × %i %s', (width, height, way) => {
  expect(splitOf(width, height, LEAST, GUTTER)).toBe(way);
});

it('turns both over only with some room to spare, and back only past the middle', () => {
  const turned = (width: number, before?: 'across' | 'down'): string | undefined =>
    splitOf(width, 600, LEAST, GUTTER, before);
  expect(turned(610)).toBe('down');
  expect(turned(719, 'down')).toBe('down');
  expect(turned(720, 'down')).toBe('across');
  expect(turned(610, 'across')).toBe('across');
  expect(turned(600, 'across')).toBe('down');
});

it('splits across where the room is higher than wide, but too low for both', () => {
  const low = { ...LEAST, down: { xml: 400, pdf: 400 } };
  expect(splitOf(600, 700, low, GUTTER)).toBe('across');
});

it('shows both only where they fit, else the one shown last by itself', () => {
  expect(shownView('both', 'pdf', 'across')).toBe('both');
  expect(shownView('both', 'pdf', undefined)).toBe('pdf');
  expect(shownView('both', 'xml', undefined)).toBe('xml');
  expect(shownView('pdf', 'pdf', undefined)).toBe('pdf');
});
