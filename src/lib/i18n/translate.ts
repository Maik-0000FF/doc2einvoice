// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import termNamesEn from '#lib/ipc/bindings/terms.en.json';

import type { Locale } from './locale.ts';
import de from './messages/de.json';
import en from './messages/en.json';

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
 * The names of the business terms in every language that has its own. A
 * language has all of them or none: a file that lacks a name does not
 * compile, so that no column shows two languages. The English names are
 * written from the model; a language without its own shows those.
 */
const TERM_NAMES: Readonly<Partial<Record<Locale, TermNames>>> = { en: termNamesEn };

/** Whether the given language has names of its own for the business terms. */
export function hasOwnTermNames(locale: Locale): boolean {
  return TERM_NAMES[locale] !== undefined;
}

/**
 * The name of a business term in the given language.
 *
 * | Identifier          | Language               | Result                       |
 * | ------------------- | ---------------------- | ---------------------------- |
 * | a business term     | with names of its own  | its name in that language    |
 * | a business term     | without names of its own | its name in English        |
 * | none the files name | any                    | the identifier, never a gap  |
 */
export function termName(locale: Locale, identifier: string): string {
  const names = TERM_NAMES[locale] ?? termNamesEn;
  return Object.hasOwn(names, identifier) ? names[identifier as TermIdentifier] : identifier;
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
