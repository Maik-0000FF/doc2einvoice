// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Where the line between two sides stands (Splitter.svelte): the share of the
// first side, the one on the left, in the width both sides take, without the
// gutter between them. Everything here counts from the left as the screen
// shows it, so ← and → move the line the way their arrows point. An owner
// whose side stands on the right turns its share into this one:
//
// | The side of the owner | Share here     | Least widths (first, second) |
// | --------------------- | -------------- | ---------------------------- |
// | left                  | its share      | its own, the other           |
// | right                 | 1 − its share  | the other, its own           |

import type { KeyPress } from './actions.ts';
import { KEY } from './keys.ts';

/** The least share of either side, as the model holds it: 15 %. */
export const SPLIT_MIN_SHARE = 0.15;

/** How far a key moves the line: 5 %, so that 40 % is five steps from 15 %. */
export const SPLIT_STEP = 0.05;

/**
 * How long after the last key the line counts as set, in milliseconds: long
 * enough that holding a key down reports once, not at every step.
 */
export const SPLIT_SETTLE_MS = 500;

/** Where the sides stand, in pixels of the window. */
export interface SplitSpan {
  /** The left edge of the first side. */
  readonly left: number;
  /** The width both sides take, the gutter not counted. */
  readonly width: number;
  /** The width of the gutter between them. */
  readonly gutter: number;
  /** The least widths of the first and of the second side. */
  readonly minFirst: number;
  readonly minSecond: number;
}

/**
 * The least and the most share of the first side: the narrower of the limit
 * in share and the one in pixels holds.
 *
 * | Width | Least widths (px) | Least  | Most   |
 * | ----- | ----------------- | ------ | ------ |
 * | 1000  | 0, 0              | 15 %   | 85 %   |
 * | 1000  | 300, 400          | 30 %   | 60 %   |
 * | 1000  | 100, 100          | 15 %   | 85 %   |
 * | 600   | 400, 400          | 67 %   | 67 %: too narrow for both; the first |
 * |       |                   |        | keeps its least width, as the grid   |
 * |       |                   |        | of the page does (`clamp` in CSS)    |
 * | 0     | any               | 50 %   | 50 %   |
 */
export function shareBounds(span: SplitSpan): { least: number; most: number } {
  if (!(span.width > 0)) {
    return { least: 0.5, most: 0.5 };
  }
  const least = Math.max(SPLIT_MIN_SHARE, span.minFirst / span.width);
  const most = Math.min(1 - SPLIT_MIN_SHARE, 1 - span.minSecond / span.width);
  if (least > most) {
    return { least, most: least };
  }
  return { least, most };
}

/**
 * A share held within its bounds; one that is no number stands in the middle
 * of them.
 *
 * | Share       | Bounds     | Held  |
 * | ----------- | ---------- | ----- |
 * | 0.4         | 15 – 85 %  | 0.4   |
 * | 0.05        | 15 – 85 %  | 0.15  |
 * | 0.95        | 15 – 85 %  | 0.85  |
 * | NaN, ±∞     | 15 – 85 %  | 0.5   |
 */
export function heldShare(share: number, span: SplitSpan): number {
  const { least, most } = shareBounds(span);
  const wanted = Number.isFinite(share) ? share : (least + most) / 2;
  return Math.min(most, Math.max(least, wanted));
}

/**
 * The share where the pointer stands on the gutter: measured from the left
 * edge of the first side to the middle of the gutter, in the width both sides
 * take, so that the line does not jump when it is first taken.
 *
 * | Pointer at (left 100, width 1000, gutter 12) | Share |
 * | -------------------------------------------- | ----- |
 * | 506 (the middle of a gutter after 400)       | 0.4   |
 * | 106                                          | 0.15: held |
 * | 1200                                         | 0.85: held |
 */
export function shareAt(pointerX: number, span: SplitSpan): number {
  const share = span.width > 0 ? (pointerX - span.left - span.gutter / 2) / span.width : Number.NaN;
  return heldShare(share, span);
}

/**
 * The share a key moves the line to, or none: the key is left alone.
 *
 * | Key                   | Share 0.4 becomes |
 * | --------------------- | ----------------- |
 * | ArrowLeft             | 0.35              |
 * | ArrowRight            | 0.45              |
 * | Home                  | the least         |
 * | End                   | the most          |
 * | ArrowLeft at the least | the least        |
 * | ArrowUp, a letter     | none              |
 * | with Ctrl/Alt/Shift/Meta | none           |
 */
