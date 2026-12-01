// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import { type Caret, type ToolbarControl, type ToolbarKeyPress, toolbarMove } from './toolbar.ts';

const press = (key: string, modifier?: 'ctrlKey' | 'metaKey' | 'altKey' | 'shiftKey') => {
  const pressed: ToolbarKeyPress = {
    key,
    ctrlKey: false,
    metaKey: false,
    altKey: false,
    shiftKey: false,
  };
  return modifier === undefined ? pressed : { ...pressed, [modifier]: true };
};

const START: Caret = { atStart: true, atEnd: false };
const END: Caret = { atStart: false, atEnd: true };
const INSIDE: Caret = { atStart: false, atEnd: false };
const EMPTY: Caret = { atStart: true, atEnd: true };

// Five controls; the focus on the middle one unless said otherwise.
const COUNT = 5;
const MIDDLE = 2;

describe('toolbarMove', () => {
  it.each<[string, ToolbarKeyPress, ToolbarControl, Caret | undefined, number, number | undefined]>(
    [
      ['button, right', press('ArrowRight'), 'button', undefined, MIDDLE, 3],
      ['button, left', press('ArrowLeft'), 'button', undefined, MIDDLE, 1],
      ['button, right at the end', press('ArrowRight'), 'button', undefined, 4, undefined],
      ['button, left at the start', press('ArrowLeft'), 'button', undefined, 0, undefined],
      ['button, Home', press('Home'), 'button', undefined, MIDDLE, 0],
      ['button, End', press('End'), 'button', undefined, MIDDLE, 4],
      ['button, down', press('ArrowDown'), 'button', undefined, MIDDLE, undefined],
      ['button, up', press('ArrowUp'), 'button', undefined, MIDDLE, undefined],
      ['select, right', press('ArrowRight'), 'select', undefined, MIDDLE, 3],
      ['select, left', press('ArrowLeft'), 'select', undefined, MIDDLE, 1],
      ['select, down', press('ArrowDown'), 'select', undefined, MIDDLE, undefined],
      ['select, Home', press('Home'), 'select', undefined, MIDDLE, undefined],
      ['select, End', press('End'), 'select', undefined, MIDDLE, undefined],
      ['text, left at start', press('ArrowLeft'), 'text', START, MIDDLE, 1],
      ['text, right at end', press('ArrowRight'), 'text', END, MIDDLE, 3],
      ['text, left at end', press('ArrowLeft'), 'text', END, MIDDLE, undefined],
      ['text, right at start', press('ArrowRight'), 'text', START, MIDDLE, undefined],
      ['text, left inside', press('ArrowLeft'), 'text', INSIDE, MIDDLE, undefined],
      ['text, right inside', press('ArrowRight'), 'text', INSIDE, MIDDLE, undefined],
      ['text empty, left', press('ArrowLeft'), 'text', EMPTY, MIDDLE, 1],
      ['text empty, right', press('ArrowRight'), 'text', EMPTY, MIDDLE, 3],
      ['text, no caret known', press('ArrowLeft'), 'text', undefined, MIDDLE, undefined],
      ['text, Home', press('Home'), 'text', START, MIDDLE, undefined],
      ['text, End', press('End'), 'text', END, MIDDLE, undefined],
      ['text, down', press('ArrowDown'), 'text', END, MIDDLE, undefined],
      ['Ctrl and right', press('ArrowRight', 'ctrlKey'), 'button', undefined, MIDDLE, undefined],
      ['Command and right', press('ArrowRight', 'metaKey'), 'button', undefined, MIDDLE, undefined],
      ['Alt and right', press('ArrowRight', 'altKey'), 'button', undefined, MIDDLE, undefined],
      ['Shift and left in text', press('ArrowLeft', 'shiftKey'), 'text', START, MIDDLE, undefined],
      ['Tab', press('Tab'), 'button', undefined, MIDDLE, undefined],
      ['a letter', press('a'), 'button', undefined, MIDDLE, undefined],
      ['focus outside', press('ArrowRight'), 'button', undefined, -1, undefined],
    ],
  )('%s', (_name, pressed, control, caret, at, to) => {
    expect(toolbarMove(pressed, { at, count: COUNT, control, caret })).toBe(to);
  });

  it('moves nowhere in an empty toolbar', () => {
    expect(toolbarMove(press('Home'), { at: 0, count: 0, control: 'button' })).toBeUndefined();
  });
});
