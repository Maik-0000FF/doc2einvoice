// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What the window can do, once: the file menu, the ribbon, the keys and the
// hints are all taken from here. A new action is one entry in `APP_ACTIONS`
// and one place in `RIBBON`, `FILE_MENU`, `START_TILES` or
// `KEY_ONLY_ACTIONS`, or several.

import Calculator from '@lucide/svelte/icons/calculator';
import FileCheck from '@lucide/svelte/icons/file-check';
import FileOutput from '@lucide/svelte/icons/file-output';
import FilePenLine from '@lucide/svelte/icons/file-pen-line';
import FileText from '@lucide/svelte/icons/file-text';
import Highlighter from '@lucide/svelte/icons/highlighter';
import History from '@lucide/svelte/icons/history';
import House from '@lucide/svelte/icons/house';
import Globe from '@lucide/svelte/icons/globe';
import Info from '@lucide/svelte/icons/info';
import X from '@lucide/svelte/icons/x';
import Landmark from '@lucide/svelte/icons/landmark';
import LogOut from '@lucide/svelte/icons/log-out';
import Scale from '@lucide/svelte/icons/scale';
import Scaling from '@lucide/svelte/icons/scaling';
import Save from '@lucide/svelte/icons/save';
import SaveAll from '@lucide/svelte/icons/save-all';
import Moon from '@lucide/svelte/icons/moon';
import Plus from '@lucide/svelte/icons/plus';
import Redo from '@lucide/svelte/icons/redo-2';
import SettingsIcon from '@lucide/svelte/icons/settings';
import SquareDashed from '@lucide/svelte/icons/square-dashed';
import Sun from '@lucide/svelte/icons/sun';
import Tag from '@lucide/svelte/icons/tag';
import Type from '@lucide/svelte/icons/type';
import Undo from '@lucide/svelte/icons/undo-2';

import {
  type ActionButton,
  type ActionDefinition,
  actionOfKey,
  type KeyBinding,
  type KeyPress,
  MAC_OS,
} from '#lib/components/base/actions.ts';
import type { UndoWay } from '#lib/components/base/fields.ts';
import type { IconDrawing } from '#lib/components/base/icon.ts';
import type { MenuFound, MenuSource } from '#lib/components/base/menu.ts';
import type { Addition } from '#lib/draft/additions.ts';
import type { MessageKey } from '#lib/i18n/translate.ts';
import type { RecentKind } from '#lib/ipc/bindings/RecentKind.ts';
import type { Settings } from '#lib/ipc/bindings/Settings.ts';
import type { Theme } from '#lib/styles/theme.ts';
import type { TaxLawChoiceView } from '#lib/ipc/bindings/TaxLawChoiceView.ts';
import { KEY } from '#lib/components/base/keys.ts';

/**
 * What the window can do. `markFill`, `markFrame`, `origins`,
 * `differences` and `fixedWidth` are switches of settings of the
 * view: each changes the same setting the settings dialog shows, and it is
 * kept at once, as the size of the interface (`zoomOut`, `zoomReset`,
 * `zoomIn`) and the other appearance are. `standardEn16931` and
 * `standardXRechnung` choose the invoice standard of the open draft.
 */
export type AppAction =
  | 'start'
  | 'open'
  | 'check'
  | 'save'
  | 'saveAs'
  | 'saveAll'
  | 'export'
  | 'close'
  | 'nextTab'
  | 'previousTab'
  | 'undo'
  | 'redo'
  | 'togglePdf'
  | 'historyBar'
  | 'markFill'
  | 'markFrame'
  | 'origins'
  | 'differences'
  | 'zoomOut'
  | 'zoomReset'
  | 'zoomIn'
  | 'fixedWidth'
  | 'otherAppearance'
  | 'standardEn16931'
  | 'standardXRechnung'
  | 'settings'
  | 'about'
  | 'quit';

