// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The pauses of the one hint of the interface (Tooltip.svelte). They are
// tokens of the style (tokens.css); the hint reads them from there, so that
// the style stays their one source.

/** The token of the pause before a hint shown on hover appears. */
export const HOVER_DELAY_TOKEN = '--tooltip-delay-hover';

/** The token of the pause before a hint shown on keyboard focus appears. */
export const FOCUS_DELAY_TOKEN = '--tooltip-delay-focus';

/** The token of the time after a hint went in which the next one comes at once. */
export const GRACE_TOKEN = '--tooltip-grace';

// When the pointer last left a hint that was seen, in milliseconds.
let leftAt = Number.NEGATIVE_INFINITY;

/** Notes that the pointer left a hint that was seen. */
export function hintLeft(now: number): void {
  leftAt = now;
}

/** Forgets the hint seen last, as after a press: the next one is waited for. */
export function hintsForgotten(): void {
  leftAt = Number.NEGATIVE_INFINITY;
}

/**
 * How long a hint waits under the pointer.
 *
 * | The pointer comes                             | Waits     |
 * | --------------------------------------------- | --------- |
 * | from a hint seen no longer ago than the grace | not       |
 * | from one seen longer ago, or from none        | the pause |
 * | onto a wide control, such as a field or a row | the pause |
 */
export function hoverPause(now: number, pause: number, grace: number, wide: boolean): number {
  return !wide && now - leftAt <= grace ? 0 : pause;
}
