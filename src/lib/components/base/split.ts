// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Where the line between two sides stands (Splitter.svelte): the share of the
// first side in the length both sides take, without the gutter between them.
// The sides stand side by side (`across`), the first on the left, or one
// above the other (`down`), the first on top. Everything here counts from the
// left or the top as the screen shows it, so the arrows move the line the way
// they point. An owner whose side stands second turns its share into this
// one:
//
// | The side of the owner | Share here     | Least lengths (first, second) |
// | --------------------- | -------------- | ----------------------------- |
// | first                 | its share      | its own, the other            |
// | second                | 1 − its share  | the other, its own            |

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

/** The way the two sides stand: side by side, or one above the other. */
export type SplitAxis = 'across' | 'down';

/** Where the sides stand along their axis, in pixels of the window. */
export interface SplitSpan {
  /** The left or upper edge of the first side. */
  readonly start: number;
  /** The length both sides take, the gutter not counted. */
  readonly length: number;
  /** The length of the gutter between them. */
  readonly gutter: number;
  /** The least lengths of the first and of the second side. */
  readonly minFirst: number;
  readonly minSecond: number;
}

/**
 * The least and the most share of the first side: the narrower of the limit
 * in share and the one in pixels holds.
 *
 * | Length | Least lengths (px) | Least  | Most   |
 * | ------ | ------------------ | ------ | ------ |
 * | 1000   | 0, 0               | 15 %   | 85 %   |
 * | 1000   | 300, 400           | 30 %   | 60 %   |
 * | 1000   | 100, 100           | 15 %   | 85 %   |
 * | 600    | 400, 400           | 67 %   | 67 %: too short for both; the first |
 * |        |                    |        | keeps its least length, as the grid |
 * |        |                    |        | of the page does (`clamp` in CSS)   |
 * | 0      | any                | 50 %   | 50 %   |
 */
export function shareBounds(span: SplitSpan): { least: number; most: number } {
  if (!(span.length > 0)) {
    return { least: 0.5, most: 0.5 };
  }
  const least = Math.max(SPLIT_MIN_SHARE, span.minFirst / span.length);
  const most = Math.min(1 - SPLIT_MIN_SHARE, 1 - span.minSecond / span.length);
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
 * The share where the pointer stands on the gutter, `pointer` along the axis:
 * measured from the start of the first side to the middle of the gutter, in
 * the length both sides take, so that the line does not jump when it is first
 * taken.
 *
 * | Pointer at (start 100, length 1000, gutter 12) | Share |
 * | ---------------------------------------------- | ----- |
 * | 506 (the middle of a gutter after 400)         | 0.4   |
 * | 106                                            | 0.15: held |
 * | 1200                                           | 0.85: held |
 */
export function shareAt(pointer: number, span: SplitSpan): number {
  const share =
    span.length > 0 ? (pointer - span.start - span.gutter / 2) / span.length : Number.NaN;
  return heldShare(share, span);
}

/** The keys that move the line back and on, by the way the sides stand. */
const STEP_KEYS: Readonly<Record<SplitAxis, { readonly back: string; readonly on: string }>> = {
  across: { back: KEY.ArrowLeft, on: KEY.ArrowRight },
  down: { back: KEY.ArrowUp, on: KEY.ArrowDown },
};

/**
 * The share a key moves the line to, or none: the key is left alone.
 *
 * | Key                        | Axis    | Share 0.4 becomes |
 * | -------------------------- | ------- | ----------------- |
 * | ArrowLeft                  | across  | 0.35              |
 * | ArrowRight                 | across  | 0.45              |
 * | ArrowUp                    | down    | 0.35              |
 * | ArrowDown                  | down    | 0.45              |
 * | Home                       | any     | the least         |
 * | End                        | any     | the most          |
 * | ArrowLeft at the least     | across  | the least         |
 * | ArrowUp, a letter          | across  | none              |
 * | ArrowLeft                  | down    | none              |
 * | with Ctrl/Alt/Shift/Meta   | any     | none              |
 */
export function shareOfKey(
  pressed: KeyPress,
  share: number,
  span: SplitSpan,
  axis: SplitAxis = 'across',
): number | undefined {
  if (pressed.ctrlKey || pressed.metaKey || pressed.altKey || pressed.shiftKey) {
    return undefined;
  }
  const { least, most } = shareBounds(span);
  const keys = STEP_KEYS[axis];
  switch (pressed.key) {
    case keys.back:
      return heldShare(share - SPLIT_STEP, span);
    case keys.on:
      return heldShare(share + SPLIT_STEP, span);
    case KEY.Home:
      return least;
    case KEY.End:
      return most;
    default:
      return undefined;
  }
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
