// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The times of the style: pauses and durations stand as tokens (tokens.css),
// and whatever waits on one reads it from there through this, so that the
// style stays their one source.

import { MILLISECONDS_PER_SECOND } from '#lib/i18n/format.ts';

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
