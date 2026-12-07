// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The tabs of the open documents, row by row of their table (DocumentTab.svelte).

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import DocumentTab from './DocumentTab.svelte';

const NAME = 'invoice-2026-12.pdf';
const CLOSE = `Close ${NAME}`;
const START = 'Start page';
const OTHER = 'invoice-2026-11.pdf';

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let on = $state(true);
let mark = $state<string>();
let done: string[];

function tab(): HTMLElement {
  const found = target.querySelector<HTMLElement>('[role="tab"]');
  if (found === null) {
    throw new Error('no tab');
  }
  return found;
}

const button = (name: string): HTMLButtonElement | null =>
  target.querySelector<HTMLButtonElement>(`button[aria-label="${name}"]`);

// What the row measures itself with; jsdom has none, and lays out nothing.
const measured: (() => void)[] = [];

beforeEach(() => {
  measured.length = 0;
  // Nor does it capture a pointer.
  HTMLElement.prototype.setPointerCapture = (): void => undefined;
  vi.stubGlobal(
    'ResizeObserver',
    class {
      constructor(callback: () => void) {
        measured.push(callback);
      }
      observe(): void {
        // Nothing is laid out to watch.
      }
      disconnect(): void {
        // Nothing is watched.
      }
    },
  );
  on = true;
  mark = undefined;
  done = [];
  target = document.createElement('div');
  document.body.append(target);
  component = mount(DocumentTab, {
    target,
    props: {
      get tabs() {
        return [
          { key: 1, name: NAME, hint: NAME, on, mark, closeLabel: CLOSE },
          { key: 2, name: OTHER, hint: OTHER, on: false, closeLabel: `Close ${OTHER}` },
        ];
      },
      label: 'Open files',
      startLabel: START,
      startHint: 'Shows the start page.',
      moreLabel: (count: number) => `${String(count)} more`,
      moreHint: 'Show the tabs that do not fit in the bar',
      menuOf: (key: string | number) => [
        { kind: 'item' as const, id: `close ${String(key)}`, label: 'Close', disabled: false },
      ],
      onmenu: (key: string | number, choice: unknown) =>
        done.push(`menu ${String(key)} ${String(choice)}`),
      onmove: (key: string | number, place: number) =>
        done.push(`move ${String(key)} ${String(place)}`),
      onselect: (key: string | number) => done.push(key === 1 ? 'select' : `select ${String(key)}`),
      onclose: (key: string | number) => done.push(key === 1 ? 'close' : `close ${String(key)}`),
      onstart: () => done.push('start'),
    },
  });
  flushSync();
});

afterEach(() => {
  vi.unstubAllGlobals();
  if (component !== undefined) {
    void unmount(component);
    component = undefined;
  }
  target.remove();
});

