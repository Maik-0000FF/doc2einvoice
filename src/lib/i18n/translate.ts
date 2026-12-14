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
 * The names of the codes the interface names, by list and code, in every
 * language, written for this program. A language that lacks a list does not
 * compile; that every code of a list is named in every language, and none
 * the core does not know, is held by a test against the codes the core
 * writes (`named-codes.json`).
 */
export const CODE_NAMES: Readonly<
  Record<Locale, Readonly<Record<NamedCodeList, Readonly<Record<string, string>>>>>
> = {
  en: codeNamesEn,
  de: codeNamesDe,
};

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

// The countries of the standard the system has no name for, named by the
// program: Northern Ireland, whose code `XI` the VAT rules of the European
// Union brought in.
const OWN_COUNTRY_NAMES: Readonly<Partial<Record<string, MessageKey>>> = {
  XI: 'country.XI',
};

// The namers of the system, made once for each language and list: a field
// that suggests every country names some 250 codes at a time.
const namers = new Map<string, Intl.DisplayNames>();

/**
 * The name of a country or a currency in the given language, as the system
 * names it, by its code. The names may differ a little from one system to
 * the next; a code the system does not know, or holds to be no code at all,
 * is shown as it is.
 *
 * | List       | Code  | Name (German)  |
 * | ---------- | ----- | -------------- |
 * | `country`  | `DE`  | Deutschland    |
 * | `country`  | `GR`  | Griechenland   |
 * | `country`  | `XX`  | `XX`           |
 * | `country`  | `1A`  | `1A`: Kosovo in the standard, which the system refuses as a code |
 * | `country`  | `XI`  | Nordirland: a code of the standard the system does not know, named by the program |
 * | `currency` | `EUR` | Euro           |
 * | `currency` | `XXY` | `XXY`          |
 */
export function systemCodeName(locale: Locale, list: SystemNamedCodeList, code: string): string {
  const own =
    list === COUNTRY_LIST && Object.hasOwn(OWN_COUNTRY_NAMES, code)
      ? OWN_COUNTRY_NAMES[code]
      : undefined;
  if (own !== undefined) {
    return translate(locale, own);
  }
  const key = `${locale} ${list}`;
  let namer = namers.get(key);
  if (namer === undefined) {
    namer = new Intl.DisplayNames([locale], { type: DISPLAY_TYPES[list], fallback: 'code' });
    namers.set(key, namer);
  }
  try {
    return namer.of(code) ?? code;
  } catch (error) {
    // A code that is not of the form of the list, as `1A`: shown as it is.
    if (error instanceof RangeError) {
      return code;
    }
    throw error;
  }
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
