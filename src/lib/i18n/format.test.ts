// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import { formatAgo, formatDate } from './format.ts';

describe('formatDate', () => {
  it('writes a date the way the language does', () => {
    expect(formatDate('2026-10-12', 'en')).toBe('October 12, 2026');
    expect(formatDate('2026-10-12', 'de')).toBe('12. Oktober 2026');
  });

  it('writes a leap day', () => {
    expect(formatDate('2024-02-29', 'en')).toBe('February 29, 2024');
  });

  it.each([
    '2026-02-30',
    '2025-02-29',
    '2026-13-01',
    '2026-10',
    '2026-10-12T10:00',
    '12.10.2026',
    '',
    'abc',
    ' 2026-10-12',
  ])('leaves %j unchanged', (text) => {
    expect(formatDate(text, 'en')).toBe(text);
  });
});

describe('formatAgo', () => {
  // A moment in the middle of a day and of a year, so that no time zone moves
  // it to another day or year.
  const NOW = 1781179200;
  const MINUTE = 60;
  const HOUR = 3600;
  const DAY = 86_400;
  const YEAR = 365 * DAY;

  it.each([
    ['under a minute', NOW - 30, 'now'],
    ['ahead of now', NOW + HOUR, 'now'],
    ['minutes', NOW - 5 * MINUTE, '5 min. ago'],
    ['hours', NOW - 3 * HOUR, '3 hr. ago'],
    ['a day and a half', NOW - DAY - 12 * HOUR, 'yesterday'],
  ])('writes %s as the language does', (_name, then, written) => {
    expect(formatAgo(then, NOW, 'en')).toBe(written);
  });

  it('names an older moment by its day, with the year only if another', () => {
    expect(formatAgo(NOW - 10 * DAY, NOW, 'en')).not.toMatch(/\d{4}/u);
    expect(formatAgo(NOW - YEAR, NOW, 'en')).toMatch(/\d{4}/u);
    expect(formatAgo(NOW - 5 * MINUTE, NOW, 'de')).toBe('vor 5 Min.');
  });

  it('writes nothing for what is no moment', () => {
    expect(formatAgo(Number.NaN, NOW, 'en')).toBe('');
  });
});
