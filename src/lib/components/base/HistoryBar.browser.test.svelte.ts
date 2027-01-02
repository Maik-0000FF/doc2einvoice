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
import { commands, page, userEvent } from 'vitest/browser';

import { MAC_OS } from './actions.ts';
import HistoryBar from './HistoryBar.svelte';
import type { HistoryFolderShown, HistoryStepShown, HistoryTexts } from './history-bar.ts';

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

const STEPS: readonly HistoryStepShown[] = [1, 2, 3].map((id) => ({
  id,
  icon: CircleDot,
  hint: { name: `Step ${String(id)}`, text: '' },
  struck: false,
  failed: false,
  lit: false,
  folder: null,
}));

// The measures of the model: 16 before the first step, a step every 32, a
// gap of 4 between two; the middle of the bar, 44 high.
const GUTTER = 16;
const PITCH = 32;
const GAP = 4;
const MIDDLE = 22;
const STRIP = '.history-bar__steps';

/** The middle of the first step, as it stands within the steps now. */
function firstStep(): { x: number; y: number } {
  const strip = document.querySelector(STRIP)?.getBoundingClientRect();
  const step = document.querySelector('[data-control="step"]')?.getBoundingClientRect();
  if (strip === undefined || step === undefined) {
    throw new Error('no step drawn');
  }
  return {
    x: step.left - strip.left + step.width / 2,
    y: step.top - strip.top + step.height / 2,
  };
}

/** Where the marker stands in a slot between two steps, or at the end. */
const slotX = (slot: number): number =>
  slot >= STEPS.length ? GUTTER + slot * PITCH + 6 : GUTTER + slot * PITCH - GAP / 2;

let target: HTMLElement;
let component: ReturnType<typeof mount>;
let sought: [number, boolean][];
let reordered: [number, number, boolean][];
let marker = $state(0);
// The steps and the folders drawn, and the folder each step dragged went into.
let shownSteps = $state.raw<readonly HistoryStepShown[]>(STEPS);
let shownFolders = $state.raw<readonly HistoryFolderShown[]>([]);
let into: (number | null)[];
let named: string[];
// Whether the steps drawn follow what is asked of them.
let follows: boolean;

