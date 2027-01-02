// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import { itemsOf, type MenuEntry } from '#lib/components/base/menu.ts';
import type { DraftSlot } from '#lib/ipc/bindings/DraftSlot.ts';
import type { GroupStep } from '#lib/ipc/bindings/GroupStep.ts';

import type { Addition } from './additions.ts';
import { everySection, findIn, type RowChoice, rowEntries, type RowMenuParts } from './rows.ts';
import { type FormSection, formSections } from './sections.ts';

function step(group: number, index: number | null = null): GroupStep {
  return { group, groupIdentifier: `BG-${String(group)}`, index, id: index };
}

function slot(number: number, path: GroupStep[], part: Partial<DraftSlot> = {}): DraftSlot {
  return {
    number,
    term: { identifier: `BT-${String(number)}`, dataType: 'text' },
    within: path.flatMap((each) =>
      each.index === null
        ? []
        : [
            {
              occurrence: { group: each.group, index: each.index, id: each.id },
              groupIdentifier: each.groupIdentifier,
            },
          ],
    ),
    path,
    settable: true,
    entries: [],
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
    ...part,
  };
}

const SELLER = step(4);
const ADDRESS = step(5);
const LINE_0 = step(25, 0);
const LINE_1 = step(25, 1);

// The invoice with its number; the seller with a name and, in its address, a
// country; two lines, the second with a problem.
const SECTIONS = formSections([
  slot(1, []),
  slot(27, [SELLER]),
  slot(40, [SELLER, ADDRESS]),
  slot(126, [LINE_0]),
  slot(126, [LINE_1], { problems: ['missing'] }),
]);

// The table of findIn (rows.ts), row by row.
describe('findIn', () => {
  it('finds a query without regard to case or the space around it', () => {
    expect(findIn('Seller name', 'name')).toEqual({ start: 7, end: 11 });
    expect(findIn('Seller name', 'NAME')).toEqual({ start: 7, end: 11 });
    expect(findIn('Seller name', '  name ')).toEqual({ start: 7, end: 11 });
    expect(findIn('Seller name', 'ler na')).toEqual({ start: 3, end: 9 });
    expect(findIn('name, name', 'name')).toEqual({ start: 0, end: 4 });
    expect(findIn('BT-1', 'bt-1')).toEqual({ start: 0, end: 4 });
  });

  it('finds nothing without a query, or where the letters differ', () => {
    expect(findIn('Seller name', 'buyer')).toBeUndefined();
    expect(findIn('Seller name', '')).toBeUndefined();
    expect(findIn('Seller name', '   ')).toBeUndefined();
    expect(findIn('Straße', 'strasse')).toBeUndefined();
  });

  it('gives the places of the text where a letter is longer in small letters', () => {
    expect(findIn('İl', 'l')).toEqual({ start: 1, end: 2 });
  });
});

describe('everySection', () => {
  it('lists the sections within others as well', () => {
    expect(everySection(SECTIONS).map((section) => section.key)).toEqual([
      'invoice',
      'invoice/BG-4',
      'invoice/BG-4/BG-5',
      'invoice/BG-25#0',
      'invoice/BG-25#1',
    ]);
  });
});

// The table of rowEntries (rows.ts), row by row.
describe('rowEntries', () => {
  const ADDITION: MenuEntry<Addition>[] = [
    { kind: 'heading', label: 'Seller' },
    {
      kind: 'item',
      id: [{ term: 29, identifier: 'BT-29', within: [] }],
      label: 'Seller identifier',
      disabled: false,
    },
  ];
  const EMPTY: MenuEntry<Addition>[] = [
    { kind: 'heading', label: 'Seller' },
    { kind: 'group', label: 'More', items: [] },
  ];
  const section = (): FormSection => {
    const found = SECTIONS.find((each) => each.key === 'invoice/BG-25#1');
    if (found === undefined) {
      throw new Error('no such section');
    }
    return found;
  };
  const offered = (part: Partial<RowMenuParts>): MenuEntry<RowChoice>[] =>
    rowEntries(section(), {
      additions: () => ADDITION,
      discardable: () => true,
      discard: 'Delete',
      ...part,
    });

  it.each<[string, Partial<RowMenuParts>, string[]]>([
    ['added to, can go', {}, ['Seller', 'Seller identifier', '-', 'Delete']],
    ['added to, cannot go', { discardable: () => false }, ['Seller', 'Seller identifier']],
    ['nothing to add, can go', { additions: () => [] }, ['Delete']],
    ['only a heading and an empty group, can go', { additions: () => EMPTY }, ['Delete']],
    [
      'only a heading and an empty group, cannot go',
      { additions: () => EMPTY, discardable: () => false },
      [],
    ],
    ['nothing to add, cannot go', { additions: () => [], discardable: () => false }, []],
  ])('%s', (_name, part, labels) => {
    expect(offered(part).map((entry) => (entry.kind === 'separator' ? '-' : entry.label))).toEqual(
      labels,
    );
  });

  it('says what each entry does', () => {
    expect(itemsOf(offered({})).map((item) => item.id)).toEqual([
      { kind: 'add', places: [{ term: 29, identifier: 'BT-29', within: [] }] },
      { kind: 'discard' },
    ]);
  });
});
