// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import type { DraftEntry } from '#lib/ipc/bindings/DraftEntry.ts';
import type { DraftSlot } from '#lib/ipc/bindings/DraftSlot.ts';
import type { GroupStep } from '#lib/ipc/bindings/GroupStep.ts';

import {
  type FormSection,
  formSections,
  gathered,
  originSections,
  pathKey,
  placesOf,
  sectionsAlong,
} from './sections.ts';

function step(group: number, index: number | null = null): GroupStep {
  return { group, groupIdentifier: `BG-${String(group)}`, index, id: index };
}

function slot(number: number, path: GroupStep[], part: Partial<DraftSlot> = {}): DraftSlot {
  return {
    number,
    term: { identifier: `BT-${String(number)}`, dataType: 'text' },
    within: [],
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

/** The sections written out: each by its key, with the numbers of its places. */
function shape(section: FormSection): unknown {
  return {
    key: section.key,
    slots: section.slots.map((each) => each.number),
    ...(section.sections.length > 0 ? { sections: section.sections.map(shape) } : {}),
  };
}

const shapes = (slots: DraftSlot[]): unknown => formSections(slots).map(shape);

const SELLER = step(4);
const ITEM = step(31);
const VALUE: DraftEntry = {
  number: 1,
  term: null,
  within: [],
  text: 'x',
  scheme: null,
  origin: 'rule',
  location: null,
  stated: false,
};

describe('formSections', () => {
  it('names each section by the groups it stands in', () => {
    const [invoice, line] = formSections([slot(153, [step(25, 1), ITEM])]);

    expect(invoice?.path).toEqual([]);
    expect(line?.path).toEqual([step(25, 1)]);
    expect(line?.sections[0]?.path).toEqual([step(25, 1), ITEM]);
    expect(pathKey(line?.sections[0]?.path ?? [])).toBe(line?.sections[0]?.key);
  });

  it('is the invoice alone, empty, without places', () => {
    expect(shapes([])).toEqual([{ key: 'invoice', slots: [] }]);
  });

  it('leaves the empty invoice out while a filter acts', () => {
    expect(formSections([], true)).toEqual([]);
    expect(formSections([slot(27, [SELLER])], true).map(shape)).toEqual([
      { key: 'invoice/BG-4', slots: [27] },
    ]);
    expect(formSections([slot(1, [])], true).map(shape)).toEqual([{ key: 'invoice', slots: [1] }]);
  });

  it('keeps a place without groups in the invoice', () => {
    expect(shapes([slot(1, [])])).toEqual([{ key: 'invoice', slots: [1] }]);
  });

  it('makes one section of a group interrupted, beside the invoice', () => {
    expect(shapes([slot(27, [SELLER]), slot(1, []), slot(28, [SELLER])])).toEqual([
      { key: 'invoice', slots: [1] },
      { key: 'invoice/BG-4', slots: [27, 28] },
    ]);
  });

  it('makes a section of each occurrence, with the groups inside it', () => {
    const sections = formSections([
      slot(131, [step(25, 0)]),
      slot(153, [step(25, 0), ITEM]),
      slot(153, [step(25, 1), ITEM]),
    ]);
    expect(sections.map(shape)).toEqual([
      { key: 'invoice', slots: [] },
      {
        key: 'invoice/BG-25#0',
        slots: [131],
        sections: [{ key: 'invoice/BG-25#0/BG-31', slots: [153] }],
      },
      {
        key: 'invoice/BG-25#1',
        slots: [],
        sections: [{ key: 'invoice/BG-25#1/BG-31', slots: [153] }],
      },
    ]);
    expect(sections.map((section) => section.depth)).toEqual([1, 1, 1]);
    expect(sections[1]?.sections[0]?.depth).toBe(2);
  });

  it('keeps the places and the sections within in the order the places came', () => {
    const [, seller] = formSections([
      slot(27, [SELLER]),
      slot(35, [SELLER, step(5)]),
      slot(31, [SELLER]),
      slot(41, [SELLER, step(6)]),
      slot(34, [SELLER]),
    ]);
    const parts = seller?.parts.map((part) =>
      part.kind === 'slot' ? part.slot.number : part.section.key,
    );
    expect(parts).toEqual([27, 'invoice/BG-4/BG-5', 31, 'invoice/BG-4/BG-6', 34]);
    expect(seller === undefined ? [] : placesOf(seller).map((each) => each.number)).toEqual([
      27, 35, 31, 41, 34,
    ]);
  });

  it('counts the values and problems of a section and of its sections', () => {
    const [invoice, seller] = formSections([
      slot(1, [], { entries: [VALUE], problems: ['missing'] }),
      slot(27, [SELLER], { entries: [{ ...VALUE, number: 27 }] }),
      slot(28, [SELLER], { problems: ['missing'] }),
      slot(29, [SELLER, step(5)]),
    ]);
    expect([invoice?.values, invoice?.problems]).toEqual([1, 1]);
    expect([seller?.values, seller?.problems]).toEqual([1, 1]);
    expect([seller?.sections[0]?.values, seller?.sections[0]?.problems]).toEqual([0, 0]);
  });
});

// The table of sectionsAlong (sections.ts), row by row.
describe('sectionsAlong', () => {
  const seller = { group: 4, groupIdentifier: 'BG-4', index: null, id: null };
  const address = { group: 5, groupIdentifier: 'BG-5', index: null, id: null };

  it('opens the invoice for its own places', () => {
    expect(sectionsAlong([])).toEqual(['invoice']);
  });

  it('opens each group on the way, not the invoice beside them', () => {
    expect(sectionsAlong([seller])).toEqual(['invoice/BG-4']);
    expect(sectionsAlong([seller, address])).toEqual(['invoice/BG-4', 'invoice/BG-4/BG-5']);
  });

  it('opens the row of the lines before a line and what is within it', () => {
    expect(sectionsAlong([step(25, 0), ITEM])).toEqual([
      'invoice/BG-25*',
      'invoice/BG-25#0',
      'invoice/BG-25#0/BG-31',
    ]);
  });
});

// The table of gathered (sections.ts), row by row.
describe('gathered', () => {
  const rows = (slots: DraftSlot[]): FormSection[] => gathered(formSections(slots));

  it('leaves the sections as they are without a line', () => {
    const slots = [slot(1, []), slot(27, [SELLER])];
    expect(rows(slots)).toEqual(formSections(slots));
  });

  it('puts the lines under one row where the first stood, before what follows', () => {
    const sections = rows([
      slot(1, []),
      slot(153, [step(25, 0), ITEM]),
      slot(153, [step(25, 1), ITEM]),
      slot(112, [step(22)]),
    ]);
    expect(sections.map(shape)).toEqual([
      { key: 'invoice', slots: [1] },
      {
        key: 'invoice/BG-25*',
        slots: [],
        sections: [
          {
            key: 'invoice/BG-25#0',
            slots: [],
            sections: [{ key: 'invoice/BG-25#0/BG-31', slots: [153] }],
          },
          {
            key: 'invoice/BG-25#1',
            slots: [],
            sections: [{ key: 'invoice/BG-25#1/BG-31', slots: [153] }],
          },
        ],
      },
      { key: 'invoice/BG-22', slots: [112] },
    ]);
    expect(sections[1]?.gathers).toBe(true);
  });

  it('puts each line and what is within it one step deeper', () => {
    const [, lines] = rows([slot(1, []), slot(153, [step(25, 0), ITEM])]);
    const [line] = lines?.sections ?? [];
    expect([lines?.depth, line?.depth, line?.sections[0]?.depth]).toEqual([1, 2, 3]);
  });

  it('keys the row apart from a line that names no occurrence', () => {
    const sections = rows([slot(131, [step(25)]), slot(131, [step(25, 0)])]);
    const keys = sections.flatMap((each) => [each.key, ...each.sections.map((line) => line.key)]);
    expect(new Set(keys).size).toBe(keys.length);
    expect(keys).toContain('invoice/BG-25');
  });

  it('counts what its lines count', () => {
    const [, lines] = rows([
      slot(1, []),
      slot(131, [step(25, 0)], { entries: [{ ...VALUE, number: 131 }], problems: ['missing'] }),
      slot(131, [step(25, 1)], { entries: [{ ...VALUE, number: 131 }] }),
    ]);
    expect([lines?.values, lines?.problems]).toEqual([2, 1]);
  });
});

// The table of originSections (sections.ts), row by row.
describe('originSections', () => {
  const valued = (number: number, path: GroupStep[], origin: DraftEntry['origin']): DraftSlot =>
    slot(number, path, { entries: [{ ...VALUE, number, origin }] });
  const read = (slots: DraftSlot[]): unknown =>
    originSections(slots, 'rule').map((each) => ({
      key: each.section.key,
      slots: each.slots.map((one) => one.number),
    }));

  it('is nothing without places', () => {
    expect(read([])).toEqual([]);
  });

  it('keeps only the places of the origin', () => {
    expect(read([valued(1, [], 'rule'), valued(2, [], 'user')])).toEqual([
      { key: 'invoice', slots: [1] },
    ]);
  });

  it('names each section that holds one, in the order of the form', () => {
    expect(read([valued(27, [SELLER], 'rule'), valued(1, [], 'rule')])).toEqual([
      { key: 'invoice', slots: [1] },
      { key: 'invoice/BG-4', slots: [27] },
    ]);
  });

  it('counts a place in a group within a section with that section', () => {
    expect(
      read([valued(131, [step(25, 0)], 'rule'), valued(153, [step(25, 0), ITEM], 'rule')]),
    ).toEqual([{ key: 'invoice/BG-25#0', slots: [131, 153] }]);
  });

  it('orders the occurrences as the form does', () => {
    expect(read([valued(131, [step(25, 1)], 'rule'), valued(131, [step(25, 0)], 'rule')])).toEqual([
      { key: 'invoice/BG-25#1', slots: [131] },
      { key: 'invoice/BG-25#0', slots: [131] },
    ]);
  });

  it('is nothing where no place has the origin', () => {
    expect(read([valued(1, [], 'user')])).toEqual([]);
  });
});
