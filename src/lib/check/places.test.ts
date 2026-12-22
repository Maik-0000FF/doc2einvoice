// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { expect, it } from 'vitest';

import { placeNames } from './places.ts';

// The table of placeNames, row by row.
it.each([
  [['/Invoice[1]/Total[1]'], ['Total']],
  [
    ['/Invoice[1]/Line[1]', '/Invoice[1]/Line[3]'],
    ['Line 1', 'Line 3'],
  ],
  [
    ['/Invoice[1]/Line[1]/Item[1]/Name[1]', '/Invoice[1]/Line[3]/Item[1]/Name[1]'],
    ['Line 1 › Name', 'Line 3 › Name'],
  ],
  [['/Invoice[1]/cac:Line[2]/cbc:ID[1]'], ['Line 2 › ID']],
  [['/Invoice[1]/Line[2]/Charge[2]/Amount[1]'], ['Charge 2 › Amount']],
  [['/Invoice[1]/ID[1]/@schemeID'], ['ID']],
  [['/Invoice[1]/Note[1]/node()[1]'], ['Note']],
  [['/Invoice[1]'], ['Invoice']],
  [
    ['/', ''],
    [undefined, undefined],
  ],
])('names %j', (locations, names) => {
  expect(placeNames(locations)).toEqual(names);
});
