// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The splitter with a real element in a grid of a known width.
//
// | What happens                       | Expected                               |
// | ---------------------------------- | -------------------------------------- |
// | it is drawn                        | a focusable separator, its share named |
// | arrow keys, Home, End              | the share moves, within its bounds     |
// | dragged                            | follows the pointer, once a frame      |
// | Escape while dragged               | back to where the drag began           |
// | a double click                     | back to where it started               |
// | least widths given, then changed,  | its bounds measured anew, the grid of  |
// | then none given                    | the same width                         |

import { flushSync, mount, unmount, untrack } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, type MockInstance, vi } from 'vitest';

import { MAIN_BUTTON } from './pointer.ts';
import { SPLIT_SETTLE_MS } from './split.ts';
import Splitter from './Splitter.svelte';

/** The grid: 1012 pixels from 0, of which the gutter takes 12. */
const GRID = 1012;
const GUTTER = 12;

let grid: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
// The shares the splitter set, followed as the page follows them.
let shares = $state<number[]>([]);
// The least widths given to the splitter, none at first.
let given = $state<{ first: number; second: number }>();
let frames: FrameRequestCallback[];
// The shares the splitter reported as set.
let settled: number[] = [];
/** Where a double click puts the line. */
const HOME = 0.4;
// How the elements are measured, to make the grid narrower.
let measure: MockInstance<() => DOMRect> | undefined;
// What the grid reports when its size changes.
let watched: (() => void) | undefined;

/** Lets the frames asked for pass. */
function nextFrame(): void {
  for (const call of frames.splice(0)) {
    call(0);
  }
  flushSync();
}

function box(width: number): DOMRect {
  return {
    left: 0,
    top: 0,
    width,
    height: 100,
    right: width,
    bottom: 100,
    x: 0,
    y: 0,
    toJSON: () => ({}),
  };
}

function separator(): HTMLElement {
  const found = grid.querySelector<HTMLElement>('[role="separator"]');
  if (found === null) {
    throw new Error('no separator');
  }
  return found;
}

function press(key: string): void {
  separator().dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }));
  flushSync();
}

function pointer(type: string, clientX: number): void {
  separator().dispatchEvent(
    new PointerEvent(type, {
      clientX,
      button: MAIN_BUTTON,
      pointerId: 1,
      bubbles: true,
      cancelable: true,
    }),
  );
  flushSync();
}

beforeEach(() => {
  shares = [];
  given = undefined;
  settled = [];
  frames = [];
  grid = document.createElement('div');
  document.body.append(grid);
  measure = vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (
    this: HTMLElement,
  ) {
    return box(this === grid ? GRID : GUTTER);
  });
  HTMLElement.prototype.setPointerCapture = (): void => undefined;
  // A frame passes when the test says so, as in a window it passes later.
  vi.stubGlobal('requestAnimationFrame', (call: FrameRequestCallback) => {
    frames.push(call);
    return frames.length;
  });
  vi.stubGlobal('cancelAnimationFrame', (): void => undefined);
  vi.stubGlobal(
    'ResizeObserver',
    class {
      constructor(private readonly report: () => void) {
        watched = report;
      }
      observe(): void {
        // A window reports later, outside what the splitter follows.
        untrack(this.report);
      }
      disconnect(): void {
        // Nothing to let go of.
      }
    },
  );
  component = mount(Splitter, {
    target: grid,
    props: {
      label: 'Width',
      home: HOME,
      get least() {
        return given;
      },
      onsettle: (share: number) => {
        settled.push(share);
      },
      get share() {
        return shares.at(-1) ?? 0.4;
      },
      set share(value: number) {
        shares.push(value);
      },
    },
  });
  flushSync();
});

