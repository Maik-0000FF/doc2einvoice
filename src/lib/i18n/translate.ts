// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import groupNamesEn from '#lib/ipc/bindings/groups.en.json';
import termNamesEn from '#lib/ipc/bindings/terms.en.json';

import descriptionsDe from './descriptions/de.json';
import descriptionsEn from './descriptions/en.json';
import codeNamesDe from './codes/de.json';
import codeNamesEn from './codes/en.json';
import type { Locale } from './locale.ts';
import de from './messages/de.json';
import en from './messages/en.json';
import groupNamesDe from './groups/de.json';
import termNamesDe from './terms/de.json';

/** The name of a text of the interface. The English file defines the names. */
export type MessageKey = keyof typeof en;

/** The values put into the placeholders of a text. */
export type MessageValues = Readonly<Record<string, string | number>>;

/**
 * Every text in every language. A language file that lacks a text does not
 * compile.
 */
export const MESSAGES: Readonly<Record<Locale, Readonly<Record<MessageKey, string>>>> = { en, de };

/** The identifier of a business term as the standard writes it, such as `BT-27`. */
export type TermIdentifier = keyof typeof termNamesEn;

/** The name of every business term in one language. */
type TermNames = Readonly<Record<TermIdentifier, string>>;

/**
 * The names of the business terms in every language. A file that lacks a
 * name does not compile, so that no column shows two languages. The English
 * names are written from the model; the German ones are kept by hand.
 */
export const TERM_NAMES: Readonly<Record<Locale, TermNames>> = {
  en: termNamesEn,
  de: termNamesDe,
};

/** The identifier of a business group as the standard writes it, such as `BG-25`. */
export type GroupIdentifier = keyof typeof groupNamesEn;

/**
 * The names of the business groups in every language, kept as those of the
 * terms: a file that lacks a name does not compile.
 */
export const GROUP_NAMES: Readonly<Record<Locale, Readonly<Record<GroupIdentifier, string>>>> = {
  en: groupNamesEn,
  de: groupNamesDe,
};

/**
 * The name an identifier has among the given names.
 *
 * | Identifier                      | Result                          |
 * | ------------------------------- | ------------------------------- |
 * | one the names hold              | its name                        |
 * | none they hold, `BT-999`        | the identifier, never a gap     |
 * | a name of the object, `toString`| the identifier: only own keys   |
 */
function nameOf(names: Readonly<Record<string, string>>, identifier: string): string {
  return Object.hasOwn(names, identifier) ? (names[identifier] ?? identifier) : identifier;
}

/**
 * What a business term or group means and what belongs into it, in every
 * language, in the words of this program. Every term and group is
 * described in every language: one without a description does not compile.
 */
export const DESCRIPTIONS: Readonly<
  Record<Locale, Readonly<Record<TermIdentifier | GroupIdentifier, string>>>
> = {
  en: descriptionsEn,
  de: descriptionsDe,
};

/** A list of codes the interface names, such as the kinds of invoice. */
export type NamedCodeList = keyof typeof codeNamesEn;

/**
 * The names of the codes, by list and code, in every language. The English
 * ones are those of the list of the codes of EN 16931 the European
 * Commission publishes, written by tools/update-code-names.sh; the others
 * are translated from them. A language that lacks a list does not compile;
 * that every code of a list is named in every language, and none the core
 * does not know, is held by a test against the codes the core writes
 * (`all-codes.json`, `scheme-codes.json`).
 */
export const CODE_NAMES: Readonly<
  Record<Locale, Readonly<Record<NamedCodeList, Readonly<Record<string, string>>>>>
> = {
  en: codeNamesEn,
  de: codeNamesDe,
};

/** Whether the interface names the codes of a list. */
export function isNamedCodeList(list: string): list is NamedCodeList {
  return Object.hasOwn(CODE_NAMES.en, list);
}

/** The name of a code of a list in the given language, if it has one. */
export function codeName(locale: Locale, list: NamedCodeList, code: string): string | undefined {
  const names = CODE_NAMES[locale][list];
  return Object.hasOwn(names, code) ? names[code] : undefined;
}

/**
 * What a business term or group means in the given language; none for an
 * identifier that names neither.
 */
export function description(locale: Locale, identifier: string): string | undefined {
  const descriptions: Readonly<Record<string, string>> = DESCRIPTIONS[locale];
  return Object.hasOwn(descriptions, identifier) ? descriptions[identifier] : undefined;
}

/** The name of a business term in the given language; its identifier if it has none. */
export function termName(locale: Locale, identifier: string): string {
  return nameOf(TERM_NAMES[locale], identifier);
}

/** The name of a business group in the given language; its identifier if it has none. */
export function groupName(locale: Locale, identifier: string): string {
  return nameOf(GROUP_NAMES[locale], identifier);
}

/** A placeholder in a text: a name in braces, for example `{name}`. */
const PLACEHOLDER = /\{([A-Za-z][A-Za-z0-9]*)\}/g;

/** The names of the placeholders a text contains. */
export function placeholdersOf(text: string): Set<string> {
  return new Set(Array.from(text.matchAll(PLACEHOLDER), ([, name]) => name ?? ''));
}

