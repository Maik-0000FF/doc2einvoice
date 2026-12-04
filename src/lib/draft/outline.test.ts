// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import type { DraftSlot } from '#lib/ipc/bindings/DraftSlot.ts';
import type { GroupStep } from '#lib/ipc/bindings/GroupStep.ts';

import { fieldRowKey, outlineRows, sectionRowKey } from './outline.ts';
import { type FormSection, formSections } from './sections.ts';

function step(group: number, index: number | null = null): GroupStep {
  return { group, groupIdentifier: `BG-${String(group)}`, index };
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
              occurrence: { group: each.group, index: each.index },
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
