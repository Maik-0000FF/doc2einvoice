// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import type { KeyPress } from './actions.ts';
import { PAGE_STEP, selectKey, type SelectOutcome } from './select.ts';

const LABELS = ['Automatic', 'Basic', 'Extended', 'Brief', 'XRechnung'];
const LAST = LABELS.length - 1;
/** More options than one page, to go by pages. */
const MANY = Array.from({ length: PAGE_STEP * 2 + 3 }, (_, index) => `Option ${String(index)}`);

const press = (key: string, modifier?: 'ctrlKey' | 'metaKey' | 'altKey' | 'shiftKey'): KeyPress => {
  const pressed: KeyPress = {
    key,
    ctrlKey: false,
    metaKey: false,
    altKey: false,
    shiftKey: false,
  };
  return modifier === undefined ? pressed : { ...pressed, [modifier]: true };
};

const closed = (at: number, typed = '') => ({ open: false, at, typed });
const opened = (at: number, typed = '') => ({ open: true, at, typed });
const move = (at: number): SelectOutcome => ({ kind: 'move', at });
const found = (at: number, typed: string): SelectOutcome => ({ kind: 'move', at, typed });
const choose = (at: number, onward = false): SelectOutcome => ({ kind: 'choose', at, onward });

describe('a key on a closed list', () => {
  it.each(['ArrowDown', 'ArrowUp', 'Enter', ' '])('%j opens it at the option chosen', (key) => {
    expect(selectKey(press(key), closed(2), LABELS)).toEqual(move(2));
  });

  it('Alt+ArrowDown opens it at the option chosen', () => {
    expect(selectKey(press('ArrowDown', 'altKey'), closed(2), LABELS)).toEqual(move(2));
  });

  it('Home and End open it at the first and the last', () => {
    expect(selectKey(press('Home'), closed(2), LABELS)).toEqual(move(0));
    expect(selectKey(press('End'), closed(2), LABELS)).toEqual(move(LAST));
  });

  it('a letter opens it at the next option after the one chosen that starts with it', () => {
    expect(selectKey(press('b'), closed(1), LABELS)).toEqual(found(3, 'b'));
    expect(selectKey(press('B'), closed(3), LABELS)).toEqual(found(1, 'B'));
  });

  it('a letter no option starts with is taken, and nothing opens', () => {
    expect(selectKey(press('q'), closed(1), LABELS)).toEqual({ kind: 'stay', typed: 'q' });
  });

  it.each(['Escape', 'Tab', 'PageDown', 'ArrowLeft', 'F2'])('%j is left to the window', (key) => {
    expect(selectKey(press(key), closed(1), LABELS)).toEqual({ kind: 'none' });
  });
});