afterEach(() => {
  if (component !== undefined) {
    void unmount(component);
  }
  grid.remove();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe('Splitter', () => {
  it('is a separator the keyboard reaches, its share named', () => {
    const element = separator();
    expect(element.tabIndex).toBe(0);
    expect(element.getAttribute('aria-orientation')).toBe('vertical');
    expect(element.getAttribute('aria-valuenow')).toBe('40');
    expect(element.getAttribute('aria-label')).toBe('Width');
  });

  it('moves with the keys, within its bounds', () => {
    press('ArrowRight');
    expect(shares.at(-1)).toBeCloseTo(0.45);
    press('Home');
    expect(shares.at(-1)).toBeCloseTo(0.15);
    press('ArrowLeft');
    expect(shares.at(-1)).toBeCloseTo(0.15);
    press('End');
    expect(shares.at(-1)).toBeCloseTo(0.85);
  });

  it('names the share it can take as its bounds', () => {
    expect(separator().getAttribute('aria-valuemin')).toBe('15');
    expect(separator().getAttribute('aria-valuemax')).toBe('85');
  });

  it('names where the line stands as seen once the grid narrows, and keeps the share', () => {
    press('End');
    expect(separator().getAttribute('aria-valuenow')).toBe('85');
    // The grid narrows to 612 pixels: the form keeps its least width.
    measure?.mockImplementation(function (this: HTMLElement) {
      return box(this === grid ? 612 : GUTTER);
    });
    grid.style.setProperty('--split-min-second', '300px');
    watched?.();
    flushSync();
    expect(separator().getAttribute('aria-valuemax')).toBe('50');
    expect(separator().getAttribute('aria-valuenow')).toBe('50');
    expect(shares.at(-1)).toBeCloseTo(0.85);
  });

  it('follows the pointer once a frame, and goes back on Escape pressed anywhere', () => {
    pointer('pointerdown', 406);
    expect(separator().hasAttribute('data-dragging')).toBe(true);
    pointer('pointermove', 456);
    pointer('pointermove', 506);
    expect(shares).toEqual([]);
    nextFrame();
    expect(shares).toHaveLength(1);
    expect(shares.at(-1)).toBeCloseTo(0.5);
    document.body.dispatchEvent(
      new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }),
    );
    flushSync();
    expect(shares.at(-1)).toBeCloseTo(0.4);
    expect(separator().hasAttribute('data-dragging')).toBe(false);
    expect(settled).toEqual([]);
  });

  it('stays where it was let go', () => {
    pointer('pointerdown', 406);
    pointer('pointermove', 306);
    pointer('pointerup', 306);
    expect(shares.at(-1)).toBeCloseTo(0.3);
    expect(separator().hasAttribute('data-dragging')).toBe(false);
    expect(settled).toHaveLength(1);
    expect(settled[0]).toBeCloseTo(0.3);
  });

  it('reports a share set by keys once, a moment after the last key', () => {
    vi.useFakeTimers();
    press('ArrowRight');
    press('ArrowRight');
    expect(settled).toEqual([]);
    vi.advanceTimersByTime(SPLIT_SETTLE_MS);
    expect(settled).toHaveLength(1);
    expect(settled[0]).toBeCloseTo(0.5);
    vi.useRealTimers();
  });

  it('goes back to where it started on a double click', () => {
    press('End');
    separator().dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
    flushSync();
    expect(shares.at(-1)).toBeCloseTo(HOME);
    expect(settled.at(-1)).toBeCloseTo(HOME);
  });
});

describe('Splitter with least widths given', () => {
  it('measures its bounds anew when they change, though the grid keeps its width', () => {
    const free = separator().getAttribute('aria-valuemax');
    given = { first: 100, second: 600 };
    flushSync();
    expect(separator().getAttribute('aria-valuemax')).toBe('40');

    given = { first: 100, second: 300 };
    flushSync();
    expect(separator().getAttribute('aria-valuemax')).toBe('70');

    // None given any more: the bounds are those of the tokens again.
    given = undefined;
    flushSync();
    expect(separator().getAttribute('aria-valuemax')).toBe(free);
  });
});
