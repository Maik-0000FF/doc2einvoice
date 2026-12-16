// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import type { KeyPress } from './actions.ts';
import { rowName, treeKey, type TreeOutcome, type TreeRowInfo } from './tree.ts';

const press = (key: string, modifiers: Partial<KeyPress> = {}): KeyPress => ({
  key,
  ctrlKey: false,
  metaKey: false,
  altKey: false,
  shiftKey: false,
  ...modifiers,
});

const row = (label: string, depth: number, expandable = false, open = false): TreeRowInfo => ({
  label,
  depth,
  expandable,
  open,
});

// 0 Invoice (open)   1 Number   2 Seller (open)   3 Name   4 Address (closed)
// 5 Buyer (closed)   6 Note
const ROWS: readonly TreeRowInfo[] = [
  row('Invoice', 0, true, true),
  row('Number', 1),
  row('Seller', 0, true, true),
  row('Name', 1),
  row('Address', 1, true, false),
  row('Buyer', 0, true, false),
  row('Note', 0),
];

const NONE: TreeOutcome = { kind: 'none' };
const STAY: TreeOutcome = { kind: 'stay' };
const focus = (at: number): TreeOutcome => ({ kind: 'focus', at });

describe('treeKey and a row that is typed as another name', () => {
  const NUMBERED: readonly TreeRowInfo[] = [
    row('Invoice', 0),
    { ...row('1. Line', 0), typedAs: 'Line' },
    { ...row('2. Line', 0), typedAs: 'Line' },
  ];

  it.each<[string, string, number, TreeOutcome]>([
    ['its letter finds it', 'l', 0, focus(1)],
    ['its letter finds the next one', 'l', 1, focus(2)],
    ['its letter goes round', 'l', 2, focus(1)],
    ['the number it begins with finds it as well', '2', 0, focus(2)],
  ])('%s', (_name, key, at, outcome) => {
    expect(treeKey(press(key), at, NUMBERED)).toEqual(outcome);
  });
});

// The table of treeKey (tree.ts), row by row.
describe('treeKey', () => {
  it.each<[string, KeyPress, number, TreeOutcome]>([
    ['ArrowDown goes to the next row', press('ArrowDown'), 0, focus(1)],
    ['ArrowDown stays at the last', press('ArrowDown'), 6, STAY],
    ['ArrowUp goes to the previous row', press('ArrowUp'), 3, focus(2)],
    ['ArrowUp stays at the first', press('ArrowUp'), 0, STAY],
    ['Home goes to the first row', press('Home'), 4, focus(0)],
    ['End goes to the last row', press('End'), 1, focus(6)],
    [
      'ArrowRight opens a closed row',
      press('ArrowRight'),
      5,
      { kind: 'toggle', at: 5, open: true },
    ],
    ['ArrowRight on an open row goes to its first row', press('ArrowRight'), 2, focus(3)],
    ['ArrowRight on a row with none within it stays', press('ArrowRight'), 1, STAY],
    ['ArrowLeft closes an open row', press('ArrowLeft'), 2, { kind: 'toggle', at: 2, open: false }],
    ['ArrowLeft on a closed row goes to the row it stands in', press('ArrowLeft'), 4, focus(2)],
    [
      'ArrowLeft on a row with none within goes to the row it stands in',
      press('ArrowLeft'),
      3,
      focus(2),
    ],
    ['ArrowLeft on a closed row at the top stays', press('ArrowLeft'), 5, STAY],
    ['ArrowLeft on a row at the top with none within stays', press('ArrowLeft'), 6, STAY],
    ['Enter chooses', press('Enter'), 3, { kind: 'choose', at: 3 }],
    ['Space chooses', press(' '), 5, { kind: 'choose', at: 5 }],
    [
      'the key of the context menu opens the menu',
      press('ContextMenu'),
      2,
      { kind: 'menu', at: 2 },
    ],
    ['Shift+F10 opens the menu', press('F10', { shiftKey: true }), 3, { kind: 'menu', at: 3 }],
    ['F10 alone is left to the window', press('F10'), 3, NONE],
    ['* opens the closed rows beside a row at the top', press('*'), 2, { kind: 'open', at: [5] }],
    ['* opens the closed rows beside, itself among them', press('*'), 5, { kind: 'open', at: [5] }],
    ['* opens only within the row it stands in', press('*'), 3, { kind: 'open', at: [4] }],
    ['* stays where no row beside is closed', press('*'), 1, STAY],
    [
      '* typed with Shift opens as well',
      press('*', { shiftKey: true }),
      2,
      { kind: 'open', at: [5] },
    ],
    ['a letter goes to the next row starting with it', press('n'), 1, focus(3)],
    ['a letter goes round from the end', press('n'), 6, focus(1)],
    ['a capital letter is the same letter', press('B'), 0, focus(5)],
    ['a letter no row starts with stays', press('x'), 0, STAY],
    ['a letter only this row starts with stays', press('i'), 0, STAY],
    ['Ctrl with a key is left to the window', press('ArrowDown', { ctrlKey: true }), 0, NONE],
    ['Command with a key is left to the window', press('n', { metaKey: true }), 0, NONE],
    ['Alt with a key is left to the window', press('Home', { altKey: true }), 3, NONE],
    ['a key that is no character and no key of the tree', press('F2'), 0, NONE],
    ['a row outside the tree', press('ArrowDown'), 7, NONE],
    ['a negative row', press('ArrowDown'), -1, NONE],
  ])('%s', (_name, pressed, at, outcome) => {
    expect(treeKey(pressed, at, ROWS)).toEqual(outcome);
  });

  it('does nothing in a tree without rows', () => {
    expect(treeKey(press('ArrowDown'), 0, [])).toEqual(NONE);
  });
});

// The table of rowName (tree.ts), row by row.
describe('rowName', () => {
  it('names a row by its name and what its end says, if anything', () => {
    expect(rowName({ label: 'Seller', aside: undefined, asideSaid: '2 with a problem' })).toBe(
      'Seller',
    );
    expect(rowName({ label: 'Seller', aside: '2', asideSaid: undefined })).toBe('Seller, 2');
    expect(rowName({ label: 'Seller', aside: '2', asideSaid: '2 with a problem' })).toBe(
      'Seller, 2 with a problem',
    );
  });
});