/** The actions that are switches of settings of the view. */
export type ViewSwitch = Extract<
  AppAction,
  'historyBar' | 'markFill' | 'markFrame' | 'origins' | 'differences' | 'fixedWidth'
>;

/**
 * Whether a switch of the view is on, as the settings shown say.
 *
 * | Switch        | On while                              |
 * | ------------- | ------------------------------------- |
 * | `historyBar`  | the bar of the history is shown       |
 * | `markFill`    | the highlighter is shown              |
 * | `markFrame`   | the frame is shown                    |
 * | `origins`     | the origins of all values are shown   |
 * | `differences` | the differences are shown             |
 * | `fixedWidth`  | fields are set in one width           |
 */
export function viewSwitchOn(action: ViewSwitch, shown: Settings): boolean {
  switch (action) {
    case 'historyBar':
      return shown.historyBarShown;
    case 'markFill':
      return shown.markFillShown;
    case 'markFrame':
      return shown.markFrameShown;
    case 'origins':
      return shown.originsShown;
    case 'differences':
      return shown.differencesShown;
    case 'fixedWidth':
      return shown.fixedWidth;
  }
}

/**
 * What pressing a switch of the view changes in the settings shown: its one
 * setting, to the other of its two values. Nothing else is touched.
 *
 * | Switch        | Settings shown        | Change                    |
 * | ------------- | --------------------- | ------------------------- |
 * | `historyBar`  | the bar shown         | `historyBarShown: false`  |
 * | `historyBar`  | not shown             | `historyBarShown: true`   |
 * | `markFill`    | the highlighter shown | `markFillShown: false`    |
 * | `markFill`    | not shown             | `markFillShown: true`     |
 * | `markFrame`   | the frame shown       | `markFrameShown: false`   |
 * | `markFrame`   | not shown             | `markFrameShown: true`    |
 * | `origins`     | all origins shown     | `originsShown: false`     |
 * | `origins`     | not all shown         | `originsShown: true`      |
 * | `differences` | the differences shown | `differencesShown: false` |
 * | `differences` | not shown             | `differencesShown: true`  |
 * | `fixedWidth`  | fields in one width   | `fixedWidth: false`       |
 * | `fixedWidth`  | fields as the rest    | `fixedWidth: true`        |
 */
export function viewSwitchChange(action: ViewSwitch, shown: Settings): Partial<Settings> {
  const on = viewSwitchOn(action, shown);
  switch (action) {
    case 'historyBar':
      return { historyBarShown: !on };
    case 'markFill':
      return { markFillShown: !on };
    case 'markFrame':
      return { markFrameShown: !on };
    case 'origins':
      return { originsShown: !on };
    case 'differences':
      return { differencesShown: !on };
    case 'fixedWidth':
      return { fixedWidth: !on };
  }
}

/**
 * The button that leads to the other appearance: it names the one it leads
 * to, as neither of the two is on or off.
 *
 * | The window is | Icon | Name  | Leads to |
 * | ------------- | ---- | ----- | -------- |
 * | light         | moon | Dark  | dark     |
 * | dark          | sun  | Light | light    |
 */
export const OTHER_APPEARANCE: Readonly<
  Record<Theme, { readonly leadsTo: Theme; readonly button: ActionButton }>
> = {
  light: {
    leadsTo: 'dark',
    button: { icon: Moon, label: 'app.dark', hint: 'app.darkHint' },
  },
  dark: {
    leadsTo: 'light',
    button: { icon: Sun, label: 'app.light', hint: 'app.lightHint' },
  },
};

