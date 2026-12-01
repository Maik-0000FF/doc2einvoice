// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Where the line between two sides stands (Splitter.svelte): the share of the
// first side in the width both sides take, without the gutter between them.

/** The share the first side starts with, and goes back to on a double click. */
export const SPLIT_DEFAULT = 0.4;

/** The least share of either side, as the model holds it: 15 %. */
export const SPLIT_MIN_SHARE = 0.15;

/** How far a key moves the line: 5 %, so that 40 % is five steps from 15 %. */
export const SPLIT_STEP = 0.05;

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
 * | 600   | 400, 400          | 50 %   | 50 %: too narrow for both, the middle |
 * | 0     | any               | 50 %   | 50 %   |
 */
export function shareBounds(span: SplitSpan): { least: number; most: number } {
  if (!(span.width > 0)) {
    return { least: 0.5, most: 0.5 };
  }
  const least = Math.max(SPLIT_MIN_SHARE, span.minFirst / span.width);
  const most = Math.min(1 - SPLIT_MIN_SHARE, 1 - span.minSecond / span.width);
  if (least > most) {
    const middle = (least + most) / 2;
    return { least: middle, most: middle };
  }
  return { least, most };
}

/**
 * A share held within its bounds; one that is no number goes back to the
 * share the sides start with.
 *
 * | Share       | Bounds     | Held  |
 * | ----------- | ---------- | ----- |
 * | 0.4         | 15 – 85 %  | 0.4   |
 * | 0.05        | 15 – 85 %  | 0.15  |
 * | 0.95        | 15 – 85 %  | 0.85  |
 * | NaN, ±∞     | 15 – 85 %  | 0.4   |
 */
export function heldShare(share: number, span: SplitSpan): number {
  const { least, most } = shareBounds(span);
  const wanted = Number.isFinite(share) ? share : SPLIT_DEFAULT;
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

/** A key as it was pressed on the gutter. */
export interface SplitKeyPress {
  readonly key: string;
  readonly ctrlKey: boolean;
  readonly metaKey: boolean;
  readonly altKey: boolean;
  readonly shiftKey: boolean;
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
export function shareOfKey(
  pressed: SplitKeyPress,
  share: number,
  span: SplitSpan,
): number | undefined {
  if (pressed.ctrlKey || pressed.metaKey || pressed.altKey || pressed.shiftKey) {
    return undefined;
  }
  const { least, most } = shareBounds(span);
  switch (pressed.key) {
    case 'ArrowLeft':
      return heldShare(share - SPLIT_STEP, span);
    case 'ArrowRight':
      return heldShare(share + SPLIT_STEP, span);
    case 'Home':
      return least;
    case 'End':
      return most;
    default:
      return undefined;
  }
}
