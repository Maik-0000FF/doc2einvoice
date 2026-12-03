// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import type { KeyPress } from '#lib/components/base/actions.ts';
import { VIEW_ACTIONS } from '#lib/components/base/pdf-view.ts';

import {
  APP_ACTIONS,
  type AppAction,
  type AppActionStates,
  appActionOfKey,
  FILE_MENU,
  RIBBON,
} from './actions.ts';

const press = (key: string, modifiers: Partial<KeyPress> = {}): KeyPress => ({
  key,
  ctrlKey: false,
  metaKey: false,
  altKey: false,
  shiftKey: false,
  ...modifiers,
});

const CTRL = { ctrlKey: true };
const READY = { available: true, running: false };
const ALL_READY: AppActionStates = {
  start: READY,
  open: READY,
  check: READY,
  togglePdf: READY,
  pdfRight: READY,
  markFill: READY,
  markFrame: READY,
  settings: READY,
  about: READY,
  quit: READY,
};
const READING: AppActionStates = { ...ALL_READY, open: { available: true, running: true } };

describe('appActionOfKey', () => {
  it.each<[string, KeyPress, AppActionStates, boolean, AppAction | undefined]>([
    ['Ctrl+O opens', press('O', CTRL), ALL_READY, false, 'open'],
    ['Ctrl+o with Caps Lock off opens', press('o', CTRL), ALL_READY, false, 'open'],
    ['Command+O opens', press('o', { metaKey: true }), ALL_READY, false, 'open'],
    ['Ctrl+, opens the settings', press(',', CTRL), ALL_READY, false, 'settings'],
    ['Command+, opens the settings', press(',', { metaKey: true }), ALL_READY, false, 'settings'],
    ['Ctrl+, with a dialog open', press(',', CTRL), ALL_READY, true, undefined],
    ['Ctrl+O with a dialog open', press('o', CTRL), ALL_READY, true, undefined],
    ['Ctrl+O while reading', press('o', CTRL), READING, false, undefined],
    ['Ctrl+Shift+O', press('O', { ctrlKey: true, shiftKey: true }), ALL_READY, false, undefined],
    ['Ctrl+Alt+O', press('o', { ctrlKey: true, altKey: true }), ALL_READY, false, undefined],
    ['O alone', press('o'), ALL_READY, false, undefined],
    ['Ctrl+Q quits', press('q', CTRL), ALL_READY, false, 'quit'],
    ['Ctrl+Q with a dialog open', press('q', CTRL), ALL_READY, true, undefined],
  ])('%s', (_name, pressed, states, dialogOpen, action) => {
    expect(appActionOfKey(pressed, states, dialogOpen)).toBe(action);
  });
});

describe('the tables of the window', () => {
  const placed = [
    ...RIBBON.flatMap((tab) => tab.groups.flatMap((group) => group.actions)),
    ...FILE_MENU.filter((entry) => entry !== 'separator' && entry !== 'recent'),
  ];

  it('give every action placed a button', () => {
    expect(placed.every((action) => APP_ACTIONS[action].button !== undefined)).toBe(true);
  });

  it('place every action somewhere', () => {
    expect(new Set(placed)).toEqual(new Set(Object.keys(APP_ACTIONS)));
  });

  it('give every key to one action only, in the window and in the view of the PDF', () => {
    const bindings = [...Object.values(APP_ACTIONS), ...Object.values(VIEW_ACTIONS)].flatMap(
      (action) => action.keys,
    );
    const names = bindings.map((binding) => `${String(binding.command)}${binding.key}`);
    expect(new Set(names).size).toBe(names.length);
  });
});
