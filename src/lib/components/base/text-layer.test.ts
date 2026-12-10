// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// @vitest-environment jsdom

import { afterEach, describe, expect, it, vi } from 'vitest';

import type { PageText } from '#lib/ipc/bindings/PageText.ts';

import {
  measurerWhenLoaded,
  passedOver,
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

// The table of passedOver, row by row: two words of a line, each 20 wide
// and 10 high, the first from 10 across, the second from 40, both from 10
// down.
describe('passedOver', () => {
  const placed = (text: string, left: number): PlacedWord => ({
    kind: 'word',
    text,
    line: 0,
    left,
    top: 10,
    width: 20,
    height: 10,
  });
  const WORDS = [placed('Invoice', 10), placed('4711', 40)];
  const passed = (from: [number, number], to: [number, number]): number[] =>
    passedOver(WORDS, { x: from[0], y: from[1] }, { x: to[0], y: to[1] }).map((each) => each.word);

  it('passes over nothing on a page without words', () => {
    expect(passedOver([], { x: 0, y: 0 }, { x: 90, y: 90 })).toEqual([]);
  });

  it('passes over the word a way begins or ends in, from where it begins or to its end', () => {
    const [left] = passedOver(WORDS, { x: 15, y: 15 }, { x: 35, y: 15 });
    expect(left?.word).toBe(0);
    expect(left?.enters.x).toBeCloseTo(15, 0);
    expect(left?.leaves.x).toBeCloseTo(30, 0);
    const [entered] = passedOver(WORDS, { x: 5, y: 15 }, { x: 25, y: 15 });
    expect(entered?.enters.x).toBeCloseTo(10, 0);
    expect(entered?.leaves.x).toBeCloseTo(25, 0);
  });

  it('passes over a word a way goes through, and several in the order it enters them', () => {
    expect(passed([5, 15], [35, 15])).toEqual([0]);
    expect(passed([5, 15], [90, 15])).toEqual([0, 1]);
    expect(passed([90, 15], [5, 15])).toEqual([1, 0]);
    expect(passed([50, 2], [50, 40])).toEqual([1]);
  });

  it('keeps where a way enters and leaves a word just within it', () => {
    const [through] = passedOver(WORDS, { x: 5, y: 15 }, { x: 35, y: 15 });
    expect(through?.enters.x).toBeGreaterThan(10);
    expect(through?.leaves.x).toBeLessThan(30);
  });

  it('passes over nothing past a word or through its corner alone', () => {
    expect(passed([5, 5], [90, 5])).toEqual([]);
    expect(passed([35, 2], [35, 40])).toEqual([]);
    expect(passed([0, 20], [20, 0])).toEqual([]);
  });

  it('passes over a word along its very edge', () => {
    expect(passed([5, 10], [35, 10])).toEqual([0]);
  });

  it('passes over the word a place is in on no way at all', () => {
    expect(passed([15, 15], [15, 15])).toEqual([0]);
    expect(passed([35, 15], [35, 15])).toEqual([]);
  });
});
