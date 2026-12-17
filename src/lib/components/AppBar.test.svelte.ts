// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The bar at the top of the window, from the table of actions to what the
// user sees and what is reported.
//
// | What happens                               | Expected                            |
// | ------------------------------------------ | ----------------------------------- |
// | it is drawn                                | file menu, ribbon on "Invoice" with |
// |                                            | open and check                      |
// | click on "Check XML" in the ribbon         | `check` reported                    |
// | the PDF cannot be shown                    | its button disabled, its entry too  |
// | the PDF is shown                           | its button pressed                  |
// | the tab "View"                             | the PDF and its side, the           |
// |                                            | highlighter and the frame, then the |
// |                                            | outline                             |
// | a switch of the view, as its setting is    | pressed where the setting is on     |
// | click on a switch of the view              | its action reported                 |
// | a switch with a note, as the outline       | usable, pressed as its setting is,  |
// | without room                               | its hint led by the note            |
// | Ctrl+O in the window                       | `open` reported                     |
// | Ctrl+O while a dialog is open              | nothing reported                    |
// | "Quit" chosen in the menu                  | `quit` reported                     |
// | nothing can be added                       | "Add" disabled, with the hint that  |
// |                                            | says so; a click opens nothing      |
// | something can be added, "Add" clicked      | its entries, each with its note     |
// | an entry of "Add" chosen                   | its places reported                 |
// | Insert, another tab shown                  | the tab of "Add" chosen, its list   |
// |                                            | open, the hint naming the key       |
// | Insert while nothing can be added          | nothing opens, the tab stays        |

