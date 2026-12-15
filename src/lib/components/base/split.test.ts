// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import type { KeyPress } from './actions.ts';

import {
  heldShare,
  paneFits,
  pixelsOf,
  shareAt,
  shareBounds,
  shareKeeping,
  shareOfKey,
  sideWidths,
  type SplitSpan,
} from './split.ts';

const SPAN: SplitSpan = { left: 100, width: 1000, gutter: 12, minFirst: 0, minSecond: 0 };

const press = (key: string, modifier?: keyof Omit<KeyPress, 'key'>): KeyPress => {
  const pressed: KeyPress = {
    key,
    ctrlKey: false,
    metaKey: false,
    altKey: false,
    shiftKey: false,
  };
  return modifier === undefined ? pressed : { ...pressed, [modifier]: true };
};

describe('shareBounds', () => {
  it.each<[string, SplitSpan, number, number]>([
    ['the shares alone', SPAN, 0.15, 0.85],
    ['least widths narrower', { ...SPAN, minFirst: 300, minSecond: 400 }, 0.3, 0.6],
    ['least widths below the shares', { ...SPAN, minFirst: 100, minSecond: 100 }, 0.15, 0.85],
    ['too narrow for both', { ...SPAN, width: 600, minFirst: 400, minSecond: 400 }, 0.667, 0.667],
    ['no width', { ...SPAN, width: 0 }, 0.5, 0.5],
  ])('%s', (_name, span, least, most) => {
    const bounds = shareBounds(span);
    expect(bounds.least).toBeCloseTo(least);
    expect(bounds.most).toBeCloseTo(most);
  });
});

describe('heldShare', () => {
  it.each([
    [0.4, 0.4],
    [0.05, 0.15],
    [0.95, 0.85],
    [Number.NaN, 0.5],
    [Number.POSITIVE_INFINITY, 0.5],
  ])('holds %f as %f', (share, held) => {
    expect(heldShare(share, SPAN)).toBeCloseTo(held);
  });
});

describe('shareAt', () => {
  it('measures to the middle of the gutter, so the line does not jump', () => {
    expect(shareAt(506, SPAN)).toBeCloseTo(0.4);
  });

  it('holds the share within its bounds', () => {
    expect(shareAt(106, SPAN)).toBeCloseTo(0.15);
    expect(shareAt(1200, SPAN)).toBeCloseTo(0.85);
  });
});

describe('shareOfKey', () => {
  it.each<[string, KeyPress, number, number | undefined]>([
    ['left', press('ArrowLeft'), 0.4, 0.35],
    ['right', press('ArrowRight'), 0.4, 0.45],
    ['Home', press('Home'), 0.4, 0.15],
    ['End', press('End'), 0.4, 0.85],
    ['left at the least', press('ArrowLeft'), 0.15, 0.15],
    ['up', press('ArrowUp'), 0.4, undefined],
    ['a letter', press('a'), 0.4, undefined],
    ['Ctrl and left', press('ArrowLeft', 'ctrlKey'), 0.4, undefined],
    ['Shift and right', press('ArrowRight', 'shiftKey'), 0.4, undefined],
  ])('%s', (_name, pressed, share, moved) => {
    const result = shareOfKey(pressed, share, SPAN);
    if (moved === undefined) {
      expect(result).toBeUndefined();
    } else {
      expect(result).toBeCloseTo(moved);
    }
  });
});

/** A span of a width, with the least widths of its sides. */
const spanOf = (width: number, minFirst: number, minSecond: number): SplitSpan => ({
  left: 0,
  width,
  gutter: 12,
  minFirst,
  minSecond,
});

// The table of sideWidths (split.ts), row by row.
describe('sideWidths', () => {
  it.each([
    [0.4, 1000, 400, 600],
    [0.1, 1000, 240, 760],
    [0.9, 1000, 640, 360],
    [0.5, 500, 240, 260],
  ])('share %d of %d px', (share, width, first, second) => {
    expect(sideWidths(share, spanOf(width, 240, 360))).toEqual({ first, second });
  });
});

// The table of shareKeeping (split.ts), row by row.
describe('shareKeeping', () => {
  it.each([
    ['second', 1000, 240, 360, 0.4],
    ['second', 900, 240, 360, 1 / 3],
    ['second', 800, 240, 360, 0.3],
    ['first', 900, 360, 240, 2 / 3],
    ['first', 800, 360, 240, 0.7],
  ] as const)('keeps the %s at 600 px in %d px', (kept, width, minFirst, minSecond, share) => {
    expect(shareKeeping(kept, 600, spanOf(width, minFirst, minSecond))).toBeCloseTo(share);
  });

  it('stands in the middle where nothing is laid out', () => {
    expect(shareKeeping('second', 600, spanOf(0, 240, 360))).toBe(0.5);
  });
});

// The table of paneFits (split.ts), row by row.
describe('paneFits', () => {
  it.each<[number, number, boolean]>([
    [1000, 600, true],
    [772, 600, true],
    [771, 600, false],
    [0, 600, true],
    [500, Number.NaN, true],
  ])('a width of %d beside a rest of %d fits: %s', (width, rest, fits) => {
    expect(paneFits(width, 160, 12, rest)).toBe(fits);
  });
});

// The table of pixelsOf (split.ts), row by row.
describe('pixelsOf', () => {
  it.each<[string, number]>([
    ['240px', 240],
    ['0.75rem', 12],
    [' 360px ', 360],
  ])('%s is %d pixels', (length, pixels) => {
    expect(pixelsOf(length, 16)).toBe(pixels);
  });

  it('knows no length that is empty or in another unit', () => {
    expect(pixelsOf('', 16)).toBeNaN();
    expect(pixelsOf('calc(1px + 2px)', 16)).toBeNaN();
    expect(pixelsOf('2em', 16)).toBeNaN();
  });
});
