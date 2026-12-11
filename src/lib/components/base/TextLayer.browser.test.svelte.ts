// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The text laid over a drawn page in a real browser: where its words stand,
// how wide they are, and what a selection over them copies.
//
// | What happens                            | Expected                        |
// | --------------------------------------- | ------------------------------- |
// | a page with words                       | each word over its printed box  |
// | a word written wider or narrower than   | its box as wide as printed      |
// | printed                                 |                                 |
// | the page shown larger                   | every box larger by as much     |
// | everything on the page selected         | words with spaces, lines with   |
// |                                         | breaks, an empty line between   |
// |                                         | blocks                          |
// | a selection drawn a little past a word  | ending with that word           |
// | into the paper beside it                |                                 |
// | drawn over the words of a line and far  | ending with its last word       |
// | past them                               |                                 |
// | drawn past, then back over the paper    | taken back with the pointer     |
// | drawn on over the paper, far from any   | ending at the place in the text |
// | word                                    | nearest to the pointer          |
// | drawn off a word to the paper above its | ending in that line, at the     |
// | line, or below it                       | place above or below the        |
// |                                         | pointer                         |
// | a word pressed with Shift held          | drawn on to it from where the   |
// |                                         | selection began                 |
// | a word of the next page pressed with    | drawn on to it across the pages |
// | Shift held                              |                                 |
// | empty paper pressed with Shift held     | drawn on to the place nearest   |
// |                                         | to the press                    |
// | a click on empty paper                  | nothing selected                |
// | drawn from empty paper over empty paper | from the place nearest to the   |
// |                                         | press to the one nearest to the |
// |                                         | pointer                         |
// | drawn from empty paper onto words       | beginning at the place nearest  |
// |                                         | to the press                    |
// | empty paper pressed twice or three      | as pressed once                 |
// | times, drawn on or not                  |                                 |
// | a page without words pressed            | as the engine leaves it         |
// | drawn from within a word to within     | from and to the places reckoned |
// | another                                 | in them, not whole words        |
// | a place in a word, reckoned from how    | what the engine tells for it,   |
// | wide its letters are written            | or a letter beside it           |
// | drawn over the paper onto a word of     | still from where it began       |
// | another line                            |                                 |
// | a word selected with a double click,    | that word and all up to the     |
// | drawn on, forth or back                 | pointer                         |
// | a line selected with a triple click,    | that line and all up to the     |
// | drawn on, also to another line          | pointer                         |
// | a press within selected text, however   | as the engine leaves it:        |
// | the pointer moves                       | nothing selected, or as it was  |
// | drawn fast, the pointer told of at two  | ending at the place nearest to  |
// | places and at none between              | the second                      |
// | drawn fast off the page, the pointer    | ending where the straight way   |
// | told of on it and next off it           | between them leaves the page    |
// | the pointer resting on empty paper, the | as it was                       |
// | button held                             |                                 |
// | drawn off the page, between two pages,  | ending where the pointer left   |
// | or over the paper of the next           | the page                        |
// | drawn off the page to its side, then on | as it was when the pointer left |
// | beside it                               | the page                        |
// | drawn on to a word of the next page     | ending in that word             |
// | drawn from empty paper to the paper of  | from the place nearest to the   |
// | the next page                           | press to where the pointer left |
// |                                         | the page                        |
// | no place in a word of another page told | that whole word, by the nearer  |
// | by the engine                           | side                            |
// | another button pressed and let go while | drawn on as before              |
// | drawing                                 |                                 |
// | the view scrolled under a pointer that  | as it was, until the pointer    |
// | rests, the button held                  | moves: then ending at the place |
// |                                         | nearest to it                   |
// | the page shown larger while drawing     | as it was, until the pointer is |
// |                                         | told of again: then ending at   |
// |                                         | the place nearest to it         |
// | the pointer moved over what covers the  | as it was over it, drawn on     |
// | page, then on past it                   | past it                         |
// | a word under what lets the pointer      | drawn through as if nothing lay |
// | through, as a mark                      | over it                         |
// | a key pressed while drawing: a modifier | drawn on as before; no further  |
// | or one the engine cannot tell, or       | after another                   |
// | another                                 |                                 |
// | a context menu asked for while drawing  | drawn no further                |
// | empty paper pressed with Shift held, a  | drawn on from where it began    |
// | selection ending in a gap               |                                 |
// | the pointer moved with no button held   | as it was                       |
// | after a press that never ended, or      |                                 |
// | after the window was left               |                                 |
// | something else selected by a command    | put right over it               |
// | while drawing, the pointer just told of |                                 |
// | the same once the pointer rested for    | left as the command set it;     |
// | the quiet time                          | drawn on again with the next    |
// |                                         | move of the pointer             |
// | the button let go after the quiet time  | left as a command set it since  |
// | where the pointer rested                |                                 |
// | the same, the view scrolled under the   | drawn on over the lines that    |
// | pointer meanwhile                       | passed under it                 |
// | the same, the page shown larger         | ending where the pointer stands |
// | meanwhile, its corner where it was      | then                            |
// | the button let go after the quiet time  | drawn on to there               |
// | elsewhere                               |                                 |
// | the main button pressed anew while      | drawn no further                |
// | drawing                                 |                                 |
// | a press that asks for a menu, however   | nothing drawn                   |
// | the pointer moves then                  |                                 |
// | a word pressed with Shift held, what is | as it was                       |
// | selected begun beside the pages         |                                 |
// | a word pressed with Ctrl or Meta held   | drawn as without                |
// | the same with Ctrl on macOS, where it   | nothing drawn                   |
// | asks for a menu                         |                                 |
// | the view scrolled under a pointer that  | ending with the last word that  |
// | comes to rest on paper                  | passed under it                 |
// | the pointer told of again where it      | as it was                       |
// | rests after the page was shown larger   |                                 |
// | the layer taken away while drawing      | the pointer followed no more    |
// | drawn over three pages                  | all of the page between taken   |
// | the view scrolled, or the page shown    | as it was, whatever the engine  |
// | larger, under a pointer that rested for | draws anew                      |
// | the quiet time                          |                                 |

import '#lib/styles/tokens.css';
import '#lib/styles/base.css';

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { commands } from 'vitest/browser';

import type { ElementPoint } from '../../../../tools/browser-commands.ts';

import type { PageText } from '#lib/ipc/bindings/PageText.ts';

import { MAC_OS } from './actions.ts';
import { SUBPIXEL } from './layout-testing.ts';
import {
  CONTROL_KEY,
  DOUBLE_CLICK,
  MAIN_BUTTON_HELD,
  NO_BUTTON_HELD,
  SECONDARY_BUTTON,
  SECONDARY_BUTTON_HELD,
  SINGLE_CLICK,
  TRIPLE_CLICK,
  UNIDENTIFIED_KEY,
} from './pointer.ts';
import {
  measurerWhenLoaded,
  nearestPlace,
  type PlacedWord,
  QUIET_MS,
  textPieces,
  WORD_CLASS,
} from './text-layer.ts';
import TextLayer from './TextLayer.svelte';

/** A page of the tests, in points. */
const PAGE = { width: 300, height: 200 };

/** A word of the tests: its box in points. */
const word = (text: string, left: number, top: number, width: number) => ({
  text,
  left,
  top,
  width,
  height: 12,
});

const TEXT: PageText = {
  lines: [
    { words: [word('Invoice', 20, 20, 60), word('4711', 90, 20, 15)], endsBlock: false },
    { words: [word('Total', 20, 40, 40)], endsBlock: true },
    { words: [word('EUR', 20, 80, 30)], endsBlock: true },
  ],
};

