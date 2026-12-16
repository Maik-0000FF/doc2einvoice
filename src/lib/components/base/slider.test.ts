// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The tables of slider.ts, row by row.

import { describe, expect, it } from 'vitest';

import type { KeyPress } from './actions.ts';
import { onStep, shareOf, type SliderRange, valueAt, valueOfKey } from './slider.ts';

const RANGE: SliderRange = { least: 3, most: 30, step: 1 };

describe('onStep', () => {
  it.each([
    [6, 6],
    [6.4, 6],
    [1, 3],
    [99, 30],
    [Number.NaN, 3],
  ])('%s stands at %s', (value, at) => {
    expect(onStep(value, RANGE)).toBe(at);
  });
});

describe('shareOf', () => {
  it('goes from 0 to 1, and stands at 0 in a range of one value', () => {
    expect([3, 16.5, 30].map((value) => shareOf(value, RANGE))).toEqual([0, 0.5, 1]);
    expect(shareOf(3, { least: 3, most: 3, step: 1 })).toBe(0);
  });
});

describe('valueAt', () => {
  it.each([
    [100, 270, 3],
    [130, 270, 6],
    [50, 270, 3],
    [500, 270, 30],
    [130, 0, 3],
  ])('%s on a track %s wide is %s', (pointer, width, value) => {
    expect(valueAt(pointer, { left: 100, width }, RANGE)).toBe(value);
  });
});

describe('valueOfKey', () => {
  const press = (key: string, modifiers: Partial<KeyPress> = {}): KeyPress => ({
    key,
    ctrlKey: false,
    metaKey: false,
    altKey: false,
    shiftKey: false,
    ...modifiers,
  });

  it.each([
    ['ArrowRight', 7],
    ['ArrowUp', 7],
    ['ArrowLeft', 5],
    ['ArrowDown', 5],
    ['PageUp', 11],
    ['PageDown', 3],
    ['Home', 3],
    ['End', 30],
    ['a', undefined],
  ])('%s goes from 6 to %s', (key, to) => {
    expect(valueOfKey(press(key), 6, RANGE)).toBe(to);
  });

  it('leaves a key with Ctrl alone', () => {
    expect(valueOfKey(press('ArrowRight', { ctrlKey: true }), 6, RANGE)).toBeUndefined();
  });
});