describe('DocumentTab', () => {
  it('shows a mark after the name where its owner gives one, hidden from assistive technology', () => {
    expect(target.querySelector('.document-tab__mark')).toBeNull();
    mark = '•';
    flushSync();
    const shown = target.querySelector('.document-tab__mark');
    expect(shown?.textContent).toBe('•');
    expect(shown?.getAttribute('aria-hidden')).toBe('true');
  });

  it('names the document, and is chosen while it is seen', () => {
    expect(tab().textContent).toContain(NAME);
    expect(tab().getAttribute('aria-selected')).toBe('true');
    on = false;
    flushSync();
    expect(tab().getAttribute('aria-selected')).toBe('false');
  });

  it('shows the document on a click, Enter or Space', () => {
    tab().click();
    tab().dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
    tab().dispatchEvent(new KeyboardEvent('keydown', { key: ' ', bubbles: true }));
    expect(done).toEqual(['select', 'select', 'select']);
  });

  it('closes the document by its × without showing it first', () => {
    button(CLOSE)?.click();
    expect(done).toEqual(['close']);
  });

  it('closes the document by Delete on the tab', () => {
    tab().dispatchEvent(new KeyboardEvent('keydown', { key: 'Delete', bubbles: true }));
    expect(done).toEqual(['close']);
  });

  it('closes the document by a click of the middle button', () => {
    tab().dispatchEvent(new MouseEvent('auxclick', { button: 1, bubbles: true }));
    tab().dispatchEvent(new MouseEvent('auxclick', { button: 2, bubbles: true }));
    expect(done).toEqual(['close']);
  });

  it('shows its × while it is on, and hides it otherwise until it is lit', () => {
    const shown = (): boolean =>
      target
        .querySelector('.document-tab__close')
        ?.classList.contains('document-tab__close--shown') === true;
    expect(shown()).toBe(true);
    on = false;
    flushSync();
    expect(shown()).toBe(false);
  });

  it('draws a tab for each document, and lets only the one on take the focus by Tab', () => {
    const all = [...target.querySelectorAll<HTMLElement>('[role="tab"]')];
    expect(all.map((each) => each.textContent.trim())).toEqual([NAME, OTHER]);
    expect(all.map((each) => each.tabIndex)).toEqual([0, -1]);
  });

  it('shows the next tab by ArrowRight and the first again by Home', () => {
    tab().dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true }));
    tab().dispatchEvent(new KeyboardEvent('keydown', { key: 'Home', bubbles: true }));
    expect(done).toEqual(['select 2', 'select']);
  });

  it('opens the menu of a tab by a right click, and reports the entry chosen', () => {
    const second = [...target.querySelectorAll<HTMLElement>('[role="tab"]')][1];
    second?.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }));
    flushSync();
    const entry = document.querySelector<HTMLElement>('[role="menuitem"]');
    expect(entry?.textContent).toContain('Close');
    entry?.click();
    flushSync();
    expect(done).toEqual(['menu 2 close 2']);
  });

  it('opens the menu of a tab by the context key as well', () => {
    tab().dispatchEvent(new KeyboardEvent('keydown', { key: 'ContextMenu', bubbles: true }));
    flushSync();
    expect(document.querySelector('[role="menuitem"]')).not.toBeNull();
  });

  it('moves a tab dragged past the next one there, and chooses none', () => {
    for (const each of target.querySelectorAll<HTMLElement>('[role="tab"]')) {
      Object.defineProperty(each, 'offsetWidth', { value: 100 });
    }
    const bar = target.querySelector('.document-tabs');
    if (bar !== null) {
      Object.defineProperty(bar, 'clientWidth', { value: 1000 });
    }
    for (const measure of measured) {
      measure();
    }
    flushSync();
    tab().dispatchEvent(new PointerEvent('pointerdown', { button: 0, clientX: 10, bubbles: true }));
    tab().dispatchEvent(
      new PointerEvent('pointermove', { clientX: 130, buttons: 1, bubbles: true }),
    );
    flushSync();
    tab().dispatchEvent(new PointerEvent('pointerup', { clientX: 130, bubbles: true }));
    tab().click();
    flushSync();
    expect(done).toEqual(['move 1 1']);
  });

  it('puts a dragged tab back on Escape', () => {
    tab().dispatchEvent(new PointerEvent('pointerdown', { button: 0, clientX: 10, bubbles: true }));
    tab().dispatchEvent(
      new PointerEvent('pointermove', { clientX: 130, buttons: 1, bubbles: true }),
    );
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
    tab().dispatchEvent(new PointerEvent('pointerup', { clientX: 130, bubbles: true }));
    flushSync();
    expect(done).toEqual([]);
  });

  it('ends a drag whose press was lost, and moves nothing', () => {
    tab().dispatchEvent(new PointerEvent('pointerdown', { button: 0, clientX: 10, bubbles: true }));
    tab().dispatchEvent(
      new PointerEvent('pointermove', { clientX: 130, buttons: 0, bubbles: true }),
    );
    tab().dispatchEvent(new PointerEvent('pointerup', { clientX: 130, bubbles: true }));
    flushSync();
    expect(done).toEqual([]);
  });

  it('chooses a tab again on the next press, though no click followed the drag', () => {
    tab().dispatchEvent(new PointerEvent('pointerdown', { button: 0, clientX: 10, bubbles: true }));
    tab().dispatchEvent(
      new PointerEvent('pointermove', { clientX: 130, buttons: 1, bubbles: true }),
    );
    tab().dispatchEvent(new PointerEvent('pointerup', { clientX: 130, bubbles: true }));
    done.length = 0;
    tab().dispatchEvent(new PointerEvent('pointerdown', { button: 0, clientX: 10, bubbles: true }));
    tab().dispatchEvent(new PointerEvent('pointerup', { clientX: 10, bubbles: true }));
    tab().click();
    flushSync();
    expect(done).toEqual(['select']);
  });

  it('opens the start page by "+"', () => {
    button(START)?.click();
    expect(done).toEqual(['start']);
  });
});
