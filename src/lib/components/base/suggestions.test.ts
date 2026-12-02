// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import { keptInView, prepare, suggest } from './suggestions.ts';

// The table of suggest (suggestions.ts), row by row.
describe('suggest', () => {
  const units = prepare([
    { code: 'H87', name: 'Piece' },
    { code: 'C62', name: 'Unit' },
    { code: 'KGM', name: 'Kilogram' },
    { code: 'KMT', name: 'Kilometre' },
    { code: 'C61' },
  ]);
  const codes = (typed: string, most?: number) =>
    suggest(units, typed, most).items.map((item) => item.code);

  it.each([
    ['nothing', '', ['H87', 'C62', 'KGM', 'KMT', 'C61']],
    ['spaces', '  ', ['H87', 'C62', 'KGM', 'KMT', 'C61']],
    ['the beginning of codes, then names', 'c6', ['C62', 'C61']],
    ['a word of names', 'kilo', ['KGM', 'KMT']],
    ['a code in any case', 'kgm', ['KGM']],
    ['nothing that matches', 'zz-x', []],
  ])('finds for %s', (_case, typed, found) => {
    expect(codes(typed)).toEqual(found);
  });

  it('puts codes that begin with what is typed before names that contain it', () => {
    const mixed = prepare([
      { code: 'XAB', name: 'Kilo' },
      { code: 'KIL', name: 'Other' },
    ]);
    expect(suggest(mixed, 'kil').items.map((item) => item.code)).toEqual(['KIL', 'XAB']);
  });

  it('shows at most so many, and says there are more', () => {
    expect(suggest(units, '', 2)).toMatchObject({ more: true });
    expect(codes('', 2)).toEqual(['H87', 'C62']);
    expect(suggest(units, 'kilo', 2)).toMatchObject({ more: false });
  });
});

// The table of keptInView (suggestions.ts), row by row.
describe('keptInView', () => {
  it.each([
    [0, 100, 40, 20, 0],
    [0, 100, 90, 20, 10],
    [50, 100, 20, 20, 20],
    [50, 100, 50, 20, 50],
    [0, 100, 0, 200, 0],
  ])('stands at %d, seeing %d, for a row at %d of %d: %d', (scrolled, seen, top, height, kept) => {
    expect(keptInView(scrolled, seen, top, height)).toBe(kept);
  });
});
