// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import { CONTROL_KEY, mayBeHeldAlong, SHIFT_KEY, UNIDENTIFIED_KEY } from './pointer.ts';

describe('a key that may be held along with others', () => {
  // The rows of the table of the function, each with a key of its kind.
  it.each([
    [SHIFT_KEY, true],
    [CONTROL_KEY, true],
    ['Meta', true],
    ['Super', true],
    ['AltGraph', true],
    [UNIDENTIFIED_KEY, true],
    ['Dead', false],
    ['Process', false],
    ['OS', false],
    ['a', false],
    ['7', false],
    ['Enter', false],
    ['Escape', false],
    ['', false],
  ])('%j: %j', (key, held) => {
    expect(mayBeHeldAlong(key)).toBe(held);
  });
});
