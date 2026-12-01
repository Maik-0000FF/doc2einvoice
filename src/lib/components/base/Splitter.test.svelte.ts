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

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import Splitter from './Splitter.svelte';

/** The grid: 1012 pixels from 0, of which the gutter takes 12. */
const GRID = 1012;
const GUTTER = 12;

let grid: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let shares: number[];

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
    new PointerEvent(type, { clientX, button: 0, pointerId: 1, bubbles: true, cancelable: true }),
  );
  flushSync();
}

beforeEach(() => {
  shares = [];
  grid = document.createElement('div');
  document.body.append(grid);
  vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (
    this: HTMLElement,
  ) {
    return box(this === grid ? GRID : GUTTER);
  });
  HTMLElement.prototype.setPointerCapture = (): void => undefined;
  // One frame passes at once.
  vi.stubGlobal('requestAnimationFrame', (call: FrameRequestCallback) => {
    call(0);
    return 1;
  });
  component = mount(Splitter, {
    target: grid,
    props: {
      label: 'Width',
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

  it('follows the pointer, and goes back on Escape', () => {
    pointer('pointerdown', 406);
    expect(separator().hasAttribute('data-dragging')).toBe(true);
    pointer('pointermove', 506);
    expect(shares.at(-1)).toBeCloseTo(0.5);
    press('Escape');
    expect(shares.at(-1)).toBeCloseTo(0.4);
    expect(separator().hasAttribute('data-dragging')).toBe(false);
  });

  it('stays where it was let go', () => {
    pointer('pointerdown', 406);
    pointer('pointermove', 306);
    pointer('pointerup', 306);
    expect(shares.at(-1)).toBeCloseTo(0.3);
    expect(separator().hasAttribute('data-dragging')).toBe(false);
  });

  it('goes back to where it started on a double click', () => {
    press('End');
    separator().dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
    flushSync();
    expect(shares.at(-1)).toBeCloseTo(0.4);
  });
});
