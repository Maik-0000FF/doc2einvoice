// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// @vitest-environment jsdom

import { afterEach, describe, expect, it, vi } from 'vitest';

import type { PageText } from '#lib/ipc/bindings/PageText.ts';

import {
  beyondSpan,
  EDGE_SCROLL_FRAME_MS,
  EDGE_SCROLL_FULL_AT,
  edgeScroll,
  layerTextRendering,
  measurerWhenLoaded,
  measurerOf,
  nearestPlace,
  type PlacedWord,
  stretchOf,
  textPieces,
} from './text-layer.ts';

/** A word of the tests, its box in points. */
const word = (text: string, left: number) => ({ text, left, top: 10, width: 20, height: 12 });

const PAGE: PageText = {
  lines: [
    { words: [word('Invoice', 10), word('4711', 40)], endsBlock: false },
    { words: [word('Total', 10)], endsBlock: true },
    { words: [word('EUR', 10)], endsBlock: true },
  ],
};

// The table of textPieces, row by row.
describe('textPieces', () => {
  it('lays out nothing for a page without text', () => {
    expect(textPieces({ lines: [] }, 1)).toEqual([]);
  });

  it('puts a space between the words of a line and a break after it, two after a block', () => {
    const kinds = textPieces(PAGE, 1).map((piece) =>
      piece.kind === 'word' ? piece.text : piece.kind,
    );
    expect(kinds).toEqual([
      'Invoice',
      'space',
      '4711',
      'break',
      'Total',
      'break',
      'break',
      'EUR',
      'break',
      'break',
    ]);
  });

  it('scales every box by the size the page is shown at', () => {
    const [first] = textPieces(PAGE, 2);
    expect(first).toEqual({
      kind: 'word',
      text: 'Invoice',
      line: 0,
      left: 20,
      top: 20,
      width: 40,
      height: 24,
    });
  });
});

describe('stretchOf', () => {
  it('stretches a word to the width it is printed at', () => {
    expect(stretchOf(30, 20)).toBe(1.5);
  });

  it('leaves a word the layer gives no width as it is', () => {
    expect(stretchOf(30, 0)).toBe(1);
    expect(stretchOf(30, Number.NaN)).toBe(1);
    expect(stretchOf(Number.POSITIVE_INFINITY, 20)).toBe(1);
  });
});

describe('measurerWhenLoaded', () => {
  // The window of the tests has no fonts to load: a test gives it some.
  const loadsWith = (load: () => Promise<FontFace[]>): void => {
    Object.defineProperty(document, 'fonts', { value: { load }, configurable: true });
  };

  afterEach(() => {
    vi.restoreAllMocks();
    Reflect.deleteProperty(document, 'fonts');
  });

  it('measures only once the font is loaded', async () => {
    let loaded: (() => void) | undefined;
    const load = vi.fn(
      () =>
        new Promise<FontFace[]>((resolve) => {
          loaded = () => {
            resolve([]);
          };
        }),
    );
    loadsWith(load);
    const drawn = vi.spyOn(document, 'createElement');
    const measuring = measurerWhenLoaded('Inter');
    await Promise.resolve();
    expect(load).toHaveBeenCalledOnce();
    expect(drawn).not.toHaveBeenCalledWith('canvas');
    loaded?.();
    await measuring;
    expect(drawn).toHaveBeenCalledWith('canvas');
  });

  it('measures what is there where loading the font fails', async () => {
    const load = vi.fn(() => Promise.reject(new Error('no font')));
    loadsWith(load);
    const drawn = vi.spyOn(document, 'createElement');
    await measurerWhenLoaded('Inter');
    expect(drawn).toHaveBeenCalledWith('canvas');
  });
});

// | The canvas of the engine         | The layer writes, the canvas measures |
// | -------------------------------- | ------------------------------------- |
// | can be told how to write         | both at the widths the font gives     |
// | cannot, as in WebKit             | both as the engine does by itself     |
describe('layerTextRendering', () => {
  // A canvas that knows how to be told how to write, or not, and the pen
  // the layer measures with on it.
  const canvasWith = (told: boolean): { textRendering?: string } => {
    const pen: { font: string; textRendering?: string; measureText: () => { width: number } } = {
      font: '',
      measureText: () => ({ width: 0 }),
    };
    vi.stubGlobal('CanvasRenderingContext2D', { prototype: told ? { textRendering: '' } : {} });
    const canvas = document.createElement('canvas');
    vi.spyOn(canvas, 'getContext').mockReturnValue(pen as unknown as RenderingContext);
    vi.spyOn(document, 'createElement').mockReturnValue(canvas);
    return pen;
  };

  afterEach(() => {
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
  });

  it.each([true, false])('lets the layer write as the canvas measures (told: %s)', (told) => {
    const pen = canvasWith(told);
    measurerOf('Inter');
    expect(pen.textRendering).toBe(layerTextRendering());
    expect(layerTextRendering() !== undefined).toBe(told);
  });
});