beforeEach(() => {
  sought = [];
  reordered = [];
  into = [];
  named = [];
  follows = false;
  shownSteps = STEPS;
  shownFolders = [];
  marker = STEPS.length;
  target = document.createElement('div');
  // As wide as the page of the tests, the steps all in view.
  target.style.width = '400px';
  document.body.append(target);
  component = mount(HistoryBar, {
    target,
    props: {
      get steps() {
        return shownSteps;
      },
      get marker() {
        return marker;
      },
      get folders() {
        return shownFolders;
      },
      texts: TEXTS,
      say: (key: string) => key,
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
      onreorder: (id: number, slot: number, before: boolean, folder: number | null) => {
        reordered.push([id, slot, before]);
        into.push(folder);
        // The draft follows, as the core answers: the step at its new place.
        if (follows) {
          const at = shownSteps.findIndex((step) => step.id === id);
          const step = shownSteps[at];
          if (step !== undefined) {
            const others = shownSteps.filter((each) => each !== step);
            const to = slot > at ? slot - 1 : slot;
            const rest = at < marker ? marker - 1 : marker;
            shownSteps = [...others.slice(0, to), { ...step, folder }, ...others.slice(to)];
            marker = to < rest || (to === rest && before) ? rest + 1 : rest;
          }
        }
        return Promise.resolve();
      },
      onrename: (_: unknown, name: string) => {
        named.push(name);
        return Promise.resolve(true);
      },
      onungroup: () => undefined,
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
    await commands.pointerDrag(STRIP, firstStep(), [{ x: slotX(3), y: MIDDLE }]);
    // A busy engine may hand the page the last events of the drag only after
    // the command came back: it is waited for.
    await expect.poll(() => reordered).toEqual([[1, 3, false]]);
    // Pressed at the middle of the step as it stands now: the steps may have
    // scrolled since.
    const again = firstStep();
    await commands.pointerDrag(STRIP, again, [{ x: again.x + 3, y: again.y }]);
    await expect
      .poll(() => document.querySelector('[data-control="step"][aria-pressed="true"]'))
      .not.toBeNull();
    expect(reordered).toHaveLength(1);
  });

  it('puts a step where it is let go, though the last move told of lies before it', async () => {
    await commands.pointerDrag(STRIP, firstStep(), [{ x: slotX(2), y: MIDDLE }], 1, false, true);
    // The drag is under way before it is let go elsewhere.
    await expect.poll(() => document.querySelector('[data-dragged]')).not.toBeNull();
    const strip = document.querySelector(STRIP)?.getBoundingClientRect();
    window.dispatchEvent(
      new PointerEvent('pointerup', {
        clientX: (strip?.left ?? 0) + slotX(3),
        clientY: (strip?.top ?? 0) + MIDDLE,
        bubbles: true,
      }),
    );
    await commands.pointerRelease();
    expect(reordered).toEqual([[1, 3, false]]);
  });

  it('drops nothing, and puts the marker back, where the system takes a drag', async () => {
    await commands.pointerDrag(STRIP, firstStep(), [{ x: slotX(3), y: MIDDLE }], 1, false, true);
    await expect.poll(() => document.querySelector('[data-dragged]')).not.toBeNull();
    window.dispatchEvent(new PointerEvent('pointercancel', { bubbles: true }));
    await commands.pointerRelease();
    expect(reordered).toEqual([]);
    expect(document.querySelector('[data-dragged]')).toBeNull();

    await commands.pointerDrag(
      STRIP,
      { x: slotX(3), y: MIDDLE },
      [{ x: slotX(1), y: MIDDLE }],
      1,
      false,
      true,
    );
    await expect.poll(() => marker).toBe(1);
    document
      .querySelector('.history-bar__handle')
      ?.dispatchEvent(new PointerEvent('pointercancel', { bubbles: true }));
    await commands.pointerRelease();
    await expect.poll(() => sought.at(-1)).toEqual([3, false]);
  });
});

// Folders at the measures of the style, as wide as their names.
//
// | What happens                                  | Expected                               |
// | --------------------------------------------- | -------------------------------------- |
// | a folder drawn                                | as wide as its name, the steps after   |
// |                                               | it clear of it; a long name cut        |
// | opened                                        | its ground under it and its steps      |
// | a step dragged onto its open tile, past its   | into it; outside; before it            |
// | ground, onto it folded                        |                                        |
// | named by its menu                             | the field within the bar, the keys in  |
// |                                               | it, over the tile                      |
describe('folders in a browser', () => {
  const box = (selector: string, at = 0): DOMRect => {
    const found = document.querySelectorAll(selector)[at];
    if (found === undefined) {
      throw new Error(`nothing at ${selector}`);
    }
    return found.getBoundingClientRect();
  };
  const WIDTH = 800;
  const HEIGHT = 300;
  const FOLDER = '[data-control="folder"]';
  const STEP = '[data-control="step"]';
  const settled = async (): Promise<void> => {
    await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
    flushSync();
  };
  /** The place of a point of the page within the steps. */
  const within = (x: number): { x: number; y: number } => ({ x: x - box(STRIP).left, y: MIDDLE });
  const middle = (rect: DOMRect): number => rect.left + rect.width / 2;

  beforeEach(async () => {
    // Room for the title, the transport and every tile, none scrolled.
    await page.viewport(WIDTH, HEIGHT);
    target.style.width = `${String(WIDTH)}px`;
    shownSteps = STEPS.map((step) => ({ ...step, folder: step.id === 1 ? null : 9 }));
    shownFolders = [{ id: 9, name: 'Lines', parent: null }];
    await settled();
  });

  async function open(): Promise<void> {
    document.querySelector<HTMLButtonElement>(FOLDER)?.click();
    await settled();
  }

  it('is as wide as its name asks for, and cuts a long one', async () => {
    const short = box(FOLDER).width;
    expect(box(FOLDER).left).toBe(box(STEP).right + GAP);
    expect(box(FOLDER).height).toBe(box(STEP).height);
    shownFolders = [{ id: 9, name: 'All the lines of the invoice put right', parent: null }];
    await settled();
    const long = box(FOLDER).width;
    expect(long).toBeGreaterThan(short);
    shownFolders = [
      { id: 9, name: 'All the lines of the invoice put right '.repeat(5), parent: null },
    ];
    await settled();
    expect(box(FOLDER).width).toBeCloseTo(long);
  });

  it('lays its ground under its tile and its steps, and nothing over another', async () => {
    await open();
    const tray = box('.history-bar__tray');
    expect(tray.left).toBeLessThan(box(FOLDER).left);
    expect(box(STEP, 1).left).toBeCloseTo(box(FOLDER).right + GAP);
    expect(tray.right).toBeCloseTo(box(STEP, 2).right + GAP);
    expect(tray.top).toBeGreaterThanOrEqual(box('.history-bar').top);
    expect(tray.bottom).toBeLessThanOrEqual(box('.history-bar').bottom);
    expect(box('.history-bar__marker').left).toBeGreaterThanOrEqual(tray.right);
  });

  it('takes a step dragged onto it where it is open, and lets one out past its ground', async () => {
    const onto = (from: DOMRect, to: number): Promise<void> =>
      commands.pointerDrag(STRIP, within(middle(from)), [within(to)]);
    await onto(box(STEP), middle(box(FOLDER)) + 20);
    // Folded, it goes before it, where it is.
    expect(reordered).toEqual([]);
    await open();
    await onto(box(STEP), middle(box(FOLDER)));
    expect(reordered.at(-1)).toEqual([1, 1, true]);
    expect(into.at(-1)).toBe(9);
    await onto(box(STEP, 2), box('.history-bar__tray').right + 4);
    expect(reordered.at(-1)).toEqual([3, 3, true]);
    expect(into.at(-1)).toBeNull();
  });

  // Step 1 by the keys through the open folder to the end and back: each place
  // in turn, the keys on it all the way.
  it('lets a step be moved through it by the keys, the focus staying on it', async () => {
    follows = true;
    await open();
    document.querySelector<HTMLButtonElement>(STEP)?.focus();
    const trace = async (key: string, times: number): Promise<string[]> => {
      const seen: string[] = [];
      for (let time = 0; time < times; time += 1) {
        await userEvent.keyboard(`{Alt>}{${key}}{/Alt}`);
        await settled();
        expect(document.activeElement?.getAttribute('aria-label')).toBe('Step 1');
        const at = shownSteps.findIndex((step) => step.id === 1);
        seen.push(
          `${String(at)} ${String(shownSteps[at]?.folder)} ${at < marker ? 'made' : 'not'}`,
        );
      }
      return seen;
    };
    expect(await trace('ArrowRight', 6)).toEqual([
      '0 9 made',
      '1 9 made',
      '2 9 made',
      '2 null made',
      '2 null not',
      '2 null not',
    ]);
    expect(await trace('ArrowLeft', 6)).toEqual([
      '2 null made',
      '2 9 made',
      '1 9 made',
      '0 9 made',
      '0 null made',
      '0 null made',
    ]);
  });

  it('lets steps be chosen by the keys with Ctrl and Shift, once each', async () => {
    await open();
    // Command on macOS, which an engine of the tests names as its system.
    const TOGGLE = MAC_OS ? 'Meta' : 'Control';
    const chosen = (): (string | null)[] =>
      [...document.querySelectorAll(`${STEP}[aria-pressed="true"]`)].map((each) =>
        each.getAttribute('aria-label'),
      );
    document.querySelector<HTMLButtonElement>(STEP)?.focus();
    await userEvent.keyboard(`{${TOGGLE}>}{Enter}{/${TOGGLE}}`);
    expect(chosen()).toEqual(['Step 1']);
    document.querySelectorAll<HTMLButtonElement>(STEP)[2]?.focus();
    await userEvent.keyboard('{Shift>} {/Shift}');
    await settled();
    expect(chosen()).toEqual(['Step 1', 'Step 2', 'Step 3']);
    await userEvent.keyboard(`{${TOGGLE}>} {/${TOGGLE}}`);
    await settled();
    expect(chosen()).toEqual(['Step 1', 'Step 2']);
  });

  // The marker between the two steps of the folder, folded.
  it('keeps the marker hidden in it by a press, and by a drag there and back', async () => {
    marker = 2;
    await settled();
    const at = within(middle(box('.history-bar__marker')));
    await commands.pointerDrag(STRIP, at, []);
    expect(marker).toBe(2);
    await commands.pointerDrag(STRIP, at, [{ ...at, x: at.x + 1 }]);
    expect(marker).toBe(2);
    await commands.pointerDrag(STRIP, at, [within(box(STEP).left - 5), at]);
    expect(marker).toBe(2);
    expect(sought.at(-1)).toEqual([2, false]);
    await commands.pointerDrag(STRIP, at, [within(box(STEP).left - 5)]);
    expect(marker).toBe(0);
  });

  it('is named in a field over it within the bar, asked for by its menu', async () => {
    document.querySelector(FOLDER)?.dispatchEvent(
      new MouseEvent('contextmenu', {
        bubbles: true,
        cancelable: true,
        clientX: middle(box(FOLDER)),
        clientY: box(FOLDER).top + 5,
      }),
    );
    flushSync();
    [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')]
      .find((entry) => entry.textContent.includes('Rename'))
      ?.click();
    await settled();
    await settled();
    const field = document.querySelector<HTMLInputElement>('.history-bar__name input');
    expect(document.activeElement).toBe(field);
    expect(field?.value).toBe('Lines');
    const bar = box('.history-bar');
    const at = box('.history-bar__name');
    expect(Math.abs(at.left - box(FOLDER).left)).toBeLessThanOrEqual(1);
    expect(at.right).toBeLessThanOrEqual(bar.right);
    expect(at.top).toBeGreaterThanOrEqual(bar.top);
    expect(at.bottom).toBeLessThanOrEqual(bar.bottom);
    await userEvent.keyboard('Items{Enter}');
    await settled();
    expect(named).toEqual(['Items']);
    expect(document.querySelector('.history-bar__name')).toBeNull();
    expect(document.activeElement).toBe(document.querySelector(FOLDER));
  });
});