import { flushSync, mount, tick, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import type { AppAction, AppActionStates, RibbonChoice } from '#lib/app/actions.ts';
import { FIELD_VALUE_ATTRIBUTE, TYPING_ATTRIBUTE } from '#lib/components/base/fields.ts';
import { mapEntries, type MenuEntry } from '#lib/components/base/menu.ts';
import type { Addition } from '#lib/draft/additions.ts';
import type { HistoryLists, HistoryWay } from '#lib/draft/steps.ts';
import { say } from '#lib/i18n/i18n.svelte.ts';
import type { RecentEntry } from '#lib/ipc/bindings/RecentEntry.ts';
import type { TaxLawChoiceView } from '#lib/ipc/bindings/TaxLawChoiceView.ts';

import AppBar from './AppBar.svelte';

const READY = { available: true, running: false };
const STATES: AppActionStates = {
  start: READY,
  open: READY,
  check: READY,
  save: READY,
  saveAs: READY,
  saveAll: READY,
  togglePdf: { available: false, running: false, pressed: false },
  pdfRight: { available: false, running: false, pressed: false },
  markFill: { available: false, running: false, pressed: true },
  markFrame: { available: false, running: false, pressed: true },
  outline: { available: false, running: false, pressed: true },
  origins: { available: false, running: false, pressed: true },
  differences: { available: false, running: false, pressed: true },
  zoomOut: READY,
  zoomReset: READY,
  zoomIn: READY,
  fixedWidth: { available: true, running: false, pressed: false },
  otherAppearance: READY,
  close: { available: false, running: false },
  nextTab: { available: false, running: false },
  previousTab: { available: false, running: false },
  undo: { available: false, running: false },
  redo: { available: false, running: false },
  standardEn16931: { available: false, running: false, pressed: false },
  standardXRechnung: { available: false, running: false, pressed: false },
  settings: READY,
  about: READY,
  quit: READY,
};

const ENTRIES: readonly RecentEntry[] = [
  {
    id: 4,
    kind: 'pdf',
    fileName: 'march.pdf',
    folder: '~/invoices',
    path: '~/invoices/march.pdf',
    openedAt: 1796126400,
    missing: false,
  },
  {
    id: 2,
    kind: 'xml',
    fileName: 'gone.xml',
    folder: '~/old',
    path: '~/old/gone.xml',
    openedAt: 1796040000,
    missing: true,
  },
];

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let reported: (AppAction | number)[];
let added: Addition[];
let taxLawsChosen: TaxLawChoiceView[];
let stepsChosen: [HistoryWay, number][];

function draw(
  states: AppActionStates,
  recent: readonly RecentEntry[] = [],
  additions: readonly MenuEntry<Addition>[] = [],
  taxLaw?: { label: string; on?: boolean; entries: readonly MenuEntry<TaxLawChoiceView>[] },
  history: HistoryLists = { undo: [], redo: [] },
): void {
  component = mount(AppBar, {
    target,
    props: {
      states,
      onaction: (action: AppAction) => {
        reported.push(action);
      },
      recent,
      onrecent: (entry: RecentEntry) => {
        reported.push(entry.id);
      },
      menus: {
        add: {
          entries: mapEntries(additions, (places): RibbonChoice => ({ menu: 'add', places })),
        },
        taxLaw: {
          label: taxLaw?.label,
          on: taxLaw?.on,
          entries: mapEntries(taxLaw?.entries ?? [], (choice): RibbonChoice => ({
            menu: 'taxLaw',
            choice,
          })),
        },
        zoom: { label: '110 %', entries: [] },
      },
      onmenu: (choice: RibbonChoice) => {
        if (choice.menu === 'add') {
          added.push(choice.places);
        } else if (choice.menu === 'taxLaw') {
          taxLawsChosen.push(choice.choice);
        }
      },
      history,
      onhistory: (way: HistoryWay, step: number) => {
        stepsChosen.push([way, step]);
      },
    },
  });
  flushSync();
}

/** The buttons of the items, without those that open the lists of the groups. */
function ribbonButtons(): HTMLButtonElement[] {
  return [...target.querySelectorAll<HTMLButtonElement>('[role="tabpanel"] button')].filter(
    (button) =>
      button.closest('.ribbon-row__opener') === null && button.closest('[data-away]') === null,
  );
}

/** The button of the ribbon named so. */
function ribbonButton(name: string): HTMLButtonElement | undefined {
  return ribbonButtons().find((button) => button.textContent.trim() === name);
}

/** What the card of the hint with a name says, and the keys it shows. */
function cardOf(name: string): { text: string | undefined; keys: string | undefined } | undefined {
  const card = [...target.querySelectorAll('[role="tooltip"] .hint-card')].find(
    (each) => each.querySelector('strong')?.textContent === name,
  );
  return card === undefined
    ? undefined
    : {
        text: card.querySelector('.hint-card__text')?.textContent,
        keys: card.querySelector('kbd')?.textContent,
      };
}

function tab(name: string): HTMLElement | undefined {
  return [...target.querySelectorAll<HTMLElement>('[role="tab"]')].find(
    (element) => element.textContent.trim() === name,
  );
}

function pressCtrl(key: string): void {
  window.dispatchEvent(new KeyboardEvent('keydown', { key, ctrlKey: true, cancelable: true }));
  flushSync();
}

beforeEach(() => {
  reported = [];
  added = [];
  taxLawsChosen = [];
  stepsChosen = [];
  target = document.createElement('div');
  document.body.append(target);
});

afterEach(() => {
  if (component !== undefined) {
    void unmount(component);
    component = undefined;
  }
  target.remove();
  document.querySelector('dialog')?.remove();
});

describe('AppBar', () => {
  it('shows the file menu and the actions of the first tab', () => {
    draw(STATES);
    expect(target.querySelector('button[aria-haspopup="menu"]')?.textContent.trim()).toBe('File');
    expect(ribbonButtons().map((button) => button.textContent.trim())).toEqual([
      'Start page',
      'Open PDF',
      'Save',
      'Save as',
      'Save all',
      'Check XML',
      'Undo',
      'Redo',
      'EN 16931',
      'XRechnung',
      'Tax law',
      'Add',
    ]);
  });

  it('disables the menu of the tax law while no draft is shown', () => {
    draw(STATES);
    expect(ribbonButton('Tax law')?.disabled).toBe(true);
  });

  it('shows the button of the tax law on while a law is checked, and never as a switch', () => {
    const entries: MenuEntry<TaxLawChoiceView>[] = [
      { kind: 'item', id: { kind: 'unchecked' }, label: "Don't check", disabled: false },
    ];
    draw(STATES, [], [], { label: 'Germany', on: true, entries });
    expect(ribbonButton('Germany')?.dataset['on']).toBe('true');
    expect(ribbonButton('Germany')?.hasAttribute('aria-pressed')).toBe(false);
    if (component !== undefined) {
      void unmount(component);
    }
    draw(STATES, [], [], { label: "Don't check", on: false, entries });
    expect(ribbonButton("Don't check")?.dataset['on']).toBeUndefined();
  });

  it('names the tax law chosen on its button, and reports the choice', () => {
    const automatic: TaxLawChoiceView = { kind: 'automatic' };
    draw(STATES, [], [], {
      label: 'Germany',
      entries: [
        {
          kind: 'item',
          id: automatic,
          label: 'Automatic',
          check: 'radio',
          checked: true,
          disabled: false,
        },
        { kind: 'separator' },
        {
          kind: 'item',
          id: { kind: 'country', country: 'AT' },
          label: 'Austria',
          check: 'radio',
          checked: false,
          disabled: true,
        },
        {
          kind: 'item',
          id: { kind: 'unchecked' },
          label: "Don't check",
          check: 'radio',
          checked: false,
          disabled: false,
        },
      ],
    });
    const button = ribbonButton('Germany');
    expect(button?.disabled).toBe(false);
    expect(button?.getAttribute('aria-label')).toBe('Tax law: Germany');
    button?.click();
    flushSync();
    expect(document.querySelector('[role="menu"]')?.getAttribute('aria-label')).toBe(
      'Tax law: Germany',
    );
    const entries = [...document.querySelectorAll<HTMLElement>('[role^="menuitem"]')];
    entries.find((each) => each.textContent.includes('Austria'))?.click();
    entries.find((each) => each.textContent.includes("Don't check"))?.click();
    flushSync();
    expect(taxLawsChosen).toEqual([{ kind: 'unchecked' }]);
  });

  it('disables the menu that adds while there is nothing to add', () => {
    draw(STATES);
    const add = ribbonButton('Add');

    expect(add?.disabled).toBe(true);
    add?.click();
    flushSync();
    expect(target.querySelectorAll('[role="menu"] [role="menuitem"]')).toHaveLength(0);
  });

  it('opens the menu that adds by its key, from another tab as well', async () => {
    const name: Addition = [{ term: 27, identifier: 'BT-27', within: [] }];
    draw(
      STATES,
      [],
      [{ kind: 'item', id: name, label: 'Seller name', note: 'BT-27', disabled: false }],
    );
    tab('View')?.click();
    flushSync();
    expect(tab('View')?.getAttribute('aria-selected')).toBe('true');

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Insert', cancelable: true }));
    await tick();
    flushSync();

    expect(tab('Invoice')?.getAttribute('aria-selected')).toBe('true');
    expect(
      [...document.querySelectorAll('[role="menuitem"]')].some((each) =>
        each.textContent.includes('Seller name'),
      ),
    ).toBe(true);
    expect(cardOf('Add')).toEqual({ text: say('app.addHint'), keys: 'Ins' });
  });

  it('says at a button what it does, and why where it cannot be used', () => {
    draw({
      ...STATES,
      save: { available: true, running: false, reason: 'app.unavailable.noDraft' },
      saveAs: { available: false, running: false, reason: 'app.unavailable.noDraft' },
      redo: { available: false, running: false, reason: 'app.unavailable.nothingToRedo' },
    });
    expect(cardOf('Save')?.text).toBe(say('app.saveHint'));
    expect(cardOf('Save as')?.text).toBe(say('app.unavailable.noDraft'));
    expect(cardOf('Redo')?.text).toBe(say('app.unavailable.nothingToRedo'));
    expect(cardOf('Tax law')?.text).toBe(say('app.unavailable.noDraft'));
  });

  it('opens nothing by that key while nothing can be added', async () => {
    draw(STATES);
    tab('View')?.click();
    flushSync();

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Insert', cancelable: true }));
    await tick();
    flushSync();

    expect(tab('View')?.getAttribute('aria-selected')).toBe('true');
  });

  it('lists what can be added, and reports the places of the entry chosen', () => {
    const name: Addition = [{ term: 27, identifier: 'BT-27', within: [] }];
    draw(
      STATES,
      [],
      [
        { kind: 'heading', label: 'Seller' },
        { kind: 'item', id: name, label: 'Seller name', note: 'BT-27', disabled: false },
      ],
    );
    const add = ribbonButton('Add');
    expect(add?.disabled).toBe(false);
    add?.click();
    flushSync();

    const [entry] = [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].filter(
      (each) => each.textContent.includes('Seller name'),
    );
    expect(entry?.textContent).toContain('BT-27');
    entry?.click();
    flushSync();
    expect(added).toEqual([name]);
  });

  it('reports the action of a button of the ribbon', () => {
    draw(STATES);
    ribbonButton('Check XML')?.click();
    expect(reported).toEqual(['check']);
  });

  it('disables the PDF while it cannot be shown, and shows it pressed once it is', () => {
    draw(STATES);
    tab('View')?.click();
    flushSync();
    expect(ribbonButtons()[0]?.disabled).toBe(true);
    if (component !== undefined) {
      void unmount(component);
    }
    draw({ ...STATES, togglePdf: { available: true, running: false, pressed: true } });
    tab('View')?.click();
    flushSync();
    expect(ribbonButtons()[0]?.disabled).toBe(false);
    expect(ribbonButtons()[0]?.getAttribute('aria-pressed')).toBe('true');
  });

  it('keeps a switch with a note usable, and leads its hint with the note', () => {
    draw({
      ...STATES,
      outline: { available: true, running: false, pressed: true, note: 'app.outlineNoRoom' },
    });
    tab('View')?.click();
    flushSync();
    const outline = ribbonButtons().find((button) => button.textContent.trim() === 'Outline');
    expect(outline?.disabled).toBe(false);
    expect(outline?.getAttribute('aria-pressed')).toBe('true');
    expect(cardOf('Outline')?.text).toBe(say('app.outlineNoRoom'));
  });

  it('shows the switches of the view as their settings are, and reports them', () => {
    const on = { available: true, running: false, pressed: true };
    const off = { available: true, running: false, pressed: false };
    draw({
      ...STATES,
      togglePdf: on,
      pdfRight: off,
      markFill: on,
      markFrame: off,
      outline: on,
      origins: off,
      differences: on,
    });
    tab('View')?.click();
    flushSync();
    const switches = ribbonButtons().filter((button) => button.hasAttribute('aria-pressed'));
    expect(switches.map((button) => button.textContent.trim())).toEqual([
      'PDF',
      'PDF on the right',
      'Highlighter',
      'Frame',
      'Outline',
      'Origins',
      'Differences',
      'Fixed width',
    ]);
    expect(switches.map((button) => button.getAttribute('aria-pressed'))).toEqual([
      'true',
      'false',
      'true',
      'false',
      'true',
      'false',
      'true',
      'false',
    ]);
    for (const button of switches.slice(1)) {
      button.click();
    }
    expect(reported).toEqual([
      'pdfRight',
      'markFill',
      'markFrame',
      'outline',
      'origins',
      'differences',
      'fixedWidth',
    ]);
  });

  it('opens with Ctrl+O, but not while a dialog is open', () => {
    draw(STATES);
    pressCtrl('o');
    expect(reported).toEqual(['open']);
    const dialog = document.createElement('dialog');
    document.body.append(dialog);
    dialog.setAttribute('open', '');
    pressCtrl('o');
    expect(reported).toEqual(['open']);
  });

  // | Ctrl+Z pressed                          | Undone | Left to the web view |
  // | --------------------------------------- | ------ | -------------------- |
  // | with the focus nowhere                  | yes    | no                   |
  // | in a field of a value as it is shown    | yes    | no                   |
  // | in a field with typing not sent         | no     | yes                  |
  // | while a dialog is open                  | no     | yes                  |
  // | with nothing to undo                    | no     | no                   |
  it('undoes by its key, unless a field typed in or a dialog has it', () => {
    const on = { available: true, running: false };
    draw({ ...STATES, undo: on, redo: on });
    const field = document.createElement('input');
    field.type = 'text';
    field.setAttribute(FIELD_VALUE_ATTRIBUTE, '');
    target.append(field);
    const press = (from: EventTarget, key = 'z', shiftKey = false): boolean => {
      const event = new KeyboardEvent('keydown', {
        key,
        ctrlKey: true,
        shiftKey,
        bubbles: true,
        cancelable: true,
      });
      from.dispatchEvent(event);
      flushSync();
      return event.defaultPrevented;
    };

    expect(press(document.body)).toBe(true);
    expect(press(field)).toBe(true);
    expect(reported).toEqual(['undo', 'undo']);
    expect(press(field, 'y')).toBe(true);
    expect(press(field, 'Z', true)).toBe(true);
    expect(reported).toEqual(['undo', 'undo', 'redo', 'redo']);

    field.setAttribute(TYPING_ATTRIBUTE, '');
    expect(press(field)).toBe(false);
    field.removeAttribute(TYPING_ATTRIBUTE);
    const dialog = document.createElement('dialog');
    document.body.append(dialog);
    dialog.setAttribute('open', '');
    expect(press(field)).toBe(false);
    dialog.remove();
    expect(reported).toHaveLength(4);
  });

  it('keeps the key that undoes from the web view where nothing is left to undo', () => {
    draw({ ...STATES, undo: { available: false, running: false } });
    const event = new KeyboardEvent('keydown', { key: 'z', ctrlKey: true, cancelable: true });
    window.dispatchEvent(event);
    expect(event.defaultPrevented).toBe(true);
    expect(reported).toEqual([]);
  });

  it('lists one change alone as well, and undoes nothing before it is chosen', () => {
    const on = { available: true, running: false };
    draw({ ...STATES, undo: on }, [], [], undefined, {
      undo: [{ id: 7, name: 'Third', value: undefined, takes: [] }],
      redo: [],
    });
    ribbonButton('Undo')?.click();
    flushSync();
    const rows = [...target.querySelectorAll<HTMLElement>('[role="menuitem"]')];
    expect(rows.map((row) => row.querySelector('.menu__label')?.textContent)).toEqual(['Third']);
    expect([reported, stepsChosen]).toEqual([[], []]);
    rows[0]?.click();
    flushSync();
    expect(stepsChosen).toEqual([['undo', 7]]);
  });

  it('lists several changes at its button and undoes the one chosen, marking those it takes', () => {
    const on = { available: true, running: false };
    draw({ ...STATES, undo: on }, [], [], undefined, {
      undo: [
        { id: 7, name: 'Third', value: 'RE-3', takes: [] },
        { id: 5, name: 'Second', value: undefined, takes: [7] },
        { id: 2, name: 'First', value: undefined, takes: [] },
      ],
      redo: [],
    });
    expect(ribbonButton('Redo')?.disabled).toBe(true);
    ribbonButton('Undo')?.click();
    flushSync();
    const rows = [...target.querySelectorAll<HTMLElement>('[role="menuitem"]')];
    expect(rows.map((row) => row.querySelector('.menu__label')?.textContent)).toEqual([
      'Third',
      'Second (with 1 other change)',
      'First',
    ]);
    const taken = (): number[] =>
      rows.flatMap((row, index) => (row.hasAttribute('data-taken') ? [index] : []));
    expect(taken()).toEqual([]);
    rows[1]?.dispatchEvent(new PointerEvent('pointermove', { bubbles: true }));
    flushSync();
    expect(taken()).toEqual([0]);

    rows[1]?.click();
    flushSync();
    expect(stepsChosen).toEqual([['undo', 5]]);
    expect(reported).toEqual([]);
  });

  it('keeps the focus on the button whose last change was chosen by the keys', () => {
    const states = $state({ ...STATES, undo: { available: true, running: false } });
    const history: HistoryLists = $state({
      undo: [{ id: 7, name: 'Third', value: undefined, takes: [] }],
      redo: [],
    });
    draw(states, [], [], undefined, history);
    const button = ribbonButton('Undo');
    button?.focus();
    const press = (key: string): void => {
      document.activeElement?.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true }));
      flushSync();
    };
    press('ArrowDown');
    press('Enter');
    expect(stepsChosen).toEqual([['undo', 7]]);
    states.undo = { available: false, running: false };
    Object.assign(history, { undo: [] });
    flushSync();
    expect(document.activeElement).toBe(button);
    expect(button?.getAttribute('aria-disabled')).toBe('true');
    press('ArrowDown');
    expect(target.querySelector('[role="menuitem"]')).toBeNull();
  });

  it('names in the hint of the button what is undone next, with its key', () => {
    const on = { available: true, running: false };
    draw({ ...STATES, undo: on }, [], [], undefined, {
      undo: [{ id: 7, name: 'Third', value: undefined, takes: [] }],
      redo: [],
    });
    expect(cardOf('Undo')).toEqual({
      text: say('app.undoChoose', { step: 'Third' }),
      keys: 'Ctrl+Z',
    });
    expect(cardOf('Redo')?.keys).toBe('Ctrl+Y');
  });

  it('names the files opened last in the file menu, and opens one chosen', () => {
    draw(STATES, ENTRIES);
    target.querySelector<HTMLButtonElement>('button[aria-haspopup="menu"]')?.click();
    flushSync();
    const entries = [...target.querySelectorAll<HTMLElement>('[role="menuitem"]')];
    const names = entries.map((entry) => entry.textContent.trim());
    // Start page, Open, Save, Save as, Save all, Check, Close, then the
    // files opened last.
    expect(names.slice(7, 9)).toEqual(['march.pdf', 'gone.xml']);
    expect(entries[8]?.getAttribute('aria-disabled')).toBe('true');
    const heading = target.querySelector('.menu__heading');
    expect(heading?.textContent.trim()).toBe('Opened recently');
    entries[7]?.click();
    flushSync();
    expect(reported).toEqual([4]);
  });

  it('reports an entry chosen in the file menu', () => {
    draw(STATES);
    target.querySelector<HTMLButtonElement>('button[aria-haspopup="menu"]')?.click();
    flushSync();
    const quit = [...target.querySelectorAll<HTMLElement>('[role="menuitem"]')].find((entry) =>
      entry.textContent.includes('Quit'),
    );
    quit?.click();
    flushSync();
    expect(reported).toEqual(['quit']);
  });
});
