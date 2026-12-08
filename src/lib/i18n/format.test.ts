// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import { breakablePath, formatAgo, formatDate, withoutExtension } from './format.ts';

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
    ['a day ago', NOW - DAY, 'yesterday'],
  ])('writes %s as the language does', (_name, then, written) => {
    expect(formatAgo(then, NOW, 'en')).toBe(written);
  });

  it('counts yesterday by the calendar, not by the hours', () => {
    // Monday at 23:00, seen on Wednesday at 00:30: 25 and a half hours, but
    // two days back.
    const wednesday = new Date(2026, 5, 10, 0, 30).getTime() / 1000;
    const monday = new Date(2026, 5, 8, 23, 0).getTime() / 1000;
    expect(formatAgo(monday, wednesday, 'en')).not.toBe('yesterday');
    const tuesday = new Date(2026, 5, 9, 1, 0).getTime() / 1000;
    expect(formatAgo(tuesday, wednesday, 'en')).toBe('23 hr. ago');
    const tuesdayEarly = new Date(2026, 5, 9, 0, 10).getTime() / 1000;
    expect(formatAgo(tuesdayEarly, wednesday, 'en')).toBe('yesterday');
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

describe('breakablePath', () => {
  it.each([
    ['~/invoices/x.pdf', '~/\u200Binvoices/\u200Bx.pdf'],
    ['C:\\Invoices\\x.pdf', 'C:\\\u200BInvoices\\\u200Bx.pdf'],
    ['x.pdf', 'x.pdf'],
  ])('lets %s break only after its separators', (path, breakable) => {
    expect(breakablePath(path)).toBe(breakable);
  });
});

describe('withoutExtension', () => {
  it.each([
    ['invoice.d2e', 'invoice'],
    ['invoice.v2.d2e', 'invoice.v2'],
    ['invoice', 'invoice'],
    ['.d2e', '.d2e'],
    ['', ''],
  ])('names %s without its extension', (name, stem) => {
    expect(withoutExtension(name)).toBe(stem);
  });
});
