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
  type MenuSearchOutcome,
  menuSearchKey,
  menuKey,
  rowsOf,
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
    ['right stays where no submenu opens', press('ArrowRight'), open(0), { kind: 'stay' }],
    ['left stays in the menu', press('ArrowLeft'), open(0), { kind: 'stay' }],
    ['Ctrl and down', press('ArrowDown', 'ctrlKey'), open(0), { kind: 'none' }],
    ['Command and o', press('o', 'metaKey'), open(0), { kind: 'none' }],
    ['Alt and Enter', press('Enter', 'altKey'), CLOSED, { kind: 'none' }],
  ])('%s', (_name, pressed, state, outcome) => {
    expect(menuKey(pressed, state, ITEMS)).toEqual(outcome);
  });

  const WITH_SUBMENUS: readonly MenuItemInfo[] = [
    { label: 'Invoice', disabled: false, opens: true },
    { label: 'Seller', disabled: true, opens: true },
    { label: 'About', disabled: false },
  ];
  const inside = (at: number) => ({ open: true, at, within: true });

  it.each<[string, KeyPress, { open: boolean; at: number; within?: boolean }, MenuOutcome]>([
    ['right opens a submenu', press('ArrowRight'), open(0), { kind: 'open', at: 0 }],
    ['Enter opens a submenu', press('Enter'), open(0), { kind: 'open', at: 0 }],
    ['Space opens a submenu', press(' '), open(0), { kind: 'open', at: 0 }],
    ['right on a disabled submenu stays', press('ArrowRight'), open(1), { kind: 'stay' }],
    ['right on an entry stays', press('ArrowRight'), open(2), { kind: 'stay' }],
    ['left in a submenu goes back', press('ArrowLeft'), inside(0), { kind: 'back' }],
    ['Escape in a submenu goes back', press('Escape'), inside(0), { kind: 'back' }],
    [
      'right in a submenu opens one of its own',
      press('ArrowRight'),
      inside(0),
      { kind: 'open', at: 0 },
    ],
    ['right on an entry of a submenu stays', press('ArrowRight'), inside(2), { kind: 'stay' }],
    ['Tab in a submenu closes', press('Tab'), inside(0), { kind: 'close', back: false }],
    ['down in a submenu goes on', press('ArrowDown'), inside(0), { kind: 'focus', at: 1 }],
  ])('%s', (_name, pressed, state, outcome) => {
    expect(menuKey(pressed, state, WITH_SUBMENUS)).toEqual(outcome);
  });

  it('does nothing in a menu without entries', () => {
    expect(menuKey(press('Enter'), CLOSED, [])).toEqual({ kind: 'none' });
  });
});

// The table of menuSearchKey, row by row.
describe('menuSearchKey', () => {
  const empty = { at: -1, searching: false };
  const found = (at: number) => ({ at, searching: true });

  it.each<[string, KeyPress, { at: number; searching: boolean }, number, MenuSearchOutcome]>([
    ['down, empty', press('ArrowDown'), empty, 3, { kind: 'focus', at: 0 }],
    ['up, empty', press('ArrowUp'), empty, 3, { kind: 'focus', at: 2 }],
    ['Enter, empty', press('Enter'), empty, 3, { kind: 'none' }],
    ['Escape', press('Escape'), empty, 3, { kind: 'close', back: true }],
    ['Tab', press('Tab'), found(1), 3, { kind: 'close', back: false }],
    ['down, with text', press('ArrowDown'), found(0), 3, { kind: 'focus', at: 1 }],
    ['down from the last', press('ArrowDown'), found(2), 3, { kind: 'focus', at: 0 }],
    ['up, with text', press('ArrowUp'), found(2), 3, { kind: 'focus', at: 1 }],
    ['up from the first', press('ArrowUp'), found(0), 3, { kind: 'focus', at: 2 }],
    ['Enter, with text', press('Enter'), found(1), 3, { kind: 'choose', at: 1 }],
    ['a letter', press('a'), found(1), 3, { kind: 'none' }],
    ['right', press('ArrowRight'), found(1), 3, { kind: 'none' }],
    ['down, nothing found', press('ArrowDown'), found(-1), 0, { kind: 'none' }],
    ['Enter, nothing found', press('Enter'), found(-1), 0, { kind: 'none' }],
    ['Ctrl and a', press('a', 'ctrlKey'), found(1), 3, { kind: 'none' }],
  ])('%s', (_name, pressed, state, count, outcome) => {
    expect(menuSearchKey(pressed, state, count)).toEqual(outcome);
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
});

describe('the entries of a menu with a submenu', () => {
  const ENTRIES: MenuEntry<number>[] = [
    { kind: 'item', id: 1, label: 'One', disabled: false },
    {
      kind: 'submenu',
      label: 'Seller',
      count: '2',
      items: [
        { kind: 'heading', label: 'Address' },
        { kind: 'item', id: 2, label: 'City', disabled: false },
        { kind: 'item', id: 3, label: 'Country', disabled: false },
      ],
    },
  ];

  it('stops the keys at the submenu, not at what is in it', () => {
    expect(rowsOf(ENTRIES).map((row) => row.label)).toEqual(['One', 'Seller']);
  });

  it('counts what is in it among the entries that can be chosen', () => {
    expect(itemsOf(ENTRIES).map((item) => item.id)).toEqual([1, 2, 3]);
  });

  it('turns what its items stand for, and keeps its headings', () => {
    const [, submenu] = mapEntries(ENTRIES, (id) => id * 10);
    expect(submenu?.kind === 'submenu' ? submenu.items : []).toEqual([
      { kind: 'heading', label: 'Address' },
      { kind: 'item', id: 20, label: 'City', disabled: false },
      { kind: 'item', id: 30, label: 'Country', disabled: false },
    ]);
  });
});
