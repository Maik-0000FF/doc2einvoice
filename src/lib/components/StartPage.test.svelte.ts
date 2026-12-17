// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The start page, from the tables of actions to what the user sees and what
// is reported.
//
// | What happens                          | Expected                                 |
// | ------------------------------------- | ---------------------------------------- |
// | it is drawn, nothing open             | rail without a row back, title, tiles,   |
// |                                       | the sentence of an empty list            |
// | something open                        | a row back naming it; it and Escape go   |
// |                                       | back                                     |
// | nothing open, Escape                  | nothing                                  |
// | a tile or a row of the rail clicked   | its action reported; "start" is the      |
// |                                       | place shown and reports nothing          |
// | files opened last                     | a row each: name, folder, time ago, kind;|
// |                                       | a file gone marked and not openable      |
// | open, clear                           | reported                                 |
// | the menu of a row, by its button or   | "show in folder" (not for a file gone)   |
// | a right click                         | and "remove", each reported              |
// | an error given                        | shown under the title                    |
// | a PDF of the list, its slot measured  | its picture asked for that wide; none    |
// |                                       | for a file gone or an XML file; a picture|
// |                                       | that fails leaves the icon, faint        |

import { flushSync, mount, tick, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { AppAction, AppActionStates } from '#lib/app/actions.ts';
import type { RecentEntry } from '#lib/ipc/bindings/RecentEntry.ts';

import StartPage from './StartPage.svelte';

// The address of a picture names the entry and the width, as the core's does.
vi.mock('#lib/ipc/page-image.ts', () => ({
  previewImageUrl: (entry: number, width: number): string =>
    `preview://localhost/${String(entry)}/${String(width)}`,
}));

const READY = { available: true, running: false };
const STATES: AppActionStates = {
  start: READY,
  open: READY,
  check: READY,
  save: READY,
  saveAs: READY,
  saveAll: READY,
  togglePdf: { available: false, running: false },
  pdfRight: { available: false, running: false },
  markFill: { available: false, running: false },
  markFrame: { available: false, running: false },
  outline: { available: false, running: false },
  origins: { available: false, running: false },
  differences: { available: false, running: false },
  zoomOut: READY,
  zoomReset: READY,
  zoomIn: READY,
  fixedWidth: READY,
  otherAppearance: READY,
  close: { available: false, running: false },
  nextTab: { available: false, running: false },
  previousTab: { available: false, running: false },
  undo: { available: false, running: false },
  redo: { available: false, running: false },
  standardEn16931: { available: false, running: false },
  standardXRechnung: { available: false, running: false },
  settings: READY,
  about: READY,
  quit: READY,
};

const NOW = Math.floor(Date.now() / 1000);
const ENTRIES: readonly RecentEntry[] = [
  {
    id: 4,
    kind: 'pdf',
    fileName: 'march.pdf',
    folder: '~/invoices',
    path: '~/invoices/march.pdf',
    openedAt: NOW,
    missing: false,
  },
  {
    id: 2,
    kind: 'xml',
    fileName: 'gone.xml',
    folder: '/srv/old',
    path: '/srv/old/gone.xml',
    openedAt: NOW - 600,
    missing: true,
  },
];

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let reported: string[];

function draw(entries: readonly RecentEntry[] = [], back?: string, error?: string): void {
  component = mount(StartPage, {
    target,
    props: {
      states: STATES,
      onaction: (action: AppAction) => {
        reported.push(action);
      },
      recent: {
        entries,
        onopen: (entry: RecentEntry) => {
          reported.push(`open ${String(entry.id)}`);
        },
        onforget: (entry: RecentEntry) => {
          reported.push(`forget ${String(entry.id)}`);
        },
        onreveal: (entry: RecentEntry) => {
          reported.push(`reveal ${String(entry.id)}`);
        },
        onforgetall: () => {
          reported.push('forget all');
        },
      },
      back,
      error,
      onback: () => {
        reported.push('back');
      },
    },
  });
  flushSync();
}

function button(name: string): HTMLButtonElement | undefined {
  return [...target.querySelectorAll<HTMLButtonElement>('button')].find(
    (element) => element.textContent.trim() === name,
  );
}

function escape(): void {
  window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', cancelable: true }));
  flushSync();
}

/** How wide the slot of a picture is, in pixels of the screen. */
const SLOT_WIDTH = 48;

beforeEach(() => {
  // The screen does not change in the tests.
  vi.stubGlobal('matchMedia', () => ({
    addEventListener: (): void => undefined,
    removeEventListener: (): void => undefined,
  }));
  // The window measures the slot of a picture; the one of the tests does not.
  vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockImplementation(function (
    this: HTMLElement,
  ) {
    return this.classList.contains('file-row__preview') ? SLOT_WIDTH : 0;
  });
  vi.stubGlobal(
    'ResizeObserver',
    class {
      constructor(private readonly report: (entries: { target: Element }[]) => void) {}
      observe(element: Element): void {
        queueMicrotask(() => {
          this.report([{ target: element }]);
        });
      }
      unobserve(): void {
        // Nothing is watched beyond the first report.
      }
      disconnect(): void {
        // As above.
      }
    },
  );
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
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe('StartPage', () => {
  it('shows the rail, the title, the tiles and an empty list', () => {
    draw();
    expect(target.querySelector('nav')?.getAttribute('aria-label')).toBe('Start page');
    expect(target.querySelector('[aria-current="page"]')?.textContent.trim()).toBe('Start page');
    expect(target.querySelector('h1')?.textContent).toBe('Start');
    expect(target.querySelectorAll('button.control-tile')).toHaveLength(2);
    expect(target.textContent).toContain('Files you open appear here.');
    expect(target.querySelector('.rail__back')).toBeNull();
    escape();
    expect(reported).toEqual([]);
  });

  it('draws the name bolder where the text puts it, even a name the text holds', () => {
    draw([], 'Back');
    const row = target.querySelector('.rail__back');
    expect(row?.querySelector('strong')?.textContent).toBe('Back');
    expect(row?.querySelector('.rail__label')?.textContent).toBe('Back to Back');
  });

  it('leads back to what is open, by its row and by Escape', () => {
    draw([], 'x.pdf');
    target.querySelector<HTMLButtonElement>('.rail__back')?.click();
    escape();
    expect(reported).toEqual(['back', 'back']);
  });

  it('reports the actions of tiles and rail, but not the place shown', () => {
    draw();
    target.querySelectorAll<HTMLButtonElement>('button.control-tile')[1]?.click();
    button('About')?.click();
    button('Start page')?.click();
    expect(reported).toEqual(['check', 'about']);
  });

  it('lists the files opened last, and reports what is done with them', () => {
    draw(ENTRIES);
    const rows = [...target.querySelectorAll('.control-file-row')];
    expect(rows).toHaveLength(2);
    expect(rows[0]?.textContent).toContain('march.pdf');
    expect(rows[0]?.textContent).toContain('~/invoices');
    expect(rows[0]?.textContent).toContain('now');
    expect(rows[0]?.textContent).toContain('PDF');
    expect(rows[1]?.textContent).toContain('Missing · /srv/old');
    expect(rows[1]?.textContent).toContain('10 min. ago');
    const open = rows.map((row) => row.querySelector<HTMLButtonElement>('.file-row__open'));
    expect(open[1]?.disabled).toBe(true);
    open[0]?.click();
    button('Clear the list')?.click();
    expect(reported).toEqual(['open 4', 'forget all']);
  });

  it('offers the actions of a row in its menu, also on a right click', () => {
    draw(ENTRIES);
    const rows = [...target.querySelectorAll('.control-file-row')];
    const items = (): HTMLElement[] => [
      ...target.querySelectorAll<HTMLElement>('[role="menuitem"]'),
    ];
    rows[0]
      ?.querySelector<HTMLButtonElement>('button[aria-label^="Actions for march.pdf"]')
      ?.click();
    flushSync();
    expect(items().map((item) => item.textContent.trim())).toEqual([
      'Show in folder',
      'Remove from the list',
    ]);
    items()[0]?.click();
    flushSync();
    rows[1]?.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }));
    flushSync();
    expect(items()[0]?.getAttribute('aria-disabled')).toBe('true');
    items()[1]?.click();
    flushSync();
    expect(reported).toEqual(['reveal 4', 'forget 2']);
  });

  it('asks for a picture of a PDF, and leaves the icon where none comes', async () => {
    draw(ENTRIES);
    await Promise.resolve();
    flushSync();
    const rows = [...target.querySelectorAll('.control-file-row')];
    const picture = rows[0]?.querySelector('img');
    expect(picture?.getAttribute('src')).toContain('4/48');
    expect(rows[1]?.querySelector('img')).toBeNull();
    picture?.dispatchEvent(new Event('error'));
    flushSync();
    expect(rows[0]?.querySelector('img')).toBeNull();
    expect(rows[0]?.querySelector('.file-row__icon--faint')).not.toBeNull();
  });

  it('shows what went wrong under the title', () => {
    draw([], undefined, 'The folder could not be opened.');
    expect(target.querySelector('[role="alert"]')?.textContent).toBe(
      'The folder could not be opened.',
    );
  });
});