export function shareOfKey(pressed: KeyPress, share: number, span: SplitSpan): number | undefined {
  if (pressed.ctrlKey || pressed.metaKey || pressed.altKey || pressed.shiftKey) {
    return undefined;
  }
  const { least, most } = shareBounds(span);
  switch (pressed.key) {
    case KEY.ArrowLeft:
      return heldShare(share - SPLIT_STEP, span);
    case KEY.ArrowRight:
      return heldShare(share + SPLIT_STEP, span);
    case KEY.Home:
      return least;
    case KEY.End:
      return most;
    default:
      return undefined;
  }
}

/** One of the two sides of a split. */
export type SplitSide = 'first' | 'second';

/**
 * The widths the two sides are drawn at, in pixels, as the grid of the page
 * lays them out (`clamp` in CSS): the first takes its share, held between its
 * least width and what the least width of the second leaves; the second the
 * rest.
 *
 * | Share | Width | Least (first, second) | First, second                  |
 * | ----- | ----- | --------------------- | ------------------------------ |
 * | 0.4   | 1000  | 240, 360              | 400, 600                       |
 * | 0.1   | 1000  | 240, 360              | 240, 760: the first at its least |
 * | 0.9   | 1000  | 240, 360              | 640, 360: the second at its least |
 * | 0.5   | 500   | 240, 360              | 240, 260: too narrow for both; |
 * |       |       |                       | the first keeps its least      |
 */
export function sideWidths(share: number, span: SplitSpan): Record<SplitSide, number> {
  const first = Math.max(span.minFirst, Math.min(span.width * share, span.width - span.minSecond));
  return { first, second: span.width - first };
}

/**
 * The share of the first side at which one side keeps a width in pixels, as
 * the width both take changes: the other side takes or gives the difference
 * until it is at its least share or width, and from then on the side kept
 * gives way.
 *
 * | Kept         | Span width | Least (first, second) | Share                     |
 * | ------------ | ---------- | --------------------- | ------------------------- |
 * | second, 600  | 1000       | 240, 360              | 0.4                       |
 * | second, 600  | 900        | 240, 360              | 1/3: the first narrower   |
 * | second, 600  | 800        | 240, 360              | 0.3: the first at its     |
 * |              |            |                       | least, the second 560     |
 * | first, 600   | 900        | 360, 240              | 2/3                       |
 * | first, 600   | 800        | 360, 240              | 0.7: the second at its    |
 * |              |            |                       | least, the first 560      |
 * | either       | 0          | any                   | 0.5: nothing laid out     |
 */
export function shareKeeping(kept: SplitSide, width: number, span: SplitSpan): number {
  const own = span.width > 0 ? width / span.width : Number.NaN;
  return heldShare(kept === 'first' ? own : 1 - own, span);
}

/**
 * Whether a pane fits beside what stands next to it: the width holds its
 * least width, the gutter between them and the least width of the rest. A
 * pane that does not fit gives way, so that the rest is never pressed below
 * what it needs.
 *
 * | Width | Pane, gutter, rest (least, px) | Fits                       |
 * | ----- | ------------------------------ | -------------------------- |
 * | 1000  | 160, 12, 600                   | yes                        |
 * | 772   | 160, 12, 600                   | yes: exactly               |
 * | 771   | 160, 12, 600                   | no                         |
 * | 0     | any                            | yes: nothing is laid out   |
 * |       |                                | yet, nothing gives way     |
 * | any   | a width that is no number      | yes: the least widths are  |
 * |       |                                | not known, nothing gives way |
 */
export function paneFits(width: number, pane: number, gutter: number, rest: number): boolean {
  const needed = pane + gutter + rest;
  if (width === 0 || Number.isNaN(needed)) {
    return true;
  }
  return width >= needed;
}

/**
 * A length a token gives, in pixels, given how many pixels the root font
 * has: the least widths stand in pixels, the gutter in the unit of the
 * fonts.
 *
 * | Length      | Root font | Pixels                          |
 * | ----------- | --------- | ------------------------------- |
 * | `240px`     | any       | 240                             |
 * | `0.75rem`   | 16        | 12                              |
 * | ` 360px `   | any       | 360                             |
 * | empty, or in another unit | any | no number: not known      |
 */
export function pixelsOf(length: string, rootFont: number): number {
  const text = length.trim();
  const value = Number.parseFloat(text);
  if (text.endsWith('rem')) {
    return value * rootFont;
  }
  return text.endsWith('px') ? value : Number.NaN;
}
