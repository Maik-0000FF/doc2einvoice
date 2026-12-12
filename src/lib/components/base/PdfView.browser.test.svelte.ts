// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The text of the pages of the view in a real browser: laid over the drawn
// pages, and copied by the menu of the program.
//
// | What happens                              | Expected                       |
// | ----------------------------------------- | ------------------------------ |
// | the view shows a page with text           | its words laid over it         |
// | the page as it is drawn                   | no part of a selection         |
// | a right click on selected text            | the menu of the text, Copy     |
// |                                           | usable                         |
// | Copy chosen                               | the selected text on the       |
// |                                           | clipboard                      |
// | a right click on text, nothing selected   | Copy not usable                |
// | a right click on a word, or on the empty  | the menu at the pointer        |
// | paper of a page                           |                                |
// | the view without the text of its pages    | no text over them, no menu     |
// | selected text of two lines dragged        | shown at the pointer as it is  |
// |                                           | printed: the picture of the    |
// |                                           | page under each line as far as |
// |                                           | selected, nothing of the paper |
// |                                           | between or beside              |
// | selected text of two lines dragged into a | written there, a space for the |
// | field, files being refused in the window  | line break; the focus in the   |
// |                                           | field; reported with Enter and |
// |                                           | marked as taken, as typed      |
// | Ctrl and A in a view of many pages        | the words of every page asked  |
// |                                           | for, once each, and all of     |
// |                                           | them selected; nothing beside  |
// |                                           | the view                       |
// | Select All chosen from the menu           | the same                       |
// | the words of a page cannot be had         | the other pages selected; that |
// |                                           | page asked for anew next time  |
// | the pointer pressed in the view, or       | nothing selected once they     |
// | Escape pressed there, before the words    | arrive                         |
// | arrive                                    |                                |
// | the focus gone into a field before the    | nothing selected in the view,  |
// | words arrive                              | the focus left where it is     |
// | the view out of reach before the words    | nothing selected               |
// | arrive, as that of a tab not shown        |                                |

import '#lib/styles/tokens.css';
import '#lib/styles/base.css';
import '#lib/styles/states.css';

