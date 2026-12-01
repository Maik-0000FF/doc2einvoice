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
// | open, remove, clear                   | reported                                 |

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import type { AppAction, AppActionStates } from '#lib/app/actions.ts';
import type { RecentEntry } from '#lib/ipc/bindings/RecentEntry.ts';

import StartPage from './StartPage.svelte';

const READY = { available: true, running: false };
const STATES: AppActionStates = {
  start: READY,
  open: READY,
  check: READY,
  togglePdf: { available: false, running: false },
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
    openedAt: NOW,
    missing: false,
  },
  {
    id: 2,
    kind: 'xml',
    fileName: 'gone.xml',
    folder: '/srv/old',
    openedAt: NOW - 600,
    missing: true,
  },
];

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let reported: string[];

function draw(entries: readonly RecentEntry[] = [], back?: string): void {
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
        onforgetall: () => {
          reported.push('forget all');
        },
      },
      back,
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
});

describe('StartPage', () => {
  it('shows the rail, the title, the tiles and an empty list', () => {
    draw();
    expect(target.querySelector('nav')?.getAttribute('aria-label')).toBe('Start page');
    expect(target.querySelector('[aria-current="page"]')?.textContent.trim()).toBe('Start page');
    expect(target.querySelector('h1')?.textContent).toBe('Start');
    expect(target.querySelectorAll('button.tile')).toHaveLength(2);
    expect(target.textContent).toContain('Files you open appear here.');
    expect(button('Back to x.pdf')).toBeUndefined();
    escape();
    expect(reported).toEqual([]);
  });

  it('leads back to what is open, by its row and by Escape', () => {
    draw([], 'x.pdf');
    button('Back to x.pdf')?.click();
    escape();
    expect(reported).toEqual(['back', 'back']);
  });

  it('reports the actions of tiles and rail, but not the place shown', () => {
    draw();
    target.querySelectorAll<HTMLButtonElement>('button.tile')[1]?.click();
    button('About')?.click();
    button('Start page')?.click();
    expect(reported).toEqual(['check', 'about']);
  });

  it('lists the files opened last, and reports what is done with them', () => {
    draw(ENTRIES);
    const rows = [...target.querySelectorAll('.file-row')];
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
    rows[1]?.querySelector<HTMLButtonElement>('button[aria-label^="Remove"]')?.click();
    button('Clear the list')?.click();
    expect(reported).toEqual(['open 4', 'forget 2', 'forget all']);
  });
});
