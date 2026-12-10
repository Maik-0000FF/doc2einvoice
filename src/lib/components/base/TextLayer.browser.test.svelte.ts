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
// | drawn on over the paper, far from the   | as it was: ending with the word |
// | word reached last                       | reached last                    |
// | drawn off a word to the paper above it, | ending where it ended in it     |
// | or aslant below its line                |                                 |
// | a word pressed with Shift held          | drawn on to it from where the   |
// |                                         | selection began                 |
// | empty paper pressed with Shift held     | as it was                       |
// | a click on empty paper                  | nothing selected                |
// | drawn from empty paper over empty paper | nothing selected                |
// | drawn from empty paper onto words       | beginning with the first word   |
// |                                         | it reaches                      |
// | drawn over the paper onto a word of     | still from where it began       |
// | another line                            |                                 |
// | a word selected with a double click,    | that word and all up to the     |
// | drawn on, forth or back                 | pointer                         |
// | a line selected with a triple click,    | that line and all up to the     |
// | drawn on, also to another line          | pointer                         |
// | a press within selected text, however   | as the engine leaves it:        |
// | the pointer moves                       | nothing selected, or as it was  |
// | the pointer moved with no button held   | as it was                       |
// | after a press that never ended, or      |                                 |
// | after the window was left               |                                 |

import '#lib/styles/tokens.css';
import '#lib/styles/base.css';

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, describe, expect, it } from 'vitest';
import { commands } from 'vitest/browser';

import type { PageText } from '#lib/ipc/bindings/PageText.ts';

import { SUBPIXEL } from './layout-testing.ts';
import { WORD_CLASS } from './text-layer.ts';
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

let target: HTMLElement | undefined;
let component: ReturnType<typeof mount> | undefined;

/** Takes the page of the tests away, and what is selected with it. */
function clear(): void {
  if (component !== undefined) {
    void unmount(component);
    component = undefined;
  }
  target?.remove();
  target = undefined;
  window.getSelection()?.removeAllRanges();
}

/**
 * Lays the text of the tests over a page shown `scale` pixels to a point,
 * once its words are measured in the font of the layer. The page drawn
 * before is taken away: there is only ever one, the one a test draws over.
 */
async function draw(scale: number): Promise<HTMLElement> {
  clear();
  const page = document.createElement('div');
  target = page;
  page.style.position = 'relative';
  page.style.width = `${String(PAGE.width * scale)}px`;
  page.style.height = `${String(PAGE.height * scale)}px`;
  document.body.append(page);
  component = mount(TextLayer, { target: page, props: { text: TEXT, scale } });
  flushSync();
  // The words are measured once the font is loaded: the first is then as
  // wide as printed.
  const first = TEXT.lines[0]?.words[0]?.width ?? 0;
  await expect
    .poll(() => Math.abs((boxes(page)[0]?.width ?? 0) - first * scale))
    .toBeLessThan(SUBPIXEL);
  return page;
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

  /** The button pressed once where a selection begins. */
  const SINGLE_CLICK = 1;

  /** The button pressed twice where a selection begins: a double click. */
  const DOUBLE_CLICK = 2;

  /** Pressed three times: a triple click. */
  const TRIPLE_CLICK = 3;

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
    from: { x: number; y: number },
    path: { x: number; y: number }[],
    presses?: number,
    shift?: boolean,
  ): Promise<string> {
    page.classList.add(PAGE_OF_THE_TEST);
    await commands.pointerDrag(`.${PAGE_OF_THE_TEST}`, from, path, presses, shift);
    return selected();
  }

  /** Draws a selection over a page of its own: [`drawOver`]. */
  async function drawSelection(
    from: { x: number; y: number },
    path: { x: number; y: number }[],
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

  it('leaves a selection with the word reached last as it is drawn on over the paper', async () => {
    const drawn = await drawSelection(IN_INVOICE, [
      IN_4711,
      RIGHT_OF_FIRST_LINE,
      RIGHT_OF_SECOND_LINE,
      BELOW_THE_TEXT,
    ]);
    expect(drawn.trim()).toMatch(/ice 4711$/u);
    expect(drawn).not.toContain('Total');
  });

  it('ends a selection drawn off a word to the paper above it where it ended in the word', async () => {
    const drawn = await drawSelection(IN_INVOICE, [IN_4711, ABOVE_4711]);
    expect(drawn.trim()).toMatch(/ice 4\d{0,2}$/u);
  });

  it('ends a selection drawn off a word aslant, below its line, where it ended in the word', async () => {
    const drawn = await drawSelection(IN_INVOICE, [IN_4711, BELOW_4711, BELOW_LEFT_OF_4711]);
    expect(drawn.trim()).toMatch(/ice 4\d{0,2}$/u);
  });

  it('draws a selection on to a word pressed with Shift held', async () => {
    const page = await draw(1);
    await drawOver(page, IN_INVOICE, [BETWEEN_THE_WORDS]);
    const drawn = await drawOver(page, IN_TOTAL, [], SINGLE_CLICK, true);
    expect(drawn).toMatch(/ice 4711\nTo\w*$/u);
  });

  it('leaves a selection as it was with Shift held and empty paper pressed', async () => {
    const page = await draw(1);
    const drawn = await drawOver(page, IN_INVOICE, [BETWEEN_THE_WORDS]);
    expect(drawn.trim()).toMatch(/ice$/u);
    expect(await drawOver(page, BELOW_THE_TEXT, [], SINGLE_CLICK, true)).toBe(drawn);
  });

  it('selects nothing with a click on empty paper', async () => {
    expect(await drawSelection(BELOW_THE_TEXT, [])).toBe('');
    expect(await drawSelection(RIGHT_OF_FIRST_LINE, [])).toBe('');
  });

  it('selects nothing drawn from empty paper over empty paper', async () => {
    expect(await drawSelection(RIGHT_OF_FIRST_LINE, [ABOVE_THE_TEXT, BELOW_THE_TEXT])).toBe('');
  });

  it('begins a selection drawn from empty paper with the first word it reaches', async () => {
    const drawn = await drawSelection(RIGHT_OF_FIRST_LINE, [IN_4711, IN_INVOICE]);
    expect(drawn.trim()).toMatch(/ice 4\d{0,3}$/u);
    expect(drawn).not.toContain('Total');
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
    const at = (point: { x: number; y: number }, buttons: number): MouseEventInit => ({
      bubbles: true,
      clientX: origin.left + point.x,
      clientY: origin.top + point.y,
      buttons,
    });
    first.dispatchEvent(new MouseEvent('mousedown', at(IN_INVOICE, 1)));
    expect(await selected()).toBe('');
    window.dispatchEvent(new MouseEvent('mousemove', at(IN_4711, 0)));
    expect(await selected()).toBe('');
    // The same press, the window left meanwhile: no longer drawn either.
    first.dispatchEvent(new MouseEvent('mousedown', at(IN_INVOICE, 1)));
    window.dispatchEvent(new Event('blur'));
    window.dispatchEvent(new MouseEvent('mousemove', at(IN_4711, 1)));
    expect(await selected()).toBe('');
    // The same press, the button held as the pointer moves: drawn on.
    first.dispatchEvent(new MouseEvent('mousedown', at(IN_INVOICE, 1)));
    window.dispatchEvent(new MouseEvent('mousemove', at(IN_4711, 1)));
    expect(await selected()).toMatch(/ice 4\d{0,2}$/u);
  });
});
