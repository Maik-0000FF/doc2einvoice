// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The bar of the history of a draft: its steps, the transport and the
// playing, the keys, and what it tells. Where the marker is dragged to is
// measured in a browser (HistoryBar.browser.test.svelte.ts).
//
// | What happens                                  | Expected                               |
// | --------------------------------------------- | -------------------------------------- |
// | the bar is drawn                              | a step each, named; those behind the   |
// |                                               | marker faint, the last made dotted     |
// | a step left out, one failed                   | struck and faint, failed               |
// | a transport button                            | the marker to its slot, one action;    |
// |                                               | its place announced                    |
// | the marker at an end                          | the buttons that go further disabled   |
// | Play at the end                               | to the start, then a step each pause,  |
// |                                               | let go at the end                      |
// | Escape while it plays                         | stopped where it stands                |
// | a change made otherwise while it plays        | stopped                                |
// | a step clicked, pointed at                    | its field shown; told while pointed    |
// | the arrows in the steps                       | the focus to the step beside           |

import CircleDot from '@lucide/svelte/icons/circle-dot';
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import HistoryBar from './HistoryBar.svelte';
import type { HistoryStepShown, HistoryTexts } from './history-bar.ts';

const said: string[] = [];
vi.mock('./announce.ts', () => ({
  announce: (text: string) => {
    said.push(text);
  },
}));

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
  markerAt: (at, count) => `${String(at)} of ${String(count)}`,
};

function step(id: number, part: Partial<HistoryStepShown> = {}): HistoryStepShown {
  return {
    id,
    icon: CircleDot,
    hint: { name: `Step ${String(id)}`, text: '' },
    struck: false,
    failed: false,
    lit: false,
    ...part,
  };
}

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let sought: [number, boolean][];
let shownSteps: number[];
let pointed: (number | undefined)[];
const bar = $state<{ steps: HistoryStepShown[]; marker: number }>({ steps: [], marker: 0 });

function draw(steps: HistoryStepShown[], marker: number): void {
  bar.steps = steps;
  bar.marker = marker;
  component = mount(HistoryBar, {
    target,
    props: {
      get steps() {
        return bar.steps;
      },
      get marker() {
        return bar.marker;
      },
      texts: TEXTS,
      // The draft follows at once, as the core answers.
      onseek: (slot: number, moving: boolean) => {
        sought.push([slot, moving]);
        bar.marker = slot;
        flushSync();
        return Promise.resolve();
      },
      onshow: (id: number) => {
        shownSteps.push(id);
      },
      onpoint: (id: number | undefined) => {
        pointed.push(id);
      },
    },
  });
  flushSync();
}

const chips = (): HTMLButtonElement[] => [
  ...target.querySelectorAll<HTMLButtonElement>('[data-control="step"]'),
];

function button(label: string): HTMLButtonElement {
  const found = target.querySelector<HTMLButtonElement>(`button[aria-label="${label}"]`);
  if (found === null) {
    throw new Error(`no button ${label}`);
  }
  return found;
}

// Presses a button and lets what it awaits come in, without letting time pass.
async function press(label: string): Promise<void> {
  button(label).click();
  await Promise.resolve();
  await Promise.resolve();
  flushSync();
}

beforeEach(() => {
  vi.useFakeTimers();
  target = document.createElement('div');
  document.body.append(target);
  sought = [];
  shownSteps = [];
  pointed = [];
  said.length = 0;
});

afterEach(() => {
  if (component !== undefined) {
    void unmount(component);
    component = undefined;
  }
  target.remove();
  vi.useRealTimers();
});

