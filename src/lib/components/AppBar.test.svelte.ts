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
// | the tab "View"                             | the PDF and its side, then the      |
// |                                            | highlighter and the frame           |
// | a switch of the view, as its setting is    | pressed where the setting is on     |
// | click on a switch of the view              | its action reported                 |
// | Ctrl+O in the window                       | `open` reported                     |
// | Ctrl+O while a dialog is open              | nothing reported                    |
// | "Quit" chosen in the menu                  | `quit` reported                     |

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import type { AppAction, AppActionStates } from '#lib/app/actions.ts';
import type { RecentEntry } from '#lib/ipc/bindings/RecentEntry.ts';

import AppBar from './AppBar.svelte';

const READY = { available: true, running: false };
const STATES: AppActionStates = {
  start: READY,
  open: READY,
  check: READY,
  togglePdf: { available: false, running: false, pressed: false },
  pdfRight: { available: false, running: false, pressed: false },
  markFill: { available: false, running: false, pressed: true },
  markFrame: { available: false, running: false, pressed: true },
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

function draw(states: AppActionStates, recent: readonly RecentEntry[] = []): void {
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
    },
  });
  flushSync();
}

function ribbonButtons(): HTMLButtonElement[] {
  return [...target.querySelectorAll<HTMLButtonElement>('[role="tabpanel"] button')];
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
      'Check XML',
    ]);
  });

  it('reports the action of a button of the ribbon', () => {
    draw(STATES);
    ribbonButtons()[2]?.click();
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

  it('shows the switches of the view as their settings are, and reports them', () => {
    const on = { available: true, running: false, pressed: true };
    const off = { available: true, running: false, pressed: false };
    draw({ ...STATES, togglePdf: on, pdfRight: off, markFill: on, markFrame: off });
    tab('View')?.click();
    flushSync();
    const switches = ribbonButtons();
    expect(switches.map((button) => button.textContent.trim())).toEqual([
      'PDF',
      'PDF on the right',
      'Highlighter',
      'Frame',
    ]);
    expect(switches.map((button) => button.getAttribute('aria-pressed'))).toEqual([
      'true',
      'false',
      'true',
      'false',
    ]);
    for (const button of switches.slice(1)) {
      button.click();
    }
    expect(reported).toEqual(['pdfRight', 'markFill', 'markFrame']);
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

  it('names the files opened last in the file menu, and opens one chosen', () => {
    draw(STATES, ENTRIES);
    target.querySelector<HTMLButtonElement>('button[aria-haspopup="menu"]')?.click();
    flushSync();
    const entries = [...target.querySelectorAll<HTMLElement>('[role="menuitem"]')];
    const names = entries.map((entry) => entry.textContent.trim());
    expect(names.slice(3, 5)).toEqual(['march.pdf', 'gone.xml']);
    expect(entries[4]?.getAttribute('aria-disabled')).toBe('true');
    const heading = target.querySelector('.menu__heading');
    expect(heading?.textContent.trim()).toBe('Opened recently');
    entries[3]?.click();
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
