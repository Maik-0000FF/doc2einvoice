// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import { itemsOf, type MenuEntry } from '#lib/components/base/menu.ts';
import type { DraftEntry } from '#lib/ipc/bindings/DraftEntry.ts';
import type { DraftSlot } from '#lib/ipc/bindings/DraftSlot.ts';
import type { GroupStep } from '#lib/ipc/bindings/GroupStep.ts';

import type { Addition } from './additions.ts';
import {
  everySection,
  fieldRowKey,
  findIn,
  type OutlineChoice,
  outlineEntries,
  type OutlineMenuParts,
  outlineRows,
  type OutlineTarget,
  searchedRows,
  sectionRowKey,
} from './outline.ts';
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

const everyOpen = (): boolean => true;
/** The rows written out: their keys with their depths. */
const shape = (isOpen: (section: FormSection) => boolean): string[] =>
  outlineRows(SECTIONS, isOpen).map((row) => `${'  '.repeat(row.depth)}${row.key}`);

// The table of outlineRows (outline.ts), row by row.
describe('outlineRows', () => {
  it('has no row for a form without sections', () => {
    expect(outlineRows([], everyOpen)).toEqual([]);
  });

  it('lists each section, its fields and the groups within it, each a step deeper', () => {
    expect(shape(everyOpen)).toEqual([
      sectionRowKey('invoice'),
      `  ${fieldRowKey('1')}`,
      sectionRowKey('invoice/BG-4'),
      `  ${fieldRowKey('27')}`,
      `  ${sectionRowKey('invoice/BG-4/BG-5')}`,
      `    ${fieldRowKey('40')}`,
      sectionRowKey('invoice/BG-25#0'),
      `  ${fieldRowKey('126 25.0')}`,
      sectionRowKey('invoice/BG-25#1'),
      `  ${fieldRowKey('126 25.1')}`,
    ]);
  });

  it('shows a closed section by its row alone', () => {
    expect(shape((section) => section.key !== 'invoice/BG-4')).not.toContain(
      `  ${fieldRowKey('27')}`,
    );
    expect(shape(() => false)).toEqual([
      sectionRowKey('invoice'),
      sectionRowKey('invoice/BG-4'),
      sectionRowKey('invoice/BG-25#0'),
      sectionRowKey('invoice/BG-25#1'),
    ]);
  });

  it('says whether a row is open and whether it holds rows', () => {
    const rows = outlineRows(SECTIONS, (section) => section.key !== 'invoice/BG-25#0');
    const line = (key: string): [boolean, boolean] | undefined => {
      const row = rows.find((each) => each.key === sectionRowKey(key));
      return row === undefined ? undefined : [row.expandable, row.open];
    };

    expect(line('invoice/BG-25#0')).toEqual([true, false]);
    expect(line('invoice/BG-25#1')).toEqual([true, true]);
    expect(rows.find((each) => each.key === fieldRowKey('1'))?.expandable).toBe(false);
    // A section the filters left no field in has nothing to open.
    expect(outlineRows(formSections([]), everyOpen)[0]?.expandable).toBe(false);
  });
});

// The table of findIn (outline.ts), row by row.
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

