// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { readdirSync, readFileSync } from 'node:fs';

import ChevronDown from '@lucide/svelte/icons/chevron-down';
import { describe, expect, it } from 'vitest';

import { type ActionDefinition, actionOfKey, hintOf, type KeyPress, type Say } from './actions.ts';

const BUTTON = { icon: ChevronDown, label: 'draft.pdf.next', hint: 'draft.pdf.nextHint' } as const;

// A table with one action for every kind of binding.
const ACTIONS = {
  plain: { button: BUTTON, keys: [{ key: 'PageDown' }] },
  command: { button: BUTTON, keys: [{ key: '-', command: true }] },
  shifted: { keys: [{ key: '+', command: true, shift: true }] },
  silent: { button: BUTTON, keys: [] },
} as const satisfies Record<string, ActionDefinition>;

const press = (key: string, ctrl = false, shift = false, alt = false, meta = false): KeyPress => ({
  key,
  ctrlKey: ctrl,
  metaKey: meta,
  shiftKey: shift,
  altKey: alt,
});

describe('actionOfKey', () => {
  it.each([
    [press('PageDown'), 'plain'],
    [press('-', true), 'command'],
    [press('-', false, false, false, true), 'command'],
    [press('PageDown', true), undefined],
    [press('-'), undefined],
    [press('+', true, true), 'shifted'],
    [press('+', true), 'shifted'],
    [press('-', true, true), undefined],
    [press('-', true, false, true), undefined],
    [press('ArrowDown'), undefined],
  ])('%j does %s', (key, action) => {
    expect(actionOfKey(ACTIONS, key)).toBe(action);
  });
});

describe('hintOf', () => {
  const say: Say = (key, values) => `${key}${values === undefined ? '' : JSON.stringify(values)}`;

  it('names a key that is not written as it is', () => {
    expect(hintOf(ACTIONS.plain, say, false)).toBe(
      'action.hintWithKeys{"hint":"draft.pdf.nextHint","keys":"action.keyPageDown"}',
    );
  });

  it('names Ctrl, or Command on macOS', () => {
    expect(hintOf(ACTIONS.command, say, false)).toContain('action.keyCtrl');
    expect(hintOf(ACTIONS.command, say, true)).toContain('action.keyCommand');
  });

  it('gives the hint alone to an action without keys', () => {
    expect(hintOf(ACTIONS.silent, say, false)).toBe('draft.pdf.nextHint');
  });
});

describe('the key a part of the interface is pressed with', () => {
  // Three times a block wrote its own copy of the fields of a key pressed;
  // they are one shape, declared once, here.
  it('is declared once, in actions.ts', () => {
    const folder = new URL('./', import.meta.url);
    const copies = readdirSync(folder)
      .filter((name) => name.endsWith('.ts') && name !== 'actions.ts')
      .filter((name) => /\bctrlKey: boolean;/u.test(readFileSync(new URL(name, folder), 'utf8')));
    expect(copies).toEqual([]);
  });
});
