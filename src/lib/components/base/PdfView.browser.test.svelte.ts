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
// | the view given the focus by a script,     | not marked: the pointer was    |
// | which the engine counts as focus of the   | used last                      |
// | keyboard                                  |                                |
// | the same while the keyboard was used last | marked by the focus ring       |
// | selected text of two lines dragged        | shown at the pointer as it is  |
// |                                           | printed: a piece for each line |
// |                                           | as far as selected, the        |
// |                                           | picture of the page its        |
// |                                           | ground; all of it as large as  |
// |                                           | what is selected, held where   |
// |                                           | it was pressed; taken from the |
// |                                           | view again at once             |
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

import '#lib/styles/look.css';
import '#lib/styles/roles.css';
import '#lib/styles/base.css';
import '#lib/styles/states.css';

import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { flushSync, mount, tick, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cdp, commands, server, userEvent } from 'vitest/browser';

import type { PageText } from '#lib/ipc/bindings/PageText.ts';
import { COPY_TEXT_COMMAND } from '#lib/ipc/clipboard.ts';

import { FIELD_MARK_ATTRIBUTE } from './field-mark.ts';
import { KEYBOARD_ATTRIBUTE } from './focus.ts';
import { refuseDroppedFiles } from './file-drop.ts';
import type { PageMark } from './pdf-view.ts';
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

