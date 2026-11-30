// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { formatDate } from './format.ts';
import { resolveLocale } from './locale.ts';
import { resolveNotation } from './notation.ts';
import type { Locale } from './locale.ts';
import { groupName, termDescription, termName, translate } from './translate.ts';
import type { MessageKey, MessageValues } from './translate.ts';

// The language of the interface. It starts as the first available one of the
// languages the operating system reports; whatever reads it is updated when it
// changes.
let locale = $state<Locale>(resolveLocale(navigator.languages));

// How numbers and days are written for the user: the full language of the
// system, with its region, which the language of the interface does not carry.
const notation = resolveNotation(navigator.languages);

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
  /** The text of the given name, with its placeholders replaced. */
  t(key: MessageKey, values?: MessageValues): string {
    return translate(locale, key, values);
  },
  /** The name of a business term; its identifier if it names none. */
  termName(identifier: string): string {
    return termName(locale, identifier);
  },
  /** What a business term means, if it is described yet. */
  termDescription(identifier: string): string | undefined {
    return termDescription(locale, identifier);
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
