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
