// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Each case is a line of the tables beside the functions (notation.ts).

import { describe, expect, it } from 'vitest';

import { readDay, readNumber, resolveNotation, showDay, showNumber } from './notation.ts';

describe('resolveNotation', () => {
  it.each([
    [['de-DE'], 'de-DE'],
    [['en-GB', 'de'], 'en-GB'],
    [['de-ch'], 'de-CH'],
    [['', 'de-AT'], 'de-AT'],
    [['de_DE', 'fr'], 'fr'],
    [[], 'en'],
  ])('takes %j as %s', (preferred, notation) => {
    expect(resolveNotation(preferred)).toBe(notation);
  });
});

describe('showNumber', () => {
  it.each([
    ['1234.5', 2, '1.234,50'],
    ['496', 2, '496,00'],
    ['1234.567', 2, '1.234,567'],
    ['12.125', 0, '12,125'],
    ['-12.5', 0, '-12,5'],
    ['12345678901234567.89', 2, '12.345.678.901.234.567,89'],
    ['1500', 0, '1500'],
    ['150000', 0, '150000'],
    ['1500000', 0, '1.500.000'],
    ['abc', 2, 'abc'],
    ['', 2, ''],
    ['1,5', 2, '1,5'],
  ])('shows %s with %d places as %s in de-DE', (draft, places, shown) => {
    expect(showNumber(draft, 'de-DE', places)).toBe(shown);
  });

  it('puts in the separators of other notations', () => {
    expect(showNumber('1234.5', 'en-US', 2)).toBe('1,234.50');
  });
});

describe('readNumber', () => {
  it.each([
    ['1.234,50', { kind: 'number', value: '1234.50' }],
    ['1234,5', { kind: 'number', value: '1234.5' }],
    ['1234', { kind: 'number', value: '1234' }],
    ['-12,5', { kind: 'number', value: '-12.5' }],
    [' 1.234,50 ', { kind: 'number', value: '1234.50' }],
    ['1.234.567', { kind: 'number', value: '1234567' }],
    ['1.234', { kind: 'ambiguous' }],
    ['12.34', { kind: 'unreadable' }],
    ['1234.5', { kind: 'unreadable' }],
    ['1,234.50', { kind: 'unreadable' }],
    ['1.234,5,6', { kind: 'unreadable' }],
    ['1 234,50', { kind: 'unreadable' }],
    ['€ 1.234,50', { kind: 'unreadable' }],
    ['', { kind: 'unreadable' }],
    ['-', { kind: 'unreadable' }],
    [',5', { kind: 'unreadable' }],
  ])('reads %j in de-DE', (typed, result) => {
    expect(readNumber(typed, 'de-DE')).toEqual(result);
  });

  it.each([
    ['1,234.50', 'en-US', { kind: 'number', value: '1234.50' }],
    ['1,234', 'en-US', { kind: 'ambiguous' }],
    ["1'234.50", 'de-CH', { kind: 'number', value: '1234.50' }],
    ['1 234,50', 'fr-FR', { kind: 'number', value: '1234.50' }],
  ])('reads %j in %s', (typed, notation, result) => {
    expect(readNumber(typed, notation)).toEqual(result);
  });

  // What is shown is read back as it was, in every notation of the tables.
  it.each(['de-DE', 'en-US', 'en-GB', 'de-CH', 'fr-FR'])(
    'reads back what it shows in %s',
    (notation) => {
      for (const draft of ['1234.50', '-12.5', '1234567.891', '0.5', '1500', '150000', '1500000']) {
        expect(readNumber(showNumber(draft, notation), notation), draft).toEqual({
          kind: 'number',
          value: draft,
        });
      }
    },
  );
});

describe('showDay', () => {
  it.each([
    ['2026-11-21', 'de-DE', '21.11.2026'],
    ['2026-11-21', 'en-GB', '21/11/2026'],
    ['2026-11-21', 'en-US', '11/21/2026'],
    ['2026-11-21', 'th-TH', '21/11/2026'],
    ['2026-11-21', 'fa-IR', '2026/11/21'],
    ['2026-11-21', 'ja-JP-u-ca-japanese', '2026/11/21'],
    ['2026-11-21', 'hi-IN-u-nu-deva', '21/11/2026'],
    ['2026-02-30', 'de-DE', '2026-02-30'],
    ['21.11.2026', 'de-DE', '21.11.2026'],
    ['abc', 'de-DE', 'abc'],
    ['', 'de-DE', ''],
  ])('shows %s in %s as %s', (draft, notation, shown) => {
    expect(showDay(draft, notation)).toBe(shown);
  });
});