import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { flushSync, mount, tick, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { commands, userEvent } from 'vitest/browser';

import type { PageText } from '#lib/ipc/bindings/PageText.ts';
import { COPY_TEXT_COMMAND } from '#lib/ipc/clipboard.ts';

import { FIELD_MARK_ATTRIBUTE } from './field-mark.ts';
import { refuseDroppedFiles } from './file-drop.ts';
import PdfView from './PdfView.svelte';
import TextField from './TextField.svelte';

/** The one page of the tests, in points. */
const PAGE = { width: 300, height: 200 };

/** A picture that stands for a drawn page: one white pixel. */
const BLANK =
  'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8/x8AAwMCAO+ip1sAAAAASUVORK5CYII=';

const TEXT: PageText = {
  lines: [
    {
      words: [
        { text: 'Invoice', left: 20, top: 20, width: 60, height: 12 },
        { text: '4711', left: 90, top: 20, width: 30, height: 12 },
      ],
      endsBlock: true,
    },
  ],
};

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let copied: string[];

/** Shows the view of the page, with its text where `withText`. */
async function show(
  withText: boolean,
  text: PageText = TEXT,
  picture: string = BLANK,
): Promise<void> {
  target = document.createElement('div');
  target.style.width = '500px';
  target.style.height = '400px';
  document.body.append(target);
  component = mount(PdfView, {
    target,
    props: {
      pages: [PAGE],
      source: () => picture,
      say: (key: string) => key,
      text: withText ? () => Promise.resolve(text) : undefined,
    },
  });
  flushSync();
  await expect.poll(() => document.querySelector('.text-layer') !== null).toBe(withText);
  await tick();
}

const word = (text: string): HTMLElement => {
  const found = [...document.querySelectorAll<HTMLElement>('.text-layer__word')].find(
    (span) => span.textContent === text,
  );
  if (found === undefined) {
    throw new Error(`no word ${text}`);
  }
  return found;
};

/** The entry of the open menu that carries `label`. */
const entry = (label: string): HTMLElement | null =>
  [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find((item) =>
    item.textContent.includes(label),
  ) ?? null;

const copyEntry = (): HTMLElement | null => entry('textMenu.copy');

/** How many pages the long document of the tests has: more than are near the view. */
const MANY_PAGES = 8;

/** The text of a page of the long document: a word all share, and its own. */
const textOf = (page: number): PageText => ({
  lines: [
    {
      words: [
        { text: 'Page', left: 20, top: 20, width: 40, height: 12 },
        { text: `P${String(page)}`, left: 70, top: 20, width: 20, height: 12 },
      ],
      endsBlock: true,
    },
  ],
});

/** All of the long document as a selection of it reads, but for what parts the pages. */
const ALL_PAGES = Array.from({ length: MANY_PAGES }, (_, page) => `Page P${String(page)}`);

/** What is selected, each run of white space as one space. */
const selectedText = (): string =>
  (window.getSelection()?.toString() ?? '').replaceAll(/\s+/gu, ' ').trim();

/**
 * Shows the view of the long document, its words given by `text`, once
 * the words of its first page are laid; the part of it that scrolls.
 */
async function showMany(text: (page: number) => Promise<PageText | null>): Promise<HTMLElement> {
  target = document.createElement('div');
  target.style.width = '500px';
  target.style.height = '400px';
  document.body.append(target);
  component = mount(PdfView, {
    target,
    props: {
      pages: Array.from({ length: MANY_PAGES }, () => PAGE),
      source: () => BLANK,
      say: (key: string) => key,
      text,
    },
  });
  flushSync();
  await expect.poll(() => document.querySelector('.text-layer') !== null).toBe(true);
  await tick();
  const scroller = document.querySelector<HTMLElement>('.pdf-view__scroller');
  if (scroller === null) {
    throw new Error('the view has nothing that scrolls');
  }
  return scroller;
}

beforeEach(() => {
  copied = [];
  mockIPC((command, payload) => {
    if (command === COPY_TEXT_COMMAND) {
      copied.push(String((payload as { text?: unknown } | undefined)?.text));
      return true;
    }
    return null;
  });
});

afterEach(async () => {
  if (component !== undefined) {
    await unmount(component);
    component = undefined;
  }
  target.remove();
  window.getSelection()?.removeAllRanges();
  clearMocks();
});

describe('the text of the pages of the view', () => {
  it('lays the words over the page', async () => {
    await show(true);
    expect(word('Invoice')).toBeTruthy();
    expect(word('4711')).toBeTruthy();
  });

  it('keeps the drawn page out of a selection', async () => {
    await show(true);
    await expect.poll(() => document.querySelector('.pdf-view__image') !== null).toBe(true);
    const image = document.querySelector('.pdf-view__image');
    const style = image === null ? undefined : getComputedStyle(image);
    // As the engine at hand names the property.
    const kept = [style?.userSelect, style?.getPropertyValue('-webkit-user-select')];
    expect(kept).toContain('none');
  });

  it('copies the text selected by the menu of the text', async () => {
    await show(true);
    window.getSelection()?.selectAllChildren(word('Invoice'));
    await userEvent.click(word('Invoice'), { button: 'right' });
    await expect.poll(copyEntry).not.toBeNull();
    expect(copyEntry()?.getAttribute('aria-disabled')).not.toBe('true');
    await userEvent.click(copyEntry() ?? document.body);
    await expect.poll(() => copied).toEqual(['Invoice']);
  });

  it('offers Copy unusable where nothing is selected', async () => {
    await show(true);
    window.getSelection()?.removeAllRanges();
    await userEvent.click(word('4711'), { button: 'right' });
    await expect.poll(copyEntry).not.toBeNull();
    expect(copyEntry()?.getAttribute('aria-disabled')).toBe('true');
  });

  /**
   * How near to the pointer the menu is to open, in pixels: nearer than an
   * entry of it is high, and so not at the end of the page or of a word.
   */
  const NEAR_PX = 16;

  // Points of the layer of the page, in pixels: in a word, and on paper
  // below its line; both with room for the menu below and right of them,
  // as a menu without that is moved into the window.
  const IN_A_WORD = { x: 60, y: 40 };
  const ON_EMPTY_PAPER = { x: 60, y: 100 };

  it.each([
    ['a word', IN_A_WORD],
    ['empty paper', ON_EMPTY_PAPER],
  ])('opens the menu of the text at the pointer on %s', async (_, point) => {
    await show(true);
    const layer = document.querySelector<HTMLElement>('.text-layer');
    if (layer === null) {
      throw new Error('the page has no layer of text');
    }
    const box = layer.getBoundingClientRect();
    await userEvent.click(layer, { button: 'right', position: point });
    await expect.poll(copyEntry).not.toBeNull();
    const menu = document.querySelector('[role="menu"]')?.getBoundingClientRect();
    expect(Math.abs((menu?.left ?? Number.NaN) - (box.left + point.x))).toBeLessThan(NEAR_PX);
    expect(Math.abs((menu?.top ?? Number.NaN) - (box.top + point.y))).toBeLessThan(NEAR_PX);
  });

  it('lays no text over the page and opens no menu without its text', async () => {
    await show(false);
    expect(document.querySelector('.text-layer')).toBeNull();
    const page = document.querySelector<HTMLElement>('.pdf-view__page');
    await userEvent.click(page ?? document.body, { button: 'right' });
    expect(document.querySelector('[role="menu"]')).toBeNull();
  });

  it('selects the text of every page with Ctrl and A, asking for the words of each page once', async () => {
    const asked: number[] = [];
    const scroller = await showMany((page) => {
      asked.push(page);
      return Promise.resolve(textOf(page));
    });
    const beside = document.createElement('p');
    beside.textContent = 'beside the view';
    document.body.append(beside);
    try {
      // Only the pages near the view have their words yet.
      expect(asked.length).toBeLessThan(MANY_PAGES);
      scroller.focus();
      await userEvent.keyboard('{Control>}a{/Control}');
      await expect.poll(selectedText).toBe(ALL_PAGES.join(' '));
      expect(asked.toSorted((one, other) => one - other)).toEqual(
        Array.from({ length: MANY_PAGES }, (_, page) => page),
      );
      // Asked anew, the words are there: selected again, and none asked for.
      window.getSelection()?.removeAllRanges();
      await userEvent.keyboard('{Control>}a{/Control}');
      await expect.poll(selectedText).toBe(ALL_PAGES.join(' '));
      expect(asked).toHaveLength(MANY_PAGES);
    } finally {
      beside.remove();
    }
  });

  it('selects the text of every page by Select All of the menu of the text', async () => {
    await showMany((page) => Promise.resolve(textOf(page)));
    await userEvent.click(word('P0'), { button: 'right' });
    await expect.poll(() => entry('textMenu.selectAll')).not.toBeNull();
    expect(entry('textMenu.selectAll')?.getAttribute('aria-disabled')).not.toBe('true');
    await userEvent.click(entry('textMenu.selectAll') ?? document.body);
    await expect.poll(selectedText).toBe(ALL_PAGES.join(' '));
  });

  it('selects the other pages where the words of one cannot be had, and asks for that one anew', async () => {
    const LOST = MANY_PAGES - 1;
    let lost = 0;
    const scroller = await showMany((page) => {
      if (page === LOST) {
        lost += 1;
        return lost === 1 ? Promise.reject(new Error('no words')) : Promise.resolve(textOf(page));
      }
      return Promise.resolve(textOf(page));
    });
    scroller.focus();
    await userEvent.keyboard('{Control>}a{/Control}');
    await expect.poll(selectedText).toBe(ALL_PAGES.slice(0, LOST).join(' '));
    await userEvent.keyboard('{Control>}a{/Control}');
    await expect.poll(selectedText).toBe(ALL_PAGES.join(' '));
    expect(lost).toBe(2);
  });

  /**
   * Shows the long document, asks for all of its text to be selected with
   * the words of all pages but the first still to come, lets `meanwhile`
   * happen, and then lets the words arrive: what is selected after that.
   */
  async function selectedAfter(
    meanwhile: (scroller: HTMLElement) => Promise<void>,
  ): Promise<string> {
    const waiting: (() => void)[] = [];
    const scroller = await showMany((page) =>
      page === 0
        ? Promise.resolve(textOf(page))
        : new Promise((arrived) => {
            waiting.push(() => {
              arrived(textOf(page));
            });
          }),
    );
    scroller.focus();
    await userEvent.keyboard('{Control>}a{/Control}');
    await expect.poll(() => waiting.length).toBe(MANY_PAGES - 1);
    await meanwhile(scroller);
    for (const arrive of waiting) {
      arrive();
    }
    await expect.poll(() => document.querySelectorAll('.text-layer').length).toBe(MANY_PAGES);
    await tick();
    return selectedText();
  }

  it('selects all once the words arrive where nothing happened meanwhile', async () => {
    expect(await selectedAfter(() => Promise.resolve())).toBe(ALL_PAGES.join(' '));
  });

  it('selects nothing once the words arrive where the pointer was pressed in the view meanwhile', async () => {
    const selected = await selectedAfter((scroller) => {
      scroller.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }));
      return Promise.resolve();
    });
    expect(selected).toBe('');
  });

  it('selects nothing once the words arrive where Escape was pressed in the view meanwhile', async () => {
    expect(await selectedAfter(() => userEvent.keyboard('{Escape}'))).toBe('');
  });

  it('selects nothing in the view once the words arrive where the focus went into a field meanwhile', async () => {
    const field = document.createElement('input');
    field.value = 'typed';
    document.body.append(field);
    try {
      const selected = await selectedAfter(() => {
        field.focus();
        return Promise.resolve();
      });
      expect(selected).toBe('');
      expect(document.activeElement).toBe(field);
    } finally {
      field.remove();
    }
  });

  it('selects nothing once the words arrive where the view was put out of reach meanwhile, as that of a tab not shown', async () => {
    const selected = await selectedAfter((scroller) => {
      // As the panel of a tab is while another is shown: out of reach,
      // which takes the focus from it.
      target.inert = true;
      scroller.blur();
      return Promise.resolve();
    });
    expect(selected).toBe('');
    // What is out of reach gives no text to a selection in it: told by
    // where the selection stands, not by what it reads.
    expect(target.contains(window.getSelection()?.anchorNode ?? null)).toBe(false);
  });

  /** A page of two lines, a word in each. */
  const TWO_LINES: PageText = {
    lines: [
      { words: [{ text: 'Invoice', left: 20, top: 20, width: 60, height: 12 }], endsBlock: false },
      { words: [{ text: '4711', left: 20, top: 40, width: 30, height: 12 }], endsBlock: true },
    ],
  };

  /** A picture that stands for a page printed all over: every pixel of it solid. */
  function printedAllOver(): string {
    const picture = document.createElement('canvas');
    picture.width = PAGE.width;
    picture.height = PAGE.height;
    const pen = picture.getContext('2d');
    if (pen === null) {
      throw new Error('the test cannot draw its page');
    }
    pen.fillRect(0, 0, picture.width, picture.height);
    return picture.toDataURL();
  }

  it('lets selected text be dragged into a field, where it arrives as typed', async () => {
    await show(true, TWO_LINES, printedAllOver());
    const reported: string[] = [];
    const holder = document.createElement('div');
    document.body.append(holder);
    const field = mount(TextField, {
      target: holder,
      props: {
        say: String,
        label: 'Invoice number',
        value: '',
        taken: 'Taken',
        oncommit: (text: string) => {
          reported.push(text);
          return Promise.resolve(true);
        },
      },
    });
    // As in the window of the program: files are refused, text is not.
    const stop = refuseDroppedFiles();
    const shownAs = vi.spyOn(DataTransfer.prototype, 'setDragImage');
    try {
      flushSync();
      const input = holder.querySelector('input');
      const layer = document.querySelector<HTMLElement>('.text-layer');
      const from = word('Invoice').firstChild;
      const to = word('4711').firstChild;
      if (input === null || layer === null || from === null || to === null) {
        throw new Error('the test lacks its field or its words');
      }
      window.getSelection()?.setBaseAndExtent(from, 0, to, '4711'.length);
      // The picture of the page is there: what is dragged is cut from it.
      await expect
        .poll(() => document.querySelector<HTMLImageElement>('.pdf-view__image')?.complete)
        .toBe(true);
      const upper = word('Invoice').getBoundingClientRect();
      const lower = word('4711').getBoundingClientRect();
      // Pressed within the selected word and drawn into the field.
      const origin = layer.getBoundingClientRect();
      const within = (box: DOMRect) => ({
        x: box.left + box.width / 2 - origin.left,
        y: box.top + box.height / 2 - origin.top,
      });
      await commands.pointerDrag('.text-layer', within(word('Invoice').getBoundingClientRect()), [
        within(word('4711').getBoundingClientRect()),
        within(input.getBoundingClientRect()),
      ]);
      await expect.poll(() => input.value).toBe('Invoice 4711');
      expect(document.activeElement).toBe(input);
      // What was shown at the pointer: drawn as wide as the longer line,
      // the print under both words on it, nothing beside the shorter word
      // and nothing of the paper between the lines.
      expect(shownAs).toHaveBeenCalledTimes(1);
      const [drawn, heldAcross, heldDown] = shownAs.mock.calls[0] ?? [];
      if (!(drawn instanceof HTMLCanvasElement)) {
        throw new Error('what is dragged was not drawn');
      }
      const perPixel = drawn.width / Number.parseFloat(drawn.style.width);
      const solid = (across: number, down: number): number =>
        drawn
          .getContext('2d')
          ?.getImageData(Math.floor(across * perPixel), Math.floor(down * perPixel), 1, 1)
          .data.at(-1) ?? Number.NaN;
      // What an engine marks of a line is a little higher than its word,
      // by as much above as below: the points are taken from the edges of
      // what is drawn. Both words begin at its left edge; the upper ends
      // at its right, and its middle lies between the lines.
      const high = Number.parseFloat(drawn.style.height);
      const inUpper = [upper.width / 2, upper.height / 2] as const;
      const inLower = [lower.width / 2, high - lower.height / 2] as const;
      const besideLower = [upper.width - lower.height / 2, inLower[1]] as const;
      const between = [inUpper[0], high / 2] as const;
      expect(solid(...inUpper)).toBeGreaterThan(0);
      expect(solid(...inLower)).toBeGreaterThan(0);
      expect(solid(...besideLower)).toBe(0);
      expect(solid(...between)).toBe(0);
      // Held where it was pressed: within what is drawn.
      expect(heldAcross).toBeGreaterThanOrEqual(0);
      expect(heldDown).toBeGreaterThanOrEqual(0);
      // Not reported before the field is left or Enter is pressed, as typed.
      expect(reported).toEqual([]);
      await userEvent.keyboard('{Enter}');
      await expect.poll(() => reported).toEqual(['Invoice 4711']);
      await expect
        .poll(() =>
          holder.querySelector(`[${FIELD_MARK_ATTRIBUTE}]`)?.getAttribute(FIELD_MARK_ATTRIBUTE),
        )
        .toBe('taken');
    } finally {
      shownAs.mockRestore();
      stop();
      await unmount(field);
      holder.remove();
    }
  });
});
