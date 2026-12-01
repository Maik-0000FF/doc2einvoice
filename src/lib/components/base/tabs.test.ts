// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import type { KeyPress } from './actions.ts';
import { tabKey } from './tabs.ts';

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

const COUNT = 3;

describe('tabKey', () => {
  it.each<[string, KeyPress, number, number | undefined]>([
    ['right', press('ArrowRight'), 0, 1],
    ['right from the last', press('ArrowRight'), 2, 0],
    ['left', press('ArrowLeft'), 1, 0],
    ['left from the first', press('ArrowLeft'), 0, 2],
    ['Home', press('Home'), 2, 0],
    ['End', press('End'), 0, 2],
    ['down', press('ArrowDown'), 1, undefined],
    ['up', press('ArrowUp'), 1, undefined],
    ['Ctrl and right', press('ArrowRight', 'ctrlKey'), 0, undefined],
    ['Command and right', press('ArrowRight', 'metaKey'), 0, undefined],
    ['Alt and right', press('ArrowRight', 'altKey'), 0, undefined],
    ['Shift and right', press('ArrowRight', 'shiftKey'), 0, undefined],
    ['outside', press('ArrowRight'), -1, undefined],
    ['a letter', press('a'), 0, undefined],
  ])('%s', (_name, pressed, at, to) => {
    expect(tabKey(pressed, at, COUNT)).toBe(to);
  });

  it('moves nowhere without tabs', () => {
    expect(tabKey(press('Home'), 0, 0)).toBeUndefined();
  });
});

describe('tabKey in a column', () => {
  it.each<[string, KeyPress, number | undefined]>([
    ['down', press('ArrowDown'), 2],
    ['up', press('ArrowUp'), 0],
    ['right', press('ArrowRight'), undefined],
  ])('%s', (_name, pressed, to) => {
    expect(tabKey(pressed, 1, COUNT, true)).toBe(to);
  });
});
