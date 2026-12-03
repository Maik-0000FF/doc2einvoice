// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import { LOCALES } from '#lib/i18n/locale.ts';
import { MESSAGES, placeholdersOf } from '#lib/i18n/translate.ts';
import type { DataTypeKind } from '#lib/ipc/bindings/DataTypeKind.ts';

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
