// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import type { KeyPress } from './actions.ts';
import { dropPlace, tabKey, tabWindow } from './tabs.ts';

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

describe('tabWindow', () => {
  const widths = [100, 100, 100, 100, 100];

  it('shows all tabs that fit, and none of none', () => {
    expect(tabWindow(widths, 2, 500, 30)).toEqual({ first: 0, count: 5 });
    expect(tabWindow([], 0, 100, 30)).toEqual({ first: 0, count: 0 });
  });

  it('keeps the tab on, with those before it first, beside the button', () => {
    expect(tabWindow(widths, 4, 330, 30)).toEqual({ first: 2, count: 3 });
    expect(tabWindow(widths, 0, 330, 30)).toEqual({ first: 0, count: 3 });
    expect(tabWindow(widths, 1, 330, 30)).toEqual({ first: 0, count: 3 });
  });

  it('shows the tab on alone where nothing else fits', () => {
    expect(tabWindow(widths, 3, 120, 30)).toEqual({ first: 3, count: 1 });
  });
});

describe('dropPlace', () => {
  const lefts = [0, 100, 200, 300];

  it('takes the place whose edge is nearest', () => {
    expect(dropPlace(-40, lefts)).toBe(0);
    expect(dropPlace(140, lefts)).toBe(1);
    expect(dropPlace(160, lefts)).toBe(2);
    expect(dropPlace(900, lefts)).toBe(3);
  });
});
