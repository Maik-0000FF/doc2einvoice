// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import { KEY, mayBeHeldAlong } from './keys.ts';

describe('a key that may be held along with others', () => {
  // The rows of the table of the function, each with a key of its kind.
  it.each([
    // Every modifier the standard names.
    ['Shift', true],
    ['Control', true],
    ['Alt', true],
    ['AltGraph', true],
    ['CapsLock', true],
    ['Fn', true],
    ['FnLock', true],
    ['Hyper', true],
    ['Meta', true],
    ['NumLock', true],
    ['ScrollLock', true],
    ['Super', true],
    ['Symbol', true],
    ['SymbolLock', true],
    ['Unidentified', true],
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

describe('the names of the keys', () => {
  it('names each key as the standard does: by its own name, the space bar by a space', () => {
    const { Space, ...named } = KEY;
    expect(Space).toBe(' ');
    for (const [name, value] of Object.entries(named)) {
      expect(value).toBe(name);
    }
  });

  it('names no key twice', () => {
    const values = Object.values(KEY);
    expect(new Set(values).size).toBe(values.length);
  });
});
