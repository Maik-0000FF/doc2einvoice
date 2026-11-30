// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The keys, the page field and the wheel of the view of the pages.
//
// | Done                                   | Where           | Then                          |
// | -------------------------------------- | --------------- | ----------------------------- |
// | Page Down, End, Page Up, Home          | the pages       | to the start of that page     |
// | Ctrl and +, then Ctrl and 0            | the pages       | one step larger, page width   |
// | Home                                   | the page field  | nothing scrolls               |
// | 2 and Enter                            | the page field  | to the start of page 2        |
// | 9 and Enter, of 3 pages                | the page field  | the range of pages is named   |
// | the current page typed again           | the page field  | to its start                  |
// | the wheel with Ctrl                    | the pages       | one step, nothing scrolls     |

import { flushSync, mount, tick, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import PdfView from './PdfView.svelte';

/** Every page in these tests is this high in CSS pixels, with this gap below it. */
const PAGE_HEIGHT = 100;
const GAP = 10;
const PAGES = 3;
const A4 = { width: 595, height: 842 };

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let scrolledTo: number[];

/** Where a page of the view lies, counted from 0; the window of the tests has no layout. */
function placeOf(element: HTMLElement): number {
  const parent = element.parentElement;
  return parent === null ? 0 : [...parent.children].indexOf(element);
}

beforeEach(() => {
  scrolledTo = [];
  vi.spyOn(HTMLElement.prototype, 'offsetTop', 'get').mockImplementation(function (
    this: HTMLElement,
  ) {
    return this.classList.contains('pdf-view__page') ? placeOf(this) * (PAGE_HEIGHT + GAP) : 0;
  });
  vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockReturnValue(PAGE_HEIGHT);
  vi.spyOn(HTMLElement.prototype, 'offsetWidth', 'get').mockReturnValue(PAGE_HEIGHT);
  HTMLElement.prototype.scrollTo = function (this: HTMLElement, to?: ScrollToOptions | number) {
    if (typeof to === 'object') {
      scrolledTo.push(to.top ?? 0);
      this.scrollTop = to.top ?? 0;
    }
  };
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe(): void {
        // The window of the tests has no layout to watch.
      }
      unobserve(): void {
        // Nothing is watched.
      }
      disconnect(): void {
        // Nothing is watched.
      }
    },
  );
  vi.stubGlobal('matchMedia', () => ({
    addEventListener: (): void => undefined,
    removeEventListener: (): void => undefined,
  }));
  target = document.createElement('div');
  document.body.append(target);
  component = mount(PdfView, {
    target,
    props: {
      pages: Array.from({ length: PAGES }, () => A4),
      source: (page: number, pixels: number) => `page/${String(page)}/${String(pixels)}`,
      say: (key: string) => key,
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
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

function element<Kind extends Element>(
  selector: string,
  kind: abstract new (...parts: never[]) => Kind,
): Kind {
  const found = target.querySelector(selector);
  if (!(found instanceof kind)) {
    throw new Error(`${selector} was not drawn`);
  }
  return found;
}

function press(on: Element, key: string, ctrl = false): void {
  on.dispatchEvent(
    new KeyboardEvent('keydown', { key, ctrlKey: ctrl, bubbles: true, cancelable: true }),
  );
  flushSync();
}

async function typeAndEnter(text: string): Promise<void> {
  const field = element('.text-field', HTMLInputElement);
  field.value = text;
  field.dispatchEvent(new Event('input', { bubbles: true }));
  press(field, 'Enter');
  await tick();
  flushSync();
}

const start = (page: number): number => page * (PAGE_HEIGHT + GAP);

describe('PdfView', () => {
  it('pages with Page Down, End, Page Up and Home', () => {
    const pages = element('.pdf-view__scroller', HTMLElement);
    press(pages, 'PageDown');
    press(pages, 'End');
    press(pages, 'PageUp');
    press(pages, 'Home');
    expect(scrolledTo).toEqual([start(1), start(2), start(1), start(0)]);
  });

  it('zooms one step with Ctrl and +, and back to the page width with Ctrl and 0', async () => {
    const pages = element('.pdf-view__scroller', HTMLElement);
    const zoom = element('select', HTMLSelectElement);
    expect(zoom.value).toBe('width');
    press(pages, '+', true);
    await tick();
    expect(zoom.value).not.toBe('width');
    press(pages, '0', true);
    await tick();
    expect(zoom.value).toBe('width');
  });

  it('leaves the keys of the page field to the field', () => {
    press(element('.text-field', HTMLInputElement), 'End');
    expect(scrolledTo).toEqual([]);
  });

  it('goes to the page typed into the page field', async () => {
    await typeAndEnter('2');
    expect(scrolledTo).toEqual([start(1)]);
  });

  it('names the range of pages for a number that names none', async () => {
    await typeAndEnter('9');
    expect(scrolledTo).toEqual([]);
    expect(target.querySelector('[role="status"]')?.textContent).toContain('draft.pdf.pageRange');
  });

  it('goes to the start of the current page typed again', async () => {
    await typeAndEnter('1');
    expect(scrolledTo).toEqual([start(0)]);
  });

  it('zooms with the wheel and Ctrl, and does not scroll as well', async () => {
    const pages = element('.pdf-view__scroller', HTMLElement);
    const wheel = new WheelEvent('wheel', { deltaY: -100, ctrlKey: true, cancelable: true });
    pages.dispatchEvent(wheel);
    flushSync();
    await tick();
    expect(wheel.defaultPrevented).toBe(true);
    expect(element('select', HTMLSelectElement).value).not.toBe('width');
  });
});
