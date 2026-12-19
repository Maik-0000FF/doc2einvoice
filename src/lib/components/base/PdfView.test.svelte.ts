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
// | the view half as wide, at page width   | -               | the same page stays at the top |
// | Page Down twice, padding wider than the gap | the pages  | on to the third page          |
// | a row pointed at                       | -               | a highlight, no scroll        |
// | another row takes the focus            | -               | a frame, scrolled into sight  |
// | the row with the focus answered anew   | -               | no scroll                     |
// | a row without places takes the focus   | -               | no frame, no scroll           |
// | the focus before the pages have a size | -               | scrolled once they have one   |

import { flushSync, mount, tick, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import PdfView from './PdfView.svelte';

import type { PageText } from '#lib/ipc/bindings/PageText.ts';

import type { PageMark } from './pdf-view.ts';
import { selectIn } from './select-testing.ts';

/** Every page in these tests is a square of this many points, the view this wide at first. */
const SIDE = 100;
const GAP = 10;
const PAGES = 3;
const PAGE = { width: SIDE, height: SIDE };

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let scrolledTo: number[];
// The window of the tests has no layout: the view is as wide as said here,
// and its pages as large as their style says, one below the other.
let viewWidth: number;
// A style a test adds to the page, taken away after it whatever its outcome.
let added: HTMLStyleElement | undefined;
const watching: (() => void)[] = [];

const sizeOf = (element: HTMLElement, side: 'width' | 'height'): number =>
  element.classList.contains('pdf-view__page') ? Number.parseFloat(element.style[side]) || 0 : 0;

function topOf(element: HTMLElement): number {
  let top = 0;
  for (
    let before = element.previousElementSibling;
    before !== null;
    before = before.previousElementSibling
  ) {
    if (before instanceof HTMLElement) {
      top += sizeOf(before, 'height') + GAP;
    }
  }
  return element.classList.contains('pdf-view__page') ? top : 0;
}

/** Makes the view as wide as given, as a change of the window or of the panes does. */
async function resize(width: number): Promise<void> {
  viewWidth = width;
  for (const report of watching) {
    report();
  }
  flushSync();
  await tick();
}

/** Draws the view of three pages and lets it take its size. */
// What the owner gives the view about the rows of the draft; a test changes it.
class Marks {
  pointed = $state<PageMark[]>([]);
  focused = $state<PageMark[]>([]);
  focusedKey = $state<string>();
}
let marks: Marks;

// The pages the view reported as shown.
let reported: number[] = [];

async function show(text?: (page: number) => Promise<PageText | null>): Promise<void> {
  reported = [];
  target = document.createElement('div');
  document.body.append(target);
  marks = new Marks();
  component = mount(PdfView, {
    target,
    props: {
      pages: Array.from({ length: PAGES }, () => PAGE),
      source: (page: number, pixels: number) => `page/${String(page)}/${String(pixels)}`,
      say: (key: string) => key,
      text,
      get pointed() {
        return marks.pointed;
      },
      get focused() {
        return marks.focused;
      },
      get focusedKey() {
        return marks.focusedKey;
      },
      onpage: (page: number) => {
        reported.push(page);
      },
    },
  });
  flushSync();
  await tick();
  flushSync();
}

beforeEach(async () => {
  scrolledTo = [];
  viewWidth = SIDE;
  watching.length = 0;
  vi.spyOn(HTMLElement.prototype, 'offsetTop', 'get').mockImplementation(function (
    this: HTMLElement,
  ) {
    return topOf(this);
  });
  vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockImplementation(function (
    this: HTMLElement,
  ) {
    return sizeOf(this, 'height');
  });
  vi.spyOn(HTMLElement.prototype, 'offsetWidth', 'get').mockImplementation(function (
    this: HTMLElement,
  ) {
    return sizeOf(this, 'width');
  });
  vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockImplementation(function (
    this: HTMLElement,
  ) {
    return this.classList.contains('pdf-view__scroller') ? viewWidth : 0;
  });
  vi.spyOn(HTMLElement.prototype, 'clientHeight', 'get').mockReturnValue(SIDE);
  HTMLElement.prototype.scrollTo = function (this: HTMLElement, to?: ScrollToOptions | number) {
    if (typeof to === 'object') {
      scrolledTo.push(to.top ?? 0);
      this.scrollTop = to.top ?? 0;
      // The window reports a scroll; the one of the tests does not by itself.
      this.dispatchEvent(new Event('scroll'));
    }
  };
  vi.stubGlobal(
    'ResizeObserver',
    class {
      constructor(private readonly report: (entries: { target: Element }[]) => void) {}
      observe(element: Element): void {
        const report = (): void => {
          this.report([{ target: element }]);
        };
        watching.push(report);
        queueMicrotask(report);
      }
      unobserve(): void {
        // Every element stays watched until the view goes.
      }
      disconnect(): void {
        watching.length = 0;
      }
    },
  );
  vi.stubGlobal('matchMedia', () => ({
    addEventListener: (): void => undefined,
    removeEventListener: (): void => undefined,
  }));
  await show();
});

afterEach(() => {
  added?.remove();
  added = undefined;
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
  const field = element('.control-text-field', HTMLInputElement);
  field.value = text;
  field.dispatchEvent(new Event('input', { bubbles: true }));
  press(field, 'Enter');
  await tick();
  flushSync();
}

const start = (page: number, side = SIDE): number => page * (side + GAP);

describe('PdfView', () => {
  it('reports the page shown once the view rests, not each page scrolled past', () => {
    vi.useFakeTimers();
    const pages = element('.pdf-view__scroller', HTMLElement);
    reported = [];
    for (const page of [1, 2]) {
      pages.scrollTop = start(page);
      pages.dispatchEvent(new Event('scroll'));
      flushSync();
    }
    expect(reported).toEqual([]);
    vi.runAllTimers();
    expect(reported).toEqual([2]);
    vi.useRealTimers();
  });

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
    const zoom = selectIn(target);
    expect(zoom.value).toBe('width');
    press(pages, '+', true);
    await tick();
    expect(zoom.value).not.toBe('width');
    press(pages, '0', true);
    await tick();
    expect(zoom.value).toBe('width');
  });

  it('leaves the keys of the page field to the field', () => {
    press(element('.control-text-field', HTMLInputElement), 'End');
    expect(scrolledTo).toEqual([]);
  });

  it('goes to the page typed into the page field', async () => {
    await typeAndEnter('2');
    expect(scrolledTo).toEqual([start(1)]);
  });

  it('names the range of pages for a number that names none', async () => {
    await typeAndEnter('9');
    expect(scrolledTo).toEqual([]);
    const note = target.querySelector('[role="status"]');
    expect(note?.textContent).toContain('draft.pdf.pageRange');
    // It lies over the pages and stands in no line of its own above them.
    expect(note?.closest('.pdf-view__note')).not.toBeNull();
    expect(target.querySelector('.pdf-view > [role="status"]')).toBeNull();
    expect(target.querySelector('.pdf-view__scroller')?.previousElementSibling).toBeNull();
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
    expect(selectIn(target).value).not.toBe('width');
  });

  it('keeps the page at the top when the view gets narrower at page width', async () => {
    press(element('.pdf-view__scroller', HTMLElement), 'PageDown');
    await resize(SIDE / 2);
    expect(scrolledTo.at(-1)).toBe(start(1, SIDE / 2));
  });

  it('pages on when the padding of the view is wider than the gap', async () => {
    const padding = 2 * GAP;
    added = document.createElement('style');
    added.textContent = `.pdf-view__scroller { padding: ${String(padding)}px; }`;
    document.head.append(added);
    if (component !== undefined) {
      void unmount(component);
    }
    target.remove();
    await show();
    const side = SIDE - 2 * padding;
    const pages = element('.pdf-view__scroller', HTMLElement);
    press(pages, 'PageDown');
    press(pages, 'PageDown');
    expect(scrolledTo).toEqual([start(1, side) - padding, start(2, side) - padding]);
  });
});

