// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import type { ActionDefinition, KeyPress } from '#lib/components/base/actions.ts';
import { VIEW_ACTIONS } from '#lib/components/base/pdf-view.ts';

import {
  FORM_ACTIONS,
  isRibbonMenu,
  RIBBON_MENUS,
  type RibbonMenu,
  ribbonMenuOfKey,
  tabOfMenu,
  APP_ACTIONS,
  type AppAction,
  type AppActionStates,
  appActionOfKey,
  FILE_MENU,
  KEY_ONLY_ACTIONS,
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
const CTRL_SHIFT = { ctrlKey: true, shiftKey: true };
const READY = { available: true, running: false };
const ALL_READY: AppActionStates = {
  start: READY,
  open: READY,
  check: READY,
  save: READY,
  saveAs: READY,
  saveAll: READY,
  togglePdf: READY,
  pdfRight: READY,
  markFill: READY,
  markFrame: READY,
  outline: READY,
  origins: READY,
  differences: READY,
  zoomOut: READY,
  zoomReset: READY,
  zoomIn: READY,
  fixedWidth: READY,
  otherAppearance: READY,
  close: READY,
  nextTab: READY,
  previousTab: READY,
  undo: READY,
  redo: READY,
  standardEn16931: READY,
  standardXRechnung: READY,
  settings: READY,
  about: READY,
  quit: READY,
};
const READING: AppActionStates = { ...ALL_READY, open: { available: true, running: true } };
const NO_DRAFT: AppActionStates = {
  ...ALL_READY,
  togglePdf: { available: false, running: false },
  save: { available: false, running: false },
  saveAs: { available: false, running: false },
  saveAll: { available: false, running: false },
};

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
    ['Ctrl+Shift+O checks', press('O', CTRL_SHIFT), ALL_READY, false, 'check'],
    ['Ctrl+Shift+o with Caps Lock on checks', press('o', CTRL_SHIFT), ALL_READY, false, 'check'],
    ['Ctrl+Shift+O with a dialog open', press('O', CTRL_SHIFT), ALL_READY, true, undefined],
    ['Ctrl+B shows or hides the PDF', press('b', CTRL), ALL_READY, false, 'togglePdf'],
    ['Ctrl+B without a draft', press('b', CTRL), NO_DRAFT, false, undefined],
    ['Ctrl+Shift+B', press('B', CTRL_SHIFT), ALL_READY, false, undefined],
    ['Ctrl+Alt+O', press('o', { ctrlKey: true, altKey: true }), ALL_READY, false, undefined],
    ['O alone', press('o'), ALL_READY, false, undefined],
    ['Ctrl+S saves', press('s', CTRL), ALL_READY, false, 'save'],
    ['Command+S saves', press('s', { metaKey: true }), ALL_READY, false, 'save'],
    ['Ctrl+Shift+S saves as', press('S', CTRL_SHIFT), ALL_READY, false, 'saveAs'],
    ['Ctrl+S without a draft', press('s', CTRL), NO_DRAFT, false, undefined],
    ['Ctrl+S with a dialog open', press('s', CTRL), ALL_READY, true, undefined],
    ['Ctrl+Q quits', press('q', CTRL), ALL_READY, false, 'quit'],
    ['Ctrl+Q with a dialog open', press('q', CTRL), ALL_READY, true, undefined],
    ['Ctrl+0 leads the size back', press('0', CTRL), ALL_READY, false, 'zoomReset'],
    ['Ctrl+0 with a dialog open', press('0', CTRL), ALL_READY, true, 'zoomReset'],
    ['Ctrl++ with a dialog open', press('+', CTRL), ALL_READY, true, 'zoomIn'],
  ])('%s', (_name, pressed, states, dialogOpen, action) => {
    expect(appActionOfKey(pressed, states, dialogOpen)).toBe(action);
  });
});