describe('a key on an open list', () => {
  it('the arrows go one on and back, and stop at the ends', () => {
    expect(selectKey(press('ArrowDown'), opened(1), LABELS)).toEqual(move(2));
    expect(selectKey(press('ArrowUp'), opened(1), LABELS)).toEqual(move(0));
    expect(selectKey(press('ArrowDown'), opened(LAST), LABELS)).toEqual(move(LAST));
    expect(selectKey(press('ArrowUp'), opened(0), LABELS)).toEqual(move(0));
  });

  it('Page Down and Page Up go by a page, at most to the ends', () => {
    expect(selectKey(press('PageDown'), opened(1), MANY)).toEqual(move(1 + PAGE_STEP));
    expect(selectKey(press('PageUp'), opened(PAGE_STEP + 2), MANY)).toEqual(move(2));
    expect(selectKey(press('PageDown'), opened(1), LABELS)).toEqual(move(LAST));
    expect(selectKey(press('PageUp'), opened(1), LABELS)).toEqual(move(0));
  });

  it('Home and End go to the first and the last', () => {
    expect(selectKey(press('Home'), opened(2), LABELS)).toEqual(move(0));
    expect(selectKey(press('End'), opened(2), LABELS)).toEqual(move(LAST));
  });

  it('Enter, Space and Alt+ArrowUp choose the option and close', () => {
    expect(selectKey(press('Enter'), opened(2), LABELS)).toEqual(choose(2));
    expect(selectKey(press(' '), opened(2), LABELS)).toEqual(choose(2));
    expect(selectKey(press('ArrowUp', 'altKey'), opened(2), LABELS)).toEqual(choose(2));
  });

  it('Tab and Shift+Tab choose the option, close, and let the focus move on', () => {
    expect(selectKey(press('Tab'), opened(2), LABELS)).toEqual(choose(2, true));
    expect(selectKey(press('Tab', 'shiftKey'), opened(2), LABELS)).toEqual(choose(2, true));
  });

  it('Escape closes and chooses nothing', () => {
    expect(selectKey(press('Escape'), opened(2), LABELS)).toEqual({ kind: 'close' });
  });

  it('a letter goes to the next option starting with it, round, and stays if none does', () => {
    expect(selectKey(press('x'), opened(0), LABELS)).toEqual(found(LAST, 'x'));
    expect(selectKey(press('a'), opened(LAST), LABELS)).toEqual(found(0, 'a'));
    expect(selectKey(press('q'), opened(2), LABELS)).toEqual({ kind: 'stay', typed: 'q' });
  });

  it.each(['ArrowLeft', 'ArrowRight', 'F2'])('%j is taken and changes nothing', (key) => {
    expect(selectKey(press(key), opened(2), LABELS)).toEqual({ kind: 'stay' });
  });
});

describe('a key on any list', () => {
  it.each([
    ['ctrlKey', 'ArrowDown'],
    ['metaKey', 'Enter'],
    ['altKey', 'Home'],
    ['altKey', 'b'],
  ] as const)('with %s, %j is left to the window', (modifier, key) => {
    expect(selectKey(press(key, modifier), closed(1), LABELS)).toEqual({ kind: 'none' });
    expect(selectKey(press(key, modifier), opened(1), LABELS)).toEqual({ kind: 'none' });
  });

  it('a list without an option leaves every key to the window', () => {
    expect(selectKey(press('ArrowDown'), closed(0), [])).toEqual({ kind: 'none' });
    expect(selectKey(press('Enter'), opened(0), [])).toEqual({ kind: 'none' });
  });

  it('takes a position outside the options as the nearest one', () => {
    expect(selectKey(press('Enter'), closed(-1), LABELS)).toEqual(move(0));
    expect(selectKey(press('Enter'), opened(LABELS.length + 4), LABELS)).toEqual(choose(LAST));
  });
});

describe('characters typed one after another', () => {
  /** Codes of a scheme, many starting alike, as the list of electronic addresses has them. */
  const CODES = ['EM', '0002', '0007', '0088', '0204', '9930'];

  it('look for the option that starts with all of them, from the one found on', () => {
    expect(selectKey(press('0'), closed(0), CODES)).toEqual(found(1, '0'));
    expect(selectKey(press('2'), opened(1, '0'), CODES)).toEqual(found(4, '02'));
    expect(selectKey(press('0'), opened(4, '02'), CODES)).toEqual(found(4, '020'));
    expect(selectKey(press('8'), opened(1, '00'), CODES)).toEqual(found(3, '008'));
  });

  it('go round to an option before the one the keys are on', () => {
    expect(selectKey(press('m'), opened(4, 'e'), CODES)).toEqual(found(0, 'em'));
  });

  it('the same character again and again goes on to the next option starting with it', () => {
    expect(selectKey(press('0'), opened(1, '0'), CODES)).toEqual(found(2, '00'));
    expect(selectKey(press('0'), opened(4, '00'), CODES)).toEqual(found(1, '000'));
  });

  it('keep what was typed where no option starts with it', () => {
    expect(selectKey(press('x'), opened(4, '02'), CODES)).toEqual({ kind: 'stay', typed: '02x' });
  });

  it('take Space as a character once something is typed', () => {
    expect(selectKey(press(' '), opened(0, 'page'), ['Page width', 'Whole page'])).toEqual(
      found(0, 'page '),
    );
    expect(selectKey(press(' '), opened(1), LABELS)).toEqual(choose(1));
  });
});
