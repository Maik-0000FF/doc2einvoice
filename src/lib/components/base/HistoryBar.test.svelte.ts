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
import type {
  HistoryFolderShown,
  HistoryNamed,
  HistoryStepShown,
  HistoryTexts,
} from './history-bar.ts';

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
  stepsMenu: 'Changes',
  controlsMenu: 'History controls',
  folderMenu: 'Folder',
  fold: 'Fold changes',
  unfold: 'Unfold changes',
  rename: 'Rename',
  ungroup: 'Ungroup',
  selectSteps: 'Select changes',
  markerHere: 'Marker here',
  nameField: 'Name',
  folderHint: (count, open) => `${String(count)} ${open ? 'open' : 'folded'}`,
  movedTo: ({ at, count, into, applied }) =>
    [String(at), String(count), String(into), String(applied)].join(' '),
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
    folder: null,
    ...part,
  };
}

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let sought: [number, boolean][];
let shownSteps: number[];
let pointed: (number | undefined)[];
// When the draft followed a step moved.
let reordered: Promise<void>;
// What the bar told of the steps chosen, deleted, edited and moved.
let told: string[];
const bar = $state<{
  steps: HistoryStepShown[];
  marker: number;
  folders: HistoryFolderShown[];
}>({ steps: [], marker: 0, folders: [] });

function draw(steps: HistoryStepShown[], marker: number, folders: HistoryFolderShown[] = []): void {
  bar.steps = steps;
  bar.folders = folders;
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
      get folders() {
        return bar.folders;
      },
      texts: TEXTS,
      say: (key: string) => key,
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
      menu: (chosen: readonly number[]) => [
        { kind: 'item', id: 'delete', label: `Delete ${String(chosen.length)}`, disabled: false },
      ],
      onchoose: (entry: string, chosen: readonly number[]) => {
        told.push(`${entry} ${chosen.join(',')}`);
      },
      ondelete: (chosen: readonly number[]) => {
        told.push(`deleted ${chosen.join(',')}`);
      },
      onedit: (id: number) => {
        told.push(`edit ${String(id)}`);
      },
      onreorder: (id: number, slot: number, before: boolean) => {
        told.push(`reorder ${String(id)} ${String(slot)} ${String(before)}`);
        return reordered;
      },
      onrename: ({ kind, id }: HistoryNamed, name: string) => {
        told.push(`name ${kind} ${String(id)} "${name}"`);
        return Promise.resolve(true);
      },
      onungroup: (id: number) => {
        told.push(`ungroup ${String(id)}`);
      },
      controls: () => [{ kind: 'item', id: 'clear', label: 'Clear history', disabled: false }],
      oncontrol: (entry: string) => {
        told.push(entry);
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
  // The window of the tests has no layout: a folder is never measured.
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe = (): void => undefined;
      unobserve = (): void => undefined;
      disconnect = (): void => undefined;
    },
  );
  target = document.createElement('div');
  document.body.append(target);
  sought = [];
  shownSteps = [];
  pointed = [];
  told = [];
  reordered = Promise.resolve();
  said.length = 0;
});