/** How far the lines of the long page of the tests lie apart, in points. */
const LONG_LINE_PITCH = 20;

/** How many lines the long page has: more than any window shows at once. */
const LONG_LINES = 300;

/** The word a line of the long page consists of, by the number of the line. */
const longWord = (line: number): string => `line${String(line)}.`;

/** A page of one word to a line, much higher than the window. */
const LONG_TEXT: PageText = {
  lines: Array.from({ length: LONG_LINES }, (_, line) => ({
    words: [word(longWord(line), 20, 20 + line * LONG_LINE_PITCH, 60)],
    endsBlock: false,
  })),
};

/** How high the long page is, in points. */
const LONG_HEIGHT = (LONG_LINES + 2) * LONG_LINE_PITCH;

/** How far a page of the tests lies below the one before it, in pixels. */
const PAGE_GAP = 20;

/** The pages of a test, top to bottom, each with the layer over it. */
const pages: { readonly page: HTMLElement; readonly layer: ReturnType<typeof mount> }[] = [];

/** Takes the pages of the tests away, and what is selected with them. */
function clear(): void {
  for (const { page, layer } of pages.splice(0)) {
    void unmount(layer);
    page.remove();
  }
  window.getSelection()?.removeAllRanges();
}

/**
 * Lays `text`, the text of the tests unless another is given, over one
 * more page, `height` points high, shown `scale` pixels to a point and
 * below the pages there are, once its words are measured in the font of
 * the layer. Its layer is shown as `shown` says, which a test may change
 * afterwards.
 */
async function drawBelow(
  scale: number,
  text: PageText = TEXT,
  height: number = PAGE.height,
  shown: { text: PageText; scale: number } = { text, scale },
): Promise<HTMLElement> {
  const page = document.createElement('div');
  page.style.position = 'relative';
  page.style.width = `${String(PAGE.width * scale)}px`;
  page.style.height = `${String(height * scale)}px`;
  page.style.marginTop = `${String(pages.length > 0 ? PAGE_GAP : 0)}px`;
  document.body.append(page);
  pages.push({ page, layer: mount(TextLayer, { target: page, props: shown }) });
  flushSync();
  // The words are measured once the font is loaded: the first is then as
  // wide as printed.
  const first = text.lines[0]?.words[0]?.width ?? 0;
  await expect
    .poll(() => Math.abs((boxes(page)[0]?.width ?? 0) - first * scale))
    .toBeLessThan(SUBPIXEL);
  return page;
}

/**
 * Lays the text of the tests over a page of its own ([`drawBelow`]): the
 * pages drawn before are taken away, so that a test draws over its own.
 */
async function draw(scale: number): Promise<HTMLElement> {
  clear();
  return drawBelow(scale);
}

/** Each word of the layer with its box, relative to the page. */
function boxes(page: HTMLElement): { text: string; left: number; top: number; width: number }[] {
  const origin = page.getBoundingClientRect();
  return [...page.querySelectorAll<HTMLElement>(`.${WORD_CLASS}`)].map((span) => {
    const box = span.getBoundingClientRect();
    return {
      text: span.textContent,
      left: box.left - origin.left,
      top: box.top - origin.top,
      width: box.width,
    };
  });
}

afterEach(clear);

