// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import { DEFAULT_LOCALE, LOCALES } from './locale.ts';
import {
  fill,
  GROUP_NAMES,
  groupName,
  MESSAGES,
  placeholdersOf,
  TERM_NAMES,
  termName,
  translate,
} from './translate.ts';
import type { MessageKey } from './translate.ts';

describe('fill', () => {
  it.each([
    ['Close', {}, 'Close'],
    ['About {name}', { name: 'x' }, 'About x'],
    ['{a} and {a}', { a: 1 }, '1 and 1'],
    ['About {name}', {}, 'About {name}'],
    ['About {name}', { name: '{name}' }, 'About {name}'],
    ['About {name}', { name: '$&' }, 'About $&'],
    ['Close', { name: 'x' }, 'Close'],
    ['{}', { name: 'x' }, '{}'],
    ['{ name }', { name: 'x' }, '{ name }'],
    ['{toString}', {}, '{toString}'],
  ])('turns %j with %j into %j', (text, values, expected) => {
    expect(fill(text, values)).toBe(expected);
  });
});

describe('translate', () => {
  it('returns the text of the language with its values', () => {
    expect(translate('en', 'about.title', { name: 'x' })).toBe('About x');
    expect(translate('de', 'about.title', { name: 'x' })).toBe('Über x');
  });
});

describe('the language files', () => {
  const keys = Object.keys(MESSAGES[DEFAULT_LOCALE]) as MessageKey[];

  it.each(LOCALES)('%s contains exactly the texts of the default language', (locale) => {
    expect(Object.keys(MESSAGES[locale]).sort()).toEqual([...keys].sort());
  });

  it.each(LOCALES)('%s leaves no text empty', (locale) => {
    for (const key of keys) {
      expect(MESSAGES[locale][key].trim(), key).not.toBe('');
    }
  });

  it.each(LOCALES)('%s uses the placeholders of the default language', (locale) => {
    for (const key of keys) {
      expect(placeholdersOf(MESSAGES[locale][key]), key).toEqual(
        placeholdersOf(MESSAGES[DEFAULT_LOCALE][key]),
      );
    }
  });
});

describe('termName', () => {
  it('names a business term in the given language', () => {
    expect(termName('en', 'BT-27')).toBe('Seller name');
    expect(termName('de', 'BT-27')).toBe('Name des Verkäufers');
  });

  // The type checks that no name is missing; this checks that none is too
  // many, and that two terms never share a name.
  it.each(LOCALES)('%s names exactly the business terms, each differently', (locale) => {
    const names = TERM_NAMES[locale];

    expect(Object.keys(names)).toEqual(Object.keys(TERM_NAMES[DEFAULT_LOCALE]));
    expect(new Set(Object.values(names)).size).toBe(Object.keys(names).length);
    for (const [identifier, name] of Object.entries(names)) {
      expect(name.trim(), identifier).not.toBe('');
    }
  });

  it.each(LOCALES)('%s shows the identifier of a term it does not name', (locale) => {
    expect(termName(locale, 'BT-999')).toBe('BT-999');
    expect(termName(locale, 'toString')).toBe('toString');
  });
});

describe('groupName', () => {
  it('names a business group in the given language', () => {
    expect(groupName('en', 'BG-25')).toBe('Invoice line');
    expect(groupName('de', 'BG-25')).toBe('Rechnungsposition');
  });

  // The type checks that no name is missing; this checks that none is too
  // many, and that two groups never share a name.
  it.each(LOCALES)('%s names exactly the business groups, each differently', (locale) => {
    const names = GROUP_NAMES[locale];

    expect(Object.keys(names)).toEqual(Object.keys(GROUP_NAMES[DEFAULT_LOCALE]));
    expect(new Set(Object.values(names)).size).toBe(Object.keys(names).length);
    for (const [identifier, name] of Object.entries(names)) {
      expect(name.trim(), identifier).not.toBe('');
    }
  });

  it.each(LOCALES)('%s shows the identifier of a group it does not name', (locale) => {
    expect(groupName(locale, 'BG-99')).toBe('BG-99');
    expect(groupName(locale, 'toString')).toBe('toString');
  });
});
