// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import groupNames from '#lib/i18n/groups/de.json';
import termNames from '#lib/i18n/terms/de.json';
import type { DraftSlot } from '#lib/ipc/bindings/DraftSlot.ts';
import type { GroupStep } from '#lib/ipc/bindings/GroupStep.ts';

import { briefOf, MAIN_GROUPS, MAIN_TERMS } from './brief.ts';
import { formSections } from './sections.ts';

function step(group: number, index: number | null = null): GroupStep {
  return { group, groupIdentifier: `BG-${String(group)}`, index, id: index };
}

/** A place with a value; with none where the text is empty. */
function slot(
  number: number,
  path: GroupStep[],
  text: string,
  part: Partial<DraftSlot> = {},
): DraftSlot {
  return {
    number,
    term: { identifier: `BT-${String(number)}`, dataType: 'text' },
    within: [],
    path,
    settable: true,
    entries:
      text === ''
        ? []
        : [
            {
              number,
              term: null,
              within: [],
              text,
              scheme: null,
              origin: 'rule',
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
    ...part,
  };
}

/**
 * The section the places stand in, as its closed row says it. The invoice
 * itself always makes the first section, also without a place of its own.
 */
function said(slots: DraftSlot[]): { values: string[]; missing: number[]; wrong: number[] } {
  const section = formSections(slots).at(-1);
  if (section === undefined) {
    throw new Error('no section');
  }
  const { values, missing, wrong } = briefOf(section, (slot) => slot.problems.length > 0);
  return {
    values: values.map(({ slots: together, joinedBy }) =>
      together.map((each) => each.entries[0]?.text).join(joinedBy),
    ),
    missing: missing.map((each) => each.number),
    wrong: wrong.map((each) => each.number),
  };
}

const SELLER = [step(4)];
const ADDRESS = [step(4), step(5)];
const LINE = [step(25, 0)];
const MISSING: Partial<DraftSlot> = { problems: ['missing'] };

// The table of briefOf, row by row.
describe('briefOf', () => {
  it.each<[string, DraftSlot[], string[], number[], number[]?]>([
    ['the invoice', [slot(1, [], 'RE-1'), slot(2, [], '2026-12-17')], ['RE-1', '2026-12-17'], []],
    [
      'a city in the address within',
      [slot(27, SELLER, 'Muster GmbH'), slot(37, ADDRESS, 'Berlin')],
      ['Muster GmbH', 'Berlin'],
      [],
    ],
    [
      'a post code with its city',
      [slot(38, [step(5)], '10115'), slot(37, [step(5)], 'Berlin')],
      ['10115 Berlin'],
      [],
    ],
    [
      'a post code without a city',
      [slot(38, [step(5)], '10115'), slot(37, [step(5)], '', MISSING)],
      ['10115'],
      [37],
    ],
    [
      'a main value emptied',
      [slot(27, SELLER, ' ', MISSING), slot(37, ADDRESS, 'Berlin')],
      ['Berlin'],
      [27],
    ],
    [
      'a line, named by its item in its title',
      [
        slot(153, [...LINE, step(31)], 'Server'),
        slot(129, LINE, '2'),
        slot(146, [...LINE, step(29)], '10'),
        slot(131, LINE, '20'),
      ],
      ['2 × 10', '20'],
      [],
    ],
    ['a line without a price', [slot(129, LINE, '2')], ['2'], []],
    [
      'missing by tax law, in a group within as well',
      [slot(31, SELLER, '', { problems: ['missingByLaw'] }), slot(40, ADDRESS, '', MISSING)],
      [],
      [31, 40],
    ],
    ['a group without main values', [slot(24, [step(2)], 'x', MISSING)], [], [24]],
    ['a value that is wrong', [slot(27, SELLER, 'M', { problems: ['blank'] })], ['M'], [], [27]],
    [
      'a place that is missing and wrong, counted once',
      [slot(27, SELLER, '', { problems: ['missing', 'blank'] })],
      [],
      [27],
    ],
  ])('%s', (_name, slots, values, missing, wrong = []) => {
    expect(said(slots)).toEqual({ values, missing, wrong });
  });

  it('counts what the form alone knows as wrong, such as a refusal', () => {
    const section = formSections([slot(27, SELLER, 'M')]).at(-1);
    expect(section && briefOf(section, () => true).wrong.map((each) => each.number)).toEqual([27]);
  });

  it('names only terms and groups the standard knows', () => {
    expect(MAIN_TERMS.filter((term) => !(term in termNames))).toEqual([]);
    expect(MAIN_GROUPS.filter((group) => !(group in groupNames))).toEqual([]);
  });
});