// The focus when files leave the list (FileList.svelte, StartPage.svelte).
//
// | What happens                                   | The focus                        |
// | ---------------------------------------------- | -------------------------------- |
// | the row the focus is in is taken away          | on the row in its place          |
// | that row cannot be opened                      | on what it can do: its menu      |
// | a row is taken away, the focus in another      | stays                            |
// | a row is taken away that held the focus until  | stays on nothing                 |
// | a click on nothing took it                     |                                  |
// | the last row is taken away with the focus in it | on the sentence of the empty list |
// | the list is cleared with its button            | on the sentence of the empty list |
// | the list is cleared, the focus taken meanwhile | stays where it went              |
describe('StartPage when files leave the list', () => {
  const LATER: RecentEntry = {
    id: 3,
    kind: 'pdf',
    fileName: 'april.pdf',
    folder: '~/invoices',
    path: '/home/user/invoices/april.pdf',
    openedAt: NOW - 60,
    missing: false,
  };
  let listed = $state<readonly RecentEntry[]>([]);

  function drawListed(entries: readonly RecentEntry[]): void {
    listed = entries;
    component = mount(StartPage, {
      target,
      props: {
        states: STATES,
        onaction: () => undefined,
        recent: {
          get entries() {
            return listed;
          },
          onopen: () => undefined,
          onforget: () => undefined,
          onreveal: () => undefined,
          onforgetall: () => {
            reported.push('forget all');
          },
        },
        onback: () => undefined,
      },
    });
    flushSync();
  }

  // The list hands the focus on once its rows are drawn anew: everything
  // that is due is let settle before the focus is looked at.
  async function leave(entries: readonly RecentEntry[]): Promise<void> {
    listed = entries;
    flushSync();
    await tick();
    await new Promise((resolve) => {
      setTimeout(resolve, 0);
    });
    flushSync();
  }

  const rowOf = (name: string): Element | undefined =>
    [...target.querySelectorAll('.control-file-row')].find((row) => row.textContent.includes(name));
  const openOf = (name: string): HTMLButtonElement | null | undefined =>
    rowOf(name)?.querySelector<HTMLButtonElement>('.file-row__open');
  const sentence = (): Element | null => target.querySelector('.file-list__empty');

  it('hands the focus of a row that goes to the row in its place, and at last to the sentence', async () => {
    const [march, gone] = ENTRIES;
    if (march === undefined || gone === undefined) {
      throw new Error('no entries');
    }
    drawListed([march, LATER, gone]);
    openOf('march.pdf')?.focus();
    expect(document.activeElement).toBe(openOf('march.pdf'));

    await leave([LATER, gone]);
    expect(document.activeElement).toBe(openOf('april.pdf'));

    // Another row goes: the focus stays where it is.
    await leave([LATER]);
    expect(document.activeElement).toBe(openOf('april.pdf'));

    // The row in its place cannot be opened: its menu takes the focus.
    await leave([LATER, gone]);
    await leave([gone]);
    expect(rowOf('gone.xml')?.contains(document.activeElement)).toBe(true);
    expect(document.activeElement).not.toBe(document.body);
    expect(openOf('gone.xml')?.disabled).toBe(true);

    await leave([]);
    expect(sentence()).not.toBeNull();
    expect(document.activeElement).toBe(sentence());
  });

  it('leaves the focus alone where the rows only change', async () => {
    const [march] = ENTRIES;
    if (march === undefined) {
      throw new Error('no entries');
    }
    drawListed([march, LATER]);
    openOf('march.pdf')?.focus();
    openOf('march.pdf')?.blur();
    await leave([{ ...march, openedAt: NOW - 1 }, LATER]);
    expect(document.activeElement).toBe(document.body);
  });

  it('hands on no focus that left its row for nothing before the row went', async () => {
    const [march] = ENTRIES;
    if (march === undefined) {
      throw new Error('no entries');
    }
    drawListed([march, LATER]);
    openOf('march.pdf')?.focus();
    // A click on nothing: the focus goes to nothing, the row stays.
    openOf('march.pdf')?.blur();
    expect(document.activeElement).toBe(document.body);

    await leave([LATER]);
    expect(document.activeElement).toBe(document.body);
  });

  it('leaves a focus alone that something else took while the list was cleared', async () => {
    drawListed(ENTRIES);
    button('Clear the list')?.click();
    const elsewhere = target.querySelector<HTMLButtonElement>('button.control-tile');
    elsewhere?.focus();

    await leave([]);
    expect(document.activeElement).toBe(elsewhere);
  });

  it('hands the focus of the button that clears the list to the sentence', async () => {
    drawListed(ENTRIES);
    const clear = button('Clear the list');
    clear?.focus();
    clear?.click();
    expect(reported).toEqual(['forget all']);

    await leave([]);
    expect(button('Clear the list')).toBeUndefined();
    expect(document.activeElement).toBe(sentence());
  });
});
