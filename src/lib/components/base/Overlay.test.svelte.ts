// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What closes a box over the content (closeOnLeave in overlay.ts), with real
// elements, row by row of its table, and whether the box is in the document.

import { createRawSnippet, flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { type Closing, closeOnLeave } from './overlay.ts';
import Overlay from './Overlay.svelte';
import { BAR_CLASS } from './scroll-area.ts';

let around: HTMLElement;
let inside: HTMLButtonElement;
let beside: HTMLButtonElement;
let closings: Closing['why'][];
let backs: boolean[];
let stop: () => void;

function record(closing: Closing): void {
  closings.push(closing.why);
  backs.push(closing.back);
}

function key(on: HTMLElement, init: KeyboardEventInit): KeyboardEvent {
  const event = new KeyboardEvent('keydown', { bubbles: true, cancelable: true, ...init });
  on.dispatchEvent(event);
  return event;
}

function watch(escape: boolean): void {
  stop = closeOnLeave(around, record, escape);
}

describe('closeOnLeave', () => {
  beforeEach(() => {
    closings = [];
    backs = [];
    around = document.createElement('div');
    inside = document.createElement('button');
    beside = document.createElement('button');
    around.append(inside);
    document.body.append(around, beside);
    inside.focus();
  });

  afterEach(() => {
    stop();
    around.remove();
    beside.remove();
  });

  it('closes on a press beside, the focus not back', () => {
    watch(true);
    beside.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }));
    expect(closings).toEqual(['beside']);
    expect(backs).toEqual([false]);
  });

  it('stays open on a press inside', () => {
    watch(true);
    inside.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }));
    expect(closings).toEqual([]);
  });

  it('closes when the window loses the focus', () => {
    watch(true);
    window.dispatchEvent(new FocusEvent('blur'));
    expect(closings).toEqual(['blur']);
  });

  it('takes the focus going to no element as the window losing it, after the turn', async () => {
    watch(true);
    inside.blur();
    expect(closings).toEqual([]);
    await Promise.resolve();
    expect(closings).toEqual(['blur']);
    expect(backs).toEqual([false]);
  });

  it('stays open where the focus is back inside after the turn, as after a redraw', async () => {
    const other = document.createElement('button');
    around.append(other);
    watch(true);
    inside.blur();
    other.focus();
    await Promise.resolve();
    expect(closings).toEqual([]);
  });

  it('closes as the focus going beside where it went on to an element in the same turn', async () => {
    watch(true);
    inside.blur();
    beside.focus();
    await Promise.resolve();
    expect(closings).toEqual(['focus-left']);
    expect(backs).toEqual([false]);
  });

  it('takes a leave for no element as the window losing the focus where it has none', async () => {
    const hasFocus = vi.spyOn(document, 'hasFocus').mockReturnValue(false);
    watch(true);
    inside.dispatchEvent(new FocusEvent('focusout', { bubbles: true, relatedTarget: null }));
    await Promise.resolve();
    hasFocus.mockRestore();
    expect(closings).toEqual(['blur']);
  });

  it('closes nothing after the stop, also for a leave in the same turn', async () => {
    watch(true);
    inside.blur();
    stop();
    stop = () => undefined;
    await Promise.resolve();
    expect(closings).toEqual([]);
  });

  it('closes when the focus goes beside', () => {
    watch(true);
    beside.focus();
    expect(closings).toEqual(['focus-left']);
  });

  it('stays open while the focus moves inside', () => {
    const other = document.createElement('button');
    around.append(other);
    watch(true);
    other.focus();
    expect(closings).toEqual([]);
  });

  it('closes on Escape with the focus back, and keeps the key from going further', () => {
    watch(true);
    let further = false;
    document.body.addEventListener('keydown', () => (further = true), { once: true });
    const event = key(inside, { key: 'Escape' });
    expect(closings).toEqual(['escape']);
    expect(backs).toEqual([true]);
    expect(event.defaultPrevented).toBe(true);
    expect(further).toBe(false);
  });

  it('leaves an Escape already taken', () => {
    inside.addEventListener('keydown', (event) => {
      event.preventDefault();
    });
    watch(true);
    key(inside, { key: 'Escape' });
    expect(closings).toEqual([]);
  });

  it('leaves Escape to the owner where told', () => {
    watch(false);
    const event = key(inside, { key: 'Escape' });
    expect(closings).toEqual([]);
    expect(event.defaultPrevented).toBe(false);
  });

  it.each([{ ctrlKey: true }, { metaKey: true }, { altKey: true }, { shiftKey: true }])(
    'leaves Escape with a modifier %o',
    (modifier) => {
      watch(true);
      key(inside, { key: 'Escape', ...modifier });
      expect(closings).toEqual([]);
    },
  );

  it('leaves any other key', () => {
    watch(true);
    key(inside, { key: 'a' });
    expect(closings).toEqual([]);
  });

  it('watches nothing once stopped', () => {
    watch(true);
    stop();
    beside.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }));
    window.dispatchEvent(new FocusEvent('blur'));
    key(inside, { key: 'Escape' });
    beside.focus();
    expect(closings).toEqual([]);
  });
});