describe('the marks on a page of the view', () => {
  const FIRST: PageMark = { page: 0, left: 20, top: 20, right: 80, bottom: 32 };
  const SECOND: PageMark = { page: 0, left: 90, top: 20, right: 120, bottom: 32 };
  const CLEAR = 'rgba(0, 0, 0, 0)';

  const marked = (kind: 'pointed' | 'focused'): HTMLElement => {
    const mark = document.querySelector<HTMLElement>(`.pdf-view__mark--${kind}`);
    if (mark === null) {
      throw new Error(`nothing ${kind}`);
    }
    return mark;
  };

  /** The colour a token of the style gives, as an element drawn in it has it. */
  function drawn(token: string): string {
    const probe = document.createElement('div');
    probe.style.background = `var(${token})`;
    document.body.append(probe);
    const color = getComputedStyle(probe).backgroundColor;
    probe.remove();
    return color;
  }

  it('stand with their rim, then fill, anew for each place pointed at', () => {
    const marks = $state<{ pointed: PageMark[]; focused: PageMark[] }>({
      pointed: [FIRST],
      focused: [SECOND],
    });
    target = document.createElement('div');
    target.style.width = '500px';
    target.style.height = '400px';
    document.body.append(target);
    component = mount(PdfView, {
      target,
      props: {
        pages: [PAGE],
        source: () => BLANK,
        say: (key: string) => key,
        get pointed() {
          return marks.pointed;
        },
        get focused() {
          return marks.focused;
        },
      },
    });
    flushSync();
    const fill = drawn('--color-pdf-mark-fill');
    let before: HTMLElement | undefined;
    for (const place of [FIRST, SECOND]) {
      marks.pointed = [place];
      flushSync();
      const mark = marked('pointed');
      expect(mark).not.toBe(before);
      const [filling] = mark.getAnimations();
      if (filling === undefined) {
        throw new Error('nothing fills');
      }
      filling.pause();
      filling.currentTime = 0;
      expect(getComputedStyle(mark).backgroundColor).toBe(CLEAR);
      expect(getComputedStyle(mark).boxShadow).toContain(fill);
      filling.finish();
      expect(getComputedStyle(mark).backgroundColor).toBe(fill);
      before = mark;
    }
    const round = getComputedStyle(document.documentElement).getPropertyValue('--pdf-mark-radius');
    expect(getComputedStyle(marked('pointed')).borderRadius).toBe(round);
    expect(getComputedStyle(marked('focused')).borderRadius).toBe(round);
  });

  it.runIf(server.browser === 'chromium')(
    'keep their colours on the paper where the system sets its own',
    async () => {
      const media = (features: { name: string; value: string }[]): Promise<unknown> =>
        cdp().send('Emulation.setEmulatedMedia', { features });
      target = document.createElement('div');
      document.body.append(target);
      component = mount(PdfView, {
        target,
        props: {
          pages: [PAGE],
          source: () => BLANK,
          say: (key: string) => key,
          pointed: [FIRST],
          focused: [SECOND],
        },
      });
      flushSync();
      const colors = (): string[] => {
        for (const filling of marked('pointed').getAnimations()) {
          filling.finish();
        }
        const { backgroundColor, boxShadow } = getComputedStyle(marked('pointed'));
        return [backgroundColor, boxShadow, getComputedStyle(marked('focused')).borderTopColor];
      };
      const own = colors();
      try {
        for (const scheme of ['dark', 'light']) {
          await media([
            { name: 'forced-colors', value: 'active' },
            { name: 'prefers-color-scheme', value: scheme },
          ]);
          expect(window.matchMedia('(forced-colors: active)').matches).toBe(true);
          expect(colors(), scheme).toEqual(own);
        }
      } finally {
        await media([]);
      }
    },
  );

  it('keep two values that stand at one place apart', async () => {
    target = document.createElement('div');
    document.body.append(target);
    component = mount(PdfView, {
      target,
      props: {
        pages: [PAGE],
        source: () => BLANK,
        say: (key: string) => key,
        pointed: [FIRST, FIRST],
      },
    });
    flushSync();
    await tick();
    expect(document.querySelectorAll('.pdf-view__mark--pointed')).toHaveLength(2);
  });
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

  /**
   * How near what is shown of dragged text lies to its print, in pixels:
   * an engine rounds the boxes of a selection to whole pixels.
   */
  const NEAR_PRINT_PX = 2;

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
    // What is shown at the pointer is taken away from the view at once:
    // measured here as it was when the engine was given it: all of it,
    // and each piece with where it lies in the window, where the picture
    // that is its ground lies, and what that picture is.
    let frame: DOMRect | undefined;
    let pieces: { piece: DOMRect; print: DOMRect; source: string }[] | undefined;
    const pixels = (text: string): number[] => text.split(' ').map(Number.parseFloat);
    const shownAs = vi.spyOn(DataTransfer.prototype, 'setDragImage').mockImplementation((shown) => {
      frame = shown.getBoundingClientRect();
      pieces = [...shown.children].map((each) => {
        const piece = each.getBoundingClientRect();
        const ground = getComputedStyle(each);
        const [across = Number.NaN, down = Number.NaN] = pixels(ground.backgroundPosition);
        const [wide = Number.NaN, high = Number.NaN] = pixels(ground.backgroundSize);
        return {
          piece,
          print: new DOMRect(piece.left + across, piece.top + down, wide, high),
          source: ground.backgroundImage,
        };
      });
    });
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
      // What was shown at the pointer: a piece for each line, each a
      // window onto the picture of the page that shows the print under
      // its word, and nothing beside the word.
      expect(shownAs).toHaveBeenCalledTimes(1);
      const [shown, heldAcross, heldDown] = shownAs.mock.calls[0] ?? [];
      if (pieces === undefined || frame === undefined || shown === undefined) {
        throw new Error('what is dragged was not shown');
      }
      // Laid out within the window as the drag began, and empty since.
      expect(shown.isConnected).toBe(true);
      await expect.poll(() => shown.children.length).toBe(0);
      const picture = document.querySelector<HTMLImageElement>('.pdf-view__image');
      const page = picture?.getBoundingClientRect() ?? new DOMRect();
      expect(pieces).toHaveLength(2);
      [upper, lower].forEach((printed, line) => {
        const { piece, print, source } = pieces?.[line] ?? {
          piece: new DOMRect(),
          print: new DOMRect(),
          source: '',
        };
        // The picture of the page itself, as large as the page shows it.
        expect(source).toContain(picture?.currentSrc);
        // Nothing of the piece reaches beyond all that is shown: an engine
        // shows the room every element of it takes.
        expect(piece.left).toBeGreaterThanOrEqual(frame?.left ?? Number.NaN);
        expect(piece.right).toBeLessThanOrEqual((frame?.right ?? Number.NaN) + NEAR_PRINT_PX);
        expect(piece.bottom).toBeLessThanOrEqual((frame?.bottom ?? Number.NaN) + NEAR_PRINT_PX);
        expect(shown.querySelector('img')).toBeNull();
        expect(Math.abs(print.width - page.width)).toBeLessThan(NEAR_PRINT_PX);
        expect(Math.abs(print.height - page.height)).toBeLessThan(NEAR_PRINT_PX);
        // What the piece shows of it: from where the word begins on the
        // page, as wide as the word, and over all its height. What an
        // engine marks of a line is a little higher than its word.
        const onPage = { left: piece.left - print.left, top: piece.top - print.top };
        expect(Math.abs(onPage.left - (printed.left - page.left))).toBeLessThan(NEAR_PRINT_PX);
        expect(Math.abs(piece.width - printed.width)).toBeLessThan(NEAR_PRINT_PX);
        expect(onPage.top).toBeLessThanOrEqual(printed.top - page.top + NEAR_PRINT_PX);
        expect(onPage.top + piece.height).toBeGreaterThanOrEqual(
          printed.bottom - page.top - NEAR_PRINT_PX,
        );
      });
      // The lines lie apart as on the page: nothing of the paper between.
      expect(pieces[1]?.piece.top ?? 0).toBeGreaterThan(pieces[0]?.piece.bottom ?? 0);
      // All that is shown is as large as what is selected, not as the page,
      // and held where it was pressed: within it.
      expect(frame.width).toBeLessThan(upper.width + NEAR_PRINT_PX);
      expect(frame.height).toBeLessThan(page.height / 2);
      expect(heldAcross).toBeGreaterThanOrEqual(0);
      expect(heldAcross).toBeLessThanOrEqual(frame.width);
      expect(heldDown).toBeGreaterThanOrEqual(0);
      expect(heldDown).toBeLessThanOrEqual(frame.height);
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

  it('marks the view given the focus by a script only while the keyboard was used last', async () => {
    await show(true);
    const scroller = document.querySelector<HTMLElement>('.pdf-view__scroller');
    if (scroller === null) {
      throw new Error('the view has nothing that scrolls');
    }
    const root = document.documentElement;
    try {
      // A key pressed before lets the engine count the focus a script
      // gives as one of the keyboard; the program was told of no key.
      await userEvent.keyboard('{Shift}');
      root.removeAttribute(KEYBOARD_ATTRIBUTE);
      scroller.focus({ preventScroll: true });
      expect(scroller.matches(':focus-visible')).toBe(true);
      expect(getComputedStyle(scroller).outlineStyle).toBe('none');
      // While the keyboard was used last, it is marked.
      root.setAttribute(KEYBOARD_ATTRIBUTE, '');
      expect(getComputedStyle(scroller).outlineStyle).toBe('solid');
    } finally {
      root.removeAttribute(KEYBOARD_ATTRIBUTE);
    }
  });
});

