// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What the window can do, once: the file menu, the ribbon, the keys and the
// hints are all taken from here. A new action is one entry in `APP_ACTIONS`
// and one place in `RIBBON`, `FILE_MENU` or `START_TILES`, or several.

import FileCheck from '@lucide/svelte/icons/file-check';
import FileText from '@lucide/svelte/icons/file-text';
import House from '@lucide/svelte/icons/house';
import Info from '@lucide/svelte/icons/info';
import LogOut from '@lucide/svelte/icons/log-out';
import PanelLeft from '@lucide/svelte/icons/panel-left';
import SettingsIcon from '@lucide/svelte/icons/settings';

import {
  type ActionDefinition,
  actionOfKey,
  type KeyBinding,
  type KeyPress,
  MAC_OS,
} from '#lib/components/base/actions.ts';
import type { MessageKey } from '#lib/i18n/translate.ts';
import type { RecentKind } from '#lib/ipc/bindings/RecentKind.ts';

/** What the window can do. */
export type AppAction = 'start' | 'open' | 'check' | 'togglePdf' | 'settings' | 'about' | 'quit';

/** Where an action stands right now; the window sets it from its parts. */
export interface AppActionState {
  /** It can be done at all: the PDF can only be shown once a draft is there. */
  readonly available: boolean;
  /** It is being done: it cannot be started again meanwhile. */
  readonly running: boolean;
  /** For a switch: whether it is on. */
  readonly pressed?: boolean | undefined;
}

/** The state of every action. */
export type AppActionStates = Readonly<Record<AppAction, AppActionState>>;

/**
 * A letter with Ctrl, or Command on macOS. Both cases are bound, so that the
 * key works with Caps Lock on as well; the capital is named in the hint.
 */
function commandLetter(letter: string): readonly KeyBinding[] {
  return [
    { key: letter.toLocaleUpperCase(), command: true },
    { key: letter.toLocaleLowerCase(), command: true },
  ];
}

/**
 * Quitting has no key of its own on macOS: the menu of the application the
 * framework puts there already quits with Command and Q, and catches the key
 * before the page sees it.
 */
const QUIT_KEYS: readonly KeyBinding[] = MAC_OS ? [] : commandLetter('q');

export const APP_ACTIONS: Readonly<Record<AppAction, ActionDefinition>> = {
  start: {
    button: { icon: House, label: 'app.startPage', hint: 'app.startPageHint' },
    keys: [],
  },
  open: {
    button: { icon: FileText, label: 'app.open', hint: 'app.openHint' },
    keys: commandLetter('o'),
  },
  check: {
    button: { icon: FileCheck, label: 'app.check', hint: 'app.checkHint' },
    keys: [],
  },
  togglePdf: {
    button: { icon: PanelLeft, label: 'app.pdf', hint: 'app.pdfHint' },
    keys: [],
  },
  settings: {
    button: { icon: SettingsIcon, label: 'app.settings', hint: 'app.settingsHint' },
    // Ctrl and the comma, Command and the comma on macOS: the key of the
    // settings in most programs. The comma has no capital to bind as well.
    keys: [{ key: ',', command: true }],
  },
  about: {
    button: { icon: Info, label: 'about.open', hint: 'app.aboutHint' },
    keys: [],
  },
  quit: {
    button: { icon: LogOut, label: 'app.quit', hint: 'app.quitHint' },
    keys: QUIT_KEYS,
  },
};

/** A tab of the ribbon: its name, and its groups with their names and actions. */
export interface RibbonTabDefinition {
  readonly label: MessageKey;
  readonly groups: readonly {
    readonly label: MessageKey;
    readonly actions: readonly AppAction[];
  }[];
}

/** The ribbon, tab by tab, group by group, from left to right. */
export const RIBBON: readonly RibbonTabDefinition[] = [
  {
    label: 'app.tabInvoice',
    groups: [{ label: 'app.groupFile', actions: ['start', 'open', 'check'] }],
  },
  {
    label: 'app.tabView',
    groups: [{ label: 'app.groupPdf', actions: ['togglePdf'] }],
  },
];

/**
 * The file menu, from top to bottom; a line parts groups of entries. `recent`
 * stands for the files opened last, as a group of its own with a line after
 * it, and for nothing while there are none.
 */
export const FILE_MENU: readonly (AppAction | 'separator' | 'recent')[] = [
  'start',
  'separator',
  'open',
  'check',
  'separator',
  'recent',
  'settings',
  'about',
  'separator',
  'quit',
];

/** The tiles of the start screen, from left to right. */
export const START_TILES: readonly AppAction[] = ['open', 'check'];

/** The rail of the start page, from top to bottom; a line parts groups of rows. */
export const START_RAIL: readonly (AppAction | 'separator')[] = [
  'start',
  'open',
  'check',
  'separator',
  'settings',
  'about',
];

/** How each kind of file opened last is named, in a word. */
export const RECENT_KIND_LABEL: Readonly<Record<RecentKind, MessageKey>> = {
  pdf: 'app.kindPdf',
  xml: 'app.kindXml',
};

/** How many of the files opened last the file menu names; the start screen names all. */
export const RECENT_MENU_COUNT = 5;

/**
 * The action a file opened last is opened again with: its icon and its state
 * are those of the action.
 */
export const RECENT_ACTION: Readonly<Record<RecentKind, AppAction>> = {
  pdf: 'open',
  xml: 'check',
};

/** Whether an action can be started now. */
export function canStart(state: AppActionState): boolean {
  return state.available && !state.running;
}

/**
 * Which action of the window a key starts, or none.
 *
 * | Key           | Dialog open | State of the action      | Starts |
 * | ------------- | ----------- | ------------------------ | ------ |
 * | Ctrl+O        | no          | available, not running   | open   |
 * | Ctrl+O        | yes         | any                      | none   |
 * | Ctrl+O        | no          | running                  | none   |
 * | Ctrl+o (Caps) | no          | available, not running   | open   |
 * | Ctrl+Shift+O  | no          | any                      | none   |
 * | Ctrl+Alt+O    | no          | any                      | none   |
 * | Ctrl+Q        | no          | available (not macOS)    | quit   |
 * | Ctrl+Q        | yes         | any                      | none   |
 * | ⌘Q (macOS)    | any         | any                      | none: the menu of the framework |
 * | O alone       | no          | any                      | none   |
 */
export function appActionOfKey(
  pressed: KeyPress,
  states: AppActionStates,
  dialogOpen: boolean,
): AppAction | undefined {
  if (dialogOpen) {
    return undefined;
  }
  const action = actionOfKey(APP_ACTIONS, pressed);
  return action !== undefined && canStart(states[action]) ? action : undefined;
}
