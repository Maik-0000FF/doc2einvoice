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
  shareOfKey,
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