// | Dragged over the pages               | The pages                     |
// | ------------------------------------ | ----------------------------- |
// | with the hand chosen by H            | follow the pointer            |
// | while the space bar is held          | follow the pointer            |
// | with the middle button               | follow the pointer            |
describe('PdfView moved by the hand, in a browser', () => {
  const UP = { from: { x: 250, y: 300 }, to: { x: 250, y: 150 } };

  it('moves the pages with the hand chosen by H', async () => {
    const pages = await showMany((page) => Promise.resolve(textOf(page)));
    pages.focus();
    await userEvent.keyboard('h');
    await commands.pointerDrag('.pdf-view__scroller', UP.from, [UP.to]);
    await expect.poll(() => pages.scrollTop).toBeGreaterThan(100);
    expect(selectedText()).toBe('');
  });

  it('moves the pages while the space bar is held', async () => {
    const pages = await showMany((page) => Promise.resolve(textOf(page)));
    pages.focus();
    await userEvent.keyboard('{Space>}');
    await commands.pointerDrag('.pdf-view__scroller', UP.from, [UP.to]);
    await userEvent.keyboard('{/Space}');
    await expect.poll(() => pages.scrollTop).toBeGreaterThan(100);
  });

  it('moves the pages with the middle button', async () => {
    const pages = await showMany((page) => Promise.resolve(textOf(page)));
    await commands.middleDrag('.pdf-view__scroller', UP.from, UP.to);
    await expect.poll(() => pages.scrollTop).toBeGreaterThan(100);
  });
});

// | The search                              | Then                                 |
// | --------------------------------------- | ------------------------------------ |
// | opened by its button, a word typed      | the hit marked; the field keeps the  |
// |                                         | focus and the keys                   |
// | the pointer onto the pages              | the hit selected as text             |
// | the hit dragged into a field            | it arrives there as typed            |
describe('PdfView searched, in a browser', () => {
  it('selects the hit at hand, which can be dragged into a field at once', async () => {
    await show(true);
    const holder = document.createElement('div');
    document.body.append(holder);
    const field = mount(TextField, {
      target: holder,
      props: {
        say: String,
        label: 'Invoice number',
        value: '',
        taken: 'Taken',
        oncommit: () => Promise.resolve(true),
      },
    });
    try {
      document.querySelector<HTMLButtonElement>('button[aria-label="draft.pdf.search"]')?.click();
      await tick();
      const find = document.querySelector<HTMLInputElement>('.pdf-view__find input');
      if (find === null) {
        throw new Error('no field of the search');
      }
      await expect.poll(() => document.activeElement).toBe(find);
      await userEvent.type(find, '4711');
      expect(document.activeElement).toBe(find);
      expect(document.querySelectorAll('.pdf-view__mark--found-now')).toHaveLength(1);
      expect(selectedText()).toBe('');
      const input = holder.querySelector('input');
      const layer = document.querySelector<HTMLElement>('.text-layer');
      if (input === null || layer === null) {
        throw new Error('the test lacks its field');
      }
      const origin = layer.getBoundingClientRect();
      const within = (box: DOMRect) => ({
        x: box.left + box.width / 2 - origin.left,
        y: box.top + box.height / 2 - origin.top,
      });
      // The pointer comes onto the pages: the hit is selected.
      await commands.pointerMove('.text-layer', within(word('4711').getBoundingClientRect()));
      await expect.poll(() => selectedText()).toBe('4711');
      await commands.pointerDrag('.text-layer', within(word('4711').getBoundingClientRect()), [
        within(input.getBoundingClientRect()),
      ]);
      await expect.poll(() => input.value).toBe('4711');
    } finally {
      await unmount(field);
      holder.remove();
    }
  });
});
