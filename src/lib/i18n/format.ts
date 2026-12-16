// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import type { Locale } from './locale.ts';

/** Length of a date written as `YYYY-MM-DD`. */
const ISO_DATE_LENGTH = 10;

/** The time added to a date so that it is read as a day in universal time. */
const START_OF_DAY_UTC = 'T00:00:00Z';

const UTC = 'UTC';

export const MILLISECONDS_PER_SECOND = 1000;

/**
 * Tells the letters of a text apart as a reader sees them: one that is
 * made of several units, as an emoji or a letter with a mark set on it, is
 * one letter.
 */
export const LETTERS = new Intl.Segmenter(undefined, { granularity: 'grapheme' });

/**
 * Writes a date of the form `YYYY-MM-DD` the way the language writes dates,
 * with the month spelled out.
 *
 * | Date               | Result                                           |
 * | ------------------ | ------------------------------------------------ |
 * | `2026-10-12`       | `October 12, 2026` or `12. Oktober 2026`         |
 * | `2024-02-29`       | written out: a leap day                          |
 * | `2026-02-30`       | unchanged: no such day, never moved to another   |
 * | `2026-13-01`       | unchanged                                        |
 * | `2026-10`          | unchanged: not a full date                       |
 * | `2026-10-12T10:00` | unchanged: more than a date                      |
 * | `12.10.2026`       | unchanged: another notation, never guessed       |
 * | `` (empty), `abc`  | unchanged                                        |
 *
 * What is not a date of that form is shown as it is, so that nothing is hidden
 * and nothing is invented.
 */
export function formatDate(isoDate: string, locale: Locale): string {
  const date = new Date(`${isoDate}${START_OF_DAY_UTC}`);
  if (Number.isNaN(date.getTime()) || isoDateOf(date) !== isoDate) {
    return isoDate;
  }
  return new Intl.DateTimeFormat(locale, { dateStyle: 'long', timeZone: UTC }).format(date);
}

/** The day of a point in time, in universal time, as `YYYY-MM-DD`. */
function isoDateOf(date: Date): string {
  return date.toISOString().slice(0, ISO_DATE_LENGTH);
}

/** The separators of folders in a path, on every system. */
const PATH_SEPARATOR = /([/\\])/gu;
/** An invisible space: a line may break where it stands. */
const LINE_BREAK_CHANCE = '\u200B';

/**
 * A path that may break its lines after each separator of folders, never
 * inside the name of a folder or a file; it reads the same.
 *
 * | Path                   | Lines may break after |
 * | ---------------------- | --------------------- |
 * | `~/invoices/x.pdf`     | `~/`, `invoices/`     |
 * | `C:\\Invoices\\x.pdf`  | `C:\\`, `Invoices\\`    |
 * | `x.pdf`                | nowhere               |
 */
export function breakablePath(path: string): string {
  return path.replace(PATH_SEPARATOR, `$1${LINE_BREAK_CHANCE}`);
}

/** What parts the name of a file from its extension. */
const EXTENSION_SEPARATOR = '.';

/**
 * The name of a file without its extension: what precedes its last dot.
 *
 * | Name             | Result                               |
 * | ---------------- | ------------------------------------ |
 * | `invoice.d2e`    | `invoice`                            |
 * | `invoice.v2.d2e` | `invoice.v2`                         |
 * | `invoice`        | `invoice`                            |
 * | `.d2e`           | `.d2e`: a name that is only a dot    |
 * |                  | and an extension stays as it is      |
 * | `` (empty)       | empty                                |
 */
export function withoutExtension(name: string): string {
  const dot = name.lastIndexOf(EXTENSION_SEPARATOR);
  return dot > 0 ? name.slice(0, dot) : name;
}

const SECONDS_PER_MINUTE = 60;
const SECONDS_PER_HOUR = 3600;
const SECONDS_PER_DAY = 86_400;

/**
 * Writes how long ago a moment was, short, the way the language does: as a
 * list of files opened shows it. Both moments are seconds since 1970.
 *
 * | Ago                                        | Result (English) |
 * | ------------------------------------------ | ---------------- |
 * | under a minute, or ahead                   | `now`            |
 * | 5 minutes                                  | `5 min. ago`     |
 * | 3 hours                                    | `3 hr. ago`      |
 * | a day or more, on the day before today     | `yesterday`      |
 * | older, this year (also 25 hours, two days  | `Nov 12`         |
 * | back by the calendar)                      |                  |
 * | older, another year                        | `Nov 12, 2025`   |
 * | not finite                                 | empty            |
 */
export function formatAgo(seconds: number, now: number, locale: Locale): string {
  if (!Number.isFinite(seconds) || !Number.isFinite(now)) {
    return '';
  }
  const ago = Math.max(0, now - seconds);
  const relative = new Intl.RelativeTimeFormat(locale, { numeric: 'auto', style: 'short' });
  if (ago < SECONDS_PER_MINUTE) {
    return relative.format(0, 'second');
  }
  if (ago < SECONDS_PER_HOUR) {
    return relative.format(-Math.floor(ago / SECONDS_PER_MINUTE), 'minute');
  }
  if (ago < SECONDS_PER_DAY) {
    return relative.format(-Math.floor(ago / SECONDS_PER_HOUR), 'hour');
  }
  const date = new Date(seconds * MILLISECONDS_PER_SECOND);
  const today = new Date(now * MILLISECONDS_PER_SECOND);
  // The day before today in the time zone of this computer, counted by the
  // calendar: a clock change does not move it.
  const yesterday = new Date(today);
  yesterday.setDate(today.getDate() - 1);
  if (date.toDateString() === yesterday.toDateString()) {
    return relative.format(-1, 'day');
  }
  const sameYear = date.getFullYear() === today.getFullYear();
  return new Intl.DateTimeFormat(locale, {
    day: 'numeric',
    month: 'short',
    ...(sameYear ? {} : { year: 'numeric' }),
  }).format(date);
}

/** What parts a short line of facts apart, such as "missing · ~/Invoices". */
const PART_SEPARATOR = ' · ';

/** Parts of a short line of facts, one after the other: `missing · ~/Invoices`. */
export function joinParts(parts: readonly string[]): string {
  return parts.join(PART_SEPARATOR);
}

/** The moment now, in whole seconds since 1970, as the core counts times. */
export function nowInSeconds(): number {
  return Math.floor(Date.now() / MILLISECONDS_PER_SECOND);
}