describe('the text laid over a drawn page', () => {
  it('stands each word over its printed box, as wide as printed', async () => {
    const page = await draw(1);
    const placed = boxes(page);
    expect(placed.map((each) => each.text)).toEqual(['Invoice', '4711', 'Total', 'EUR']);
    const printed = TEXT.lines.flatMap((line) => line.words);
    placed.forEach((each, index) => {
      const of = printed[index];
      expect(Math.abs(each.left - (of?.left ?? 0))).toBeLessThan(SUBPIXEL);
      expect(Math.abs(each.top - (of?.top ?? 0))).toBeLessThan(SUBPIXEL);
      expect(Math.abs(each.width - (of?.width ?? 0))).toBeLessThan(SUBPIXEL);
    });
  });

  it('grows every box with the page shown larger', async () => {
    const placed = boxes(await draw(2));
    expect(Math.abs((placed[0]?.left ?? 0) - 40)).toBeLessThan(SUBPIXEL);
    expect(Math.abs((placed[0]?.width ?? 0) - 120)).toBeLessThan(SUBPIXEL);
  });

  it('copies words with spaces, lines with breaks and an empty line between blocks', async () => {
    const page = await draw(1);
    const selection = window.getSelection();
    selection?.selectAllChildren(page);
    // What follows the last word differs between the engines, and is not
    // pasted anywhere it matters.
    expect(selection?.toString().trimEnd()).toBe('Invoice 4711\nTotal\n\nEUR');
  });

  /** The class that lets a test find the page to draw a selection over. */
  const PAGE_OF_THE_TEST = 'page-of-the-test';

  /**
   * How long the pointer rests in a test, in milliseconds: longer than an
   * engine waits before it draws a selection on by itself under a pointer
   * that rests with the button held.
   */
  const REST_MS = 200;

  /** How many times as large a test shows a page while a selection is drawn. */
  const ZOOMED = 2;

  // How far a test moves that page then, in pixels: so far that the pointer
  // resting right of the first line comes to stand at the left edge of the
  // page below its second line, the words of both between.
  const ZOOM_MOVES = { x: 250, y: -94 };

  // Within the word of the first line of the long page, and within that of
  // a line some lines further down, well within any window.
  const LATER_LONG_LINE = 5;
  const IN_FIRST_LONG_WORD = { x: 40, y: 26 };
  const IN_LATER_LONG_WORD = { x: 40, y: 26 + LATER_LONG_LINE * LONG_LINE_PITCH };

  // The paper right of that later word; and the line whose word that place
  // lies in once the page is shown larger, its corner where it was.
  const RIGHT_OF_LATER_LONG_WORD = { x: 100, y: IN_LATER_LONG_WORD.y };
  const LONG_LINE_THERE_ZOOMED = 2;

  /**
   * By how many letters at most the place reckoned in a word may differ
   * from what the engine tells for the same point: between two letters,
   * the two may round to either side.
   */
  const LETTERS_OFF = 1;

  /** By how many lines a test scrolls the long page on under a resting pointer. */
  const SCROLLED_LINES = 4;

  /** How often a test looks at what is selected while the pointer rests. */
  const RESTS = 5;

  /** How high a test makes the document so that it scrolls, in pixels. */
  const SCROLLING_HEIGHT = 4000;

  /** What is selected once the selection is put right, before the next frame. */
  async function selected(): Promise<string> {
    await new Promise((frame) => requestAnimationFrame(frame));
    return window.getSelection()?.toString() ?? '';
  }

  /** Lets the quiet time pass, and a while more: nothing is put right then. */
  async function quiet(): Promise<void> {
    await new Promise((passed) => setTimeout(passed, QUIET_MS + REST_MS));
    await selected();
  }

  /**
   * Draws a selection over `page` from `from` through `path`, the button
   * held, pressed at `from` `presses` times in all.
   */
  async function drawOver(
    page: HTMLElement,
    from: ElementPoint,
    path: ElementPoint[],
    presses?: number,
    shift?: boolean,
  ): Promise<string> {
    page.classList.add(PAGE_OF_THE_TEST);
    await commands.pointerDrag(`.${PAGE_OF_THE_TEST}`, from, path, presses, shift);
    return selected();
  }

  /** Draws a selection over a page of its own: [`drawOver`]. */
  async function drawSelection(
    from: ElementPoint,
    path: ElementPoint[],
    presses?: number,
  ): Promise<string> {
    return drawOver(await draw(1), from, path, presses);
  }

  // The first line lies from 20 to 32 points down: its first word from 20
  // to 80 points across, its second from 90 to 105. Which letter of a word
  // its middle falls on differs between the engines, so the selections are
  // told by how they begin and end.
  const IN_INVOICE = { x: 50, y: 26 };
  const IN_4711 = { x: 97, y: 26 };
  // A pixel on from there, within the same word.
  const A_PIXEL_ON_IN_4711 = { x: 98, y: 26 };
  // The paper above that word; and between the first line and the second,
  // the paper below it and the paper left of there: aslant from the word.
  const ABOVE_4711 = { x: 97, y: 5 };
  const BELOW_4711 = { x: 97, y: 36 };
  const BELOW_LEFT_OF_4711 = { x: 85, y: 36 };
  // The paper of that line: left of it, between its words, right of it.
  const LEFT_OF_FIRST_LINE = { x: 5, y: 26 };
  const BETWEEN_THE_WORDS = { x: 85, y: 26 };
  const RIGHT_OF_FIRST_LINE = { x: 250, y: 26 };
  // Right of it and above: paper no word stands beside.
  const ABOVE_THE_TEXT = { x: 250, y: 5 };
  // The middle of the only word of the second line, and the paper far
  // right of it and below the last line.
  const IN_TOTAL = { x: 40, y: 46 };
  const RIGHT_OF_SECOND_LINE = { x: 250, y: 46 };
  const BELOW_THE_TEXT = { x: 200, y: 120 };
  // Below the page: between it and the next, where there is one.
  const BELOW_THE_PAGE = { x: 150, y: PAGE.height + PAGE_GAP / 2 };
  // Beside the page to its right, level with its second line; and further
  // down beside it, level with its last.
  const RIGHT_OF_THE_PAGE = { x: PAGE.width + PAGE_GAP, y: 46 };
  const FURTHER_DOWN_BESIDE = { x: PAGE.width + PAGE_GAP, y: 86 };
  // Near the start of the first word of the first line, and near the end
  // of its last.
  const NEAR_START_OF_INVOICE = { x: 25, y: 26 };
  const NEAR_END_OF_4711 = { x: 103, y: 26 };

  /** A point of a page as it lies on the page below it, from the upper one. */
  const onNextPage = (point: ElementPoint): ElementPoint => ({
    x: point.x,
    y: point.y + PAGE.height + PAGE_GAP,
  });

  /** The main button and the secondary held at once, as an event counts them. */
  const BOTH_HELD = MAIN_BUTTON_HELD + SECONDARY_BUTTON_HELD;

  // What covers the second word of the first line in a test, and a little
  // of the paper around it, in pixels from the top left corner of the page.
  const OVER_4711 = { left: 86, top: 16, width: 24, height: 20 };

  /** What an event of the mouse at a point of a page at `origin` is made with. */
  const mouseOver =
    (origin: DOMRect) =>
    (point: ElementPoint, buttons: number): MouseEventInit => ({
      bubbles: true,
      clientX: origin.left + point.x,
      clientY: origin.top + point.y,
      buttons,
    });

  it('ends a selection drawn a little past a word with that word', async () => {
    const drawn = await drawSelection(IN_INVOICE, [BETWEEN_THE_WORDS]);
    expect(drawn.trim()).toMatch(/ice$/u);
    expect(drawn).not.toContain('4711');
  });

  it('ends a selection drawn over the words of a line and far past them with the last', async () => {
    const drawn = await drawSelection(IN_INVOICE, [IN_4711, RIGHT_OF_FIRST_LINE]);
    expect(drawn.trim()).toMatch(/ice 4711$/u);
    expect(drawn).not.toContain('Total');
  });

  it('takes a selection back as it is drawn back over the paper', async () => {
    const drawn = await drawSelection(IN_INVOICE, [
      IN_4711,
      RIGHT_OF_FIRST_LINE,
      IN_4711,
      BETWEEN_THE_WORDS,
    ]);
    expect(drawn.trim()).toMatch(/ice$/u);
    expect(drawn).not.toContain('4711');
  });

  it('draws a selection on over the paper to the place nearest to the pointer', async () => {
    const beside = await drawSelection(IN_INVOICE, [
      IN_4711,
      RIGHT_OF_FIRST_LINE,
      RIGHT_OF_SECOND_LINE,
    ]);
    expect(beside).toMatch(/ice 4711\nTotal$/u);
    const below = await drawSelection(IN_INVOICE, [
      IN_4711,
      RIGHT_OF_FIRST_LINE,
      RIGHT_OF_SECOND_LINE,
      BELOW_THE_TEXT,
    ]);
    expect(below).toMatch(/ice 4711\nTotal\n\nEUR$/u);
  });

  it('ends a selection drawn off a word to the paper above it where it ended in the word', async () => {
    const drawn = await drawSelection(IN_INVOICE, [IN_4711, ABOVE_4711]);
    expect(drawn.trim()).toMatch(/ice 4\d{0,2}$/u);
  });

  it('ends a selection drawn onto the paper below a line in that line, above the pointer', async () => {
    // Below the gap between its two words, as near to the one as to the
    // other: the end of the one before.
    const drawn = await drawSelection(IN_INVOICE, [IN_4711, BELOW_4711, BELOW_LEFT_OF_4711]);
    expect(drawn).toMatch(/ice$/u);
    // Straight below its second word: within that word.
    expect(await drawSelection(IN_INVOICE, [IN_4711, BELOW_4711])).toMatch(/ice 4\d{0,2}$/u);
  });

  it('draws a selection on to a word pressed with Shift held', async () => {
    const page = await draw(1);
    await drawOver(page, IN_INVOICE, [BETWEEN_THE_WORDS]);
    const drawn = await drawOver(page, IN_TOTAL, [], SINGLE_CLICK, true);
    expect(drawn).toMatch(/ice 4711\nTo\w*$/u);
  });

  it('draws a selection on to a word of the next page pressed with Shift held', async () => {
    const page = await draw(1);
    await drawBelow(1);
    await drawOver(page, IN_INVOICE, [BETWEEN_THE_WORDS]);
    const drawn = await drawOver(page, onNextPage(IN_TOTAL), [], SINGLE_CLICK, true);
    expect(drawn).toMatch(/ice 4711\nTotal\n\nEUR\s+Invoice 4711\nTo\w*$/u);
  });

  it('draws a selection on to the place nearest to empty paper pressed with Shift held', async () => {
    const page = await draw(1);
    const drawn = await drawOver(page, IN_INVOICE, [BETWEEN_THE_WORDS]);
    expect(drawn.trim()).toMatch(/ice$/u);
    const on = await drawOver(page, BELOW_THE_TEXT, [], SINGLE_CLICK, true);
    expect(on).toBe(`${drawn.trim()} 4711\nTotal\n\nEUR`);
  });

  it('selects nothing with a click on empty paper', async () => {
    expect(await drawSelection(BELOW_THE_TEXT, [])).toBe('');
    expect(await drawSelection(RIGHT_OF_FIRST_LINE, [])).toBe('');
  });

  it('draws a selection from empty paper over empty paper, from the place nearest to the press', async () => {
    const drawn = await drawSelection(RIGHT_OF_FIRST_LINE, [ABOVE_THE_TEXT, BELOW_THE_TEXT]);
    expect(drawn).toBe('\nTotal\n\nEUR');
  });

  it.each([DOUBLE_CLICK, TRIPLE_CLICK])(
    'takes no word or line beside empty paper pressed %i times',
    async (presses) => {
      expect(await drawSelection(RIGHT_OF_FIRST_LINE, [], presses)).toBe('');
      expect(await drawSelection(RIGHT_OF_FIRST_LINE, [RIGHT_OF_SECOND_LINE], presses)).toBe(
        '\nTotal',
      );
    },
  );

  it('leaves a press on a page without words to the engine', async () => {
    clear();
    const page = await drawBelow(1, { lines: [] });
    const beside = document.createElement('p');
    beside.textContent = 'beside the page';
    document.body.append(beside);
    try {
      window.getSelection()?.selectAllChildren(beside);
      const at = mouseOver(page.getBoundingClientRect());
      page.firstElementChild?.dispatchEvent(
        new MouseEvent('mousedown', at(IN_INVOICE, MAIN_BUTTON_HELD)),
      );
      window.dispatchEvent(new MouseEvent('mousemove', at(IN_4711, MAIN_BUTTON_HELD)));
      expect(await selected()).toBe(beside.textContent);
    } finally {
      beside.remove();
    }
  });

  it('begins a selection drawn from empty paper onto words at the place nearest to the press', async () => {
    const drawn = await drawSelection(RIGHT_OF_FIRST_LINE, [IN_4711, IN_INVOICE]);
    expect(drawn).toMatch(/ice 4711$/u);
  });

  it('keeps where a selection began as it is drawn over the paper onto another line', async () => {
    const drawn = await drawSelection(IN_INVOICE, [IN_4711, RIGHT_OF_FIRST_LINE, IN_TOTAL]);
    expect(drawn).toMatch(/ice 4711\nTo\w*$/u);
  });

  it('keeps a word selected with a double click as the selection is drawn back', async () => {
    const drawn = await drawSelection(IN_4711, [IN_INVOICE, LEFT_OF_FIRST_LINE], DOUBLE_CLICK);
    expect(drawn.trim()).toBe('Invoice 4711');
  });

  it('keeps a word selected with a double click as the selection is drawn on', async () => {
    const drawn = await drawSelection(IN_INVOICE, [IN_4711, RIGHT_OF_FIRST_LINE], DOUBLE_CLICK);
    expect(drawn.trim()).toBe('Invoice 4711');
  });

  it('keeps a line selected with a triple click as the selection is drawn on', async () => {
    expect((await drawSelection(IN_INVOICE, [], TRIPLE_CLICK)).trim()).toBe('Invoice 4711');
    const drawn = await drawSelection(IN_INVOICE, [RIGHT_OF_FIRST_LINE], TRIPLE_CLICK);
    expect(drawn.trim()).toBe('Invoice 4711');
  });

  it('keeps the line of a triple click as the selection is drawn on to another line', async () => {
    const drawn = await drawSelection(IN_INVOICE, [RIGHT_OF_FIRST_LINE, IN_TOTAL], TRIPLE_CLICK);
    expect(drawn).toMatch(/^Invoice 4711\nTo/u);
    expect(drawn).not.toContain('EUR');
  });

  it('leaves a press within selected text to the engine, however the pointer moves', async () => {
    const page = await draw(1);
    const drawn = await drawOver(page, IN_INVOICE, [IN_4711, RIGHT_OF_FIRST_LINE]);
    expect(drawn.trim()).toMatch(/ice 4711$/u);
    // Moved less than it takes to drag the text away, to another point or
    // back to the one pressed: the engines leave it selected or take it as a
    // click, and nothing else is selected for them.
    expect(['', drawn]).toContain(await drawOver(page, IN_4711, [A_PIXEL_ON_IN_4711]));
    await drawOver(page, IN_INVOICE, [IN_4711, RIGHT_OF_FIRST_LINE]);
    expect(['', drawn]).toContain(await drawOver(page, IN_4711, [A_PIXEL_ON_IN_4711, IN_4711]));
    await drawOver(page, IN_INVOICE, [IN_4711, RIGHT_OF_FIRST_LINE]);
    expect(await drawOver(page, IN_4711, [])).toBe('');
  });

  it('leaves the selection as the pointer moves with no button held', async () => {
    const page = await draw(1);
    const origin = page.getBoundingClientRect();
    const first = page.querySelector(`.${WORD_CLASS}`);
    if (first === null) {
      throw new Error('the page of the test has no word');
    }
    // A press that never ended, as the button let go outside the window.
    const at = mouseOver(origin);
    first.dispatchEvent(new MouseEvent('mousedown', at(IN_INVOICE, MAIN_BUTTON_HELD)));
    expect(await selected()).toBe('');
    window.dispatchEvent(new MouseEvent('mousemove', at(IN_4711, NO_BUTTON_HELD)));
    expect(await selected()).toBe('');
    // The same press, the window left meanwhile: no longer drawn either.
    first.dispatchEvent(new MouseEvent('mousedown', at(IN_INVOICE, MAIN_BUTTON_HELD)));
    window.dispatchEvent(new Event('blur'));
    window.dispatchEvent(new MouseEvent('mousemove', at(IN_4711, MAIN_BUTTON_HELD)));
    expect(await selected()).toBe('');
    // The same press, the button held as the pointer moves: drawn on.
    first.dispatchEvent(new MouseEvent('mousedown', at(IN_INVOICE, MAIN_BUTTON_HELD)));
    window.dispatchEvent(new MouseEvent('mousemove', at(IN_4711, MAIN_BUTTON_HELD)));
    expect(await selected()).toMatch(/ice 4\d{0,2}$/u);
  });

  it('draws a selection through what lies over a word and lets the pointer through', async () => {
    const page = await draw(1);
    // As a mark laid over a word of the page: seen, and no hold for a pointer.
    const mark = document.createElement('div');
    mark.style.position = 'absolute';
    mark.style.pointerEvents = 'none';
    for (const side of ['left', 'top', 'width', 'height'] as const) {
      mark.style[side] = `${String(OVER_4711[side])}px`;
    }
    page.append(mark);
    const drawn = await drawOver(page, IN_INVOICE, [IN_4711]);
    expect(drawn.trim()).toMatch(/ice 4\d{1,2}$/u);
    // Nothing selected before the next: a press within selected text is
    // left to the engine.
    window.getSelection()?.removeAllRanges();
    const past = await drawOver(page, IN_INVOICE, [IN_4711, RIGHT_OF_FIRST_LINE]);
    expect(past.trim()).toMatch(/ice 4711$/u);
  });

  it('leaves a selection as it was over what covers the page, and draws it on past it', async () => {
    const page = await draw(1);
    const first = page.querySelector(`.${WORD_CLASS}`);
    if (first === null) {
      throw new Error('the page of the test has no word');
    }
    const cover = document.createElement('div');
    cover.style.position = 'absolute';
    for (const side of ['left', 'top', 'width', 'height'] as const) {
      cover.style[side] = `${String(OVER_4711[side])}px`;
    }
    page.append(cover);
    const at = mouseOver(page.getBoundingClientRect());
    first.dispatchEvent(new MouseEvent('mousedown', at(IN_INVOICE, MAIN_BUTTON_HELD)));
    window.dispatchEvent(new MouseEvent('mousemove', at(BETWEEN_THE_WORDS, MAIN_BUTTON_HELD)));
    const before = await selected();
    expect(before).toMatch(/ice$/u);
    // Over what covers the second word: nothing tells where in the text.
    window.dispatchEvent(new MouseEvent('mousemove', at(IN_4711, MAIN_BUTTON_HELD)));
    expect(await selected()).toBe(before);
    // Past it, on the paper right of the line: its end, the covered word
    // with it.
    window.dispatchEvent(new MouseEvent('mousemove', at(RIGHT_OF_FIRST_LINE, MAIN_BUTTON_HELD)));
    expect(await selected()).toBe(`${before} 4711`);
  });

  it('draws a selection no further once a key is pressed that is no modifier', async () => {
    const page = await draw(1);
    const first = page.querySelector(`.${WORD_CLASS}`);
    if (first === null) {
      throw new Error('the page of the test has no word');
    }
    const at = mouseOver(page.getBoundingClientRect());
    // A press whose end the window is not told of, as with a menu of the
    // system open: a modifier pressed changes nothing of it, nor a key
    // the engine cannot tell.
    first.dispatchEvent(new MouseEvent('mousedown', at(IN_INVOICE, MAIN_BUTTON_HELD)));
    window.dispatchEvent(new KeyboardEvent('keydown', { key: CONTROL_KEY }));
    window.dispatchEvent(new KeyboardEvent('keydown', { key: UNIDENTIFIED_KEY }));
    window.dispatchEvent(new MouseEvent('mousemove', at(IN_4711, MAIN_BUTTON_HELD)));
    expect(await selected()).toMatch(/ice 4\d{0,2}$/u);
    // Everything selected with the keys then stays selected.
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'a', ctrlKey: true }));
    window.getSelection()?.selectAllChildren(page);
    const all = await selected();
    expect(all).toContain('EUR');
    expect(await selected()).toBe(all);
  });

  it('draws a selection that ends in a gap on from where it began with Shift held and empty paper pressed', async () => {
    const page = await draw(1);
    const first = page.querySelector(`.${WORD_CLASS}`);
    const word = first?.firstChild ?? null;
    const gap = first?.nextElementSibling?.firstChild ?? null;
    if (word === null || gap === null) {
      throw new Error('the page of the test has no word with a gap after it');
    }
    window.getSelection()?.setBaseAndExtent(word, 0, gap, gap.textContent?.length ?? 0);
    expect((await selected()).trim()).toBe('Invoice');
    expect(await drawOver(page, BELOW_THE_TEXT, [], SINGLE_CLICK, true)).toBe(
      'Invoice 4711\nTotal\n\nEUR',
    );
  });

  it('draws a selection on as another button is pressed and let go meanwhile', async () => {
    const page = await draw(1);
    const first = page.querySelector(`.${WORD_CLASS}`);
    if (first === null) {
      throw new Error('the page of the test has no word');
    }
    const at = mouseOver(page.getBoundingClientRect());
    first.dispatchEvent(new MouseEvent('mousedown', at(IN_INVOICE, MAIN_BUTTON_HELD)));
    const right = { button: SECONDARY_BUTTON };
    first.dispatchEvent(new MouseEvent('mousedown', { ...at(IN_INVOICE, BOTH_HELD), ...right }));
    window.dispatchEvent(
      new MouseEvent('mouseup', { ...at(IN_INVOICE, MAIN_BUTTON_HELD), ...right }),
    );
    window.dispatchEvent(new MouseEvent('mousemove', at(IN_4711, MAIN_BUTTON_HELD)));
    expect(await selected()).toMatch(/ice 4\d{0,2}$/u);
  });

  it('leaves a selection as it was while the view scrolls under a resting pointer, and draws it on once the pointer moves', async () => {
    clear();
    const page = await drawBelow(1, LONG_TEXT, LONG_HEIGHT);
    const first = page.querySelector(`.${WORD_CLASS}`);
    if (first === null) {
      throw new Error('the page of the test has no word');
    }
    const at = mouseOver(page.getBoundingClientRect());
    try {
      first.dispatchEvent(new MouseEvent('mousedown', at(IN_FIRST_LONG_WORD, MAIN_BUTTON_HELD)));
      window.dispatchEvent(new MouseEvent('mousemove', at(IN_LATER_LONG_WORD, MAIN_BUTTON_HELD)));
      const before = await selected();
      expect(before).toContain(longWord(LATER_LONG_LINE - 1));
      expect(before).not.toContain(longWord(LATER_LONG_LINE + 1));
      // The view scrolled on by some lines under the pointer, which rests.
      window.scrollTo(0, SCROLLED_LINES * LONG_LINE_PITCH);
      expect(await selected()).toBe(before);
      // Told of again where it rests: over the line that has come to lie
      // under it, the lines between passed over.
      window.dispatchEvent(new MouseEvent('mousemove', at(IN_LATER_LONG_WORD, MAIN_BUTTON_HELD)));
      const after = await selected();
      expect(after).toContain(longWord(LATER_LONG_LINE + SCROLLED_LINES - 1));
      expect(after).not.toContain(longWord(LATER_LONG_LINE + SCROLLED_LINES + 1));
    } finally {
      window.scrollTo(0, 0);
    }
  });

  it('leaves a selection as it was once the page is shown larger while drawing, until the pointer is told of again', async () => {
    clear();
    const shown = $state({ text: TEXT, scale: 1 });
    const page = await drawBelow(1, TEXT, PAGE.height, shown);
    page.classList.add(PAGE_OF_THE_TEST);
    // With the pointer itself: an engine tells of one that rests over the
    // page once the page has moved, as moved with no button held.
    const path = [RIGHT_OF_FIRST_LINE];
    await commands.pointerDrag(`.${PAGE_OF_THE_TEST}`, IN_INVOICE, path, SINGLE_CLICK, false, true);
    let held = true;
    try {
      const before = await selected();
      expect(before).toMatch(/ice 4711$/u);
      // Shown twice as large and moved, as a view moves a page it shows
      // larger: the pointer, which rests, then stands at the left edge of
      // the page below its second line.
      shown.scale = ZOOMED;
      page.style.marginLeft = `${String(ZOOM_MOVES.x)}px`;
      page.style.marginTop = `${String(ZOOM_MOVES.y)}px`;
      flushSync();
      await selected();
      expect(await selected()).toBe(before);
      // Told of again as the button is let go: the start of that line.
      await commands.pointerRelease();
      held = false;
      expect(await selected()).toBe(`${before}\n`);
    } finally {
      if (held) {
        await commands.pointerRelease();
      }
    }
  });

  it('draws a selection no further once a context menu is asked for', async () => {
    const page = await draw(1);
    const first = page.querySelector(`.${WORD_CLASS}`);
    if (first === null) {
      throw new Error('the page of the test has no word');
    }
    const at = mouseOver(page.getBoundingClientRect());
    first.dispatchEvent(new MouseEvent('mousedown', at(IN_INVOICE, MAIN_BUTTON_HELD)));
    window.dispatchEvent(new MouseEvent('mousemove', at(IN_4711, MAIN_BUTTON_HELD)));
    expect(await selected()).toMatch(/ice 4\d{0,2}$/u);
    // What changes the selection then stays, as everything selected.
    window.dispatchEvent(new MouseEvent('contextmenu'));
    window.getSelection()?.selectAllChildren(page);
    const all = await selected();
    expect(all).toContain('EUR');
    expect(await selected()).toBe(all);
  });

  it('puts a selection right over what a command selects, and no more once the pointer rested for the quiet time', async () => {
    const page = await draw(1);
    const first = page.querySelector(`.${WORD_CLASS}`);
    if (first === null) {
      throw new Error('the page of the test has no word');
    }
    const at = mouseOver(page.getBoundingClientRect());
    first.dispatchEvent(new MouseEvent('mousedown', at(IN_INVOICE, MAIN_BUTTON_HELD)));
    window.dispatchEvent(new MouseEvent('mousemove', at(IN_4711, MAIN_BUTTON_HELD)));
    const before = await selected();
    expect(before).toMatch(/ice 4\d{0,2}$/u);
    // The pointer just told of: not told apart from what an engine draws.
    window.getSelection()?.selectAllChildren(page);
    expect(await selected()).toBe(before);
    // Rested for the quiet time: what a command selects then stays.
    await quiet();
    window.getSelection()?.selectAllChildren(page);
    const all = await selected();
    expect(all).toContain('EUR');
    expect(await selected()).toBe(all);
    // Its next move with the button held draws the selection on.
    window.dispatchEvent(new MouseEvent('mousemove', at(A_PIXEL_ON_IN_4711, MAIN_BUTTON_HELD)));
    const after = await selected();
    expect(after).toMatch(/ice 4\d{0,3}$/u);
    expect(after).not.toContain('EUR');
  });

  it('leaves what a command selected as the button is let go where the pointer rested for the quiet time', async () => {
    const page = await draw(1);
    const first = page.querySelector(`.${WORD_CLASS}`);
    if (first === null) {
      throw new Error('the page of the test has no word');
    }
    const at = mouseOver(page.getBoundingClientRect());
    first.dispatchEvent(new MouseEvent('mousedown', at(IN_INVOICE, MAIN_BUTTON_HELD)));
    window.dispatchEvent(new MouseEvent('mousemove', at(IN_4711, MAIN_BUTTON_HELD)));
    await quiet();
    window.getSelection()?.selectAllChildren(page);
    const all = await selected();
    window.dispatchEvent(new MouseEvent('mouseup', at(IN_4711, NO_BUTTON_HELD)));
    expect(await selected()).toBe(all);
    expect(all).toContain('EUR');
  });

  it('draws a selection on to where the button is let go elsewhere after the quiet time', async () => {
    const page = await draw(1);
    const first = page.querySelector(`.${WORD_CLASS}`);
    if (first === null) {
      throw new Error('the page of the test has no word');
    }
    const at = mouseOver(page.getBoundingClientRect());
    first.dispatchEvent(new MouseEvent('mousedown', at(IN_INVOICE, MAIN_BUTTON_HELD)));
    window.dispatchEvent(new MouseEvent('mousemove', at(IN_4711, MAIN_BUTTON_HELD)));
    await quiet();
    window.dispatchEvent(new MouseEvent('mouseup', at(IN_TOTAL, NO_BUTTON_HELD)));
    const drawn = await selected();
    expect(drawn).toContain('4711');
    expect(drawn).toMatch(/\nTo\w{0,3}$/u);
  });

  it('draws a selection on as the button is let go after the quiet time, the view scrolled under the pointer', async () => {
    clear();
    const page = await drawBelow(1, LONG_TEXT, LONG_HEIGHT);
    page.classList.add(PAGE_OF_THE_TEST);
    const path = [IN_LATER_LONG_WORD];
    // With the pointer itself: an engine tells of one that rests over the
    // page once the view has scrolled, as moved with no button held.
    await commands.pointerDrag(
      `.${PAGE_OF_THE_TEST}`,
      IN_FIRST_LONG_WORD,
      path,
      SINGLE_CLICK,
      false,
      true,
    );
    let held = true;
    try {
      const before = await selected();
      window.scrollTo(0, SCROLLED_LINES * LONG_LINE_PITCH);
      await quiet();
      expect(await selected()).toBe(before);
      // Let go where it rests in the window: over another line of the page.
      await commands.pointerRelease();
      held = false;
      const after = await selected();
      expect(after).toContain(longWord(LATER_LONG_LINE + SCROLLED_LINES - 1));
      expect(after).not.toContain(longWord(LATER_LONG_LINE + SCROLLED_LINES + 1));
    } finally {
      if (held) {
        await commands.pointerRelease();
      }
      window.scrollTo(0, 0);
    }
  });

  it('ends a selection where the pointer stands as the button is let go after the quiet time, the page shown larger', async () => {
    clear();
    const shown = $state({ text: LONG_TEXT, scale: 1 });
    const page = await drawBelow(1, LONG_TEXT, LONG_HEIGHT, shown);
    page.classList.add(PAGE_OF_THE_TEST);
    const path = [IN_LATER_LONG_WORD, RIGHT_OF_LATER_LONG_WORD];
    await commands.pointerDrag(
      `.${PAGE_OF_THE_TEST}`,
      IN_FIRST_LONG_WORD,
      path,
      SINGLE_CLICK,
      false,
      true,
    );
    let held = true;
    try {
      const before = await selected();
      expect(before).toContain(longWord(LATER_LONG_LINE));
      shown.scale = ZOOMED;
      page.style.width = `${String(PAGE.width * ZOOMED)}px`;
      page.style.height = `${String(LONG_HEIGHT * ZOOMED)}px`;
      flushSync();
      await quiet();
      expect(await selected()).toBe(before);
      await commands.pointerRelease();
      held = false;
      const after = await selected();
      expect(after).toContain(longWord(LONG_LINE_THERE_ZOOMED - 1));
      expect(after).not.toContain(longWord(LONG_LINE_THERE_ZOOMED + 1));
    } finally {
      if (held) {
        await commands.pointerRelease();
      }
    }
  });

  it('draws a selection no further once the main button is pressed anew', async () => {
    const page = await draw(1);
    const first = page.querySelector(`.${WORD_CLASS}`);
    if (first === null) {
      throw new Error('the page of the test has no word');
    }
    const at = mouseOver(page.getBoundingClientRect());
    first.dispatchEvent(new MouseEvent('mousedown', at(IN_INVOICE, MAIN_BUTTON_HELD)));
    window.dispatchEvent(new MouseEvent('mousemove', at(IN_4711, MAIN_BUTTON_HELD)));
    expect(await selected()).toMatch(/ice 4\d{0,2}$/u);
    // Pressed anew beside the page: the button held was let go untold.
    document.body.dispatchEvent(new MouseEvent('mousedown', at(IN_4711, MAIN_BUTTON_HELD)));
    window.getSelection()?.selectAllChildren(page);
    const all = await selected();
    expect(all).toContain('EUR');
    expect(await selected()).toBe(all);
  });

  it('leaves a selection as it was as the view scrolls under a pointer that rested for the quiet time', async () => {
    clear();
    const page = await drawBelow(1, LONG_TEXT, LONG_HEIGHT);
    page.classList.add(PAGE_OF_THE_TEST);
    const path = [IN_LATER_LONG_WORD];
    await commands.pointerDrag(
      `.${PAGE_OF_THE_TEST}`,
      IN_FIRST_LONG_WORD,
      path,
      SINGLE_CLICK,
      false,
      true,
    );
    try {
      const before = await selected();
      expect(before).toContain(longWord(LATER_LONG_LINE - 1));
      await quiet();
      // An engine draws on by itself from then, to the line come to lie
      // under the pointer.
      window.scrollTo(0, SCROLLED_LINES * LONG_LINE_PITCH);
      for (let rests = 0; rests < RESTS; rests += 1) {
        await new Promise((rested) => setTimeout(rested, REST_MS));
        expect(await selected()).toBe(before);
      }
    } finally {
      await commands.pointerRelease();
      window.scrollTo(0, 0);
    }
  });

  it('leaves a selection as it was as the page is shown larger under a pointer that rested for the quiet time', async () => {
    clear();
    const shown = $state({ text: LONG_TEXT, scale: 1 });
    const page = await drawBelow(1, LONG_TEXT, LONG_HEIGHT, shown);
    page.classList.add(PAGE_OF_THE_TEST);
    const path = [IN_LATER_LONG_WORD];
    await commands.pointerDrag(
      `.${PAGE_OF_THE_TEST}`,
      IN_FIRST_LONG_WORD,
      path,
      SINGLE_CLICK,
      false,
      true,
    );
    try {
      const before = await selected();
      expect(before).toContain(longWord(LATER_LONG_LINE - 1));
      await quiet();
      shown.scale = ZOOMED;
      page.style.width = `${String(PAGE.width * ZOOMED)}px`;
      page.style.height = `${String(LONG_HEIGHT * ZOOMED)}px`;
      flushSync();
      for (let rests = 0; rests < RESTS; rests += 1) {
        await new Promise((rested) => setTimeout(rested, REST_MS));
        expect(await selected()).toBe(before);
      }
    } finally {
      await commands.pointerRelease();
    }
  });

  it('leaves a selection as it was while the pointer rests on empty paper, the button held', async () => {
    const page = await draw(1);
    page.classList.add(PAGE_OF_THE_TEST);
    // In a document that scrolls, an engine draws a selection on by itself
    // while the button is held, also under a pointer that rests: over the
    // paper right of a line to the end of the page.
    const below = document.createElement('div');
    below.style.height = `${String(SCROLLING_HEIGHT)}px`;
    document.body.append(below);
    const path = [IN_4711, RIGHT_OF_FIRST_LINE];
    await commands.pointerDrag(`.${PAGE_OF_THE_TEST}`, IN_INVOICE, path, SINGLE_CLICK, false, true);
    try {
      for (let rests = 0; rests < RESTS; rests += 1) {
        await new Promise((rested) => setTimeout(rested, REST_MS));
        expect(await selected()).toMatch(/ice 4711$/u);
      }
    } finally {
      await commands.pointerRelease();
      below.remove();
    }
  });

  it('draws nothing from a press that asks for a menu', async () => {
    const page = await draw(1);
    const first = page.querySelector(`.${WORD_CLASS}`);
    if (first === null) {
      throw new Error('the page of the test has no word');
    }
    const at = mouseOver(page.getBoundingClientRect());
    first.dispatchEvent(
      new MouseEvent('mousedown', { ...at(IN_INVOICE, BOTH_HELD), button: SECONDARY_BUTTON }),
    );
    window.dispatchEvent(new MouseEvent('mousemove', at(IN_4711, BOTH_HELD)));
    expect(await selected()).toBe('');
  });

  it('leaves a selection begun beside the pages as it was with Shift held and a word pressed', async () => {
    const page = await draw(1);
    const first = page.querySelector(`.${WORD_CLASS}`);
    if (first === null) {
      throw new Error('the page of the test has no word');
    }
    const beside = document.createElement('p');
    beside.textContent = 'beside the page';
    document.body.append(beside);
    try {
      window.getSelection()?.selectAllChildren(beside);
      const at = mouseOver(page.getBoundingClientRect());
      first.dispatchEvent(
        new MouseEvent('mousedown', { ...at(IN_INVOICE, MAIN_BUTTON_HELD), shiftKey: true }),
      );
      window.dispatchEvent(new MouseEvent('mousemove', at(IN_4711, MAIN_BUTTON_HELD)));
      expect(await selected()).toBe(beside.textContent);
    } finally {
      beside.remove();
    }
  });

  it.each(['ctrlKey', 'metaKey'] as const)(
    'draws a selection as without from a press with %s, unless it asks for a menu',
    async (key) => {
      const page = await draw(1);
      const first = page.querySelector(`.${WORD_CLASS}`);
      if (first === null) {
        throw new Error('the page of the test has no word');
      }
      // Something selected before: not kept beside what is drawn then.
      const last = page.querySelectorAll(`.${WORD_CLASS}`).item(3);
      window.getSelection()?.selectAllChildren(last);
      expect(await selected()).toBe('EUR');
      const at = mouseOver(page.getBoundingClientRect());
      first.dispatchEvent(
        new MouseEvent('mousedown', { ...at(IN_INVOICE, MAIN_BUTTON_HELD), [key]: true }),
      );
      window.dispatchEvent(new MouseEvent('mousemove', at(IN_4711, MAIN_BUTTON_HELD)));
      // On macOS the main button with Ctrl held asks for a menu: nothing
      // is drawn then, and what was selected stays.
      const menu = MAC_OS && key === 'ctrlKey';
      expect(await selected()).toMatch(menu ? /^EUR$/u : /^\w*ice 4\d{0,2}$/u);
    },
  );

  it('ends a selection with the last word that passed as the view scrolls the pointer onto paper', async () => {
    clear();
    const page = await drawBelow(1, LONG_TEXT, LONG_HEIGHT);
    page.classList.add(PAGE_OF_THE_TEST);
    const path = [IN_LATER_LONG_WORD];
    // With the pointer itself: an engine tells of one that rests over the
    // page once the view has scrolled, as moved with no button held.
    await commands.pointerDrag(
      `.${PAGE_OF_THE_TEST}`,
      IN_FIRST_LONG_WORD,
      path,
      SINGLE_CLICK,
      false,
      true,
    );
    let held = true;
    try {
      await selected();
      // Scrolled on by some lines and half a line more: the pointer then
      // rests on the paper between two lines, and is told of there as the
      // button is let go.
      window.scrollTo(0, SCROLLED_LINES * LONG_LINE_PITCH + LONG_LINE_PITCH / 2);
      await commands.pointerRelease();
      held = false;
      const drawn = await selected();
      // The way left the last line that passed within its word.
      const ended = drawn.split('\n').at(-1) ?? '';
      expect(drawn).toContain(`${longWord(LATER_LONG_LINE + SCROLLED_LINES - 1)}\n`);
      expect(ended).not.toBe('');
      expect(longWord(LATER_LONG_LINE + SCROLLED_LINES).startsWith(ended)).toBe(true);
    } finally {
      if (held) {
        await commands.pointerRelease();
      }
      window.scrollTo(0, 0);
    }
  });

  it('follows the pointer no more once the layer is taken away while drawing', async () => {
    const page = await draw(1);
    const layer = page.querySelector(`.${WORD_CLASS}`)?.parentElement;
    const first = page.querySelector(`.${WORD_CLASS}`);
    if (first === null || layer === null || layer === undefined) {
      throw new Error('the page of the test has no word');
    }
    const at = mouseOver(page.getBoundingClientRect());
    first.dispatchEvent(new MouseEvent('mousedown', at(IN_INVOICE, MAIN_BUTTON_HELD)));
    window.dispatchEvent(new MouseEvent('mousemove', at(IN_4711, MAIN_BUTTON_HELD)));
    expect(await selected()).toMatch(/ice 4\d{0,2}$/u);
    const [taken] = pages.splice(-1);
    if (taken === undefined) {
      throw new Error('the test has no page');
    }
    // Following the pointer begins with asking where the layer lies.
    const asked = vi.spyOn(layer, 'getBoundingClientRect');
    try {
      void unmount(taken.layer);
      flushSync();
      asked.mockClear();
      window.dispatchEvent(new MouseEvent('mousemove', at(IN_TOTAL, MAIN_BUTTON_HELD)));
      window.dispatchEvent(new MouseEvent('mouseup', at(IN_TOTAL, NO_BUTTON_HELD)));
      expect(asked).not.toHaveBeenCalled();
    } finally {
      asked.mockRestore();
      taken.page.remove();
    }
  });

  it('draws a selection over three pages, all of the page between taken', async () => {
    const page = await draw(1);
    await drawBelow(1);
    await drawBelow(1);
    const drawn = await drawOver(page, IN_INVOICE, [
      onNextPage(IN_TOTAL),
      onNextPage(onNextPage(IN_TOTAL)),
    ]);
    expect(drawn).toMatch(
      /ice 4711\nTotal\n\nEUR\s+Invoice 4711\nTotal\n\nEUR\s+Invoice 4711\nTo\w*$/u,
    );
  });

  it('ends a selection where a pointer moved fast is told of next, and where its way left the page', async () => {
    const page = await draw(1);
    const [first, second] = page.querySelectorAll(`.${WORD_CLASS}`);
    if (first === undefined || second === undefined) {
      throw new Error('the page of the test has too few words');
    }
    const at = mouseOver(page.getBoundingClientRect());
    // Told of in the first word, then far right of the line: never in the
    // second.
    first.dispatchEvent(new MouseEvent('mousedown', at(IN_INVOICE, MAIN_BUTTON_HELD)));
    window.dispatchEvent(new MouseEvent('mousemove', at(RIGHT_OF_FIRST_LINE, MAIN_BUTTON_HELD)));
    expect(await selected()).toMatch(/ice 4711$/u);
    // And back, nothing selected before: told of in the second word, then
    // left of the line.
    window.getSelection()?.removeAllRanges();
    second.dispatchEvent(new MouseEvent('mousedown', at(IN_4711, MAIN_BUTTON_HELD)));
    window.dispatchEvent(new MouseEvent('mousemove', at(LEFT_OF_FIRST_LINE, MAIN_BUTTON_HELD)));
    expect(await selected()).toMatch(/^Invoice 4\d{0,2}$/u);
    // Told of in the first word, then below the page and never between:
    // the straight way there leaves the page at its lower edge, below its
    // last line.
    window.getSelection()?.removeAllRanges();
    first.dispatchEvent(new MouseEvent('mousedown', at(IN_INVOICE, MAIN_BUTTON_HELD)));
    window.dispatchEvent(new MouseEvent('mousemove', at(BELOW_THE_PAGE, MAIN_BUTTON_HELD)));
    expect(await selected()).toMatch(/ice 4711\nTotal\n\nEUR$/u);
  });

  it('ends a selection drawn off the page below it where the pointer left the page', async () => {
    const drawn = await drawSelection(IN_INVOICE, [IN_4711, BELOW_THE_PAGE]);
    expect(drawn).toMatch(/ice 4711\nTotal\n\nEUR$/u);
  });

  it('leaves a selection as it was as the pointer moves on beside the page', async () => {
    // Off the page to its right, level with its second line, then down
    // beside it to the height of its last.
    const drawn = await drawSelection(IN_INVOICE, [
      IN_4711,
      RIGHT_OF_THE_PAGE,
      FURTHER_DOWN_BESIDE,
    ]);
    expect(drawn).toMatch(/ice 4711\nTotal$/u);
  });

  it('ends a selection where the pointer left the page, between two pages and over the paper of the next', async () => {
    const page = await draw(1);
    await drawBelow(1);
    const between = await drawOver(page, IN_INVOICE, [IN_4711, BELOW_THE_PAGE]);
    expect(between).toMatch(/ice 4711\nTotal\n\nEUR$/u);
    const onNext = await drawOver(page, IN_INVOICE, [IN_4711, onNextPage(BELOW_THE_TEXT)]);
    expect(onNext).toBe(between);
  });

  it('draws a selection on to a word of the next page', async () => {
    const page = await draw(1);
    await drawBelow(1);
    const drawn = await drawOver(page, IN_INVOICE, [IN_4711, onNextPage(IN_TOTAL)]);
    expect(drawn).toMatch(/ice 4711\nTotal\n\nEUR\s+Invoice 4711\nTo\w*$/u);
  });

  it('draws a selection from empty paper to where the pointer left the page for the paper of the next', async () => {
    const page = await draw(1);
    await drawBelow(1);
    expect(await drawOver(page, RIGHT_OF_FIRST_LINE, [onNextPage(BELOW_THE_TEXT)])).toBe(
      '\nTotal\n\nEUR',
    );
  });

  it('ends a selection with a whole word of another page where the engine tells no place in it', async () => {
    const told = ['caretPositionFromPoint', 'caretRangeFromPoint'] as const;
    for (const way of told) {
      Object.defineProperty(document, way, { value: undefined, configurable: true });
    }
    try {
      const page = await draw(1);
      await drawBelow(1);
      const near = await drawOver(page, IN_INVOICE, [onNextPage(NEAR_END_OF_4711)]);
      expect(near).toMatch(/EUR\s+Invoice 4711$/u);
      // Anew, not as a press within what is selected.
      window.getSelection()?.removeAllRanges();
      const far = await drawOver(page, IN_INVOICE, [onNextPage(NEAR_START_OF_INVOICE)]);
      expect(far).toMatch(/EUR\s+$/u);
    } finally {
      for (const way of told) {
        Reflect.deleteProperty(document, way);
      }
    }
  });

  it('draws a selection from and to the places reckoned from how wide the letters are written', async () => {
    const page = await draw(1);
    const layer = page.firstElementChild;
    if (layer === null) {
      throw new Error('the page of the test has no layer');
    }
    const words = textPieces(TEXT, 1).filter((piece): piece is PlacedWord => piece.kind === 'word');
    const widthOf = await measurerWhenLoaded(getComputedStyle(layer).fontFamily);
    const from = nearestPlace(words, IN_INVOICE, widthOf)?.offset ?? 0;
    const to = nearestPlace(words, IN_4711, widthOf)?.offset ?? 0;
    // Within both words, not at an end of either: told apart from whole
    // words.
    expect(from).toBeGreaterThan(0);
    expect(to).toBeLessThan('4711'.length);
    expect(await drawOver(page, IN_INVOICE, [IN_4711])).toBe(
      `${'Invoice'.slice(from)} ${'4711'.slice(0, to)}`,
    );
  });

  it('reckons the place in a word as the engine tells it, or a letter beside it', async () => {
    const page = await draw(1);
    const layer = page.firstElementChild;
    const words = textPieces(TEXT, 1).filter((piece): piece is PlacedWord => piece.kind === 'word');
    const spans = [...page.querySelectorAll(`.${WORD_CLASS}`)];
    if (layer === null) {
      throw new Error('the page of the test has no layer');
    }
    const widthOf = await measurerWhenLoaded(getComputedStyle(layer).fontFamily);
    const origin = page.getBoundingClientRect();
    const asked: {
      caretPositionFromPoint?: (
        x: number,
        y: number,
      ) => { offsetNode: Node; offset: number } | null;
      caretRangeFromPoint?: (x: number, y: number) => Range | null;
    } = document;
    words.forEach((word, index) => {
      for (let across = 1; across < word.width; across += 1) {
        const here = { x: word.left + across, y: word.top + word.height / 2 };
        const position = asked.caretPositionFromPoint?.(origin.left + here.x, origin.top + here.y);
        const range = asked.caretRangeFromPoint?.(origin.left + here.x, origin.top + here.y);
        const node = position?.offsetNode ?? range?.startContainer;
        const offset = position?.offset ?? range?.startOffset ?? Number.NaN;
        expect(node).toBe(spans[index]?.firstChild);
        const reckoned = nearestPlace(words, here, widthOf);
        expect(reckoned?.word).toBe(index);
        expect(Math.abs((reckoned?.offset ?? Number.NaN) - offset)).toBeLessThanOrEqual(
          LETTERS_OFF,
        );
      }
    });
  });
});
