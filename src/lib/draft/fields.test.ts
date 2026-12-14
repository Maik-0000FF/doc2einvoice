// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import { LOCALES } from '#lib/i18n/locale.ts';
import { MESSAGES, placeholdersOf } from '#lib/i18n/translate.ts';
import type { DataTypeKind } from '#lib/ipc/bindings/DataTypeKind.ts';

import { ALL_CODES } from './summary.ts';
import { fieldForm } from './fields.ts';

const NOTATION = 'de-DE';

describe('fieldForm', () => {
  // | Data type          | Draft        | Shown        | Typed        | Read            |
  it.each([
    ['amount', '496', '496,00', '1.234,5', { value: '1234.5' }],
    ['unitPriceAmount', '12.125', '12,125', '12,5', { value: '12.5' }],
    ['unitPriceAmount', '0.1', '0,10', '0,10', { value: '0.10' }],
    ['unitPriceAmount', '5', '5,00', '5', { value: '5' }],
    ['unitPriceAmount', '0.0125', '0,0125', '0,0125', { value: '0.0125' }],
    ['quantity', '2', '2', '10', { value: '10' }],
    ['percentage', '19', '19', '7', { value: '7' }],
    ['date', '2026-11-21', '21.11.2026', '1.2.2026', { value: '2026-02-01' }],
    ['text', 'Sample 1.5', 'Sample 1.5', 'x 1,5', { value: 'x 1,5' }],
    ['code', 'EUR', 'EUR', '€', { value: '€' }],
    [undefined, '4.5', '4.5', '4.5', { value: '4.5' }],
  ] as [DataTypeKind | undefined, string, string, string, object][])(
    '%s shows %s as %s and reads %s',
    (dataType, draft, shownText, typed, read) => {
      const form = fieldForm(dataType, NOTATION);

      expect(form.show(draft)).toBe(shownText);
      expect(form.read(typed)).toEqual(read);
    },
  );

  // The table of a code of a list (fields.ts), row by row.
  it.each([
    ['DE', 'DE'],
    ['de', 'DE'],
    ['De', 'DE'],
    [' eur ', 'EUR'],
    ['XX', 'XX'],
    ['Germany', 'Germany'],
    [' xx ', ' xx '],
    ['', ''],
    ['  ', ''],
  ])('reads the code %j of a list as %j', (typed, read) => {
    const form = fieldForm('code', NOTATION, false, ['DE', 'FR', 'EUR']);

    expect(form.read(typed)).toEqual({ value: read });
    expect(form.show(read)).toBe(read);
  });

  // The table of a code of a closed list (fields.ts), row by row.
  it.each([
    ['DE', { value: 'DE' }],
    ['de', { value: 'DE' }],
    [' fr ', { value: 'FR' }],
    ['XX', { refused: { name: 'draft.read.unknownCode' } }],
    ['Germany', { refused: { name: 'draft.read.unknownCode' } }],
    ['D E', { refused: { name: 'draft.read.unknownCode' } }],
    ['', { value: '' }],
    ['  ', { value: '' }],
  ])('reads the code %j of a closed list as %j', (typed, read) => {
    const form = fieldForm('code', NOTATION, false, ['DE', 'FR'], true);

    expect(form.read(typed)).toEqual(read);
  });

  it('makes the form of a list open and closed apart', () => {
    const countries = ['DE', 'FR'];

    expect(fieldForm('code', NOTATION, false, countries, true)).toBe(
      fieldForm('code', NOTATION, false, countries, true),
    );
    expect(fieldForm('code', NOTATION, false, countries).read('XX')).toEqual({ value: 'XX' });
    expect(fieldForm('code', NOTATION, false, countries, true).read('XX')).toEqual({
      refused: { name: 'draft.read.unknownCode' },
    });
  });

  it('makes the form of a list once, and that of another list apart from it', () => {
    const countries = ['DE', 'FR'];
    const currencies = ['EUR'];

    expect(fieldForm('code', NOTATION, false, countries)).toBe(
      fieldForm('code', 'en-GB', true, countries),
    );
    expect(fieldForm('code', NOTATION, false, currencies)).not.toBe(
      fieldForm('code', NOTATION, false, countries),
    );
    expect(fieldForm('code', NOTATION, false, currencies).read('de')).toEqual({ value: 'de' });
  });

  it('reads a code as it is where its term has no list', () => {
    expect(fieldForm('code', NOTATION).read('de')).toEqual({ value: 'de' });
  });

  it('reads the letters of a code alike in a language that has letters of its own', () => {
    // Under Turkish rules a capital I has a small form of its own; a code is
    // read without the rules of a language.
    const form = fieldForm('code', 'tr-TR', false, ['IT', 'FI']);

    expect(form.read('it')).toEqual({ value: 'IT' });
    expect(form.read('fi')).toEqual({ value: 'FI' });
  });

  it('has no list with two codes that differ in their letters alone', () => {
    for (const [list, codes] of Object.entries(ALL_CODES)) {
      expect(new Set(codes.map((code) => code.toLowerCase())).size, list).toBe(codes.length);
    }
  });

  it('refuses a number it cannot read, and one it can read two ways, with an example', () => {
    const form = fieldForm('amount', NOTATION);

    expect(form.read('12.34')).toEqual({
      refused: { name: 'draft.read.unreadableNumber', values: { example: '1.234,50' } },
    });
    expect(form.read('1.234')).toEqual({
      refused: {
        name: 'draft.read.ambiguousNumber',
        values: { example: '1.234,50', whole: '1234' },
      },
    });
  });

  it('refuses a day it cannot read, with an example', () => {
    expect(fieldForm('date', NOTATION).read('31.02.2026')).toEqual({
      refused: { name: 'draft.read.unreadableDay', values: { example: '21.11.2026' } },
    });
  });

  it('gives every text of a refusal the values it asks for', () => {
    const asked = {
      'draft.read.ambiguousNumber': new Set(['example', 'whole']),
      'draft.read.unreadableNumber': new Set(['example']),
      'draft.read.unreadableDay': new Set(['example']),
    } as const;
    for (const locale of LOCALES) {
      for (const [key, values] of Object.entries(asked)) {
        expect(placeholdersOf(MESSAGES[locale][key as keyof typeof asked]), key).toEqual(values);
      }
    }
  });
});

// An emptied field of any kind sends no value: the core empties the place.
describe('an emptied field', () => {
  it.each([
    'amount',
    'quantity',
    'percentage',
    'unitPriceAmount',
    'date',
    'code',
    'identifier',
    'text',
    undefined,
  ] as const)('of the kind %s reads as no value', (dataType) => {
    const form = fieldForm(dataType, NOTATION);

    expect(form.read('')).toEqual({ value: '' });
    expect(form.read('   ')).toEqual({ value: '' });
  });
});