// The table of searchedRows (outline.ts), row by row.
describe('searchedRows', () => {
  /** The rows a search leaves, written out, by the identifiers or keys that match. */
  const searched = (...wanted: string[]): string[] =>
    searchedRows(SECTIONS, (target) =>
      target.kind === 'field'
        ? wanted.includes(target.slot.term?.identifier ?? '')
        : wanted.includes(target.section.key),
    ).map((row) => `${'  '.repeat(row.depth)}${row.key}`);

  it('leaves no row where nothing matches', () => {
    expect(searched()).toEqual([]);
  });

  it('shows a field under the sections it stands in, closed or not', () => {
    expect(searched('BT-40')).toEqual([
      sectionRowKey('invoice/BG-4'),
      `  ${sectionRowKey('invoice/BG-4/BG-5')}`,
      `    ${fieldRowKey('40')}`,
    ]);
  });

  it('shows a section that matches without its content', () => {
    expect(searched('invoice/BG-4')).toEqual([sectionRowKey('invoice/BG-4')]);
    expect(searched('invoice/BG-4', 'BT-27')).toEqual([
      sectionRowKey('invoice/BG-4'),
      `  ${fieldRowKey('27')}`,
    ]);
  });

  it('shows each section once, its fields in their order', () => {
    expect(searched('BT-126')).toEqual([
      sectionRowKey('invoice/BG-25#0'),
      `  ${fieldRowKey('126 25.0')}`,
      sectionRowKey('invoice/BG-25#1'),
      `  ${fieldRowKey('126 25.1')}`,
    ]);
  });

  it('shows the sections open, and none can be closed', () => {
    const rows = searchedRows(SECTIONS, (target) => target.kind === 'field');
    expect(
      rows
        .filter((row) => row.target.kind === 'section')
        .every((row) => row.open && !row.expandable),
    ).toBe(true);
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

// The table of outlineEntries (outline.ts), row by row.
describe('outlineEntries', () => {
  const NAMES = {
    discard: 'Delete',
    remove: 'Delete field',
    restore: 'Restore',
    noActions: 'No actions available',
    nothing: 'Nothing can be added here.',
  };
  const ADDITION: MenuEntry<Addition>[] = [
    { kind: 'heading', label: 'Seller' },
    {
      kind: 'item',
      id: [{ term: 29, identifier: 'BT-29', within: [] }],
      label: 'Seller identifier',
      disabled: false,
    },
  ];
  const VALUE: DraftEntry = {
    number: 1,
    term: { identifier: 'BT-1', dataType: 'text' },
    within: [],
    text: 'RE-1',
    scheme: null,
    origin: 'rule',
    location: null,
  };
  const parts = (part: Partial<OutlineMenuParts> = {}): OutlineMenuParts => ({
    additions: () => ADDITION,
    discardable: () => false,
    names: NAMES,
    ...part,
  });
  /** The section of the form with a key. */
  const sectionOf = (key: string): OutlineTarget & { kind: 'section' } => {
    const section = SECTIONS.find((each) => each.key === key);
    if (section === undefined) {
      throw new Error(`no section ${key}`);
    }
    return { kind: 'section', section };
  };
  const labels = (entries: readonly MenuEntry<OutlineChoice>[]): string[] =>
    entries.map((entry) => (entry.kind === 'separator' ? '-' : entry.label));

  it('offers at a section what adding offers there', () => {
    const entries = outlineEntries(sectionOf('invoice/BG-4'), parts());

    expect(labels(entries)).toEqual(['Seller', 'Seller identifier']);
    expect(itemsOf(entries)[0]?.id).toEqual({
      kind: 'add',
      places: [{ term: 29, identifier: 'BT-29', within: [] }],
    });
  });

  it('offers deleting a section that can go, after a line, or alone', () => {
    const line = sectionOf('invoice/BG-25#1');

    expect(labels(outlineEntries(line, parts({ discardable: () => true })))).toEqual([
      'Seller',
      'Seller identifier',
      '-',
      'Delete',
    ]);
    expect(
      labels(outlineEntries(line, parts({ additions: () => [], discardable: () => true }))),
    ).toEqual(['Delete']);
  });

  it('says that nothing can be added at a section that offers nothing and cannot go', () => {
    const entries = outlineEntries(sectionOf('invoice/BG-4'), parts({ additions: () => [] }));

    expect(labels(entries)).toEqual(['Nothing can be added here.']);
    expect(itemsOf(entries).every((item) => item.disabled)).toBe(true);
  });

  it('counts a heading or an empty group as nothing offered', () => {
    const empty: MenuEntry<Addition>[] = [
      { kind: 'heading', label: 'Seller' },
      { kind: 'group', label: 'Address', items: [] },
    ];

    expect(
      labels(outlineEntries(sectionOf('invoice/BG-4'), parts({ additions: () => empty }))),
    ).toEqual(['Nothing can be added here.']);
    expect(
      labels(
        outlineEntries(
          sectionOf('invoice/BG-25#1'),
          parts({ additions: () => empty, discardable: () => true }),
        ),
      ),
    ).toEqual(['Delete']);
  });

  it('offers restoring and deleting a field, each only where it can be done', () => {
    const { section } = sectionOf('invoice');
    const offered = (part: Partial<DraftSlot>): string[] =>
      labels(outlineEntries({ kind: 'field', slot: slot(1, [], part), section }, parts()));

    expect(offered({ entries: [VALUE], read: [VALUE] })).toEqual(['Restore', 'Delete field']);
    expect(offered({ entries: [VALUE] })).toEqual(['Delete field']);
    expect(offered({ entries: [VALUE], read: [] })).toEqual(['Delete field']);
    expect(offered({ added: true })).toEqual(['Delete field']);
  });

  it('says that a field offers nothing, disabled, so that its row has a menu', () => {
    const { section } = sectionOf('invoice');
    const entries = outlineEntries({ kind: 'field', slot: slot(1, [], {}), section }, parts());

    expect(labels(entries)).toEqual(['No actions available']);
    expect(itemsOf(entries).every((item) => item.disabled)).toBe(true);
  });

  it('offers no deleting of a field that stays once its value goes', () => {
    const { section } = sectionOf('invoice');
    const field = slot(1, [], { entries: [VALUE], read: [VALUE], removal: 'stays' });
    const entries = outlineEntries({ kind: 'field', slot: field, section }, parts());

    expect(labels(entries)).toEqual(['Restore']);
  });
});
