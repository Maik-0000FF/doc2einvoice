// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import { DEFAULT_LOCALE, LOCALES } from './locale.ts';
import namedCodes from '#lib/ipc/bindings/named-codes.json';
import allCodes from '#lib/ipc/bindings/all-codes.json';

import {
  CODE_NAMES,
  codeName,
  either,
  isGroupIdentifier,
  systemCodeName,
  together,
  DESCRIPTIONS,
  fill,
  GROUP_NAMES,
  groupName,
  MESSAGES,
  placeholdersOf,
  TERM_NAMES,
  description,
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

describe('description', () => {
  it('describes a term or a group in the given language, and none it does not describe yet', () => {
    expect(description('en', 'BT-2')).toBe('The day the invoice was issued.');
    expect(description('de', 'BT-2')).toBe('Der Tag, an dem die Rechnung ausgestellt wurde.');
    expect(description('en', 'BG-2')).toBe(
      'The business process the invoice belongs to and the rules it is built by.',
    );
    expect(description('en', 'BT-999')).toBeUndefined();
    expect(description('en', 'toString')).toBeUndefined();
  });

  // The descriptions come step by step; what is there is a business term or
  // group, and every language describes the same ones.
  it.each(LOCALES)('%s describes only terms and groups, the same as every language', (locale) => {
    const described = Object.keys(DESCRIPTIONS[locale]);

    expect(described).toEqual(Object.keys(DESCRIPTIONS[DEFAULT_LOCALE]));
    for (const identifier of described) {
      const named =
        Object.hasOwn(TERM_NAMES[DEFAULT_LOCALE], identifier) ||
        Object.hasOwn(GROUP_NAMES[DEFAULT_LOCALE], identifier);
      expect(named, identifier).toBe(true);
      expect(description(locale, identifier)?.trim(), identifier).not.toBe('');
    }
  });
});

// The names of the codes against the codes the core writes: every code of
// a list is named in every language, and no code is named that the core
// does not know, so that a list the core changes does not go unnoticed.
describe('the names of the codes', () => {
  it.each(LOCALES)('name every code the core names, and no other (%s)', (locale) => {
    expect(Object.keys(CODE_NAMES[locale]).sort()).toEqual(Object.keys(namedCodes).sort());
    for (const [list, codes] of Object.entries(namedCodes)) {
      const names: Readonly<Record<string, string>> =
        CODE_NAMES[locale][list as keyof typeof namedCodes];
      expect(Object.keys(names).sort(), list).toEqual([...codes].sort());
      for (const code of codes) {
        expect(names[code]?.trim(), `${list} ${code}`).not.toBe('');
      }
    }
  });

  it('gives a name only to a code of the list', () => {
    expect(codeName('de', 'vatCategory', 'S')).toBe('Regelsatz oder ermäßigter Satz');
    expect(codeName('de', 'vatCategory', 'X')).toBeUndefined();
    expect(codeName('de', 'vatCategory', 'toString')).toBeUndefined();
  });
});

// The table of systemCodeName (translate.ts), row by row.
describe('systemCodeName', () => {
  it.each([
    ['country', 'DE', 'Deutschland'],
    ['country', 'GR', 'Griechenland'],
    ['country', 'XX', 'XX'],
    ['country', '1A', '1A'],
    ['country', 'XI', 'Nordirland'],
    ['country', 'toString', 'toString'],
    ['currency', 'EUR', 'Euro'],
    ['currency', 'XXY', 'XXY'],
  ] as const)('names the %s %s as %s in German', (list, code, name) => {
    expect(systemCodeName('de', list, code)).toBe(name);
  });
});

// The tables of either, together and isGroupIdentifier (translate.ts), row by row.
describe('either', () => {
  it.each([
    [[], ''],
    [['a'], 'a'],
    [['a', 'b'], 'a or b'],
    [['a', 'b', 'c'], 'a, b, or c'],
  ])('joins %j as %j in English', (names, joined) => {
    expect(either('en', names)).toBe(joined);
  });
});

describe('together', () => {
  it.each([
    [[], ''],
    [['a'], 'a'],
    [['a', 'b'], 'a and b'],
    [['a', 'b', 'c'], 'a, b, and c'],
  ])('joins %j as %j in English', (names, joined) => {
    expect(together('en', names)).toBe(joined);
  });
});

describe('isGroupIdentifier', () => {
  it.each([
    ['BG-25', true],
    ['BT-25', false],
    ['BG-999', false],
    ['toString', false],
  ])('says whether %s is a group: %s', (identifier, group) => {
    expect(isGroupIdentifier(identifier)).toBe(group);
  });
});

// Every country and currency the standard allows is named by the system of
// the tests, or shown as it is: none makes the naming fail.
describe('systemCodeName with every code of the standard', () => {
  it.each(LOCALES)('names every country and currency without failing (%s)', (locale) => {
    for (const code of allCodes.country) {
      expect(systemCodeName(locale, 'country', code).trim(), code).not.toBe('');
    }
    for (const code of allCodes.currency) {
      expect(systemCodeName(locale, 'currency', code).trim(), code).not.toBe('');
    }
  });
});
