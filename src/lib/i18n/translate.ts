// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import groupNamesEn from '#lib/ipc/bindings/groups.en.json';
import termNamesEn from '#lib/ipc/bindings/terms.en.json';

import descriptionsDe from './descriptions/de.json';
import descriptionsEn from './descriptions/en.json';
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
 * What a business term means and what belongs into it, in every language,
 * in the words of this program. They come step by step: a term without one
 * has none yet, and every language describes the same terms.
 */
export const DESCRIPTIONS: Readonly<
  Record<Locale, Readonly<Partial<Record<TermIdentifier, string>>>>
> = {
  en: descriptionsEn,
  de: descriptionsDe,
};

/** What a business term means in the given language, if it is described yet. */
export function termDescription(locale: Locale, identifier: string): string | undefined {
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
