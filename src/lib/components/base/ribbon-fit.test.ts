// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The table of ribbon-fit.ts, row by row, and what holds at every width.

import { describe, expect, it } from 'vitest';

import { fitGroups, type GroupFit, type GroupSize } from './ribbon-fit.ts';

const BUTTON = 70;
const SPACING = { buttons: 4, groups: 10, menu: 30 };

function group(count: number, stays = 0): GroupSize {
  return { buttons: Array.from({ length: count }, () => BUTTON), list: BUTTON, stays };
}

/** How the groups are shown, in a word each: a number of buttons, the list or the menu. */
function shown(groups: readonly GroupSize[], room: number): (number | string)[] {
  return fitGroups(groups, room, SPACING).map((fit: GroupFit) =>
    fit.kind === 'buttons' ? fit.shown : fit.kind,
  );
}

describe('fitGroups', () => {
  it.each([
    ['all where they fit to the pixel', [group(3), group(2)], 372, [3, 2]],
    ['one button less from the group with the most', [group(3), group(2)], 371, [2, 2]],
    ['the group that stays shorter first', [group(3), group(2, 1)], 297, ['list', 2]],
    ['the rightmost of equals first', [group(3), group(2)], 297, [2, 'list']],
    ['one button for each group', [group(3), group(2)], 223, ['list', 'list']],
    ['the last group in the menu', [group(3), group(2)], 149, ['list', 'menu']],
    ['every group in the menu', [group(3), group(2)], 109, ['menu', 'menu']],
    ['a single button whole or in the menu', [{ ...group(1), buttons: [200] }], 199, ['menu']],
    ['nothing of no groups', [], 0, []],
  ] as const)('shows %s', (_, groups, room, expected) => {
    expect(shown(groups, room)).toEqual(expected);
  });

  it('shows all while nothing is laid out', () => {
    const flat = { buttons: [0, 0, 0], list: 0, stays: 0 };
    expect(fitGroups([flat, flat], 0, { buttons: 0, groups: 0, menu: 0 })).toEqual([
      { kind: 'buttons', shown: 3 },
      { kind: 'buttons', shown: 3 },
    ]);
  });

  it('never sends more groups into the menu in more room, and none without need', () => {
    const groups = [group(6, 1), group(2, 2), group(2), group(1), group(1)];
    const inMenu = (room: number): number =>
      shown(groups, room).filter((each) => each === 'menu').length;
    const oneEach = groups.length * BUTTON + (groups.length - 1) * SPACING.groups;
    for (let room = 0; room < 1000; room += 1) {
      expect(inMenu(room + 1)).toBeLessThanOrEqual(inMenu(room));
      expect(inMenu(room) === 0).toBe(room >= oneEach);
    }
  });
});