// | The pointer on the pages                  | The pages                      |
// | ----------------------------------------- | ------------------------------ |
// | the main button dragged, selecting        | stay: text is selected         |
// | the main button dragged, the hand on      | follow the pointer             |
// | the middle button dragged, any tool       | follow the pointer             |
// | the main button, the space bar held       | follow the pointer             |
describe('PdfView and the hand', () => {
  const drag = (pages: HTMLElement, button: number, by: number): PointerEvent => {
    const down = new PointerEvent('pointerdown', {
      button,
      clientX: 100,
      clientY: 100,
      pointerId: 1,
      cancelable: true,
      bubbles: true,
    });
    pages.setPointerCapture = () => undefined;
    pages.dispatchEvent(down);
    const at = { clientX: 100 - by, clientY: 100 - by, pointerId: 1, bubbles: true };
    pages.dispatchEvent(new PointerEvent('pointermove', at));
    pages.dispatchEvent(new PointerEvent('pointerup', at));
    flushSync();
    return down;
  };
  const handButton = (): HTMLButtonElement =>
    element('button[aria-label="draft.pdf.hand"]', HTMLButtonElement);

  it('selects text by default, and moves the pages with the hand switched on', () => {
    const pages = element('.pdf-view__scroller', HTMLElement);
    expect(drag(pages, 0, 30).defaultPrevented).toBe(false);
    expect(pages.scrollTop).toBe(0);
    handButton().click();
    flushSync();
    expect(handButton().getAttribute('aria-pressed')).toBe('true');
    expect(pages.hasAttribute('data-hand')).toBe(true);
    expect(drag(pages, 0, 30).defaultPrevented).toBe(true);
    expect(pages.scrollTop).toBe(30);
    handButton().click();
    flushSync();
    expect(pages.hasAttribute('data-hand')).toBe(false);
  });

  it('moves the pages with the middle button whatever the tool', () => {
    const pages = element('.pdf-view__scroller', HTMLElement);
    expect(drag(pages, 1, 20).defaultPrevented).toBe(true);
    expect(pages.scrollTop).toBe(20);
  });

  it('chooses the tools by H and V, and gives the hand while the space bar is held', () => {
    const pages = element('.pdf-view__scroller', HTMLElement);
    press(pages, 'h');
    expect(handButton().getAttribute('aria-pressed')).toBe('true');
    press(pages, 'v');
    expect(handButton().getAttribute('aria-pressed')).toBe('false');
    press(pages, ' ');
    expect(pages.hasAttribute('data-hand')).toBe(true);
    pages.dispatchEvent(new KeyboardEvent('keyup', { key: ' ', bubbles: true }));
    flushSync();
    expect(pages.hasAttribute('data-hand')).toBe(false);
  });
});