describe('readDay', () => {
  it.each([
    ['21.11.2026', 'de-DE', { kind: 'day', value: '2026-11-21' }],
    ['1.2.2026', 'de-DE', { kind: 'day', value: '2026-02-01' }],
    ['05/06/2026', 'en-GB', { kind: 'day', value: '2026-06-05' }],
    ['05/06/2026', 'en-US', { kind: 'day', value: '2026-05-06' }],
    ['21/11/2026', 'th-TH', { kind: 'day', value: '2026-11-21' }],
    ['21/11/2569', 'th-TH', { kind: 'day', value: '2569-11-21' }],
    ['21.11.2026 г.', 'bg-BG', { kind: 'day', value: '2026-11-21' }],
    ['21.11.2026\u202Fг.', 'bg-BG', { kind: 'day', value: '2026-11-21' }],
    ['21.11.2026', 'bg-BG', { kind: 'day', value: '2026-11-21' }],
    ['21.11.2026 x.', 'bg-BG', { kind: 'unreadable' }],
    ['2026. 11. 21', 'ko-KR', { kind: 'day', value: '2026-11-21' }],
    ['2026. 11. 21.', 'ko-KR', { kind: 'day', value: '2026-11-21' }],
    ['21/11/2026', 'ar-EG', { kind: 'day', value: '2026-11-21' }],
    ['2026-02-01', 'ky', { kind: 'day', value: '2026-01-02' }],
    ['2026-11-21', 'ky', { kind: 'unreadable' }],
    ['21.11.2026', 'cs-CZ', { kind: 'day', value: '2026-11-21' }],
    ['21. 11. 2026', 'cs-CZ', { kind: 'day', value: '2026-11-21' }],
    ['2026.11.21', 'ko-KR', { kind: 'day', value: '2026-11-21' }],
    ['21112026', 'cs-CZ', { kind: 'unreadable' }],
    ['21\u200F/11\u200F/2026', 'ar-EG', { kind: 'day', value: '2026-11-21' }],
    ['2026-11-21', 'de-DE', { kind: 'day', value: '2026-11-21' }],
    ['30.02.2026', 'de-DE', { kind: 'unreadable' }],
    ['21.11.26', 'de-DE', { kind: 'unreadable' }],
    ['21/11/2026', 'de-DE', { kind: 'unreadable' }],
    ['21. November 2026', 'de-DE', { kind: 'unreadable' }],
    ['abc', 'de-DE', { kind: 'unreadable' }],
    ['', 'de-DE', { kind: 'unreadable' }],
  ])('reads %j in %s', (typed, notation, result) => {
    expect(readDay(typed, notation)).toEqual(result);
  });

  it.each([
    'de-DE',
    'en-US',
    'en-GB',
    'de-CH',
    'fr-FR',
    'th-TH',
    'fa-IR',
    'ar-EG',
    'ar-SA',
    'bg-BG',
    'ko-KR',
    'ja-JP-u-ca-japanese',
    'he-IL-u-ca-hebrew',
    'hi-IN-u-nu-deva',
    'ky',
    'cs-CZ',
  ])('reads back what it shows in %s', (notation) => {
    for (const draft of ['2026-11-21', '2026-01-02', '2026-02-01', '2024-02-29']) {
      expect(readDay(showDay(draft, notation), notation), draft).toEqual({
        kind: 'day',
        value: draft,
      });
    }
  });
});

describe('readNumber, read strictly', () => {
  it.each([
    ['1.234', 'de-DE', '1234'],
    ['1,234', 'en-US', '1234'],
  ])('reads %s in %s as %s once the notation is chosen', (typed, notation, value) => {
    expect(readNumber(typed, notation, true)).toEqual({ kind: 'number', value });
  });
});
