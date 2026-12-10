// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// @vitest-environment jsdom

import { afterEach, describe, expect, it, vi } from 'vitest';

import type { PageText } from '#lib/ipc/bindings/PageText.ts';

import { measurerWhenLoaded, stretchOf, textPieces } from './text-layer.ts';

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
