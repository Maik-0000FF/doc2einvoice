// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The marker of the bar of the history, dragged with the real pointer, at
// the measures of the style.
//
// | What happens                                  | Expected                               |
// | --------------------------------------------- | -------------------------------------- |
// | the marker dragged across the steps           | the draft follows each slot crossed;   |
// |                                               | let go, the movement ends there        |
// | dragged past the first step                   | to the start                           |
// | a step pressed and dragged                    | the marker stays: the step keeps its   |
// |                                               | own press                              |

import CircleDot from '@lucide/svelte/icons/circle-dot';
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { commands } from 'vitest/browser';

import '#lib/styles/look.css';
import '#lib/styles/roles.css';
import '#lib/styles/states.css';

import HistoryBar from './HistoryBar.svelte';
import type { HistoryStepShown, HistoryTexts } from './history-bar.ts';

const TEXTS: HistoryTexts = {
  title: 'History',
  first: 'Go to beginning',
  back: 'Go back one step',
  play: 'Play history',
  playFromStart: 'Play from the start',
  stop: 'Stop history',
  forward: 'Go forward one step',
  last: 'Go to end',
  markerHint: 'History marker',
  stepsMenu: 'Changes',
  controlsMenu: 'History controls',
  markerAt: (at, count) => `${String(at)} of ${String(count)}`,
};

const STEPS: readonly HistoryStepShown[] = [1, 2, 3].map((id) => ({
  id,
  icon: CircleDot,
  hint: { name: `Step ${String(id)}`, text: '' },
  struck: false,
  failed: false,
  lit: false,
}));

// The measures of the model: 16 before the first step, a step every 32, a
// gap of 4 between two; the middle of the bar, 44 high.
const GUTTER = 16;
const PITCH = 32;
const GAP = 4;
const MIDDLE = 22;
const STRIP = '.history-bar__steps';

/** Where the marker stands in a slot between two steps, or at the end. */
const slotX = (slot: number): number =>
  slot >= STEPS.length ? GUTTER + slot * PITCH + 6 : GUTTER + slot * PITCH - GAP / 2;

let target: HTMLElement;
let component: ReturnType<typeof mount>;
let sought: [number, boolean][];
let reordered: [number, number, boolean][];
let marker = $state(0);

beforeEach(() => {
  sought = [];
  reordered = [];
  marker = STEPS.length;
  target = document.createElement('div');
  // As wide as the page of the tests, the steps all in view.
  target.style.width = '400px';
  document.body.append(target);
  component = mount(HistoryBar, {
    target,
    props: {
      steps: STEPS,
      get marker() {
        return marker;
      },
      texts: TEXTS,
      onseek: (slot: number, moving: boolean) => {
        sought.push([slot, moving]);
        marker = slot;
        flushSync();
        return Promise.resolve();
      },
      onshow: () => undefined,
      onpoint: () => undefined,
      menu: () => [],
      onchoose: () => undefined,
      ondelete: () => undefined,
      onedit: () => undefined,
      onreorder: (id: number, slot: number, before: boolean) => {
        reordered.push([id, slot, before]);
      },
      controls: () => [],
      oncontrol: () => undefined,
    },
  });
  flushSync();
});

afterEach(() => {
  void unmount(component);
  target.remove();
});

describe('HistoryBar in a browser', () => {
  it('lets the draft follow the marker dragged, and ends the movement where it is let go', async () => {
    await commands.pointerDrag(STRIP, { x: slotX(3), y: MIDDLE }, [{ x: slotX(1), y: MIDDLE }]);
    expect(sought.at(-1)).toEqual([1, false]);
    expect(sought.slice(0, -1).every(([, moving]) => moving)).toBe(true);
    expect(sought.slice(0, -1).map(([slot]) => slot)).toEqual([2, 1]);
    expect(marker).toBe(1);
  });

  it('goes to the start when dragged past the first step', async () => {
    await commands.pointerDrag(STRIP, { x: slotX(3), y: MIDDLE }, [{ x: 0, y: MIDDLE }]);
    expect(sought.at(-1)).toEqual([0, false]);
  });

  it('keeps the marker where a step is pressed and dragged', async () => {
    const onStep = GUTTER + PITCH + PITCH / 2;
    await commands.pointerDrag(STRIP, { x: onStep, y: MIDDLE }, [{ x: slotX(0), y: MIDDLE }]);
    expect(sought).toEqual([]);
  });

  it('puts a step dragged where it is let go, and a step let go at its place nowhere', async () => {
    const first = GUTTER + PITCH / 2 - GAP / 2;
    await commands.pointerDrag(STRIP, { x: first, y: MIDDLE }, [{ x: slotX(3), y: MIDDLE }]);
    expect(reordered).toEqual([[1, 3, false]]);
    await commands.pointerDrag(STRIP, { x: first, y: MIDDLE }, [{ x: first + 3, y: MIDDLE }]);
    expect(reordered).toHaveLength(1);
  });
});
