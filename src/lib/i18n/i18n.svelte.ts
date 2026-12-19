// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { formatDate } from './format.ts';
import { resolveLocale } from './locale.ts';
import { resolveNotation } from './notation.ts';
import type { Locale } from './locale.ts';
import {
  codeName,
  compareNames,
  either,
  together,
  groupName,
  systemCodeName,
  description,
  termName,
  translate,
} from './translate.ts';
import type { MessageKey, MessageValues, NamedCodeList, SystemNamedCodeList } from './translate.ts';
import type { Language } from '#lib/ipc/bindings/Language.ts';
import type { Notation } from '#lib/ipc/bindings/Notation.ts';

/** The language of the interface a setting names; `system` has none of its own. */
const LANGUAGE_LOCALES: Readonly<Record<Exclude<Language, 'system'>, Locale>> = {
  german: 'de',
  english: 'en',
};

// The language of the interface. It starts as the first available one of the
// languages the operating system reports; whatever reads it is updated when it
// changes.
let locale = $state<Locale>(resolveLocale(navigator.languages));

// How numbers and days are written for the user: the full language of the
// system, with its region, which the language of the interface does not carry,
// unless the settings name one. A notation named is read strictly: `1.234`
// is then a number of its own notation, not a case of doubt.
let notation = $state(resolveNotation(navigator.languages));
let notationChosen = $state(false);

/**
 * The texts and notations of the interface in its current language. Every
 * visible text comes from here; components contain none of their own.
 */
export const i18n = {
  get locale(): Locale {
    return locale;
  },
  set locale(value: Locale) {
    locale = value;
  },
  /** The language whose notation numbers and days are written and read in. */
  get notation(): string {
    return notation;
  },
  /** Whether the notation was chosen in the settings, and is read strictly. */
  get notationChosen(): boolean {
    return notationChosen;
  },
  /** Takes the language a setting names: that of the system, or one of its own. */
  chooseLanguage(language: Language): void {
    locale =
      language === 'system' ? resolveLocale(navigator.languages) : LANGUAGE_LOCALES[language];
  },
  /**
   * Takes the notation a setting names. It changes how the interface shows
   * and reads numbers and days, never how the core reads them from a PDF.
   */
  chooseNotation(chosen: Notation): void {
    notationChosen = chosen !== 'automatic';
    notation = notationChosen ? chosen : resolveNotation(navigator.languages);
  },
  /** The text of the given name, with its placeholders replaced. */
  t(key: MessageKey, values?: MessageValues): string {
    return translate(locale, key, values);
  },
  /** The name of a business term; its identifier if it names none. */
  termName(identifier: string): string {
    return termName(locale, identifier);
  },
  /** What a business term or group means; none for an identifier that names neither. */
  description(identifier: string): string | undefined {
    return description(locale, identifier);
  },
  /** The name of a code of a list, if it has one. */
  codeName(list: NamedCodeList, code: string): string | undefined {
    return codeName(locale, list, code);
  },
  /** The name of a country or a currency by its code, as the system names it in the language. */
  systemCodeName(list: SystemNamedCodeList, code: string): string {
    return systemCodeName(locale, list, code);
  },
  /** Compares two names as the language sorts them. */
  get compareNames(): (a: string, b: string) => number {
    return compareNames(locale);
  },
  /** Names joined as alternatives, as "a, b or c". */
  either(names: readonly string[]): string {
    return either(locale, names);
  },
  /** Names joined as a list, as "a, b and c". */
  together(names: readonly string[]): string {
    return together(locale, names);
  },
  /** The name of a business group; its identifier if it names none. */
  groupName(identifier: string): string {
    return groupName(locale, identifier);
  },
  /** A date of the form `YYYY-MM-DD`, written out. */
  date(isoDate: string): string {
    return formatDate(isoDate, locale);
  },
};

/**
 * Says a message in the language shown: what a building block is given to
 * get its texts by (`Say`, actions.ts), as it names no language itself.
 */
export function say(key: MessageKey, values?: MessageValues): string {
  return i18n.t(key, values);
}
