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

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import type { AppAction, AppActionStates } from '#lib/app/actions.ts';

import StartScreen from './StartScreen.svelte';

const READY = { available: true, running: false };
const STATES: AppActionStates = {
  open: READY,
  check: READY,
  togglePdf: { available: false, running: false },
  about: READY,
  quit: READY,
};

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let reported: AppAction[];

function draw(states: AppActionStates): void {
  component = mount(StartScreen, {
    target,
    props: {
      states,
      onaction: (action: AppAction) => {
        reported.push(action);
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