// The table of nearestPlace, row by row. Every letter is written 10 wide,
// so a word of four letters printed 40 wide has its letters 10 apart.
describe('nearestPlace', () => {
  const LETTER = 10;
  const letters = new Intl.Segmenter(undefined, { granularity: 'grapheme' });
  const widthOf = (text: string): number => Array.from(letters.segment(text)).length * LETTER;
  /** A word 12 high, as wide as its letters are written unless said. */
  const placed = (
    text: string,
    line: number,
    left: number,
    top: number,
    width = widthOf(text),
  ): PlacedWord => ({ kind: 'word', text, line, left, top, width, height: 12 });
  const at = (x: number, y: number) => ({ x, y });

  // A line of two words, 20..60 and 80..120 across, 40..52 down.
  const LINE = [placed('Tota', 0, 20, 40), placed('4711', 0, 80, 40)];

  it('finds no place on a page without words', () => {
    expect(nearestPlace([], at(10, 10), widthOf)).toBeUndefined();
  });

  it('finds the place before the letter whose left edge is nearest, or after the last', () => {
    expect(nearestPlace(LINE, at(20, 46), widthOf)).toEqual({ word: 0, offset: 0 });
    expect(nearestPlace(LINE, at(34, 46), widthOf)).toEqual({ word: 0, offset: 1 });
    expect(nearestPlace(LINE, at(36, 46), widthOf)).toEqual({ word: 0, offset: 2 });
    expect(nearestPlace(LINE, at(59, 46), widthOf)).toEqual({ word: 0, offset: 4 });
  });

  it('finds the places of a word stretched to its printed width in proportion', () => {
    // Written 40 wide, printed 80 wide: its letters lie 20 apart.
    const stretched = [placed('Tota', 0, 20, 40, 80)];
    expect(nearestPlace(stretched, at(49, 46), widthOf)).toEqual({ word: 0, offset: 1 });
    expect(nearestPlace(stretched, at(51, 46), widthOf)).toEqual({ word: 0, offset: 2 });
  });

  it('finds the nearer end of a word with no means to measure, or nothing measured', () => {
    expect(nearestPlace(LINE, at(39, 46))).toEqual({ word: 0, offset: 0 });
    expect(nearestPlace(LINE, at(41, 46))).toEqual({ word: 0, offset: 4 });
    expect(nearestPlace(LINE, at(41, 46), () => 0)).toEqual({ word: 0, offset: 4 });
    expect(nearestPlace(LINE, at(41, 46), () => Number.NaN)).toEqual({ word: 0, offset: 4 });
  });

  it('finds no place within a letter of several units', () => {
    // An emoji of two units between two letters: places 0, 1, 3 and 4.
    const emoji = [placed('a\u{1F600}b', 0, 20, 40)];
    const across = [22, 29, 31, 39, 41, 49];
    expect(across.map((x) => nearestPlace(emoji, at(x, 46), widthOf)?.offset)).toEqual([
      0, 1, 1, 3, 3, 4,
    ]);
    // The same with a letter and the mark set on it.
    const marked = [placed('ae\u0301b', 0, 20, 40)];
    expect(across.map((x) => nearestPlace(marked, at(x, 46), widthOf)?.offset)).toEqual([
      0, 1, 1, 3, 3, 4,
    ]);
  });

  it('finds the nearer of two words between them, the one before at the middle', () => {
    expect(nearestPlace(LINE, at(69, 46), widthOf)).toEqual({ word: 0, offset: 4 });
    expect(nearestPlace(LINE, at(70, 46), widthOf)).toEqual({ word: 0, offset: 4 });
    expect(nearestPlace(LINE, at(71, 46), widthOf)).toEqual({ word: 1, offset: 0 });
  });

  it('finds the start of a line left of it and its end right of it', () => {
    expect(nearestPlace(LINE, at(5, 46), widthOf)).toEqual({ word: 0, offset: 0 });
    expect(nearestPlace(LINE, at(290, 46), widthOf)).toEqual({ word: 1, offset: 4 });
  });

  it('finds the end of a short line right of it, whatever a longer line above reaches', () => {
    // 20..60, 40..52, and above it 20..200, 20..32.
    const lines = [placed('123456789012345678', 0, 20, 20), placed('Tota', 1, 20, 40)];
    expect(nearestPlace(lines, at(150, 46), widthOf)).toEqual({ word: 1, offset: 4 });
  });

  it('finds the nearer of two lines between them, the upper at the middle', () => {
    // 40..52 and 60..72 down: the middle between them is 56.
    const lines = [placed('Tota', 0, 20, 40), placed('4711', 1, 20, 60)];
    expect(nearestPlace(lines, at(34, 55), widthOf)).toEqual({ word: 0, offset: 1 });
    expect(nearestPlace(lines, at(34, 56), widthOf)).toEqual({ word: 0, offset: 1 });
    expect(nearestPlace(lines, at(34, 57), widthOf)).toEqual({ word: 1, offset: 1 });
  });

  it('finds a place in the first line above all lines and in the last below all', () => {
    const lines = [placed('Tota', 0, 20, 40), placed('4711', 1, 20, 60)];
    expect(nearestPlace(lines, at(36, 0), widthOf)).toEqual({ word: 0, offset: 2 });
    expect(nearestPlace(lines, at(36, 500), widthOf)).toEqual({ word: 1, offset: 2 });
  });

  it('finds a line right above the point, not one of another column level with it', () => {
    // 20..100 across, 40..52 and 60..72 down, and beside them a line
    // 140..220, 50..62.
    const lines = [
      placed('LeftOne_', 0, 20, 40),
      placed('RightOne', 1, 140, 50),
      placed('LeftTwo_', 2, 20, 60),
    ];
    expect(nearestPlace(lines, at(50, 56), widthOf)).toEqual({ word: 0, offset: 3 });
    // Left of them both, in the margin: the same line, at its start.
    expect(nearestPlace(lines, at(5, 56), widthOf)).toEqual({ word: 0, offset: 0 });
    // Level with the upper one alone: that one.
    expect(nearestPlace(lines, at(50, 45), widthOf)).toEqual({ word: 0, offset: 3 });
  });

  // A line 20..100, 40..52, and two beside it across a gutter, 140..220,
  // 30..42 and 50..62, in the order a page is read.
  const COLUMNS = [
    placed('RightOne', 0, 140, 30),
    placed('LeftLine', 1, 20, 40),
    placed('RightTwo', 2, 140, 50),
  ];

  it('finds the line right beside the point across a gutter, not one level with it further away', () => {
    expect(nearestPlace(COLUMNS, at(130, 46), widthOf)).toEqual({ word: 0, offset: 0 });
  });

  it('finds the line level with the point in a gutter where that is the nearer', () => {
    expect(nearestPlace(COLUMNS, at(110, 46), widthOf)).toEqual({ word: 1, offset: 8 });
  });

  it('finds the line level with the point where the one beside it lies far above', () => {
    const lines = [placed('RightOne', 0, 140, 10), placed('LeftLine', 1, 20, 40)];
    expect(nearestPlace(lines, at(130, 46), widthOf)).toEqual({ word: 1, offset: 8 });
  });

  it('finds the nearest place for a point outside the page', () => {
    expect(nearestPlace(LINE, at(-50, -50), widthOf)).toEqual({ word: 0, offset: 0 });
  });
});

