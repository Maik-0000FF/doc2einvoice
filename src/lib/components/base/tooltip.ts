// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The pauses of the one hint of the interface (Tooltip.svelte). They are
// tokens of the style (tokens.css); the hint reads them from there, so that
// the style stays their one source.

/** The token of the pause before a hint shown on hover appears. */
export const HOVER_DELAY_TOKEN = '--tooltip-delay-hover';

/** The token of the pause before a hint shown on keyboard focus appears. */
export const FOCUS_DELAY_TOKEN = '--tooltip-delay-focus';

const MILLISECONDS_PER_SECOND = 1000;

/** A time as CSS writes it: a number followed by `ms` or `s`. */
const CSS_TIME = /^(\d+(?:\.\d+)?)(ms|s)$/;

/**
 * A time of the style in milliseconds.
 *
 * | Value            | Milliseconds          |
 * | ---------------- | --------------------- |
 * | `500ms`          | 500                   |
 * | `0.5s`           | 500                   |
 * | ` 500ms ` (space around) | 500           |
 * | `0ms`, `0s`      | 0                     |
 * | empty: the token is not defined | 0: the hint appears at once |
 * | `500`, `-1s`, `fast`, `1e3ms` | 0: not a time of CSS |
 */
export function millisecondsOf(value: string): number {
  const match = CSS_TIME.exec(value.trim());
  if (match === null) {
    return 0;
  }
  const [, amount = '0', unit] = match;
  const number = Number(amount);
  return unit === 's' ? number * MILLISECONDS_PER_SECOND : number;
}

/** A box on the screen, in CSS pixels from the top left of the window. */
export interface ScreenBox {
  readonly left: number;
  readonly top: number;
  readonly width: number;
  readonly height: number;
}

/**
 * Where a hint of the given size stands for a control at `control`, in a
 * window of the given size, `gap` apart from the control: below it where it
 * fits, else above it where it fits, else on the side with more room; from
 * the left edge of the control, moved left as far as it would reach past
 * the right edge of the window, never past its left edge.
 *
 * | Control (left, top, w × h) | Hint (w × h) | Window   | Hint at (left, top) | Above |
 * | -------------------------- | ------------ | -------- | ------------------- | ----- |
 * | 10, 100, 50 × 20           | 100 × 40     | 800 × 600 | 10, 124            | no    |
 * | 10, 540, 50 × 20           | 100 × 40     | 800 × 600 | 10, 496            | yes   |
 * | 10, 20, 50 × 20            | 100 × 700    | 800 × 600 | 10, 44: more room below | no |
 * | 750, 100, 40 × 20          | 100 × 40     | 800 × 600 | 700, 124: moved left | no   |
 * | -20, 100, 40 × 20          | 100 × 40     | 800 × 600 | 0, 124: never past the left | no |
 * | 10, 100, 40 × 20           | 900 × 40     | 800 × 600 | 0, 124: wider than the window | no |
 * | 10, 100, 600 × 20, pointer at 300 | 100 × 40 | 800 × 600 | 300, 124: at the pointer | no |
 * | 10, 100, 600 × 20, pointer at 750 | 100 × 40 | 800 × 600 | 700, 124: moved left | no |
 *
 * `pointerLeft` is for a wide control, a row: the hint stands where the
 * pointer entered it rather than at its far left edge.
 */
export function placeHint(
  control: ScreenBox,
  hint: { readonly width: number; readonly height: number },
  gap: number,
  window: { readonly width: number; readonly height: number },
  pointerLeft?: number,
): { left: number; top: number; above: boolean } {
  const roomBelow = window.height - (control.top + control.height + gap);
  const roomAbove = control.top - gap;
  const above = hint.height > roomBelow && (hint.height <= roomAbove || roomAbove > roomBelow);
  const top = above ? control.top - gap - hint.height : control.top + control.height + gap;
  const left = Math.max(0, Math.min(pointerLeft ?? control.left, window.width - hint.width));
  return { left, top, above };
}
