// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import { actionOfKey } from './actions.ts';
import { fieldActions } from './field-help.ts';

// The table of fieldActions (field-help.ts), row by row.
describe('fieldActions', () => {
  const press = (key: string, modifiers: { ctrl?: boolean; meta?: boolean; shift?: boolean }) => ({
    key,
    ctrlKey: modifiers.ctrl ?? false,
    metaKey: modifiers.meta ?? false,
    shiftKey: modifiers.shift ?? false,
    altKey: false,
  });

  it('names Command and ? first on macOS, and F1 elsewhere', () => {
    expect(fieldActions(true).help.keys[0]).toEqual({ key: '?', command: true, shift: true });
    expect(fieldActions(false).help.keys[0]).toEqual({ key: 'F1' });
  });

  it.each([true, false])('takes both keys, whatever the system (macOS: %s)', (macOS) => {
    const actions = fieldActions(macOS);
    expect(actionOfKey(actions, press('F1', {}))).toBe('help');
    expect(actionOfKey(actions, press('?', { meta: true, shift: true }))).toBe('help');
    expect(actionOfKey(actions, press('?', { ctrl: true, shift: true }))).toBe('help');
  });

  it.each([true, false])('takes F4 alone for the place of the value (macOS: %s)', (macOS) => {
    const actions = fieldActions(macOS);
    expect(actionOfKey(actions, press('F4', {}))).toBe('place');
    expect(actionOfKey(actions, press('F4', { ctrl: true }))).toBeUndefined();
  });

  it('leaves ? typed alone, and F1 with Ctrl, to the field', () => {
    const actions = fieldActions(false);
    expect(actionOfKey(actions, press('?', { shift: true }))).toBeUndefined();
    expect(actionOfKey(actions, press('F1', { ctrl: true }))).toBeUndefined();
  });
});