// | The search                                 | The row of the search              |
// | ------------------------------------------ | ---------------------------------- |
// | its button, or Ctrl+F in the pages         | opens, the focus in its field      |
// | a text no page holds                       | says it found nothing              |
// | Escape in its empty field                  | closes, the focus back on the pages |
describe('PdfView searched', () => {
  it('opens, says what it found, and closes by Escape', async () => {
    const pages = element('.pdf-view__scroller', HTMLElement);
    press(pages, 'f', true);
    await tick();
    flushSync();
    const field = element('.pdf-view__find input', HTMLInputElement);
    expect(document.activeElement).toBe(field);
    field.value = 'Total';
    field.dispatchEvent(new Event('input', { bubbles: true }));
    flushSync();
    expect(target.querySelector('.pdf-view__find')?.textContent).toContain('draft.pdf.foundNone');
    field.value = '';
    field.dispatchEvent(new Event('input', { bubbles: true }));
    flushSync();
    press(field, 'Escape');
    expect(target.querySelector('.pdf-view__find')).toBeNull();
    expect(document.activeElement).toBe(pages);
  });

  it('brings the first hit into sight when the words of its page come after the text typed', async () => {
    if (component !== undefined) {
      void unmount(component);
    }
    target.remove();
    let give: (text: PageText) => void = () => undefined;
    const late = new Promise<PageText>((resolve) => {
      give = resolve;
    });
    await show((page) => (page === 2 ? late : Promise.resolve({ lines: [] })));
    press(element('.pdf-view__scroller', HTMLElement), 'f', true);
    await tick();
    const field = element('.pdf-view__find input', HTMLInputElement);
    field.value = 'Total';
    field.dispatchEvent(new Event('input', { bubbles: true }));
    flushSync();
    scrolledTo = [];
    give({
      lines: [
        { words: [{ text: 'Total', left: 10, top: 10, width: 30, height: 10 }], endsBlock: true },
      ],
    });
    await late;
    await tick();
    flushSync();
    expect(scrolledTo.length).toBeGreaterThan(0);
    expect(scrolledTo.at(-1)).toBeGreaterThan(start(1));
  });
});

describe('PdfView marking the places of a row', () => {
  /** A place on a page, in points: at this scale a point is a CSS pixel. */
  const place = (page: number): PageMark => ({ page, left: 10, top: 20, right: 50, bottom: 30 });

  async function settle(): Promise<void> {
    flushSync();
    await tick();
    flushSync();
  }

  it('highlights the places of the row pointed at, without scrolling', async () => {
    marks.pointed = [place(0)];
    await settle();
    const mark = element('.pdf-view__mark--pointed', HTMLElement);
    // The place of the value; the style lets the mark reach a little beyond it.
    const placed = ['--mark-left', '--mark-top', '--mark-width', '--mark-height'].map((name) =>
      mark.style.getPropertyValue(name),
    );
    expect(placed).toEqual(['8px', '18px', '44px', '16.5px']);
    expect(scrolledTo).toEqual([]);
  });

  it('frames the places of another row with the focus, and scrolls them into sight', async () => {
    marks.focused = [place(2)];
    marks.focusedKey = 'total';
    await settle();
    expect(target.querySelectorAll('.pdf-view__mark--focused')).toHaveLength(1);
    expect(scrolledTo).toHaveLength(1);
  });

  it('does not scroll again when the row with the focus is answered anew', async () => {
    marks.focused = [place(2)];
    marks.focusedKey = 'total';
    await settle();
    // The user scrolls elsewhere meanwhile; the answer to a change must not
    // take the view back.
    const pages = element('.pdf-view__scroller', HTMLElement);
    pages.scrollTop = 0;
    pages.dispatchEvent(new Event('scroll'));
    marks.focused = [place(2)];
    await settle();
    expect(scrolledTo).toHaveLength(1);
  });

  it('neither frames nor scrolls for a row without places', async () => {
    marks.focusedKey = 'typed';
    await settle();
    expect(target.querySelectorAll('.pdf-view__mark--focused')).toHaveLength(0);
    expect(scrolledTo).toEqual([]);
  });

  it('scrolls once the pages have a size, when the focus came before', async () => {
    await resize(0);
    marks.focused = [place(2)];
    marks.focusedKey = 'total';
    await settle();
    expect(scrolledTo).toEqual([]);
    await resize(SIDE);
    expect(scrolledTo).toHaveLength(1);
  });
});