/** Where an action stands right now; the window sets it from its parts. */
export interface AppActionState {
  /** It can be done at all: the PDF can only be shown once a draft is there. */
  readonly available: boolean;
  /** It is being done: it cannot be started again meanwhile. */
  readonly running: boolean;
  /** Its button, where that depends on how things stand, in place of the one of the table. */
  readonly button?: ActionButton | undefined;
  /** For a switch: whether it is on. */
  readonly pressed?: boolean | undefined;
  /**
   * Why what it does cannot be seen right now, said in place of its hint, as
   * for a switch whose setting is on while the window has no room for what it
   * shows.
   */
  readonly note?: MessageKey | undefined;
  /** Why it cannot be done, said by its hint while it is not available. */
  readonly reason?: MessageKey | undefined;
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

/** A letter with Ctrl and Shift, or Command and Shift on macOS, in both cases as well. */
function shiftedCommandLetter(letter: string): readonly KeyBinding[] {
  return commandLetter(letter).map((binding) => ({ ...binding, withShift: true }));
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
    // The second way of opening a file, on the key of the first with Shift.
    keys: shiftedCommandLetter('o'),
  },
  // Ctrl and S, Ctrl and Shift and S: Save and Save as, as in every program
  // that keeps documents.
  save: {
    button: { icon: Save, label: 'app.save', hint: 'app.saveHint' },
    keys: commandLetter('s'),
  },
  saveAs: {
    button: { icon: FilePenLine, label: 'app.saveAs', hint: 'app.saveAsHint' },
    keys: shiftedCommandLetter('s'),
  },
  // Without keys, as in the programs this one follows; editors that have
  // keys for it take a sequence of two.
  saveAll: {
    button: { icon: SaveAll, label: 'app.saveAll', hint: 'app.saveAllHint' },
    keys: [],
  },
  // Ctrl and E, as image editors export.
  export: {
    button: { icon: FileOutput, label: 'app.export', hint: 'app.exportHint' },
    keys: commandLetter('e'),
  },
  // Ctrl and W, as a document is closed in editors and browsers.
  close: {
    button: { icon: X, label: 'app.close', hint: 'app.closeHint' },
    keys: commandLetter('w'),
  },
  // Ctrl and Tab, Ctrl and Shift and Tab: the next tab and the one before,
  // round from the last to the first, as in editors and browsers; on macOS
  // with Control as well. They have no button: the tabs themselves are.
  nextTab: {
    keys: [{ key: KEY.Tab, command: true }],
  },
  previousTab: {
    keys: [{ key: KEY.Tab, command: true, withShift: true }],
  },
  togglePdf: {
    button: { icon: FileText, label: 'app.pdf', hint: 'app.pdfHint' },
    // Ctrl and B, as the panel at the side is shown and hidden in editors.
    keys: commandLetter('b'),
  },
  historyBar: {
    button: { icon: History, label: 'app.historyBar', hint: 'app.historyBarHint' },
    keys: [],
  },
  markFill: {
    button: { icon: Highlighter, label: 'app.markFill', hint: 'app.markFillHint' },
    keys: [],
  },
  markFrame: {
    button: { icon: SquareDashed, label: 'app.markFrame', hint: 'app.markFrameHint' },
    keys: [],
  },
  // The keys of every program that undoes; doing again has two habits.
  undo: {
    button: { icon: Undo, label: 'app.undo', hint: 'app.undoHint' },
    keys: commandLetter('z'),
  },
  redo: {
    button: { icon: Redo, label: 'app.redo', hint: 'app.redoHint' },
    keys: MAC_OS
      ? shiftedCommandLetter('z')
      : [...commandLetter('y'), ...shiftedCommandLetter('z')],
  },
  origins: {
    button: { icon: Tag, label: 'app.origins', hint: 'app.originsSwitchHint' },
    keys: [],
  },
  // The icon the differences have in the status bar.
  differences: {
    button: { icon: Calculator, label: 'app.differences', hint: 'app.differencesSwitchHint' },
    keys: [],
  },
  // The size of the interface by the keys of every browser; the ribbon has a
  // list of sizes instead (RIBBON_MENUS). Plus is bound with and without Shift, as
  // keyboards differ. Where the PDF has the focus, they zoom its pages.
  zoomOut: {
    keys: [{ key: '-', command: true }],
  },
  zoomReset: {
    keys: [{ key: '0', command: true }],
  },
  zoomIn: {
    keys: [
      { key: '+', command: true, shift: true },
      { key: '=', command: true, shift: true },
    ],
  },
  fixedWidth: {
    button: { icon: Type, label: 'app.fixedWidth', hint: 'app.fixedWidthHint' },
    keys: [],
  },
  // Its button says which appearance it leads to (OTHER_APPEARANCE).
  otherAppearance: {
    button: OTHER_APPEARANCE.light.button,
    keys: [],
  },
  // The invoice standard of the draft: the European ground every electronic
  // invoice stands on, or the German form public bodies ask for.
  standardEn16931: {
    button: { icon: Globe, label: 'app.standardEn16931', hint: 'app.standardEn16931Hint' },
    keys: [],
  },
  standardXRechnung: {
    button: { icon: Landmark, label: 'app.standardXRechnung', hint: 'app.standardXRechnungHint' },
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

/**
 * What the ribbon opens a list for. A menu is no action of the window: what
 * it lists, and what choosing does, the part that knows it says. `add` adds
 * a field or a group to the draft; `taxLaw` chooses the tax law it is
 * checked against; `zoom` the size of the whole interface.
 */
export type RibbonMenu = 'add' | 'taxLaw' | 'zoom';

/** The name of the tax law, as the ribbon, its group and the status bar say it. */
export const TAX_LAW_NAME: MessageKey = 'app.taxLaw';

/**
 * The icon of the standard of an invoice: on its group of the ribbon, and
 * wherever a change of it is shown.
 */
export const STANDARD_ICON: IconDrawing = Landmark;

/** What was chosen in a menu of the ribbon, with the menu it was chosen in. */
export type RibbonChoice =
  | { readonly menu: 'add'; readonly places: Addition }
  | { readonly menu: 'taxLaw'; readonly choice: TaxLawChoiceView }
  | { readonly menu: 'zoom'; readonly zoom: number };

/**
 * What a menu of the ribbon lists, and the name its button shows in place of
 * its own where it names what is chosen. A menu that lists nothing cannot be
 * opened.
 */
export interface RibbonMenuContent {
  readonly label?: string | undefined;
  /** Whether what it names is in effect: its button then looks on. */
  readonly on?: boolean | undefined;
  /** Every text its button may show, so that it keeps the width of the widest. */
  readonly labels?: readonly string[] | undefined;
  readonly entries: MenuSource<RibbonChoice>;
  /** Why it lists nothing, where it does; without it, as its button says (`empty`). */
  readonly reason?: MessageKey | undefined;
  /** What a query finds among all it can list, where it can be searched. */
  readonly find?: ((query: string) => MenuFound<RibbonChoice>) | undefined;
}

/** What each menu of the ribbon lists. */
export type RibbonMenus = Readonly<Record<RibbonMenu, RibbonMenuContent>>;

/** The menus of the ribbon that concern a draft, while none is shown: they list nothing. */
export const NO_RIBBON_MENUS: Omit<RibbonMenus, 'zoom'> = {
  add: { entries: [], reason: 'app.unavailable.noDraft' },
  taxLaw: { entries: [], reason: 'app.unavailable.noDraft' },
};

/**
 * How the button of each menu of the ribbon is drawn and named, and the keys
 * that open it. The button is that of an action, so that its hint names the
 * keys as the hint of an action does; `empty` is the hint while the menu has
 * nothing to list.
 */
export const RIBBON_MENUS: Readonly<
  Record<
    RibbonMenu,
    ActionDefinition & { readonly button: ActionButton; readonly empty: MessageKey }
  >
> = {
  add: {
    button: { icon: Plus, label: 'app.add', hint: 'app.addHint' },
    empty: 'app.addEmptyHint',
    // The key that inserts a row in a table.
    keys: [{ key: KEY.Insert }],
  },
  taxLaw: {
    button: { icon: Scale, label: TAX_LAW_NAME, hint: 'app.taxLawHint' },
    empty: 'app.unavailable.noDraft',
    keys: [],
  },
  // Its list is never empty; the keys take its steps (APP_ACTIONS).
  zoom: {
    button: { icon: Scaling, label: 'app.zoom', hint: 'app.zoomHint' },
    empty: 'app.zoomHint',
    keys: [],
  },
};

/** What the form of a draft does by a key of the window. */
export type FormAction = 'filter' | 'search';

/** The actions of the form of a draft that have a key: its search and the list of its filters. */
export const FORM_ACTIONS: Readonly<Record<FormAction, ActionDefinition>> = {
  // Ctrl and Shift and L, as a table sets and takes its filter in a spreadsheet.
  filter: { keys: shiftedCommandLetter('l') },
  // Ctrl and F, as in every program that searches what it shows.
  search: { keys: commandLetter('f') },
};

/**
 * The tab of the ribbon a menu stands on, counted from zero: the tab that is
 * chosen before the menu is opened by its key.
 */
export function tabOfMenu(menu: RibbonMenu): number {
  return RIBBON.findIndex((tab) => tab.groups.some((group) => group.items.includes(menu)));
}

/**
 * Which menu of the ribbon a key opens, or none.
 *
 * | Key      | Dialog open | The menu           | Opens |
 * | -------- | ----------- | ------------------ | ----- |
 * | Insert   | no          | has entries        | add   |
 * | Insert   | no          | has nothing        | none  |
 * | Insert   | yes         | any                | none  |
 * | Ctrl+Insert, Shift+Insert | no | any         | none: copying and pasting |
 * | any other | any        | any                | none  |
 */
export function ribbonMenuOfKey(
  pressed: KeyPress,
  filled: (menu: RibbonMenu) => boolean,
  dialogOpen: boolean,
): RibbonMenu | undefined {
  if (dialogOpen) {
    return undefined;
  }
  const menu = actionOfKey(RIBBON_MENUS, pressed);
  return menu !== undefined && filled(menu) ? menu : undefined;
}

/** Whether an item of the ribbon is a menu and not an action. */
export function isRibbonMenu(item: AppAction | RibbonMenu): item is RibbonMenu {
  return item in RIBBON_MENUS;
}

/**
 * A tab of the ribbon: its name, and its groups with their names and their
 * items, actions and menus in the order they stand in. In a narrow window a
 * group becomes a button with its icon; among groups that show as many
 * buttons, the one that `stays` higher gives way later (ribbon-fit.ts).
 */
export interface RibbonTabDefinition {
  readonly label: MessageKey;
  readonly groups: readonly {
    readonly label: MessageKey;
    readonly icon: IconDrawing;
    readonly items: readonly (AppAction | RibbonMenu)[];
    readonly stays?: number;
  }[];
}

/** The ribbon, tab by tab, group by group, from left to right. */
export const RIBBON: readonly RibbonTabDefinition[] = [
  {
    label: 'app.tabInvoice',
    groups: [
      // A file is opened, then saved; checking an XML is a work of its own.
      {
        label: 'app.groupFile',
        icon: FileText,
        items: ['start', 'open', 'save', 'saveAs', 'saveAll', 'check'],
        stays: 1,
      },
      // Undoing far to the left, where common office programs have it: it is
      // wanted at any time, whatever is worked on; so it also stays longest.
      { label: 'app.groupChanges', icon: Undo, items: ['undo', 'redo'], stays: 2 },
      // The standard beside the file: it is chosen first, as it decides which
      // fields the draft demands, before anything is added to it.
      {
        label: 'app.groupStandard',
        icon: STANDARD_ICON,
        items: ['standardEn16931', 'standardXRechnung'],
      },
      // The tax law after the standard: both decide which details are
      // mandatory, so both stand before what adds them.
      { label: TAX_LAW_NAME, icon: Scale, items: ['taxLaw'] },
      { label: 'app.groupDraft', icon: Plus, items: ['add'] },
      // At the end, as it is the last thing done with a draft: once its
      // standard, its tax law and its fields are settled.
      { label: 'app.groupOutput', icon: FileOutput, items: ['export'] },
    ],
  },
  {
    label: 'app.tabView',
    groups: [
      // The panes of a draft beside the form: the PDF, then the history below.
      { label: 'app.groupPdf', icon: FileText, items: ['togglePdf'], stays: 1 },
      { label: 'app.groupHistory', icon: History, items: ['historyBar'] },
      { label: 'app.groupMarks', icon: Highlighter, items: ['markFill', 'markFrame'] },
      // They are switched while working, so the group stays longest.
      {
        label: 'app.groupForm',
        icon: Tag,
        items: ['origins', 'differences'],
        stays: 2,
      },
      // After what concerns the draft, how the whole program is shown: its
      // size, then its letters, and at the end, as it is changed most
      // seldom, light or dark.
      { label: 'app.groupDisplay', icon: Scaling, items: ['zoom', 'fixedWidth'] },
      { label: 'app.groupAppearance', icon: Sun, items: ['otherAppearance'] },
    ],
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
  'save',
  'saveAs',
  'saveAll',
  'export',
  'check',
  'close',
  'separator',
  'recent',
  'settings',
  'about',
  'separator',
  'quit',
];

/**
 * The actions that have their keys alone: going from tab to tab, where the
 * tabs themselves are what is clicked, and the steps of the size of the
 * interface, which the ribbon has a list for.
 */
export const KEY_ONLY_ACTIONS: readonly AppAction[] = [
  'nextTab',
  'previousTab',
  'zoomOut',
  'zoomReset',
  'zoomIn',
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
  draft: 'app.kindDraft',
};

/**
 * What follows the name of a document with changes that are not saved, in
 * its tab and in the title of the window, as editors mark one.
 */
export const UNSAVED_MARK = '•';

/** How many of the files opened last the file menu names; the start screen names all. */
export const RECENT_MENU_COUNT = 5;

/**
 * The action a file opened last is opened again with: its icon and its state
 * are those of the action.
 */
export const RECENT_ACTION: Readonly<Record<RecentKind, AppAction>> = {
  pdf: 'open',
  xml: 'check',
  draft: 'open',
};

/** Whether an action can be started now. */
export function canStart(state: AppActionState): boolean {
  return state.available && !state.running;
}

/**
 * Whether a key undoes or does again, and which, whatever can be done right
 * now; none for any other key. Where no text field has it for itself, the
 * window takes it, so that the web view never brings back text of its own
 * into a field.
 */
export function undoWayOfKey(pressed: KeyPress): UndoWay | undefined {
  const action = actionOfKey(APP_ACTIONS, pressed);
  return action === 'undo' || action === 'redo' ? action : undefined;
}

/**
 * The actions whose keys work while a dialog is open as well: the size of the
 * interface, which the dialog is shown in too.
 */
const DIALOG_ACTIONS: readonly AppAction[] = ['zoomOut', 'zoomReset', 'zoomIn'];

/**
 * Which action of the window a key starts, or none.
 *
 * | Key           | Dialog open | State of the action      | Starts |
 * | ------------- | ----------- | ------------------------ | ------ |
 * | Ctrl+O        | no          | available, not running   | open   |
 * | Ctrl+O        | yes         | any                      | none   |
 * | Ctrl+O        | no          | running                  | none   |
 * | Ctrl+0        | yes or no   | available                | zoomReset |
 * | Ctrl+o (Caps) | no          | available, not running   | open   |
 * | Ctrl+Shift+O  | no          | available, not running   | check  |
 * | Ctrl+Shift+o (Caps) | no    | available, not running   | check  |
 * | Ctrl+B        | no          | a draft is shown         | togglePdf |
 * | Ctrl+B        | no          | no draft                 | none   |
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
  const action = actionOfKey(APP_ACTIONS, pressed);
  return action !== undefined &&
    canStart(states[action]) &&
    (!dialogOpen || DIALOG_ACTIONS.includes(action))
    ? action
    : undefined;
}