describe('HistoryBar', () => {
  it('draws a step each, those behind the marker faint, the last made dotted', () => {
    draw([step(1), step(2), step(3)], 2);
    expect(chips().map((chip) => chip.getAttribute('aria-label'))).toEqual([
      'Step 1',
      'Step 2',
      'Step 3',
    ]);
    expect(chips().map((chip) => chip.hasAttribute('data-faint'))).toEqual([false, false, true]);
    expect(target.querySelectorAll('.history-chip__dot')).toHaveLength(1);
    expect(chips()[1]?.parentElement?.parentElement?.querySelector('.history-chip__dot')).not.toBe(
      null,
    );
  });

  it('strikes a step left out and marks one that failed', () => {
    draw([step(1, { struck: true }), step(2, { failed: true }), step(3, { lit: true })], 3);
    const [struck, failed, lit] = chips();
    expect(struck?.hasAttribute('data-faint')).toBe(true);
    expect(struck?.querySelector('.history-chip__struck')).not.toBeNull();
    expect(failed?.hasAttribute('data-failed')).toBe(true);
    expect(failed?.querySelector('.history-chip__badge')).not.toBeNull();
    expect(lit?.hasAttribute('data-lit')).toBe(true);
  });

  it('goes by the transport, each press one action, and says where the marker is', async () => {
    draw([step(1), step(2), step(3)], 2);
    await press('Go back one step');
    await press('Go to beginning');
    await press('Go to end');
    await press('Go back one step');
    await press('Go forward one step');
    expect(sought).toEqual([
      [1, false],
      [0, false],
      [3, false],
      [2, false],
      [3, false],
    ]);
    expect(said.at(-1)).toBe('3 of 3');
  });

  it('cannot go further than an end', () => {
    draw([step(1)], 0);
    expect(button('Go to beginning').disabled).toBe(true);
    expect(button('Go back one step').disabled).toBe(true);
    expect(button('Go forward one step').disabled).toBe(false);
    bar.marker = 1;
    flushSync();
    expect(button('Go to end').disabled).toBe(true);
    expect(button('Go forward one step').disabled).toBe(true);
    expect(button('Play from the start').disabled).toBe(false);
  });

  it('plays from the start at the end, a step each pause, and lets go at the end', async () => {
    draw([step(1), step(2)], 2);
    await press('Play from the start');
    expect(button('Stop history').getAttribute('aria-pressed')).toBe('true');
    await vi.runAllTimersAsync();
    flushSync();
    expect(sought).toEqual([
      [0, true],
      [1, true],
      [2, false],
    ]);
    expect(button('Play from the start').getAttribute('aria-pressed')).toBe('false');
  });

  it('stops playing where it stands by Escape', async () => {
    draw([step(1), step(2), step(3)], 0);
    await press('Play history');
    await vi.advanceTimersToNextTimerAsync();
    flushSync();
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', cancelable: true }));
    await vi.advanceTimersByTimeAsync(0);
    flushSync();
    expect(sought).toEqual([
      [1, true],
      [1, false],
    ]);
    await vi.runAllTimersAsync();
    expect(sought).toHaveLength(2);
  });

  it('stops playing when the draft changes otherwise', async () => {
    draw([step(1), step(2), step(3)], 0);
    await press('Play history');
    bar.marker = 3;
    flushSync();
    await vi.runAllTimersAsync();
    expect(sought).toEqual([[3, false]]);
  });

  it('shows the field of a step clicked, and tells which one is pointed at', () => {
    draw([step(1), step(2)], 2);
    const [first] = chips();
    first?.dispatchEvent(new PointerEvent('pointerenter'));
    first?.click();
    first?.dispatchEvent(new PointerEvent('pointerleave'));
    expect(shownSteps).toEqual([1]);
    expect(pointed).toEqual([1, undefined]);
  });

  it('moves the focus between the steps by the arrows, one of them in the tab order', () => {
    draw([step(1), step(2), step(3)], 3);
    expect(chips().map((chip) => chip.tabIndex)).toEqual([0, -1, -1]);
    chips()[0]?.focus();
    for (const key of ['ArrowRight', 'End', 'ArrowLeft']) {
      document.activeElement?.dispatchEvent(
        new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }),
      );
      flushSync();
    }
    expect(document.activeElement).toBe(chips()[1]);
    expect(chips().map((chip) => chip.tabIndex)).toEqual([-1, 0, -1]);
  });
});
