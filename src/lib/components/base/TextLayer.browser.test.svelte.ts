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
// | into empty paper                        |                                 |
// | drawn far past the words of a line      | ending with its last word       |
// | drawn past, then back over the paper    | taken back with the pointer     |
// | a click on empty paper                  | nothing selected                |
// | drawn from empty paper onto a word      | beginning by the word before    |
// |                                         | the press                       |
// | drawn over the paper onto a word of     | still from where it began       |
// | another line                            |                                 |
// | a word selected with a double click,    | that word and all up to the     |
// | drawn on over the paper, forth or back  | pointer                         |
// | a line selected with a triple click,    | that line and all up to the     |
// | drawn on over the paper                 | pointer                         |
// | a click within selected text, with or   | as the engine leaves it:        |
// | without a slight move                   | nothing selected, or as it was  |
// | the pointer moved with no button held   | as it was                       |
// | after a press that never ended          |                                 |

import '#lib/styles/tokens.css';
import '#lib/styles/base.css';

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, describe, expect, it } from 'vitest';
import { commands } from 'vitest/browser';

import '../../../../tools/browser-commands.ts';

import type { PageText } from '#lib/ipc/bindings/PageText.ts';

import { SUBPIXEL } from './layout-testing.ts';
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
  return [...page.querySelectorAll<HTMLElement>('.text-layer__word')].map((span) => {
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

  /** The button pressed twice where a selection begins: a double click. */
  const DOUBLE_CLICK = 2;

  /** Pressed three times: a triple click. */
  const TRIPLE_CLICK = 3;

  /**
   * Draws a selection from `from` on the page through `path`, the button
   * held, pressed there `presses` times in all.
   */
  async function drawSelection(
    from: { x: number; y: number },
    path: { x: number; y: number }[],
    presses?: number,
  ): Promise<string> {
    const page = await draw(1);
    page.classList.add(PAGE_OF_THE_TEST);
    await commands.pointerDrag(`.${PAGE_OF_THE_TEST}`, from, path, presses);
    // The selection is put right before the next frame.
    await new Promise((frame) => requestAnimationFrame(frame));
    return window.getSelection()?.toString() ?? '';
  }

  // From the middle of the first word; its line lies from 20 to 32 points
  // down, the word from 20 to 80 points across, the next from 90 to 105.
  // Which letter of the word the middle falls on differs between the
  // engines, so the selections are told by how they end.
  const IN_INVOICE = { x: 50, y: 26 };

  it('ends a selection drawn a little past a word with that word', async () => {
    const selected = await drawSelection(IN_INVOICE, [{ x: 85, y: 26 }]);
    expect(selected.trim()).toMatch(/ice$/u);
    expect(selected).not.toContain('4711');
  });

  it('ends a selection drawn far past the words of a line with its last word', async () => {
    const selected = await drawSelection(IN_INVOICE, [{ x: 250, y: 26 }]);
    expect(selected.trim()).toMatch(/ice 4711$/u);
    expect(selected).not.toContain('Total');
  });

  it('takes a selection back as it is drawn back over the paper', async () => {
    const selected = await drawSelection(IN_INVOICE, [
      { x: 250, y: 26 },
      { x: 85, y: 26 },
    ]);
    expect(selected.trim()).toMatch(/ice$/u);
    expect(selected).not.toContain('4711');
  });

  // Empty paper right of the first line, and below the last.
  const RIGHT_OF_FIRST_LINE = { x: 250, y: 26 };
  const BELOW_THE_TEXT = { x: 200, y: 120 };
  // The middle of the second word of the first line, and the paper left of
  // the line.
  const IN_4711 = { x: 97, y: 26 };
  const LEFT_OF_FIRST_LINE = { x: 5, y: 26 };
  // The middle of the only word of the second line.
  const IN_TOTAL = { x: 40, y: 46 };

  it('selects nothing with a click on empty paper', async () => {
    expect(await drawSelection(BELOW_THE_TEXT, [])).toBe('');
    expect(await drawSelection(RIGHT_OF_FIRST_LINE, [])).toBe('');
  });

  it('begins a selection drawn from empty paper by the word before it', async () => {
    const selected = await drawSelection(RIGHT_OF_FIRST_LINE, [IN_INVOICE]);
    expect(selected.trim()).toMatch(/ice 4711$/u);
    expect(selected).not.toContain('Total');
  });

  it('keeps where a selection began as it is drawn over the paper onto another line', async () => {
    const selected = await drawSelection(IN_INVOICE, [RIGHT_OF_FIRST_LINE, IN_TOTAL]);
    expect(selected).toMatch(/ice 4711\nTo\w*$/u);
  });

  it('keeps a word selected with a double click as the selection is drawn back', async () => {
    const selected = await drawSelection(IN_4711, [LEFT_OF_FIRST_LINE], DOUBLE_CLICK);
    expect(selected.trim()).toBe('Invoice 4711');
  });

  it('keeps a word selected with a double click as the selection is drawn on', async () => {
    const selected = await drawSelection(IN_INVOICE, [RIGHT_OF_FIRST_LINE], DOUBLE_CLICK);
    expect(selected.trim()).toBe('Invoice 4711');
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

  it('leaves a click within selected text to the engine, with or without a slight move', async () => {
    const page = await draw(1);
    page.classList.add(PAGE_OF_THE_TEST);
    const selector = `.${PAGE_OF_THE_TEST}`;
    const selected = async (): Promise<string> => {
      await new Promise((frame) => requestAnimationFrame(frame));
      return window.getSelection()?.toString() ?? '';
    };
    await commands.pointerDrag(selector, IN_INVOICE, [RIGHT_OF_FIRST_LINE]);
    const drawn = await selected();
    expect(drawn.trim()).toMatch(/ice 4711$/u);
    // Moved less than it takes to drag the text away: the engines leave it
    // selected, and nothing else is selected for them.
    await commands.pointerDrag(selector, IN_4711, [{ x: IN_4711.x + 1, y: IN_4711.y }]);
    expect(['', drawn]).toContain(await selected());
    await commands.pointerDrag(selector, IN_INVOICE, [RIGHT_OF_FIRST_LINE]);
    await commands.pointerDrag(selector, IN_4711, []);
    expect(await selected()).toBe('');
  });

  it('leaves the selection as the pointer moves with no button held', async () => {
    const page = await draw(1);
    const origin = page.getBoundingClientRect();
    const first = page.querySelector('.text-layer__word');
    if (first === null) {
      throw new Error('the page of the test has no word');
    }
    const selection = window.getSelection();
    selection?.selectAllChildren(first);
    // A press that never ended, as the button let go outside the window.
    const at = (point: { x: number; y: number }, buttons: number): MouseEventInit => ({
      bubbles: true,
      clientX: origin.left + point.x,
      clientY: origin.top + point.y,
      buttons,
    });
    first.dispatchEvent(new MouseEvent('mousedown', at(IN_INVOICE, 1)));
    window.dispatchEvent(new MouseEvent('mousemove', at(RIGHT_OF_FIRST_LINE, 0)));
    await new Promise((frame) => requestAnimationFrame(frame));
    expect(selection?.toString()).toBe('Invoice');
  });
});
