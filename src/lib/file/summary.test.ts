// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import { LOCALES } from '#lib/i18n/locale.ts';
import { MESSAGES, placeholdersOf } from '#lib/i18n/translate.ts';

import { type FileRefusal, fileRefusalMessage, isFileRefusal } from './summary.ts';

// The size limit of the tests, and the same in bytes, worked out here and not
// taken from the code: the test checks the conversion instead of repeating it.
const SIZE_LIMIT_MEBIBYTES = 32;
const SIZE_LIMIT_BYTES = SIZE_LIMIT_MEBIBYTES * 1024 * 1024;

const REFUSALS: readonly FileRefusal[] = [
  { reason: 'notAFile' },
  { reason: 'unreadable' },
  { reason: 'tooLarge', limitBytes: SIZE_LIMIT_BYTES },
];

describe('fileRefusalMessage', () => {
  it('states the size limit in mebibytes', () => {
    expect(fileRefusalMessage({ reason: 'tooLarge', limitBytes: SIZE_LIMIT_BYTES }).values).toEqual(
      { mebibytes: SIZE_LIMIT_MEBIBYTES },
    );
  });

  it.each(REFUSALS)('gives $reason every value its text asks for', (refusal) => {
    const message = fileRefusalMessage(refusal);
    const given = new Set(Object.keys(message.values ?? {}));

    for (const locale of LOCALES) {
      expect(placeholdersOf(MESSAGES[locale][message.name]), locale).toEqual(given);
    }
  });
});

describe('isFileRefusal', () => {
  it('knows every refusal of a file, and nothing else', () => {
    expect(REFUSALS.every((refusal) => isFileRefusal(refusal))).toBe(true);
    expect(isFileRefusal({ reason: 'notAPdf' })).toBe(false);
  });
});