/**
 * The text of the given name in the given language, with its placeholders
 * replaced.
 *
 * | Text              | Values           | Result                              |
 * | ----------------- | ---------------- | ----------------------------------- |
 * | `Close`           | none             | `Close`                             |
 * | `About {name}`    | `name: "x"`      | `About x`                           |
 * | `{a} and {a}`     | `a: 1`           | `1 and 1`                           |
 * | `About {name}`    | none             | `About {name}`: a missing value is  |
 * |                   |                  | visible, never an empty gap         |
 * | `About {name}`    | `name: "{name}"` | `About {name}`: a value is text and |
 * |                   |                  | is not searched for placeholders    |
 * | `About {name}`    | `name: "$&"`     | `About $&`: a value is taken as is  |
 * | `Close`           | `name: "x"`      | `Close`: an unused value is ignored |
 * | `{}`, `{ name }`  | any              | unchanged: not a placeholder        |
 */
export function translate(locale: Locale, key: MessageKey, values: MessageValues = {}): string {
  return fill(MESSAGES[locale][key], values);
}

/** Replaces the placeholders of a text by their values. */
export function fill(text: string, values: MessageValues): string {
  return text.replace(PLACEHOLDER, (placeholder, name: string) =>
    Object.hasOwn(values, name) ? String(values[name]) : placeholder,
  );
}

/** A list of codes the system names: countries (ISO 3166-1) and currencies (ISO 4217). */
export type SystemNamedCodeList = 'country' | 'currency';

/** The list of the codes of countries, as the core names it. */
export const COUNTRY_LIST: SystemNamedCodeList = 'country';

/** What the system calls each such list. */
const DISPLAY_TYPES: Readonly<Record<SystemNamedCodeList, Intl.DisplayNamesType>> = {
  country: 'region',
  currency: 'currency',
};

// The codes of the standard some systems have no name for, named by the
// program where the system gives only the code back: Kosovo, whose code
// `1A` the system refuses; Northern Ireland, whose code `XI` the VAT rules
// of the European Union brought in; and two currencies newer than the names
// some systems carry. The names follow those of the list of the codes of
// the standard.
const OWN_NAMES: Readonly<
  Record<SystemNamedCodeList, Readonly<Partial<Record<string, MessageKey>>>>
> = {
  country: { '1A': 'country.1A', XI: 'country.XI' },
  currency: { UYW: 'currency.UYW', VED: 'currency.VED' },
};

// The namers of the system, made once for each language and list: a field
// that suggests every country names some 250 codes at a time.
const namers = new Map<string, Intl.DisplayNames>();

/** The name the system gives a code, or none where it gives only the code back. */
function systemName(locale: Locale, list: SystemNamedCodeList, code: string): string | undefined {
  const key = `${locale} ${list}`;
  let namer = namers.get(key);
  if (namer === undefined) {
    namer = new Intl.DisplayNames([locale], { type: DISPLAY_TYPES[list], fallback: 'none' });
    namers.set(key, namer);
  }
  try {
    const name = namer.of(code);
    return name === undefined || name === code ? undefined : name;
  } catch (error) {
    // A code that is not of the form of the list, as `1A`.
    if (error instanceof RangeError) {
      return undefined;
    }
    throw error;
  }
}

/**
 * The name of a country or a currency in the given language, as the system
 * names it, by its code; where the system gives only the code back, the
 * name the program gives it, else the code. The names may differ a little
 * from one system to the next.
 *
 * | List       | Code  | Name (German)  |
 * | ---------- | ----- | -------------- |
 * | `country`  | `DE`  | Deutschland    |
 * | `country`  | `GR`  | Griechenland   |
 * | `country`  | `1A`  | Kosovo: the system refuses the code, the program names it |
 * | `country`  | `XI`  | Nordirland: the system does not know the code, the program names it |
 * | `country`  | `XX`  | `XX`: no code of the standard, named by neither |
 * | `currency` | `EUR` | Euro           |
 * | `currency` | `VED` | the name of the system where it has one, else that of the program |
 * | `currency` | `XXY` | `XXY`          |
 */
export function systemCodeName(locale: Locale, list: SystemNamedCodeList, code: string): string {
  const system = systemName(locale, list, code);
  if (system !== undefined) {
    return system;
  }
  const own = OWN_NAMES[list];
  const key = Object.hasOwn(own, code) ? own[code] : undefined;
  return key === undefined ? code : translate(locale, key);
}

// The orders of names, made once for each language.
const collators = new Map<Locale, Intl.Collator>();

/** Compares two names as the given language sorts them. */
export function compareNames(locale: Locale): (a: string, b: string) => number {
  let collator = collators.get(locale);
  if (collator === undefined) {
    collator = new Intl.Collator([locale]);
    collators.set(locale, collator);
  }
  return collator.compare;
}

/** Whether an identifier is that of a business group, such as `BG-25`. */
export function isGroupIdentifier(identifier: string): boolean {
  return Object.hasOwn(GROUP_NAMES.en, identifier);
}

/**
 * Names joined as alternatives in the given language, as "a, b or c".
 *
 * | Names             | Joined (English)   |
 * | ----------------- | ------------------ |
 * | none              | empty              |
 * | `a`               | `a`                |
 * | `a`, `b`          | `a or b`           |
 * | `a`, `b`, `c`     | `a, b, or c`       |
 */
export function either(locale: Locale, names: readonly string[]): string {
  return new Intl.ListFormat([locale], { type: 'disjunction' }).format(names);
}

/**
 * Names joined as a list in the given language, as "a, b and c".
 *
 * | Names             | Joined (English)   |
 * | ----------------- | ------------------ |
 * | none              | empty              |
 * | `a`               | `a`                |
 * | `a`, `b`          | `a and b`          |
 * | `a`, `b`, `c`     | `a, b, and c`      |
 */
export function together(locale: Locale, names: readonly string[]): string {
  return new Intl.ListFormat([locale], { type: 'conjunction' }).format(names);
}
