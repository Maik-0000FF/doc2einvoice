// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import type { KeyPress } from '#lib/components/base/actions.ts';
import { VIEW_ACTIONS } from '#lib/components/base/pdf-view.ts';

import {
  isRibbonMenu,
  APP_ACTIONS,
  type AppAction,
  type AppActionStates,
  appActionOfKey,
  FILE_MENU,
  RIBBON,
  type ViewSwitch,
  viewSwitchChange,
  viewSwitchOn,
} from './actions.ts';
import { DEFAULT_SETTINGS } from './settings.svelte.ts';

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
  discard: READY,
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
    ...RIBBON.flatMap((tab) =>
      tab.groups.flatMap((group) =>
        group.items.flatMap((item) => (isRibbonMenu(item) ? [] : [item])),
      ),
    ),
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

// The tables of viewSwitchOn and viewSwitchChange (actions.ts), row by row.
describe('the switches of the view', () => {
  const left = { ...DEFAULT_SETTINGS, pdfSide: 'left' } as const;
  const right = { ...DEFAULT_SETTINGS, pdfSide: 'right' } as const;
  const marked = { ...DEFAULT_SETTINGS, markFillShown: true, markFrameShown: false };
  const framed = { ...DEFAULT_SETTINGS, markFillShown: false, markFrameShown: true };

  it.each([
    ['pdfRight', left, false, { pdfSide: 'right' }],
    ['pdfRight', right, true, { pdfSide: 'left' }],
    ['markFill', marked, true, { markFillShown: false }],
    ['markFill', framed, false, { markFillShown: true }],
    ['markFrame', framed, true, { markFrameShown: false }],
    ['markFrame', marked, false, { markFrameShown: true }],
  ] as const)('%s says %j is on: %s, and changes one setting', (action, shown, on, change) => {
    expect(viewSwitchOn(action, shown)).toBe(on);
    expect(viewSwitchChange(action, shown)).toEqual(change);
  });

  it('is off again after it was pressed, with every other setting as it was', () => {
    const switches: readonly ViewSwitch[] = ['pdfRight', 'markFill', 'markFrame'];
    for (const action of switches) {
      for (const shown of [left, right, marked, framed]) {
        const pressed = { ...shown, ...viewSwitchChange(action, shown) };
        expect(viewSwitchOn(action, pressed), action).toBe(!viewSwitchOn(action, shown));
        for (const other of switches.filter((each) => each !== action)) {
          expect(viewSwitchOn(other, pressed), other).toBe(viewSwitchOn(other, shown));
        }
        expect({ ...pressed, ...viewSwitchChange(action, pressed) }, action).toEqual(shown);
      }
    }
  });
});