// The table of ribbonMenuOfKey (actions.ts), row by row.
describe('ribbonMenuOfKey', () => {
  const filled = (): boolean => true;
  const nothing = (): boolean => false;

  it.each<[string, KeyPress, () => boolean, boolean, RibbonMenu | undefined]>([
    ['Insert opens the menu that adds', press('Insert'), filled, false, 'add'],
    ['Insert while it has nothing', press('Insert'), nothing, false, undefined],
    ['Insert with a dialog open', press('Insert'), filled, true, undefined],
    ['Ctrl+Insert', press('Insert', CTRL), filled, false, undefined],
    ['Shift+Insert', press('Insert', { shiftKey: true }), filled, false, undefined],
    ['another key', press('Delete'), filled, false, undefined],
  ])('%s', (_name, pressed, has, dialogOpen, menu) => {
    expect(ribbonMenuOfKey(pressed, has, dialogOpen)).toBe(menu);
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

  it('give every action placed a button, and every one without a place its keys', () => {
    expect(placed.every((action) => APP_ACTIONS[action].button !== undefined)).toBe(true);
    expect(KEY_ONLY_ACTIONS.every((action) => APP_ACTIONS[action].keys.length > 0)).toBe(true);
  });

  it('place every action somewhere', () => {
    expect(new Set([...placed, ...KEY_ONLY_ACTIONS])).toEqual(new Set(Object.keys(APP_ACTIONS)));
  });

  it('name the tab of the ribbon each menu stands on', () => {
    expect(RIBBON[tabOfMenu('add')]?.groups.some((group) => group.items.includes('add'))).toBe(
      true,
    );
  });

  it('give every key to one action only, but for the zoom, which the PDF has for itself', () => {
    // A key with Shift demanded is another key than the same without.
    const namesOf = (actions: readonly ActionDefinition[]): string[] =>
      actions
        .flatMap((action) => action.keys)
        .map((binding) => `${String(binding.command)}${String(binding.withShift)}${binding.key}`);
    const ofWindow = namesOf([
      ...Object.values(APP_ACTIONS),
      ...Object.values(RIBBON_MENUS),
      ...Object.values(FORM_ACTIONS),
    ]);
    const ofPdf = namesOf(Object.values(VIEW_ACTIONS));
    expect(new Set(ofWindow).size).toBe(ofWindow.length);
    expect(new Set(ofPdf).size).toBe(ofPdf.length);
    const { zoomOut, zoomReset, zoomIn } = APP_ACTIONS;
    expect(ofWindow.filter((name) => ofPdf.includes(name)).sort()).toEqual(
      namesOf([zoomOut, zoomReset, zoomIn]).sort(),
    );
  });
});

// The tables of viewSwitchOn and viewSwitchChange (actions.ts), row by row.
describe('the switches of the view', () => {
  const left = { ...DEFAULT_SETTINGS, pdfSide: 'left' } as const;
  const right = { ...DEFAULT_SETTINGS, pdfSide: 'right' } as const;
  const marked = { ...DEFAULT_SETTINGS, markFillShown: true, markFrameShown: false };
  const framed = { ...DEFAULT_SETTINGS, markFillShown: false, markFrameShown: true };
  const outlined = { ...DEFAULT_SETTINGS, outlineShown: true };
  const plain = { ...DEFAULT_SETTINGS, outlineShown: false };
  const told = { ...DEFAULT_SETTINGS, originsShown: true, differencesShown: true };
  const fixed = { ...DEFAULT_SETTINGS, fixedWidth: true };
  const quiet = { ...DEFAULT_SETTINGS, originsShown: false, differencesShown: false };

  it.each([
    ['pdfRight', left, false, { pdfSide: 'right' }],
    ['pdfRight', right, true, { pdfSide: 'left' }],
    ['markFill', marked, true, { markFillShown: false }],
    ['markFill', framed, false, { markFillShown: true }],
    ['markFrame', framed, true, { markFrameShown: false }],
    ['markFrame', marked, false, { markFrameShown: true }],
    ['outline', outlined, true, { outlineShown: false }],
    ['outline', plain, false, { outlineShown: true }],
    ['origins', told, true, { originsShown: false }],
    ['origins', quiet, false, { originsShown: true }],
    ['differences', told, true, { differencesShown: false }],
    ['differences', quiet, false, { differencesShown: true }],
    ['fixedWidth', told, false, { fixedWidth: true }],
    ['fixedWidth', fixed, true, { fixedWidth: false }],
  ] as const)('%s says %j is on: %s, and changes one setting', (action, shown, on, change) => {
    expect(viewSwitchOn(action, shown)).toBe(on);
    expect(viewSwitchChange(action, shown)).toEqual(change);
  });

  it('is off again after it was pressed, with every other setting as it was', () => {
    const switches: readonly ViewSwitch[] = [
      'pdfRight',
      'markFill',
      'markFrame',
      'outline',
      'origins',
      'differences',
      'fixedWidth',
    ];
    for (const action of switches) {
      for (const shown of [left, right, marked, framed, outlined, plain, told, quiet, fixed]) {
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
