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
// | all the words of some pages selected    | from the first word to the      |
// |                                         | last, a page without words      |
// |                                         | between passed over; those of   |
// |                                         | other pages left out            |
// | the same, no word there                 | nothing changes                 |
// | a word reaching beyond the page         | found on the page and not       |
// |                                         | beyond it, and not scrolled to  |
// | everything on the page selected         | words with spaces, lines with   |
// |                                         | breaks, an empty line between   |
// |                                         | blocks                          |
// | the text of a page far out of view      | copied all the same             |
// | selected                                |                                 |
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
// | a page without words pressed            | nothing selected, the press     |
// |                                         | kept from the engine            |
// | drawn from within a word to within      | from and to the places reckoned |
// | another                                 | in them, not whole words        |
// | a place in a word, reckoned from how    | what the engine tells for it,   |
// | wide its letters are written            | or a letter beside it           |
// | drawn over the paper onto a word of     | still from where it began       |
// | another line                            |                                 |
// | a word selected with a double click,    | that word and all up to the     |
// | drawn on, forth or back                 | pointer                         |
// | a line selected with a triple click,    | that line and all up to the     |
// | drawn on, also to another line          | pointer                         |
// | selected text gripped by a press within | the layer dragged from there    |
// | it, what is selected changed since      | carries the text selected at    |
// |                                         | the grip, selected again        |
// | what is selected changed as the pointer | selected again as at the grip   |
// | moves after a grip, and through a drag  | before the next frame; left as  |
// |                                         | it is once the drag has ended   |
// | the pointer moved with no button held   | gripped no more: what is        |
// | after a grip                            | selected left as it is, a drag  |
// |                                         | then refused                    |
// | a drag of the layer without a grip      | refused, nothing carried        |
// | the button let go after a grip          | nothing selected but the place  |
// |                                         | let go at; a drag then refused  |
// | the layer                               | can be dragged                  |
// | a press within selected text, however   | as the engine leaves it:        |
// | the pointer moves                       | nothing selected, or as it was  |
// | drawn fast, the pointer told of at two  | ending at the place nearest to  |
// | places and at none between              | the second                      |
// | drawn fast off the page, the pointer    | ending at the place nearest to  |
// | told of on it and next below it         | where it is told of below it    |
// | the pointer resting on empty paper, the | as it was                       |
// | button held                             |                                 |
// | drawn off the page, to between two      | ending at the place nearest to  |
// | pages                                   | the pointer in the nearer page, |
// |                                         | the one before where both are   |
// |                                         | as near                         |
// | drawn to between two pages as near, the | ending in the upper all the     |
// | lower laid first                        | same                            |
// | drawn on over a page without words      | ending in the nearer of those   |
// | between two with words                  | two                             |
// | drawn off the page to its side, then on | ending in the line level with   |
// | beside it                               | the pointer                     |
// | drawn on to the paper of the next page  | ending at the place nearest to  |
// |                                         | the pointer in that page        |
// | drawn on over what lies beside the view | as beside the pages: nothing    |
// | the pages are seen in, as a toolbar     | covers them there               |
// | the pointer held below the window       | the view scrolled on, the       |
// |                                         | selection growing with the      |
// |                                         | lines that come into view       |
// | the pointer brought back within the     | scrolled no further             |
// | window                                  |                                 |
// | the button let go below the window, the | scrolled no further             |
// | pointer moved with no button held, a    |                                 |
// | key pressed that is no modifier, a      |                                 |
// | context menu asked for or the window    |                                 |
// | left meanwhile                          |                                 |
// | the pointer held beside a view that     | that view scrolled sideways     |
// | scrolls sideways                        |                                 |
// | the pointer held below a view at its    | nothing scrolled, and no more   |
// | end                                     | asked of the view               |
// | that view scrolled back much later, the | scrolled on by the time of a    |
// | pointer still held below it             | frame, not by the time it stood |
// | drawn on to a word of the next page     | ending in that word             |
// | drawn from empty paper to the paper of  | from the place nearest to the   |
// | the next page                           | press to the one nearest to the |
// |                                         | pointer                         |
// | another button pressed and let go while | drawn on as before              |
// | drawing                                 |                                 |
// | the view scrolled under a pointer that  | ending at the place nearest to  |
// | rests, the button held                  | where the pointer stands on the |
// |                                         | page then                       |
// | the page moved under a pointer that     | as it was, until the pointer is |
// | rests, neither scrolled nor resized     | told of again                   |
// | the pointer moved over what covers the  | as it was over it, drawn on     |
// | page, then on past it                   | past it                         |
// | the pointer itself moved onto what      | as it was: its events name what |
// | covers the page, and on over the pages  | lies under it, and the engine   |
// |                                         | is not asked                    |
// | told of past it and then over it,       | ending at the place past it     |
// | before a frame is drawn                 |                                 |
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
// | something else selected by a command    | left as the command set it;     |
// | while drawing                           | drawn on again with the next    |
// |                                         | move of the pointer             |
// | the view scrolled after that, the       | drawn on over what the command  |
// | command having selected something else  | selected                        |
// | the button let go where the pointer was | left as a command set it since  |
// | told of last                            |                                 |
// | the same, the view scrolled under the   | left as that drew it on         |
// | pointer or the page shown larger        |                                 |
// | meanwhile                               |                                 |
// | the button let go elsewhere             | drawn on to there               |
// | the main button pressed anew while      | drawn no further                |
// | drawing                                 |                                 |
// | pressed between two pages, drawn on to  | from the place nearest to the   |
// | a word of the lower                     | press, in the upper where both  |
// |                                         | are as near                     |
// | pressed beside a page, on what the      | kept from the engine, and drawn |
// | pages lie in                            | from the place nearest to the   |
// |                                         | press                           |
// | pressed beside a page without words,    | kept from the engine, nothing   |
// | the only one                            | selected                        |
// | pressed on what the view lies in, on    | left to the engine              |
// | what holds no page, or beside a page as |                                 |
// | a menu is asked for                     |                                 |
// | pressed beside a page, the press kept   | not taken: nothing drawn        |
// | from the engine by what heard it before |                                 |
// | drawn in a view, the page of another    | beginning and ending in the     |
// | view lying in the same place, unseen,   | page of the view drawn in       |
// | as that of a tab not shown              |                                 |
// | pressed beside the page of that view    | kept from the engine, and drawn |
// |                                         | in the page of that view        |
// | a word pressed with Shift held, what is | drawn as without Shift          |
// | selected begun in the unseen view       |                                 |
// | a press that asks for a menu, however   | nothing drawn                   |
// | the pointer moves then                  |                                 |
// | a word pressed with Shift held, what is | drawn as without Shift          |
// | selected begun beside the pages         |                                 |
// | a press on a word or on paper           | kept from the engine            |
// | a press within selected text, or one    | left to the engine              |
// | that asks for a menu                    |                                 |
// | a press on a page in a view that takes  | that view has the focus, asked  |
// | the focus                               | not to scroll for it            |
// | a press on a page nothing around takes  | the field that had the focus    |
// | the focus                               | has it no more                  |
// | a word pressed with Ctrl or Meta held   | drawn as without                |
// | the same with Ctrl on macOS, where it   | nothing drawn                   |
// | asks for a menu                         |                                 |
// | the view scrolled under a pointer that  | ending in the nearer line, at   |
// | comes to rest on paper between two      | the place above or below it; in |
// | lines                                   | the upper at the middle         |
// | the layer taken away while drawing      | the pointer followed no more    |
// | drawn over three pages                  | all of the page between taken   |

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { commands } from 'vitest/browser';