describe('beyondSpan', () => {
  it('is zero within the span and at its ends', () => {
    expect(beyondSpan(50, 0, 100)).toBe(0);
    expect(beyondSpan(0, 0, 100)).toBe(0);
    expect(beyondSpan(100, 0, 100)).toBe(0);
  });

  it('is below zero before the span and above zero after it, by how far', () => {
    expect(beyondSpan(-10, 0, 100)).toBe(-10);
    expect(beyondSpan(130, 0, 100)).toBe(30);
  });
});

// The table of edgeScroll, row by row.
describe('edgeScroll', () => {
  it('scrolls nothing within the view', () => {
    expect(edgeScroll(0, 50)).toBe(0);
  });

  it('scrolls by the distance and the time, to the side the pointer lies on', () => {
    expect(edgeScroll(10, 50)).toBe(10);
    expect(edgeScroll(-10, 50)).toBe(-10);
  });

  it('scrolls as far in two frames of half the time as in one', () => {
    expect(edgeScroll(10, 25) + edgeScroll(10, 25)).toBe(edgeScroll(10, 50));
  });

  it('scrolls no faster further out than counts', () => {
    expect(edgeScroll(1000, 50)).toBe(edgeScroll(EDGE_SCROLL_FULL_AT, 50));
    expect(edgeScroll(-1000, 50)).toBe(edgeScroll(-EDGE_SCROLL_FULL_AT, 50));
  });

  it('scrolls nothing for no time, or less', () => {
    expect(edgeScroll(10, 0)).toBe(0);
    expect(edgeScroll(10, -50)).toBe(0);
  });

  it('scrolls for no more time than a late frame counts as', () => {
    expect(edgeScroll(10, 5000)).toBe(edgeScroll(10, EDGE_SCROLL_FRAME_MS));
  });

  it('scrolls nothing for what is no number, or without end', () => {
    expect(edgeScroll(Number.NaN, 50)).toBe(0);
    expect(edgeScroll(Number.POSITIVE_INFINITY, 50)).toBe(0);
    expect(edgeScroll(10, Number.NaN)).toBe(0);
  });
});
