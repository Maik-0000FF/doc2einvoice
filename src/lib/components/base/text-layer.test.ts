// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// @vitest-environment jsdom

import { afterEach, describe, expect, it, vi } from 'vitest';

import type { PageText } from '#lib/ipc/bindings/PageText.ts';

import {
  caretOver,
  measurerWhenLoaded,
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
      block: 0,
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

// The table of caretOver, row by row, on two lines of two words each.
describe('caretOver', () => {
  const placed = (
    text: string,
    line: number,
    left: number,
    top: number,
    block = 0,
  ): PlacedWord => ({
    kind: 'word',
    text,
    line,
    block,
    left,
    top,
    width: 20,
    height: 10,
  });
  const WORDS = [
    placed('Invoice', 0, 10, 10),
    placed('4711', 0, 40, 10),
    placed('Total', 1, 10, 30),
    placed('EUR', 1, 40, 30),
  ];

  it('leaves a page without words to the engine', () => {
    expect(caretOver([], 5, 5)).toBeUndefined();
  });

  it('ends right of a word with the last word before the point on its line', () => {
    expect(caretOver(WORDS, 35, 15)).toEqual({ word: 0, atEnd: true });
    expect(caretOver(WORDS, 90, 15)).toEqual({ word: 1, atEnd: true });
  });

  it('ends before the first word of a line at its start', () => {
    expect(caretOver(WORDS, 2, 35)).toEqual({ word: 2, atEnd: false });
  });

  it('ends between two lines, or below the last, with the line above', () => {
    expect(caretOver(WORDS, 15, 25)).toEqual({ word: 1, atEnd: true });
    expect(caretOver(WORDS, 15, 90)).toEqual({ word: 3, atEnd: true });
  });

  it('ends above the first line at the start of the first word', () => {
    expect(caretOver(WORDS, 50, 2)).toEqual({ word: 0, atEnd: false });
  });

  // Two blocks side by side, of two lines each on the same heights.
  const COLUMNS = [
    placed('Left', 0, 10, 10, 0),
    placed('Below', 1, 10, 30, 0),
    placed('Right', 2, 200, 10, 1),
    placed('Under', 3, 200, 30, 1),
  ];

  it('ends beside, above or below one of several blocks by the lines of the nearest', () => {
    expect(caretOver(COLUMNS, 260, 15)).toEqual({ word: 2, atEnd: true });
    expect(caretOver(COLUMNS, 260, 90)).toEqual({ word: 3, atEnd: true });
    expect(caretOver(COLUMNS, 260, 2)).toEqual({ word: 2, atEnd: false });
    expect(caretOver(COLUMNS, 100, 15)).toEqual({ word: 0, atEnd: true });
    expect(caretOver(COLUMNS, 60, 25)).toEqual({ word: 0, atEnd: true });
    expect(caretOver(COLUMNS, 100, 90)).toEqual({ word: 1, atEnd: true });
    expect(caretOver(COLUMNS, 2, 15)).toEqual({ word: 0, atEnd: false });
  });

  it('ends far below two blocks by the one reaching lower, heights counting more', () => {
    expect(caretOver(COLUMNS.slice(0, 3), 260, 90)).toEqual({ word: 1, atEnd: true });
  });

  // A block whose first line is as wide as the page and whose other lines
  // are short, and a block right of those short lines: the box around the
  // first holds the second.
  const AROUND = [
    placed('Wide', 0, 10, 10, 0),
    placed('End', 0, 480, 10, 0),
    placed('Short', 1, 10, 30, 0),
    placed('Brief', 2, 10, 50, 0),
    placed('Right', 3, 300, 30, 1),
    placed('Under', 4, 300, 50, 1),
  ];

  it('ends within the box around another block by the block whose line is nearest', () => {
    expect(caretOver(AROUND, 360, 35)).toEqual({ word: 4, atEnd: true });
    expect(caretOver(AROUND, 360, 45)).toEqual({ word: 4, atEnd: true });
    expect(caretOver(AROUND, 100, 35)).toEqual({ word: 2, atEnd: true });
    expect(caretOver(AROUND, 100, 45)).toEqual({ word: 2, atEnd: true });
    expect(caretOver(AROUND, 520, 55)).toEqual({ word: 5, atEnd: true });
    expect(caretOver(AROUND, 520, 15)).toEqual({ word: 1, atEnd: true });
  });

  it('ends right of a block between two of its lines there, whatever stands on that height', () => {
    const uneven = [
      placed('Left', 0, 10, 10, 0),
      placed('Below', 1, 10, 22, 0),
      placed('Right', 2, 200, 10, 1),
      placed('Under', 3, 200, 40, 1),
    ];
    expect(caretOver(uneven, 260, 27)).toEqual({ word: 2, atEnd: true });
  });

  it('ends left of a block standing further right, nearest to it, at the start of its word', () => {
    const indented = [placed('Text', 0, 10, 10, 0), placed('Total', 1, 300, 60, 1)];
    expect(caretOver(indented, 290, 65)).toEqual({ word: 1, atEnd: false });
  });

  it('ends as far from one block as from another by the one read first', () => {
    expect(caretOver(COLUMNS, 115, 15)).toEqual({ word: 0, atEnd: true });
  });

  it('ends on the height of two lines of one block by the last beginning left of the point', () => {
    const row = [placed('Item', 0, 10, 10), placed('Price', 1, 200, 10)];
    expect(caretOver(row, 260, 15)).toEqual({ word: 1, atEnd: true });
    expect(caretOver(row, 100, 15)).toEqual({ word: 0, atEnd: true });
    expect(caretOver(row, 2, 15)).toEqual({ word: 0, atEnd: false });
  });
});