import type { ElementPoint } from '../../../../tools/browser-commands.ts';

import type { PageText } from '#lib/ipc/bindings/PageText.ts';

import { MAC_OS } from './actions.ts';
import { SUBPIXEL } from './layout-testing.ts';
import {
  DOUBLE_CLICK,
  MAIN_BUTTON_HELD,
  NO_BUTTON_HELD,
  SECONDARY_BUTTON,
  SECONDARY_BUTTON_HELD,
  SINGLE_CLICK,
  TRIPLE_CLICK,
} from './pointer.ts';
import {
  DRAGGED_KIND,
  edgeScroll,
  layerTextRendering,
  measurerWhenLoaded,
  nearestPlace,
  type PlacedWord,
  selectAllWords,
  textPieces,
  WORD_CLASS,
} from './text-layer.ts';
import TextLayer from './TextLayer.svelte';

// A face the tests add to the page without loading it, so that the layer
// is drawn while its font is still on the way: any file of a font does.
import LATE_FONT from '#lib/assets/fonts/ibm-plex-mono/IBMPlexMono-Regular.woff2?url';
const LATE_FAMILY = 'Late Test Face';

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

/**
 * How many pages a test lays below those the window shows, for one that is
 * far out of view.
 */
const PAGES_BEYOND = 10;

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
    // Written as the canvas measures (text-layer.ts); a keyword of CSS is
    // matched without regard to case.
    const layer = page.firstElementChild;
    expect(layer === null ? undefined : getComputedStyle(layer).textRendering.toLowerCase()).toBe(
      (layerTextRendering() ?? 'auto').toLowerCase(),
    );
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

  it('measures its words once a font still on the way has arrived', async () => {
    // Measured before, the words would be stretched by the widths of the
    // font standing in, and stand off their print once the face arrives.
    const face = new FontFace(LATE_FAMILY, `url(${LATE_FONT})`);
    document.fonts.add(face);
    document.body.style.fontFamily = `'${LATE_FAMILY}', serif`;
    try {
      expect(face.status).toBe('unloaded');
      const page = await draw(1);
      expect(face.status).toBe('loaded');
      const printed = TEXT.lines.flatMap((line) => line.words);
      boxes(page).forEach((each, index) => {
        expect(Math.abs(each.width - (printed[index]?.width ?? 0))).toBeLessThan(SUBPIXEL);
      });
    } finally {
      document.body.style.removeProperty('font-family');
      document.fonts.delete(face);
    }
  });

  it('cuts a word off that reaches beyond the page: found on the page, and not beyond it', async () => {
    clear();
    // A word printed over the right edge of the page, as far beyond it
    // as it lies on it.
    const reach = 20;
    const over = word('Over', PAGE.width - reach, 20, 2 * reach);
    const page = await drawBelow(1, { lines: [{ words: [over], endsBlock: true }] });
    const span = page.querySelector(`.${WORD_CLASS}`);
    const origin = page.getBoundingClientRect();
    const level = origin.top + over.top + over.height / 2;
    // What lets an engine pass by the words of a page a point does not
    // fall on, when it is asked what lies there.
    expect(document.elementFromPoint(origin.right - reach / 2, level)).toBe(span);
    expect(document.elementFromPoint(origin.right + reach / 2, level)).not.toBe(span);
    // And nothing of it can be scrolled to.
    const style = getComputedStyle(span?.parentElement ?? page);
    expect(style.overflowX).toBe('clip');
    expect(style.overflowY).toBe('clip');
  });

  it('selects all the words of the pages within an element, and no others', async () => {
    const within = document.createElement('div');
    clear();
    document.body.append(within);
    try {
      within.append(await drawBelow(1), await drawBelow(1, { lines: [] }), await drawBelow(1));
      await drawBelow(1);
      expect(selectAllWords(within)).toBe(true);
      expect(window.getSelection()?.toString()).toMatch(
        /^Invoice 4711\nTotal\n\nEUR\s+Invoice 4711\nTotal\n\nEUR$/u,
      );
    } finally {
      clear();
      within.remove();
    }
  });

  it('selects nothing where there is no word, and leaves what is selected', async () => {
    clear();
    const page = await drawBelow(1, { lines: [] });
    const beside = document.createElement('p');
    beside.textContent = 'beside the page';
    document.body.append(beside);
    try {
      window.getSelection()?.selectAllChildren(beside);
      expect(selectAllWords(page)).toBe(false);
      expect(window.getSelection()?.toString()).toBe(beside.textContent);
    } finally {
      beside.remove();
    }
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

  it('copies the text of a page far out of view', async () => {
    clear();
    const far = Math.ceil(window.innerHeight / (PAGE.height + PAGE_GAP)) + PAGES_BEYOND;
    let last = await drawBelow(1);
    for (let page = 1; page < far; page += 1) {
      last = await drawBelow(1);
    }
    // Far below what the window shows.
    expect(last.getBoundingClientRect().top).toBeGreaterThan(window.innerHeight);
    window.getSelection()?.selectAllChildren(document.body);
    const copied = window.getSelection()?.toString() ?? '';
    expect(copied.split('EUR')).toHaveLength(far + 1);
    expect(copied.trimEnd().endsWith('EUR')).toBe(true);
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

  /**
   * How many frames a test lets pass for what moved the pages to be told
   * of and the selection to be drawn after it, and to see that nothing
   * scrolls any more.
   */
  const FRAMES_TO_SETTLE = 10;

  /** How far beyond the edge of a view a test holds the pointer, in pixels. */
  const BEYOND_THE_EDGE = 50;

  /** How high a test makes the document so that it scrolls, in pixels. */
  const SCROLLING_HEIGHT = 4000;

  /** What is selected once the selection is put right, before the next frame. */
  async function selected(): Promise<string> {
    await new Promise((frame) => requestAnimationFrame(frame));
    return window.getSelection()?.toString() ?? '';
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
  // On the paper near the lower edge of the page, right of all its lines.
  const NEAR_THE_LOWER_EDGE = { x: 250, y: PAGE.height - PAGE_GAP };
  // Between the page and the next, nearer to the next.
  const JUST_ABOVE_THE_NEXT_PAGE = { x: 150, y: PAGE.height + PAGE_GAP - 2 };
  /** How high the toolbar above the view of a test is, in pixels. */
  const TOOLBAR_HEIGHT = 40;
  /**
   * Within how long a selection is to have grown as the view is scrolled
   * on, in milliseconds.
   */
  const GROWS_WITHIN_MS = 5000;
  // Beside the page to its right, level with its second line; and further
  // down beside it, level with its last.
  const RIGHT_OF_THE_PAGE = { x: PAGE.width + PAGE_GAP, y: 46 };
  const FURTHER_DOWN_BESIDE = { x: PAGE.width + PAGE_GAP, y: 86 };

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

  /** A press of the main button as an engine tells of it: one that can be kept from it. */
  const pressAt = (init: MouseEventInit): MouseEvent =>
    new MouseEvent('mousedown', { ...init, cancelable: true });

  /** Lets as many frames pass as `count` says. */
  async function frames(count: number): Promise<void> {
    for (let passed = 0; passed < count; passed += 1) {
      await new Promise((frame) => requestAnimationFrame(frame));
    }
  }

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

  it('selects nothing with a press on a page without words, kept from the engine', async () => {
    clear();
    const page = await drawBelow(1, { lines: [] });
    const beside = document.createElement('p');
    beside.textContent = 'beside the page';
    document.body.append(beside);
    try {
      window.getSelection()?.selectAllChildren(beside);
      const at = mouseOver(page.getBoundingClientRect());
      const press = pressAt(at(IN_INVOICE, MAIN_BUTTON_HELD));
      page.firstElementChild?.dispatchEvent(press);
      expect(press.defaultPrevented).toBe(true);
      window.dispatchEvent(new MouseEvent('mousemove', at(IN_4711, MAIN_BUTTON_HELD)));
      expect(await selected()).toBe('');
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

  it('tells what covers the page from what the events of the mouse name, without asking the engine', async () => {
    const page = await draw(1);
    await drawBelow(1);
    page.classList.add(PAGE_OF_THE_TEST);
    const cover = document.createElement('div');
    cover.style.position = 'absolute';
    for (const side of ['left', 'top', 'width', 'height'] as const) {
      cover.style[side] = `${String(OVER_4711[side])}px`;
    }
    page.append(cover);
    const asked = vi.spyOn(document, 'elementFromPoint');
    try {
      // With the pointer itself, whose events name what lies under it:
      // onto what covers the second word, where the selection stays.
      const onto = await drawOver(page, IN_INVOICE, [IN_4711]);
      expect(onto).toMatch(/ice$/u);
      // And on over the paper, between the pages and onto the next.
      window.getSelection()?.removeAllRanges();
      const on = await drawOver(page, IN_INVOICE, [
        BELOW_THE_TEXT,
        BELOW_THE_PAGE,
        onNextPage(IN_TOTAL),
      ]);
      expect(on).toMatch(/EUR\s+Invoice 4711\nTo\w*$/u);
      expect(asked).not.toHaveBeenCalled();
    } finally {
      asked.mockRestore();
    }
  });

  it('ends a selection by the last place nothing covers where a pointer moved fast is told of over what covers the page', async () => {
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
    // Told of right of the line and then over what covers its second
    // word, before a frame is drawn.
    first.dispatchEvent(new MouseEvent('mousedown', at(IN_INVOICE, MAIN_BUTTON_HELD)));
    window.dispatchEvent(new MouseEvent('mousemove', at(RIGHT_OF_FIRST_LINE, MAIN_BUTTON_HELD)));
    window.dispatchEvent(new MouseEvent('mousemove', at(IN_4711, MAIN_BUTTON_HELD)));
    expect(await selected()).toMatch(/ice 4711$/u);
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
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Control' }));
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Unidentified' }));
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

  it('draws a selection on as the view scrolls under a resting pointer', async () => {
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
      // The view scrolled on by some lines under the pointer, which rests:
      // it stands over the line that has come to lie under it. The scroll
      // is told of with the next frame, and the selection drawn before the
      // one after.
      window.scrollTo(0, SCROLLED_LINES * LONG_LINE_PITCH);
      await selected();
      const after = await selected();
      expect(after).toContain(longWord(LATER_LONG_LINE + SCROLLED_LINES - 1));
      expect(after).not.toContain(longWord(LATER_LONG_LINE + SCROLLED_LINES + 1));
    } finally {
      window.scrollTo(0, 0);
    }
  });

  it('leaves a selection as it was as the page moves under a resting pointer, neither scrolled nor resized, until the pointer is told of again', async () => {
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

  it('leaves what a command selects while drawing, until the pointer is told of elsewhere', async () => {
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
    // The pointer rests: what a command selects stays.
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

  it('draws a selection on over what a command selected as the view scrolls', async () => {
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
      await selected();
      window.getSelection()?.selectAllChildren(page);
      expect(await selected()).toContain(longWord(LONG_LINES - 1));
      // The pages move under the pointer. The scroll is told of with the
      // next frame, and the selection drawn before the one after.
      window.scrollTo(0, SCROLLED_LINES * LONG_LINE_PITCH);
      await selected();
      const drawn = await selected();
      expect(drawn).toContain(longWord(LATER_LONG_LINE + SCROLLED_LINES - 1));
      expect(drawn).not.toContain(longWord(LATER_LONG_LINE + SCROLLED_LINES + 1));
    } finally {
      window.scrollTo(0, 0);
    }
  });

  it('leaves what a command selected as the button is let go where the pointer was told of last', async () => {
    const page = await draw(1);
    const first = page.querySelector(`.${WORD_CLASS}`);
    if (first === null) {
      throw new Error('the page of the test has no word');
    }
    const at = mouseOver(page.getBoundingClientRect());
    first.dispatchEvent(new MouseEvent('mousedown', at(IN_INVOICE, MAIN_BUTTON_HELD)));
    window.dispatchEvent(new MouseEvent('mousemove', at(IN_4711, MAIN_BUTTON_HELD)));
    await selected();
    window.getSelection()?.selectAllChildren(page);
    const all = await selected();
    window.dispatchEvent(new MouseEvent('mouseup', at(IN_4711, NO_BUTTON_HELD)));
    expect(await selected()).toBe(all);
    expect(all).toContain('EUR');
  });

  it('draws a selection on to where the button is let go elsewhere', async () => {
    const page = await draw(1);
    const first = page.querySelector(`.${WORD_CLASS}`);
    if (first === null) {
      throw new Error('the page of the test has no word');
    }
    const at = mouseOver(page.getBoundingClientRect());
    first.dispatchEvent(new MouseEvent('mousedown', at(IN_INVOICE, MAIN_BUTTON_HELD)));
    window.dispatchEvent(new MouseEvent('mousemove', at(IN_4711, MAIN_BUTTON_HELD)));
    await selected();
    window.dispatchEvent(new MouseEvent('mouseup', at(IN_TOTAL, NO_BUTTON_HELD)));
    const drawn = await selected();
    expect(drawn).toContain('4711');
    expect(drawn).toMatch(/\nTo\w{0,3}$/u);
  });

  it('leaves a selection as the view scrolling drew it on as the button is let go', async () => {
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
      window.scrollTo(0, SCROLLED_LINES * LONG_LINE_PITCH);
      await frames(FRAMES_TO_SETTLE);
      const drawn = await selected();
      expect(drawn).toContain(longWord(LATER_LONG_LINE + SCROLLED_LINES - 1));
      expect(drawn).not.toContain(longWord(LATER_LONG_LINE + SCROLLED_LINES + 1));
      await commands.pointerRelease();
      held = false;
      expect(await selected()).toBe(drawn);
    } finally {
      if (held) {
        await commands.pointerRelease();
      }
      window.scrollTo(0, 0);
    }
  });

  it('leaves a selection as the page shown larger drew it on as the button is let go', async () => {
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
      expect(await selected()).toContain(longWord(LATER_LONG_LINE));
      shown.scale = ZOOMED;
      page.style.width = `${String(PAGE.width * ZOOMED)}px`;
      page.style.height = `${String(LONG_HEIGHT * ZOOMED)}px`;
      flushSync();
      await frames(FRAMES_TO_SETTLE);
      const drawn = await selected();
      expect(drawn).toContain(longWord(LONG_LINE_THERE_ZOOMED - 1));
      expect(drawn).not.toContain(longWord(LONG_LINE_THERE_ZOOMED + 1));
      await commands.pointerRelease();
      held = false;
      expect(await selected()).toBe(drawn);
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
    // Pressed anew on what holds no page: the button held was let go
    // untold.
    const beside = document.createElement('p');
    document.body.append(beside);
    try {
      beside.dispatchEvent(new MouseEvent('mousedown', at(IN_4711, MAIN_BUTTON_HELD)));
      window.getSelection()?.selectAllChildren(page);
      const all = await selected();
      expect(all).toContain('EUR');
      expect(await selected()).toBe(all);
    } finally {
      beside.remove();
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

  it('draws a selection as without Shift from a word pressed with it held, what is selected begun beside the pages', async () => {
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
      expect(await selected()).toMatch(/^\w*ice 4\d{0,2}$/u);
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

  it('ends a selection in the line nearest to the pointer as the view scrolls it onto paper', async () => {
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
      // As near to the line above as to the one below: within the upper,
      // at the place above the pointer.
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

  it('ends a selection where a pointer moved fast is told of next, on the page or below it', async () => {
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
    // the place nearest to there is the end of its last line.
    window.getSelection()?.removeAllRanges();
    first.dispatchEvent(new MouseEvent('mousedown', at(IN_INVOICE, MAIN_BUTTON_HELD)));
    window.dispatchEvent(new MouseEvent('mousemove', at(BELOW_THE_PAGE, MAIN_BUTTON_HELD)));
    expect(await selected()).toMatch(/ice 4711\nTotal\n\nEUR$/u);
  });

  it('ends a selection drawn off the page below it where the pointer left the page', async () => {
    const drawn = await drawSelection(IN_INVOICE, [IN_4711, BELOW_THE_PAGE]);
    expect(drawn).toMatch(/ice 4711\nTotal\n\nEUR$/u);
  });

  it('draws a selection on beside the page, to the line level with the pointer', async () => {
    // Off the page to its right, level with its second line, then down
    // beside it to the height of its last.
    expect(await drawSelection(IN_INVOICE, [IN_4711, RIGHT_OF_THE_PAGE])).toMatch(
      /ice 4711\nTotal$/u,
    );
    const further = await drawSelection(IN_INVOICE, [
      IN_4711,
      RIGHT_OF_THE_PAGE,
      FURTHER_DOWN_BESIDE,
    ]);
    expect(further).toMatch(/ice 4711\nTotal\n\nEUR$/u);
  });

  it('draws a selection on over what lies beside the view, not as over what covers the pages', async () => {
    // A view that scrolls its pages, and a toolbar above it.
    const toolbar = document.createElement('div');
    toolbar.style.height = `${String(TOOLBAR_HEIGHT)}px`;
    const view = document.createElement('div');
    view.style.overflow = 'auto';
    view.style.height = `${String(PAGE.height / 2)}px`;
    clear();
    document.body.append(toolbar, view);
    try {
      const page = await drawBelow(1);
      view.append(page);
      const total = page.querySelectorAll(`.${WORD_CLASS}`).item(2);
      const at = mouseOver(page.getBoundingClientRect());
      total.dispatchEvent(new MouseEvent('mousedown', at(IN_TOTAL, MAIN_BUTTON_HELD)));
      // Over the toolbar, above the first line and right of it.
      window.dispatchEvent(
        new MouseEvent(
          'mousemove',
          at({ x: RIGHT_OF_FIRST_LINE.x, y: -TOOLBAR_HEIGHT / 2 }, MAIN_BUTTON_HELD),
        ),
      );
      expect(await selected()).toMatch(/^\nTo\w{0,3}$/u);
    } finally {
      toolbar.remove();
      view.remove();
    }
  });

  it('scrolls the view on under a pointer held below the window, the selection growing with what comes into view', async () => {
    clear();
    const page = await drawBelow(1, LONG_TEXT, LONG_HEIGHT);
    page.classList.add(PAGE_OF_THE_TEST);
    const path = [
      IN_LATER_LONG_WORD,
      { x: IN_LATER_LONG_WORD.x, y: window.innerHeight + PAGE_GAP },
    ];
    await commands.pointerDrag(
      `.${PAGE_OF_THE_TEST}`,
      IN_FIRST_LONG_WORD,
      path,
      SINGLE_CLICK,
      false,
      true,
    );
    try {
      // More lines than the window shows at once.
      const beyond = Math.ceil(window.innerHeight / LONG_LINE_PITCH) + SCROLLED_LINES;
      await expect.poll(selected, { timeout: GROWS_WITHIN_MS }).toContain(longWord(beyond));
    } finally {
      await commands.pointerRelease();
      window.scrollTo(0, 0);
    }
  });

  it('ends a selection between two pages in the nearer, and on the paper of the next at the place nearest there', async () => {
    const page = await draw(1);
    await drawBelow(1);
    // As near to the one page as to the other: the one before.
    const between = await drawOver(page, IN_INVOICE, [IN_4711, BELOW_THE_PAGE]);
    expect(between).toMatch(/ice 4711\nTotal\n\nEUR$/u);
    // Nearer to the next: its first line, right of which the pointer stands.
    window.getSelection()?.removeAllRanges();
    const nearer = await drawOver(page, IN_INVOICE, [IN_4711, JUST_ABOVE_THE_NEXT_PAGE]);
    expect(nearer).toMatch(/EUR\s+Invoice 4711$/u);
    // On its paper below its text: all of it.
    window.getSelection()?.removeAllRanges();
    const onNext = await drawOver(page, IN_INVOICE, [IN_4711, onNextPage(BELOW_THE_TEXT)]);
    expect(onNext).toMatch(/EUR\s+Invoice 4711\nTotal\n\nEUR$/u);
  });

  it('draws a selection on to a word of the next page', async () => {
    const page = await draw(1);
    await drawBelow(1);
    const drawn = await drawOver(page, IN_INVOICE, [IN_4711, onNextPage(IN_TOTAL)]);
    expect(drawn).toMatch(/ice 4711\nTotal\n\nEUR\s+Invoice 4711\nTo\w*$/u);
  });

  it('ends a selection between two pages as near in the upper, whichever was laid first', async () => {
    // The page laid second moved above the one laid first.
    const lower = await draw(1);
    const upper = await drawBelow(1);
    lower.before(upper);
    lower.style.marginTop = `${String(PAGE_GAP)}px`;
    const first = upper.querySelector(`.${WORD_CLASS}`);
    if (first === null) {
      throw new Error('the page of the test has no word');
    }
    const at = mouseOver(upper.getBoundingClientRect());
    first.dispatchEvent(new MouseEvent('mousedown', at(IN_INVOICE, MAIN_BUTTON_HELD)));
    window.dispatchEvent(new MouseEvent('mousemove', at(BELOW_THE_PAGE, MAIN_BUTTON_HELD)));
    expect(await selected()).toMatch(/^\w*ice 4711\nTotal\n\nEUR$/u);
  });

  it('draws a selection on over a page without words, to the nearer of the pages with words', async () => {
    const page = await draw(1);
    await drawBelow(1, { lines: [] });
    await drawBelow(1);
    const first = page.querySelector(`.${WORD_CLASS}`);
    if (first === null) {
      throw new Error('the page of the test has no word');
    }
    const at = mouseOver(page.getBoundingClientRect());
    first.dispatchEvent(new MouseEvent('mousedown', at(IN_INVOICE, MAIN_BUTTON_HELD)));
    // In the upper part of the page without words: nearer to the first.
    window.dispatchEvent(
      new MouseEvent('mousemove', at(onNextPage(ABOVE_THE_TEXT), MAIN_BUTTON_HELD)),
    );
    expect(await selected()).toMatch(/^\w*ice 4711\nTotal\n\nEUR$/u);
    // In its lower part: nearer to the third, right of whose first line
    // the pointer stands.
    window.dispatchEvent(
      new MouseEvent('mousemove', at(onNextPage(NEAR_THE_LOWER_EDGE), MAIN_BUTTON_HELD)),
    );
    expect(await selected()).toMatch(/EUR\s+Invoice 4711$/u);
  });

  it('draws a selection from empty paper to the place nearest to the pointer on the paper of the next page', async () => {
    const page = await draw(1);
    await drawBelow(1);
    expect(await drawOver(page, RIGHT_OF_FIRST_LINE, [onNextPage(BELOW_THE_TEXT)])).toMatch(
      /^\nTotal\n\nEUR\s+Invoice 4711\nTotal\n\nEUR$/u,
    );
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
  it('keeps a press on the layer from the engine, but not one within selected text or one that asks for a menu', async () => {
    const page = await draw(1);
    const [first, second] = page.querySelectorAll(`.${WORD_CLASS}`);
    if (first === undefined || second === undefined) {
      throw new Error('the page of the test has too few words');
    }
    const at = mouseOver(page.getBoundingClientRect());
    const onWord = pressAt(at(IN_INVOICE, MAIN_BUTTON_HELD));
    first.dispatchEvent(onWord);
    expect(onWord.defaultPrevented).toBe(true);
    window.dispatchEvent(new MouseEvent('mousemove', at(RIGHT_OF_FIRST_LINE, MAIN_BUTTON_HELD)));
    window.dispatchEvent(new MouseEvent('mouseup', at(RIGHT_OF_FIRST_LINE, NO_BUTTON_HELD)));
    expect(await selected()).toMatch(/ice 4711$/u);
    const within = pressAt(at(IN_4711, MAIN_BUTTON_HELD));
    second.dispatchEvent(within);
    expect(within.defaultPrevented).toBe(false);
    window.dispatchEvent(new MouseEvent('mouseup', at(IN_4711, NO_BUTTON_HELD)));
    const menu = pressAt({ ...at(IN_INVOICE, BOTH_HELD), button: SECONDARY_BUTTON });
    first.dispatchEvent(menu);
    expect(menu.defaultPrevented).toBe(false);
    const onPaper = pressAt(at(BELOW_THE_TEXT, MAIN_BUTTON_HELD));
    page.firstElementChild?.dispatchEvent(onPaper);
    expect(onPaper.defaultPrevented).toBe(true);
  });

  it('gives the focus to the view around a page pressed, asked not to scroll for it', async () => {
    const view = document.createElement('div');
    view.tabIndex = 0;
    clear();
    document.body.append(view);
    const focused = vi.spyOn(view, 'focus');
    try {
      const page = await drawBelow(1);
      view.append(page);
      const at = mouseOver(page.getBoundingClientRect());
      page.firstElementChild?.dispatchEvent(pressAt(at(BELOW_THE_TEXT, MAIN_BUTTON_HELD)));
      expect(document.activeElement).toBe(view);
      expect(focused).toHaveBeenCalledWith({ preventScroll: true });
    } finally {
      focused.mockRestore();
      view.remove();
    }
  });

  it('takes the focus from a field as a page is pressed that nothing around takes the focus', async () => {
    const page = await draw(1);
    const field = document.createElement('input');
    document.body.append(field);
    try {
      field.focus();
      expect(document.activeElement).toBe(field);
      const at = mouseOver(page.getBoundingClientRect());
      page.firstElementChild?.dispatchEvent(pressAt(at(BELOW_THE_TEXT, MAIN_BUTTON_HELD)));
      expect(document.activeElement).not.toBe(field);
    } finally {
      field.remove();
    }
  });

  /** A point below the window, from the corner of a page at `origin`. */
  const belowTheWindow = (origin: DOMRect): ElementPoint => ({
    x: IN_FIRST_LONG_WORD.x,
    y: window.innerHeight + BEYOND_THE_EDGE - origin.top,
  });

  /**
   * Presses the first word of the long page and holds the pointer below
   * the window until the view has scrolled on, the button left held for
   * the test to let go. With the pointer itself: once a view has scrolled,
   * an engine tells of a pointer that rests over the page as moved, with
   * the buttons it holds, which would end a selection drawn by events of
   * the test alone.
   */
  async function scrollBelowTheWindow(): Promise<void> {
    clear();
    const page = await drawBelow(1, LONG_TEXT, LONG_HEIGHT);
    page.classList.add(PAGE_OF_THE_TEST);
    const path = [IN_LATER_LONG_WORD, belowTheWindow(page.getBoundingClientRect())];
    await commands.pointerDrag(
      `.${PAGE_OF_THE_TEST}`,
      IN_FIRST_LONG_WORD,
      path,
      SINGLE_CLICK,
      false,
      true,
    );
    await expect
      .poll(() => window.scrollY, { timeout: GROWS_WITHIN_MS })
      .toBeGreaterThan(LONG_LINE_PITCH);
  }

  /** Whether the document scrolls on over the frames a test lets pass. */
  async function scrollsOn(): Promise<boolean> {
    await frames(FRAMES_TO_SETTLE);
    const from = window.scrollY;
    await frames(FRAMES_TO_SETTLE);
    return window.scrollY !== from;
  }

  it('scrolls the view on under a pointer held below the window, and no further once it is back within', async () => {
    try {
      await scrollBelowTheWindow();
      // The line the lower edge of the window lay on at first has come
      // into view, and is selected with those before it.
      const shownAtFirst = Math.floor(window.innerHeight / LONG_LINE_PITCH);
      await expect.poll(selected, { timeout: GROWS_WITHIN_MS }).toContain(longWord(shownAtFirst));
      expect(await scrollsOn()).toBe(true);
      // Back onto the page, to the middle of what the window shows of it:
      // still within the window, however far the view scrolls on until
      // the pointer is there.
      const within = { x: IN_FIRST_LONG_WORD.x, y: window.scrollY + window.innerHeight / 2 };
      await commands.pointerMove(`.${PAGE_OF_THE_TEST}`, within);
      expect(await scrollsOn()).toBe(false);
    } finally {
      await commands.pointerRelease();
      window.scrollTo(0, 0);
    }
  });

  it.each([
    ['the pointer moves with no button held', () => new MouseEvent('mousemove')],
    ['a key is pressed that is no modifier', () => new KeyboardEvent('keydown', { key: 'Escape' })],
    ['a context menu is asked for', () => new MouseEvent('contextmenu')],
    ['the window is left', () => new Event('blur')],
    ['the button is told of as let go', () => new MouseEvent('mouseup')],
  ])('scrolls the view no further under a pointer below the window once %s', async (_, told) => {
    try {
      await scrollBelowTheWindow();
      window.dispatchEvent(told());
      expect(await scrollsOn()).toBe(false);
    } finally {
      await commands.pointerRelease();
      window.scrollTo(0, 0);
    }
  });

  it('scrolls the view no further once the button of the pointer itself is let go below the window', async () => {
    let held = true;
    try {
      await scrollBelowTheWindow();
      await commands.pointerRelease();
      held = false;
      expect(await scrollsOn()).toBe(false);
    } finally {
      if (held) {
        await commands.pointerRelease();
      }
      window.scrollTo(0, 0);
    }
  });

  it('puts a selection back that is taken away as the button is let go, as an engine does at times', async () => {
    const page = await draw(1);
    const first = page.querySelector(`.${WORD_CLASS}`);
    if (first === null) {
      throw new Error('the page of the test has no word');
    }
    const at = mouseOver(page.getBoundingClientRect());
    first.dispatchEvent(pressAt(at(IN_INVOICE, MAIN_BUTTON_HELD)));
    window.dispatchEvent(new MouseEvent('mousemove', at(IN_4711, MAIN_BUTTON_HELD)));
    const drawn = await selected();
    expect(drawn).toMatch(/ice 4\d{0,2}$/u);
    window.dispatchEvent(new MouseEvent('mouseup', at(IN_4711, NO_BUTTON_HELD)));
    window.getSelection()?.removeAllRanges();
    expect(await selected()).toBe(drawn);
    // Taken away later, as by a command: left so.
    window.getSelection()?.removeAllRanges();
    expect(await selected()).toBe('');
  });

  it('scrolls a view sideways under a pointer held beside it, and not the document', async () => {
    const view = document.createElement('div');
    view.style.overflow = 'auto';
    view.style.width = `${String(PAGE.width / 2)}px`;
    clear();
    document.body.append(view);
    try {
      const page = await drawBelow(1);
      view.append(page);
      const first = page.querySelector(`.${WORD_CLASS}`);
      if (first === null) {
        throw new Error('the page of the test has no word');
      }
      const at = mouseOver(page.getBoundingClientRect());
      first.dispatchEvent(pressAt(at(IN_INVOICE, MAIN_BUTTON_HELD)));
      window.dispatchEvent(
        new MouseEvent(
          'mousemove',
          at({ x: PAGE.width / 2 + BEYOND_THE_EDGE, y: IN_INVOICE.y }, MAIN_BUTTON_HELD),
        ),
      );
      await expect.poll(() => view.scrollLeft, { timeout: GROWS_WITHIN_MS }).toBeGreaterThan(0);
      expect(view.scrollTop).toBe(0);
      expect(window.scrollX).toBe(0);
      expect(window.scrollY).toBe(0);
    } finally {
      window.dispatchEvent(new MouseEvent('mouseup'));
      view.remove();
    }
  });

  it('asks no more of a view at its end under a pointer held below it', async () => {
    const view = document.createElement('div');
    view.style.overflow = 'auto';
    view.style.height = `${String(PAGE.height / 2)}px`;
    clear();
    document.body.append(view);
    const asked = vi.spyOn(view, 'scrollBy');
    try {
      const page = await drawBelow(1);
      view.append(page);
      view.scrollTop = PAGE.height;
      const atItsEnd = view.scrollTop;
      expect(atItsEnd).toBeGreaterThan(0);
      const at = mouseOver(page.getBoundingClientRect());
      page.firstElementChild?.dispatchEvent(pressAt(at(BELOW_THE_TEXT, MAIN_BUTTON_HELD)));
      window.dispatchEvent(
        new MouseEvent(
          'mousemove',
          at({ x: BELOW_THE_TEXT.x, y: PAGE.height + BEYOND_THE_EDGE }, MAIN_BUTTON_HELD),
        ),
      );
      await expect.poll(() => asked.mock.calls.length, { timeout: GROWS_WITHIN_MS }).toBe(1);
      await frames(FRAMES_TO_SETTLE);
      expect(asked).toHaveBeenCalledTimes(1);
      expect(view.scrollTop).toBe(atItsEnd);
    } finally {
      asked.mockRestore();
      window.dispatchEvent(new MouseEvent('mouseup'));
      view.remove();
    }
  });

  // When the frames of a test that draws them by hand are drawn, as frames
  // tell the time, in milliseconds: the first, how long after it the next,
  // and how long the view of the test then stands at its end.
  const FIRST_FRAME_AT = 1000;
  const FRAME_MS = 16;
  const STOOD_MS = 5000;

  it('scrolls a view on by the time of a frame once it is scrolled back from its end, not by the time it stood there', async () => {
    const view = document.createElement('div');
    view.style.overflow = 'auto';
    view.style.height = `${String(PAGE.height / 2)}px`;
    clear();
    document.body.append(view);
    const page = await drawBelow(1);
    view.append(page);
    view.scrollTop = PAGE.height;
    // The frames are drawn by hand from here, each at a time the test names.
    const waiting: FrameRequestCallback[] = [];
    const frame = vi
      .spyOn(window, 'requestAnimationFrame')
      .mockImplementation((drawn) => waiting.push(drawn));
    const drawFrame = (now: number): void => {
      for (const drawn of waiting.splice(0)) {
        drawn(now);
      }
    };
    const asked = vi.spyOn(view, 'scrollBy');
    try {
      const at = mouseOver(page.getBoundingClientRect());
      page.firstElementChild?.dispatchEvent(pressAt(at(BELOW_THE_TEXT, MAIN_BUTTON_HELD)));
      window.dispatchEvent(
        new MouseEvent(
          'mousemove',
          at({ x: BELOW_THE_TEXT.x, y: PAGE.height + BEYOND_THE_EDGE }, MAIN_BUTTON_HELD),
        ),
      );
      // No time has passed with the first frame; with the second the view
      // is asked to scroll, and stays at its end.
      drawFrame(FIRST_FRAME_AT);
      expect(asked).not.toHaveBeenCalled();
      drawFrame(FIRST_FRAME_AT + FRAME_MS);
      expect(asked).toHaveBeenCalledTimes(1);
      // Scrolled back much later, as by the wheel: told of with a frame,
      // and scrolled on with the one after, by the time between the two.
      view.scrollTop = 0;
      view.dispatchEvent(new Event('scroll'));
      drawFrame(FIRST_FRAME_AT + STOOD_MS);
      expect(asked).toHaveBeenCalledTimes(1);
      drawFrame(FIRST_FRAME_AT + STOOD_MS + FRAME_MS);
      expect(asked).toHaveBeenLastCalledWith({
        left: 0,
        top: Math.trunc(edgeScroll(BEYOND_THE_EDGE, FRAME_MS)),
        behavior: 'instant',
      });
    } finally {
      asked.mockRestore();
      frame.mockRestore();
      window.dispatchEvent(new MouseEvent('mouseup'));
      view.remove();
    }
  });

  it('draws a selection from between two pages, from the place nearest to the press', async () => {
    const page = await draw(1);
    await drawBelow(1);
    // As near to the one page as to the other: begun at the end of the
    // upper.
    const drawn = await drawOver(page, BELOW_THE_PAGE, [onNextPage(IN_TOTAL)]);
    expect(drawn).toMatch(/^\s+Invoice 4711\nTo\w*$/u);
  });

  it('keeps a press beside a page from the engine, and draws from the place nearest to it', async () => {
    const page = await draw(1);
    const at = mouseOver(page.getBoundingClientRect());
    const press = pressAt(at(RIGHT_OF_THE_PAGE, MAIN_BUTTON_HELD));
    document.body.dispatchEvent(press);
    expect(press.defaultPrevented).toBe(true);
    // Level with the second line, right of it: from its end.
    window.dispatchEvent(new MouseEvent('mousemove', at(IN_INVOICE, MAIN_BUTTON_HELD)));
    expect(await selected()).toMatch(/^\w*ice 4711\nTotal$/u);
  });

  it('selects nothing with a press beside a page without words, the only one', async () => {
    clear();
    const page = await drawBelow(1, { lines: [] });
    const beside = document.createElement('p');
    beside.textContent = 'beside the page';
    document.body.append(beside);
    try {
      window.getSelection()?.selectAllChildren(beside);
      const at = mouseOver(page.getBoundingClientRect());
      const press = pressAt(at(RIGHT_OF_THE_PAGE, MAIN_BUTTON_HELD));
      document.body.dispatchEvent(press);
      expect(press.defaultPrevented).toBe(true);
      expect(await selected()).toBe('');
    } finally {
      beside.remove();
    }
  });

  it('leaves a press to the engine on what the view lies in, on what holds no page, or as a menu is asked for', async () => {
    const view = document.createElement('div');
    view.style.overflow = 'auto';
    const beside = document.createElement('p');
    clear();
    document.body.append(view, beside);
    try {
      const page = await drawBelow(1);
      view.append(page);
      const at = mouseOver(page.getBoundingClientRect());
      const around = pressAt(at(RIGHT_OF_THE_PAGE, MAIN_BUTTON_HELD));
      document.body.dispatchEvent(around);
      expect(around.defaultPrevented).toBe(false);
      const elsewhere = pressAt(at(RIGHT_OF_THE_PAGE, MAIN_BUTTON_HELD));
      beside.dispatchEvent(elsewhere);
      expect(elsewhere.defaultPrevented).toBe(false);
      const menu = pressAt({ ...at(RIGHT_OF_THE_PAGE, BOTH_HELD), button: SECONDARY_BUTTON });
      view.dispatchEvent(menu);
      expect(menu.defaultPrevented).toBe(false);
      // Within the view, on what the pages lie in: kept from it.
      const within = pressAt(at(RIGHT_OF_THE_PAGE, MAIN_BUTTON_HELD));
      view.dispatchEvent(within);
      expect(within.defaultPrevented).toBe(true);
    } finally {
      window.dispatchEvent(new MouseEvent('mouseup'));
      view.remove();
      beside.remove();
    }
  });

  it('takes no press beside a page that was kept from the engine by what heard it before', async () => {
    const page = await draw(1);
    const beside = document.createElement('p');
    beside.textContent = 'beside the page';
    document.body.append(beside);
    const taken = new AbortController();
    document.body.addEventListener(
      'mousedown',
      (event) => {
        event.preventDefault();
      },
      { signal: taken.signal },
    );
    try {
      window.getSelection()?.selectAllChildren(beside);
      const at = mouseOver(page.getBoundingClientRect());
      document.body.dispatchEvent(pressAt(at(RIGHT_OF_THE_PAGE, MAIN_BUTTON_HELD)));
      window.dispatchEvent(new MouseEvent('mousemove', at(IN_INVOICE, MAIN_BUTTON_HELD)));
      expect(await selected()).toBe(beside.textContent);
    } finally {
      taken.abort();
      beside.remove();
    }
  });

  /**
   * Two views that scroll, laid in the same place as the panels of tabs
   * are, a page of the text of the tests in each: the page of the first
   * laid first, the second view seen over it. The first is made unseen and
   * out of reach by `hide`.
   */
  async function twoViews(): Promise<{
    first: HTMLElement;
    second: HTMLElement;
    page: HTMLElement;
    hide: () => void;
    remove: () => void;
  }> {
    const cell = document.createElement('div');
    cell.style.display = 'grid';
    const first = document.createElement('div');
    const second = document.createElement('div');
    for (const view of [first, second]) {
      view.style.overflow = 'auto';
      view.style.gridArea = '1 / 1';
    }
    clear();
    cell.append(first, second);
    document.body.append(cell);
    first.append(await drawBelow(1));
    const page = await drawBelow(1);
    // In the very place of the page of the first view.
    page.style.marginTop = '0';
    second.append(page);
    return {
      first,
      second,
      page,
      hide: () => {
        first.style.visibility = 'hidden';
        first.inert = true;
      },
      remove: () => {
        cell.remove();
      },
    };
  }

  it('draws a selection in the page of its view, the page of an unseen view lying in the same place', async () => {
    const views = await twoViews();
    views.hide();
    try {
      const first = views.page.querySelector(`.${WORD_CLASS}`);
      if (first === null) {
        throw new Error('the page of the test has no word');
      }
      const at = mouseOver(views.page.getBoundingClientRect());
      first.dispatchEvent(pressAt(at(IN_INVOICE, MAIN_BUTTON_HELD)));
      window.dispatchEvent(new MouseEvent('mousemove', at(IN_TOTAL, MAIN_BUTTON_HELD)));
      expect(await selected()).toMatch(/^\w*ice 4711\nTo\w*$/u);
      const selection = window.getSelection();
      expect(views.second.contains(selection?.anchorNode ?? null)).toBe(true);
      expect(views.second.contains(selection?.focusNode ?? null)).toBe(true);
    } finally {
      window.dispatchEvent(new MouseEvent('mouseup'));
      views.remove();
    }
  });

  it('keeps a press beside the page of a view from the engine, the page of an unseen view lying in the same place', async () => {
    const views = await twoViews();
    views.hide();
    try {
      const at = mouseOver(views.page.getBoundingClientRect());
      const press = pressAt(at(RIGHT_OF_THE_PAGE, MAIN_BUTTON_HELD));
      views.second.dispatchEvent(press);
      expect(press.defaultPrevented).toBe(true);
      window.dispatchEvent(new MouseEvent('mousemove', at(IN_INVOICE, MAIN_BUTTON_HELD)));
      expect(await selected()).toMatch(/^\w*ice 4711\nTotal$/u);
      const selection = window.getSelection();
      expect(views.second.contains(selection?.anchorNode ?? null)).toBe(true);
      expect(views.second.contains(selection?.focusNode ?? null)).toBe(true);
    } finally {
      window.dispatchEvent(new MouseEvent('mouseup'));
      views.remove();
    }
  });

  it('draws a selection as without Shift from a word pressed with it held, what is selected begun in an unseen view', async () => {
    const views = await twoViews();
    try {
      // Selected in the first view while it is seen, as before another
      // tab is shown.
      const before = views.first.querySelector(`.${WORD_CLASS}`);
      const first = views.page.querySelector(`.${WORD_CLASS}`);
      if (before === null || first === null) {
        throw new Error('the pages of the test have no word');
      }
      window.getSelection()?.selectAllChildren(before);
      views.hide();
      expect(views.first.contains(window.getSelection()?.anchorNode ?? null)).toBe(true);
      const at = mouseOver(views.page.getBoundingClientRect());
      first.dispatchEvent(pressAt({ ...at(IN_INVOICE, MAIN_BUTTON_HELD), shiftKey: true }));
      window.dispatchEvent(new MouseEvent('mousemove', at(IN_4711, MAIN_BUTTON_HELD)));
      expect(await selected()).toMatch(/^\w*ice 4\d{0,2}$/u);
      expect(views.second.contains(window.getSelection()?.anchorNode ?? null)).toBe(true);
    } finally {
      window.dispatchEvent(new MouseEvent('mouseup'));
      views.remove();
    }
  });

  /**
   * Selects the first line of a page of its own, presses within its second
   * word where `grip`, as to drag it, and then selects on to the next
   * line, as an engine does at times before it begins to drag: the page,
   * and what was selected at first.
   */
  async function changedAfterGrip(grip: boolean): Promise<{ page: HTMLElement; before: string }> {
    const page = await draw(1);
    const [first, second, third] = page.querySelectorAll(`.${WORD_CLASS}`);
    const from = first?.firstChild ?? null;
    const to = second?.firstChild ?? null;
    const further = third?.firstChild ?? null;
    if (second === undefined || from === null || to === null || further === null) {
      throw new Error('the page of the test has too few words');
    }
    const selection = window.getSelection();
    selection?.setBaseAndExtent(from, 0, to, to.textContent?.length ?? 0);
    const before = selection?.toString() ?? '';
    if (grip) {
      const at = mouseOver(page.getBoundingClientRect());
      const press = pressAt(at(IN_4711, MAIN_BUTTON_HELD));
      second.dispatchEvent(press);
      // Within what is selected: left to the engine.
      expect(press.defaultPrevented).toBe(false);
    }
    selection?.setBaseAndExtent(from, 0, further, 2);
    expect(selection?.toString()).not.toBe(before);
    return { page, before };
  }

  /** A drag that begins on the layer of `page`, as an engine tells of it; and what it carries. */
  function dragFrom(page: HTMLElement): { begun: DragEvent; carried: DataTransfer } {
    const carried = new DataTransfer();
    const begun = new DragEvent('dragstart', {
      bubbles: true,
      cancelable: true,
      dataTransfer: carried,
    });
    page.firstElementChild?.dispatchEvent(begun);
    return { begun, carried };
  }

  it('drags the text selected at a grip as plain text, selected again as it was', async () => {
    const { page, before } = await changedAfterGrip(true);
    expect(before).toBe('Invoice 4711');
    const { begun, carried } = dragFrom(page);
    expect(begun.defaultPrevented).toBe(false);
    expect(window.getSelection()?.toString()).toBe(before);
    expect(carried.getData(DRAGGED_KIND)).toBe(before);
  });

  it('selects again what was gripped as the pointer moves on, before the next frame and through the drag', async () => {
    const { page, before } = await changedAfterGrip(true);
    const at = mouseOver(page.getBoundingClientRect());
    // Selected on by the engine as the pointer moves, before the drag.
    window.dispatchEvent(new MouseEvent('mousemove', at(IN_TOTAL, MAIN_BUTTON_HELD)));
    expect(await selected()).toBe(before);
    // And on through the drag, which tells the layer of itself.
    dragFrom(page);
    const layer = page.firstElementChild;
    const [first] = page.querySelectorAll(`.${WORD_CLASS}`);
    window.getSelection()?.selectAllChildren(first ?? page);
    layer?.dispatchEvent(new DragEvent('drag', { bubbles: true }));
    expect(await selected()).toBe(before);
    // Once the drag has ended, what is selected is left as it is.
    layer?.dispatchEvent(new DragEvent('dragend', { bubbles: true }));
    window.getSelection()?.selectAllChildren(first ?? page);
    window.dispatchEvent(new MouseEvent('mousemove', at(IN_TOTAL, NO_BUTTON_HELD)));
    expect(await selected()).toBe('Invoice');
  });

  it('grips no more once the pointer moves with no button held, and leaves what is selected', async () => {
    const { page, before } = await changedAfterGrip(true);
    const at = mouseOver(page.getBoundingClientRect());
    // The button was let go where no event told of it.
    window.dispatchEvent(new MouseEvent('mousemove', at(IN_TOTAL, NO_BUTTON_HELD)));
    const left = await selected();
    expect(left).not.toBe(before);
    // Nor is it selected again as the pointer moves on, a button held.
    window.dispatchEvent(new MouseEvent('mousemove', at(IN_INVOICE, MAIN_BUTTON_HELD)));
    expect(await selected()).toBe(left);
    expect(dragFrom(page).begun.defaultPrevented).toBe(true);
  });

  it('refuses a drag of the layer that begins without a grip, and leaves what is selected', async () => {
    const { page, before } = await changedAfterGrip(false);
    const { begun, carried } = dragFrom(page);
    expect(begun.defaultPrevented).toBe(true);
    expect(carried.getData(DRAGGED_KIND)).toBe('');
    expect(window.getSelection()?.toString()).not.toBe(before);
  });

  it('selects nothing but the place let go at after a grip, and refuses a drag that begins then', async () => {
    const { page } = await changedAfterGrip(true);
    const at = mouseOver(page.getBoundingClientRect());
    window.dispatchEvent(new MouseEvent('mouseup', at(IN_4711, NO_BUTTON_HELD)));
    expect(window.getSelection()?.toString()).toBe('');
    expect(page.contains(window.getSelection()?.anchorNode ?? null)).toBe(true);
    expect(dragFrom(page).begun.defaultPrevented).toBe(true);
  });

  it('lets its layer be dragged', async () => {
    const layer = (await draw(1)).firstElementChild;
    expect(layer instanceof HTMLElement && layer.draggable).toBe(true);
  });
});