describe('Overlay', () => {
  const content = createRawSnippet(() => ({ render: () => '<span>Help</span>' }));
  let target: HTMLElement;
  let component: ReturnType<typeof mount> | undefined;

  function box(): HTMLElement | null {
    return target.querySelector<HTMLElement>('[role="dialog"]');
  }

  // The frame around the content, which stands in the window and is cut.
  function frame(): HTMLElement | null {
    return box()?.parentElement ?? null;
  }

  function show(
    open: boolean,
    keep: boolean,
    kind: 'menu' | 'popover' | 'tooltip' = 'popover',
  ): void {
    target = document.createElement('div');
    document.body.append(target);
    component = mount(Overlay, {
      target,
      props: { kind, open, keep, anchor: target, role: 'dialog', children: content },
    });
    flushSync();
  }

  afterEach(() => {
    if (component !== undefined) {
      void unmount(component);
    }
    target.remove();
  });

  it('is not in the document while closed', () => {
    show(false, false);
    expect(box()).toBeNull();
  });

  it('stays in the document while closed where kept, unseen', () => {
    show(false, true);
    expect(frame()?.classList.contains('overlay--shown')).toBe(false);
    expect(frame()?.classList.contains('overlay--open')).toBe(false);
  });

  it('puts the bar of what scrolls in the frame, which moves with it', () => {
    show(true, false);
    const bar = frame()?.querySelector(`.${BAR_CLASS}`);
    expect(bar?.parentElement?.classList.contains('overlay')).toBe(true);
  });

  it('gives a hint no bar', () => {
    show(true, false, 'tooltip');
    expect(frame()?.querySelector(`.${BAR_CLASS}`)).toBeNull();
  });

  it('is placed and shown when open', () => {
    show(true, false);
    expect(frame()?.classList.contains('overlay--shown')).toBe(true);
    expect(frame()?.style.top).not.toBe('');
  });

  describe('when a size changes while it is open', () => {
    // Each watcher made, with what it watches; the area that scrolls in the
    // box makes watchers of its own, so the one of the box is found by what
    // it watches: the box and its anchor, nothing else.
    interface Watcher {
      readonly report: () => void;
      readonly watched: Element[];
      connected: boolean;
    }
    let watchers: Watcher[];

    beforeEach(() => {
      watchers = [];
      vi.stubGlobal(
        'ResizeObserver',
        class {
          private readonly watcher: Watcher;
          constructor(report: () => void) {
            this.watcher = { report, watched: [], connected: true };
            watchers.push(this.watcher);
          }
          observe(element: Element): void {
            this.watcher.watched.push(element);
          }
          disconnect(): void {
            this.watcher.connected = false;
          }
        },
      );
    });

    afterEach(() => {
      vi.unstubAllGlobals();
    });

    function ofTheBox(): Watcher {
      const found = watchers.find(
        (watcher) =>
          watcher.watched.length === 2 &&
          watcher.watched[0] === frame() &&
          watcher.watched[1] === target,
      );
      if (found === undefined) {
        throw new Error('nothing watches just the box and its anchor');
      }
      return found;
    }

    function anchorAt(top: number): void {
      target.getBoundingClientRect = () => new DOMRect(10, top, 50, 20);
    }

    it('watches the box and its anchor, and places the box again', () => {
      show(true, false);
      expect(ofTheBox().connected).toBe(true);
      anchorAt(200);
      ofTheBox().report();
      flushSync();
      expect(frame()?.style.top).toBe('220px');
    });

    it('is placed again when the page scrolls, not when its own content does', () => {
      show(true, false);
      anchorAt(200);
      box()?.dispatchEvent(new Event('scroll'));
      flushSync();
      expect(frame()?.style.top).not.toBe('220px');
      document.dispatchEvent(new Event('scroll'));
      flushSync();
      expect(frame()?.style.top).toBe('220px');
    });

    it('keeps where its content was scrolled to while it is placed again', () => {
      show(true, false);
      const content = box();
      if (content === null) {
        throw new Error('no box');
      }
      // The document of the tests does not scroll; the place is kept by hand,
      // and lost as a browser loses it once nothing is cut.
      let scrolled = 120;
      Object.defineProperty(content, 'scrollTop', {
        get: () => scrolled,
        set: (value: number) => {
          scrolled = value;
        },
      });
      const frameOf = frame();
      if (frameOf === null) {
        throw new Error('no frame');
      }
      Object.defineProperty(frameOf, 'offsetHeight', {
        get: () => {
          scrolled = 0;
          return 100;
        },
      });
      ofTheBox().report();
      expect(scrolled).toBe(120);
    });

    it('cuts a box that fits nowhere to the room on its side, and no more once it fits', () => {
      show(true, false);
      const shown = frame();
      if (shown === null) {
        throw new Error('no box');
      }
      anchorAt(20);
      let own = window.innerHeight * 2;
      Object.defineProperty(shown, 'offsetHeight', { get: () => own });
      ofTheBox().report();
      expect(shown.style.maxHeight).toBe(`${String(window.innerHeight - 40)}px`);
      own = 100;
      ofTheBox().report();
      expect(shown.style.maxHeight).toBe('');
    });

    it('never cuts a hint, which has no bar to scroll with', () => {
      show(true, false, 'tooltip');
      const shown = frame();
      if (shown === null) {
        throw new Error('no box');
      }
      anchorAt(20);
      Object.defineProperty(shown, 'offsetHeight', { get: () => window.innerHeight * 2 });
      ofTheBox().report();
      expect(shown.style.maxHeight).toBe('');
    });

    it('takes a last report of a change of size after it closed without failing', () => {
      show(true, false);
      const watcher = ofTheBox();
      if (component !== undefined) {
        void unmount(component);
        component = undefined;
      }
      flushSync();
      expect(() => {
        watcher.report();
      }).not.toThrow();
    });

    it('stops watching once closed', () => {
      show(true, false);
      const watcher = ofTheBox();
      if (component !== undefined) {
        void unmount(component);
        component = undefined;
      }
      flushSync();
      expect(watcher.connected).toBe(false);
    });
  });
});
