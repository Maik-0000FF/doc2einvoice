// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The tabs of the open documents, row by row of their table (DocumentTab.svelte).

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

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

beforeEach(() => {
  on = true;
  mark = undefined;
  done = [];
  target = document.createElement('div');
  document.body.append(target);
  component = mount(DocumentTab<number>, {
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
      onselect: (key: number) => done.push(key === 1 ? 'select' : `select ${String(key)}`),
      onclose: (key: number) => done.push(key === 1 ? 'close' : `close ${String(key)}`),
      onstart: () => done.push('start'),
    },
  });
  flushSync();
});

afterEach(() => {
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

  it('opens the start page by "+"', () => {
    button(START)?.click();
    expect(done).toEqual(['start']);
  });
});
