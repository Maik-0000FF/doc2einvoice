// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import type { KeyPress } from './actions.ts';
import {
  itemsOf,
  mapEntries,
  type MenuEntry,
  type MenuItemInfo,
  type MenuOutcome,
  menuKey,
} from './menu.ts';

const ITEMS: readonly MenuItemInfo[] = [
  { label: 'Open', disabled: false },
  { label: 'Check', disabled: false },
  { label: 'About', disabled: true },
  { label: 'Other', disabled: false },
];

const press = (key: string, modifier?: 'ctrlKey' | 'metaKey' | 'altKey'): KeyPress => {
  const pressed: KeyPress = {
    key,
    ctrlKey: false,
    metaKey: false,
    altKey: false,
    shiftKey: false,
  };
  return modifier === undefined ? pressed : { ...pressed, [modifier]: true };
};

const CLOSED = { open: false, at: -1 };
const open = (at: number) => ({ open: true, at });

describe('menuKey', () => {
  it.each<[string, KeyPress, { open: boolean; at: number }, MenuOutcome]>([
    ['Enter opens on the first', press('Enter'), CLOSED, { kind: 'focus', at: 0 }],
    ['Space opens on the first', press(' '), CLOSED, { kind: 'focus', at: 0 }],
    ['down opens on the first', press('ArrowDown'), CLOSED, { kind: 'focus', at: 0 }],
    ['up opens on the last', press('ArrowUp'), CLOSED, { kind: 'focus', at: 3 }],
    ['a letter leaves a closed menu', press('o'), CLOSED, { kind: 'none' }],
    ['Escape leaves a closed menu', press('Escape'), CLOSED, { kind: 'none' }],
    ['down goes on', press('ArrowDown'), open(0), { kind: 'focus', at: 1 }],
    ['down goes round', press('ArrowDown'), open(3), { kind: 'focus', at: 0 }],
    ['up goes back', press('ArrowUp'), open(1), { kind: 'focus', at: 0 }],
    ['up goes round', press('ArrowUp'), open(0), { kind: 'focus', at: 3 }],
    ['down reaches a disabled entry', press('ArrowDown'), open(1), { kind: 'focus', at: 2 }],
    ['Home', press('Home'), open(2), { kind: 'focus', at: 0 }],
    ['End', press('End'), open(0), { kind: 'focus', at: 3 }],
    ['Enter chooses', press('Enter'), open(1), { kind: 'choose', at: 1 }],
    ['Space chooses', press(' '), open(3), { kind: 'choose', at: 3 }],
    ['Enter on a disabled entry stays', press('Enter'), open(2), { kind: 'stay' }],
    ['Escape closes, focus back', press('Escape'), open(1), { kind: 'close', back: true }],
    ['Tab closes, focus moves on', press('Tab'), open(1), { kind: 'close', back: false }],
    ['a letter goes to the next with it', press('o'), open(0), { kind: 'focus', at: 3 }],
    ['a letter goes round', press('o'), open(3), { kind: 'focus', at: 0 }],
    ['a capital letter as well', press('C'), open(0), { kind: 'focus', at: 1 }],
    ['a letter no entry starts with', press('x'), open(0), { kind: 'stay' }],
    ['right stays', press('ArrowRight'), open(0), { kind: 'stay' }],
    ['Ctrl and down', press('ArrowDown', 'ctrlKey'), open(0), { kind: 'none' }],
    ['Command and o', press('o', 'metaKey'), open(0), { kind: 'none' }],
    ['Alt and Enter', press('Enter', 'altKey'), CLOSED, { kind: 'none' }],
  ])('%s', (_name, pressed, state, outcome) => {
    expect(menuKey(pressed, state, ITEMS)).toEqual(outcome);
  });

  it('does nothing in a menu without entries', () => {
    expect(menuKey(press('Enter'), CLOSED, [])).toEqual({ kind: 'none' });
  });
});

describe('mapEntries', () => {
  const ENTRIES: MenuEntry<number>[] = [
    { kind: 'heading', label: 'Lines' },
    { kind: 'item', id: 1, label: 'One', disabled: false },
    { kind: 'separator' },
    {
      kind: 'group',
      label: 'More',
      items: [{ kind: 'item', id: 2, label: 'Two', disabled: true }],
    },
  ];

  it('turns what each item stands for, in groups as well, and keeps the rest', () => {
    expect(mapEntries(ENTRIES, (id) => `#${String(id)}`)).toEqual([
      { kind: 'heading', label: 'Lines' },
      { kind: 'item', id: '#1', label: 'One', disabled: false },
      { kind: 'separator' },
      {
        kind: 'group',
        label: 'More',
        items: [{ kind: 'item', id: '#2', label: 'Two', disabled: true }],
      },
    ]);
  });

  it('disables every item where told', () => {
    const items = itemsOf(mapEntries(ENTRIES, (id) => id, true));
    expect(items.map((each) => each.disabled)).toEqual([true, true]);
  });
});
