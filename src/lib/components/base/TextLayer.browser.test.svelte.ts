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

import '#lib/styles/tokens.css';
import '#lib/styles/base.css';

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, describe, expect, it } from 'vitest';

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

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;

/**
 * Lays the text of the tests over a page shown `scale` pixels to a point,
 * once its words are measured in the font of the layer.
 */
async function draw(scale: number): Promise<HTMLElement> {
  target = document.createElement('div');
  target.style.position = 'relative';
  target.style.width = `${String(PAGE.width * scale)}px`;
  target.style.height = `${String(PAGE.height * scale)}px`;
  document.body.append(target);
  component = mount(TextLayer, { target, props: { text: TEXT, scale } });
  flushSync();
  // The words are measured once the font is loaded: the first is then as
  // wide as printed.
  const first = TEXT.lines[0]?.words[0]?.width ?? 0;
  await expect
    .poll(() => Math.abs((boxes(target)[0]?.width ?? 0) - first * scale))
    .toBeLessThan(SUBPIXEL);
  return target;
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

afterEach(() => {
  if (component !== undefined) {
    void unmount(component);
    component = undefined;
  }
  target.remove();
  window.getSelection()?.removeAllRanges();
});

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
});