afterEach(() => {
  if (component !== undefined) {
    void unmount(component);
    component = undefined;
  }
  target.remove();
  vi.unstubAllGlobals();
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

  it('chooses one step by a click, more with Ctrl and Shift, none by Escape', () => {
    draw([step(1), step(2), step(3), step(4)], 4);
    const pressedOnes = (): boolean[] =>
      chips().map((chip) => chip.getAttribute('aria-pressed') === 'true');
    chips()[1]?.click();
    flushSync();
    expect(pressedOnes()).toEqual([false, true, false, false]);
    chips()[3]?.dispatchEvent(new MouseEvent('click', { shiftKey: true, bubbles: true }));
    flushSync();
    expect(pressedOnes()).toEqual([false, true, true, true]);
    chips()[2]?.dispatchEvent(new MouseEvent('click', { ctrlKey: true, bubbles: true }));
    flushSync();
    expect(pressedOnes()).toEqual([false, true, false, true]);
    chips()[1]?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    flushSync();
    expect(pressedOnes()).toEqual([false, false, false, false]);
  });

  it('chooses once by a key held down with Ctrl', () => {
    draw([step(1), step(2)], 2);
    const press = (repeat: boolean): void => {
      chips()[0]?.dispatchEvent(
        new KeyboardEvent('keydown', { key: 'Enter', ctrlKey: true, repeat, bubbles: true }),
      );
      flushSync();
    };
    press(false);
    press(true);
    expect(chips()[0]?.getAttribute('aria-pressed')).toBe('true');
    press(false);
    expect(chips()[0]?.getAttribute('aria-pressed')).toBe('false');
  });

  it.each([
    ['keeps the focus on a step moved', false],
    ['leaves the focus where it went while a step was moved', true],
  ])('%s', async (_case, went) => {
    let follow = (): void => undefined;
    reordered = new Promise((resolve) => {
      follow = resolve;
    });
    draw([step(1), step(2), step(3)], 3);
    chips()[0]?.focus();
    chips()[0]?.dispatchEvent(
      new KeyboardEvent('keydown', { key: 'ArrowRight', altKey: true, bubbles: true }),
    );
    expect(told).toEqual(['reorder 1 2 true']);
    if (went) {
      chips()[2]?.focus();
    }
    bar.steps = [step(2), step(1), step(3)];
    flushSync();
    follow();
    await vi.advanceTimersByTimeAsync(0);
    expect(document.activeElement?.getAttribute('aria-label')).toBe(went ? 'Step 3' : 'Step 1');
    expect(said).toEqual(['2 3 undefined undefined']);
  });

  it('deletes the steps chosen by Delete, and edits one double-clicked', () => {
    draw([step(1), step(2), step(3)], 3);
    chips()[0]?.click();
    chips()[1]?.dispatchEvent(new MouseEvent('click', { ctrlKey: true, bubbles: true }));
    flushSync();
    chips()[1]?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Delete', bubbles: true }));
    chips()[2]?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Delete', bubbles: true }));
    chips()[2]?.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
    expect(told).toEqual(['deleted 1,2', 'deleted 3', 'edit 3']);
  });

  it('opens the menu of the steps chosen at a right click, a step not chosen alone', () => {
    draw([step(1), step(2)], 2);
    chips()[0]?.click();
    flushSync();
    chips()[1]?.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }));
    flushSync();
    const item = document.querySelector<HTMLElement>('[role="menuitem"]');
    expect(item?.textContent).toContain('Delete 1');
    item?.click();
    flushSync();
    expect(told).toEqual(['delete 2']);
  });

  it('opens the menu of the transport at a right click on it', () => {
    draw([step(1)], 1);
    target
      .querySelector('.history-bar__transport')
      ?.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }));
    flushSync();
    document.querySelector<HTMLElement>('[role="menuitem"]')?.click();
    flushSync();
    expect(told).toEqual(['clear']);
  });

  describe('with a folder', () => {
    const FOLDER: HistoryFolderShown = { id: 9, name: 'Lines', parent: null };
    const folder = (): HTMLButtonElement => {
      const found = target.querySelector<HTMLButtonElement>('[data-control="folder"]');
      if (found === null) {
        throw new Error('no folder');
      }
      return found;
    };
    const names = (): (string | null)[] =>
      [...target.querySelectorAll('.history-bar__content button')].map((each) =>
        each.getAttribute('aria-label'),
      );
    const pick = (label: string): void => {
      [...target.querySelectorAll<HTMLElement>('[role="menuitem"]')]
        .find((entry) => entry.textContent.includes(label))
        ?.click();
      flushSync();
    };
    const askMenu = (): void => {
      folder().dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }));
      flushSync();
    };

    beforeEach(() => {
      draw([step(1), step(2, { folder: 9 }), step(3, { folder: 9 }), step(4)], 2, [FOLDER]);
    });

    it('hides its steps at first, and shows them by a click', () => {
      expect(names()).toEqual(['Step 1', 'Lines', 'Step 4']);
      expect(folder().getAttribute('aria-expanded')).toBe('false');
      expect(folder().textContent.replace(/\s+/gu, '')).toBe('Lines2');
      folder().click();
      flushSync();
      expect(names()).toEqual(['Step 1', 'Lines', 'Step 2', 'Step 3', 'Step 4']);
      expect(folder().getAttribute('aria-expanded')).toBe('true');
      expect(target.querySelectorAll('.history-bar__tray')).toHaveLength(1);
      folder().click();
      flushSync();
      expect(names()).toEqual(['Step 1', 'Lines', 'Step 4']);
    });

    it('is faint only behind the marker, and says how many of its steps are made', () => {
      const said = (): string =>
        document.getElementById(folder().getAttribute('aria-describedby') ?? '')?.textContent ?? '';
      expect(folder().hasAttribute('data-faint')).toBe(false);
      expect(said()).toContain('1 of 2');
      bar.marker = 1;
      flushSync();
      expect(folder().hasAttribute('data-faint')).toBe(true);
      expect(said()).not.toContain('of 2');
    });

    it('shows that a step hidden in it failed, is lit or chosen', () => {
      askMenu();
      pick('Select changes');
      expect(folder().hasAttribute('data-chosen')).toBe(true);
      bar.steps = [
        step(1),
        step(2, { folder: 9, failed: true, lit: true }),
        step(3, { folder: 9 }),
      ];
      flushSync();
      expect(folder().hasAttribute('data-failed')).toBe(true);
      expect(folder().hasAttribute('data-lit')).toBe(true);
    });

    it('is reached by the arrows between the steps', () => {
      chips()[0]?.focus();
      chips()[0]?.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true }));
      flushSync();
      expect(document.activeElement).toBe(folder());
    });

    it('does by its menu what that says', () => {
      askMenu();
      expect(
        [...target.querySelectorAll('[role="menuitem"]')].map((entry) => entry.textContent.trim()),
      ).toEqual([
        'Unfold changes',
        expect.stringContaining('Rename'),
        'Ungroup',
        'Select changes',
        'Marker here',
      ]);
      pick('Marker here');
      expect(sought).toEqual([[3, false]]);
      askMenu();
      pick('Ungroup');
      expect(told).toEqual(['ungroup 9']);
    });

    // The field of a name, by F2 on a step and on a folder.
    async function name(tile: HTMLButtonElement, typed: string, key: string): Promise<void> {
      tile.focus();
      tile.dispatchEvent(new KeyboardEvent('keydown', { key: 'F2', bubbles: true }));
      await vi.advanceTimersByTimeAsync(0);
      flushSync();
      const field = target.querySelector<HTMLInputElement>('.history-bar__name input');
      if (field === null) {
        throw new Error('no field');
      }
      expect(document.activeElement).toBe(field);
      field.value = typed;
      field.dispatchEvent(new Event('input', { bubbles: true }));
      field.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }));
      await vi.advanceTimersByTimeAsync(0);
      flushSync();
    }

    it('takes a name by Enter and not by Escape, and gives the keys back to the tile', async () => {
      await name(folder(), 'Items', 'Enter');
      expect(told).toEqual(['name folder 9 "Items"']);
      expect(target.querySelector('.history-bar__name')).toBeNull();
      expect(document.activeElement).toBe(folder());
      const first = chips()[0];
      if (first === undefined) {
        throw new Error('no step');
      }
      await name(first, 'Corrected', 'Escape');
      expect(told).toEqual(['name folder 9 "Items"']);
      expect(target.querySelector('.history-bar__name')).toBeNull();
      await name(first, '', 'Enter');
      expect(told.at(-1)).toBe('name step 1 ""');
    });
  });
});
