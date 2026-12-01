// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The start screen, from the table of tiles to what the user sees and what
// is reported.
//
// | What happens                       | Expected                                 |
// | ---------------------------------- | ---------------------------------------- |
// | it is drawn                        | a tile for open and one for check, each  |
// |                                    | with its title and what it does          |
// | click on a tile                    | its action reported                      |
// | the action of a tile runs          | the tile busy and not pressable          |
// | the action is not available        | the tile disabled                        |
// | no file opened yet                 | no list                                  |
// | files opened last                  | listed: name, folder, a mark if gone     |
// | open, remove, clear                | reported; a file gone cannot be opened   |

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import type { AppAction, AppActionStates } from '#lib/app/actions.ts';
import type { RecentEntry } from '#lib/ipc/bindings/RecentEntry.ts';

import StartScreen from './StartScreen.svelte';

const READY = { available: true, running: false };
const STATES: AppActionStates = {
  open: READY,
  check: READY,
  togglePdf: { available: false, running: false },
  about: READY,
  quit: READY,
};

const ENTRIES: readonly RecentEntry[] = [
  {
    id: 4,
    kind: 'pdf',
    fileName: 'march.pdf',
    folderName: 'invoices',
    openedAt: 1796126400,
    missing: false,
  },
  {
    id: 2,
    kind: 'xml',
    fileName: 'gone.xml',
    folderName: 'old',
    openedAt: 1796040000,
    missing: true,
  },
];

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let reported: string[];

function draw(states: AppActionStates, entries: readonly RecentEntry[] = []): void {
  component = mount(StartScreen, {
    target,
    props: {
      states,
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
    },
  });
  flushSync();
}

function tiles(): HTMLButtonElement[] {
  return [...target.querySelectorAll<HTMLButtonElement>('button.tile')];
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

describe('StartScreen', () => {
  it('shows a tile for each way to begin', () => {
    draw(STATES);
    expect(tiles().map((tile) => tile.querySelector('.tile__title')?.textContent)).toEqual([
      'Open PDF',
      'Check XML',
    ]);
    expect(tiles().every((tile) => tile.querySelector('svg.app-icon') !== null)).toBe(true);
    expect(tiles()[0]?.querySelector('.tile__text')?.textContent).toContain('PDF');
  });

  it('lists no files while none was opened', () => {
    draw(STATES);
    expect(target.querySelector('table')).toBeNull();
  });

  it('lists the files opened last, and reports what is done with them', () => {
    draw(STATES, ENTRIES);
    const rows = [...target.querySelectorAll('tbody tr')];
    expect(rows).toHaveLength(2);
    expect(rows[0]?.textContent).toContain('march.pdf');
    expect(rows[0]?.textContent).toContain('invoices');
    expect(rows[1]?.textContent).toContain('The file is no longer there');
    const openButtons = rows.map((row) => row.querySelector('button'));
    expect(openButtons[1]?.disabled).toBe(true);
    openButtons[0]?.click();
    rows[1]?.querySelector<HTMLButtonElement>('button[aria-label^="Remove"]')?.click();
    const clear = [...target.querySelectorAll('button')].find(
      (button) => button.textContent.trim() === 'Clear the list',
    );
    clear?.click();
    expect(reported).toEqual(['open 4', 'forget 2', 'forget all']);
  });

  it('reports the action of a tile clicked', () => {
    draw(STATES);
    tiles()[1]?.click();
    expect(reported).toEqual(['check']);
  });

  it('shows a running action busy, and an unavailable one disabled', () => {
    draw({
      ...STATES,
      open: { available: true, running: true },
      check: { available: false, running: false },
    });
    expect(tiles()[0]?.disabled).toBe(true);
    expect(tiles()[0]?.getAttribute('aria-busy')).toBe('true');
    expect(tiles()[1]?.disabled).toBe(true);
    expect(tiles()[1]?.getAttribute('aria-busy')).toBe('false');
  });
});
