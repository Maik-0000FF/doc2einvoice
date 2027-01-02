// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import type { MenuEntry } from '#lib/components/base/menu.ts';
import type { DraftSlot } from '#lib/ipc/bindings/DraftSlot.ts';
import type { GroupStep } from '#lib/ipc/bindings/GroupStep.ts';

import { additionHits, type HitNames, MOST_HITS, rankOf } from './addition-search.ts';
import { addableIn, type Addition, occurrencesAlong } from './additions.ts';

// The table of rankOf, row by row: the lower, the better.
describe('rankOf', () => {
  it.each([
    ['BT-2', 'BT-2', 'Invoice issue date', 0],
    ['bt2', 'BT-2', 'Invoice issue date', 0],
    [' 2 ', 'BT-2', 'Invoice issue date', 0],
    ['BT-2', 'BT-21', 'Invoice note subject code', 1],
    ['2', 'BT-21', 'Invoice note subject code', undefined],
    ['SELLER', 'BT-27', 'Seller name', 2],
    ['name', 'BT-27', 'Seller name', 3],
    ['ller', 'BT-27', 'Seller name', 4],
    ['name seller', 'BT-27', 'Seller name', 5],
    ['name buyer', 'BT-27', 'Seller name', undefined],
    ['', 'BT-27', 'Seller name', undefined],
    ['  ', 'BT-27', 'Seller name', undefined],
  ])('"%s" for %s %s', (query, identifier, name, rank) => {
    expect(rankOf(identifier, name, query)).toBe(rank);
  });
});

const NAMES: HitNames = {
  term: (identifier) => `field ${identifier}`,
  group: (identifier) => identifier,
  required: (name) => `${name}*`,
  further: (group) => `another ${group}`,
  missing: (group, index) => `missing ${group} ${String(index + 1)}`,
  kept: (name) => `${name} kept`,
  requiredKept: (name) => `${name}* kept`,
  section: (path) => {
    const last = path.at(-1);
    return last === undefined
      ? 'Invoice'
      : last.index === null
        ? last.groupIdentifier
        : `${last.groupIdentifier} ${String(last.index + 1)}`;
  },
  whole: (group) => `whole ${group}`,
  removed: 'Removed',
  workedIn: 'Worked in',
  present: (name) => `${name} (there)`,
  others: (name, count) => `${name}: ${String(count)} more`,
  more: 'More',
};

function step(group: number, index: number | null = null): GroupStep {
  return { group, groupIdentifier: `BG-${String(group)}`, index, id: index };
}

/** A field of the draft that holds a value. */
function slot(number: number, path: readonly GroupStep[]): DraftSlot {
  const term = { identifier: `BT-${String(number)}`, dataType: 'text' as const };
  return {
    number,
    term,
    within: [],
    path: [...path],
    settable: true,
    entries: [
      {
        number,
        term,
        within: [],
        text: 'x',
        scheme: null,
        origin: 'user',
        location: null,
        stated: false,
      },
    ],
    read: null,
    added: false,
    problems: [],
    adjustment: null,
    hints: [],
    pageDifference: null,
    offered: false,
    demandedBy: [],
    removal: 'deletes',
    requirement: 'optional',
    requiredByLaw: [],
  };
}

const line = (index: number): GroupStep => step(25, index);
const lines = (count: number): DraftSlot[] =>
  Array.from({ length: count }, (_, index) => slot(126, [line(index)]));

function hits(
  query: string,
  slots: readonly DraftSlot[],
  workedIn: readonly GroupStep[] = [],
): readonly MenuEntry<Addition>[] {
  return additionHits(addableIn(slots, 'en16931'), workedIn, query, NAMES).entries;
}
const labels = (entries: readonly MenuEntry<Addition>[]): string[] =>
  entries.map((entry) => (entry.kind === 'separator' ? '-' : entry.label));

// The table of additionHits, row by row.
describe('additionHits', () => {
  it('finds a field that has no place yet, its groups coming with it', () => {
    const [only, ...rest] = hits('BT-80', []);
    expect(rest).toEqual([]);
    expect(only).toMatchObject({ kind: 'item', label: 'field BT-80*, BG-15', note: 'BT-80' });
    const [country] = only?.kind === 'item' ? only.id : [];
    expect(country?.identifier).toBe('BT-80');
  });

  it('finds a field that is there already, marked, at its own place', () => {
    expect(hits('BT-1', [slot(1, [])])[0]).toMatchObject({
      label: 'field BT-1 (there), Invoice',
      id: [{ term: 1, within: [] }],
    });
  });

  it('puts the field whose identifier it is before those that begin with it', () => {
    const found = labels(hits('bt-2', []));
    expect(found[0]).toContain('BT-2*');
    expect(found.some((label) => label.includes('BT-21'))).toBe(true);
  });

  it('lists a field of a group that repeats for each occurrence, then for a further one', () => {
    expect(labels(hits('BT-127', lines(2)))).toEqual([
      'field BT-127, BG-25 1',
      'field BT-127, BG-25 2',
      'field BT-127, another BG-25',
    ]);
  });

  it('names the nearest of many, the further one, and the others behind one entry', () => {
    const found = hits('BT-127', lines(6), [line(3)]);
    expect(labels(found)).toEqual([
      'field BT-127, BG-25 4',
      'field BT-127, another BG-25',
      'field BT-127: 5 more',
    ]);
    const others = found[2]?.kind === 'submenu' ? found[2].items : [];
    expect(others.map((each) => (each.kind === 'item' ? each.label : ''))).toEqual(
      [1, 2, 3, 5, 6].map((count) => `field BT-127, BG-25 ${String(count)}`),
    );
    // Nothing worked in: the last one.
    expect(labels(hits('BT-127', lines(6)))[0]).toBe('field BT-127, BG-25 6');
  });

  it('names the line a further allowance would stand in', () => {
    const allowances = [0, 1].map((index) => slot(136, [line(index), step(27, 0)]));
    expect(labels(hits('BT-136', allowances))).toEqual([
      'field BT-136 (there), BG-27 1, BG-25 1',
      'field BT-136 (there), BG-27 1, BG-25 2',
      'field BT-136*, another BG-27, BG-25 2',
    ]);
  });

  it('adds a field of a further occurrence with what that needs', () => {
    const further = hits('BT-127', lines(1))[1];
    const places = further?.kind === 'item' ? further.id : [];
    expect(places[0]).toMatchObject({
      identifier: 'BT-127',
      within: [{ group: 25, index: 1, id: null }],
    });
    expect(places.map((place) => place.identifier)).toContain('BT-129');
  });

  it('offers the first occurrence of a group that has none, and no further one', () => {
    const found = hits('BT-127', []);
    expect(labels(found)).toEqual(['field BT-127, BG-25 1']);
    const places = found[0]?.kind === 'item' ? found[0].id : [];
    expect(places[0]?.within).toEqual(occurrencesAlong([{ ...line(0), id: null }]));
  });

  it('stops at the most shown and says that there are more', () => {
    const found = hits('field', []);
    expect(found).toHaveLength(MOST_HITS + 1);
    expect(found.at(-1)).toEqual({ kind: 'heading', label: 'More' });
    expect(additionHits(addableIn([], 'en16931'), [], 'field', NAMES).more).toBe(true);
    expect(additionHits(addableIn([], 'en16931'), [], 'BT-80', NAMES).more).toBe(false);
  });

  it('finds nothing where no field answers', () => {
    expect(hits('no such field', [])).toEqual([]);
    expect(hits(' ', [])).toEqual([]);
  });
});
