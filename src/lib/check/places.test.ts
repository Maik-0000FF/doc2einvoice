// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import { keysOfPlaces, namesOfPlaces, placeNames, withAttribute } from './places.ts';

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
    ['/Invoice[1]/ID[1]', '/Invoice[1]/Line[1]/ID[1]', '/Invoice[1]/ID[1]/@scheme'],
    ['Invoice › ID', 'Line › ID', 'Invoice › ID'],
  ],
  [
    ['/Invoice[1]/Line[3]/Name[1]', '/Invoice[1]/Line[3]/Item[1]/Name[1]'],
    ['Line 3 › Name', 'Line 3 › Item › Name'],
  ],
  [
    ['/Invoice[1]/A[1]/B[1]/ID[1]', '/Invoice[1]/C[1]/B[1]/ID[1]', '/Invoice[1]/D[1]'],
    ['A › B › ID', 'C › B › ID', 'D'],
  ],
  // Two prefixes, which the names leave out: nothing more tells them apart.
  [
    ['/Invoice[1]/a:ID[1]', '/Invoice[1]/b:ID[1]'],
    ['ID', 'ID'],
  ],
  [
    ['/', ''],
    [undefined, undefined],
  ],
])('names %j', (locations, names) => {
  expect(placeNames(locations)).toEqual(names);
});

it('names the places of thousands of findings at once', () => {
  const findings = Array.from({ length: 5000 }, (_, at) => ({
    location: `/Invoice[1]/Line[${String(at + 1)}]/ID[1]`,
  }));
  const names = namesOfPlaces(findings);
  expect(names.size).toBe(findings.length);
  expect(findings.map((finding) => names.get(finding)).at(-1)).toBe('Line 5000 › ID');
});

it('numbers the first of several though no other has a finding', () => {
  const places = ['/Invoice[1]/a:Line[1]/ID[1]', '/Invoice[1]/ID[1]'];
  expect(placeNames(places, ['/Invoice[1]/a:Line[1]'])).toEqual(['Line 1 › ID', 'ID']);
});

// The table of withAttribute, row by row.
it.each([
  ['ID', '/Invoice[1]/ID[1]/@scheme', 'ID › @scheme'],
  ['ID', '/Invoice[1]/ID[1]', 'ID'],
  [undefined, '/', undefined],
])('names the attribute with %s at %s', (name, location, whole) => {
  expect(withAttribute(name, location)).toBe(whole);
});

// The table of keysOfPlaces (places.ts), row by row.
describe('keysOfPlaces', () => {
  it('tells places of one name apart by their count', () => {
    expect(keysOfPlaces(['/a[1]', '/b[1]'])).toEqual(['/a[1] 1', '/b[1] 1']);
    expect(keysOfPlaces(['/a[1]', '/a[1]'])).toEqual(['/a[1] 1', '/a[1] 2']);
  });
});
