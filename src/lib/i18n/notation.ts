// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// How numbers and days are written for the user and read from what the user
// types. The draft holds them in one form (a point before the decimals, no
// grouping; a day as `2026-11-21`), which is also the form of the invoice
// file. The notation of the user is that of the full language of the system,
// with its region (`de-CH`, `en-GB`): the language of the interface is only
// `en` or `de`, and its notation would read 05/06/2026 as the 6th of May for
// someone in Britain.
//
// The separators and the order of day, month and year come from the data of
// the language (`Intl`), not from a table of this program. Reading is strict:
// what cannot be read without guessing is refused at the field and never
// sent on. Showing works on the text of the draft and never on a number of
// floating point, so that nothing is rounded and no digit is lost.
//
// Numbers are written and read with Latin digits and groups of three. A
// notation with other digits or groups of two (as in India) is shown in that
// form, and read back in it, not in its own.
//
// A day is always one of the Gregorian calendar, written with Latin digits:
// that is the calendar of the invoice file. A notation with another calendar
// (the Buddhist one in Thailand, the Persian one in Iran) or other digits
// gives only its order and its marks. Its own year, read back as it is shown,
// would be another day in the draft.

/** A number of the draft: digits, a point before the decimals, a minus in front. */
const DRAFT_NUMBER = /^(-?)(\d+)(?:\.(\d+))?$/;

/** A day of the draft. */
const DRAFT_DAY = /^(\d{4})-(\d{2})-(\d{2})$/;

/** How many digits a group of thousands has. */
const GROUP_SIZE = 3;

/** The decimal places an amount of money is shown with, at least. */
export const AMOUNT_PLACES = 2;

/**
 * Characters a keyboard has for a grouping character a language writes with
 * one it does not have: a space for the narrow and the plain no-break space,
 * a straight apostrophe for the typographic one.
 */
const TYPED_FOR: Readonly<Record<string, readonly string[]>> = {
  '\u202F': [' ', '\u00A0'],
  '\u00A0': [' '],
  '\u2019': ["'"],
};

/** The most digits a whole number shown without decimals has before it is grouped. */
const UNGROUPED_DIGITS = 6;

/** A number and a day the separators and the order are taken from. */
const SAMPLE_NUMBER = 12345.6;
const SAMPLE_DAY = new Date(Date.UTC(2026, 10, 21));

const UTC = 'UTC';

/**
 * The spaces a notation writes between the parts of a day (plain, no-break,
 * narrow no-break): one that is typed stands for any of them.
 */
const DAY_SPACES = ' \u00A0\u202F';

/** The marks of the writing direction: not seen and not typed, so never asked for. */
const DIRECTION_MARKS = /[\u200E\u200F\u061C]/gu;

/** The calendar and the digits a day is written with, whatever the notation. */
const DAY_CALENDAR = 'gregory';
const DAY_DIGITS = 'latn';

/**
 * The notation of the user: the first of the languages the system states that
 * the platform knows, with its region. English if there is none.
 *
 * | Preferred              | Notation   |
 * | ---------------------- | ---------- |
 * | `de-DE`                | `de-DE`    |
 * | `en-GB`, `de`          | `en-GB`    |
 * | `de-ch`                | `de-CH`    |
 * | `` (empty), `de-AT`    | `de-AT`    |
 * | `de_DE`, `fr`          | `fr`: what is no tag is skipped |
 * | none                   | `en`       |
 */
export function resolveNotation(preferred: readonly string[]): string {
  for (const tag of preferred) {
    try {
      const [canonical] = Intl.getCanonicalLocales(tag);
      if (canonical !== undefined) {
        return canonical;
      }
    } catch {
      // Not a language tag: the next one is tried.
    }
  }
  return 'en';
}

/** The characters a notation groups thousands and marks decimals with. */
interface Separators {
  readonly group: string;
  readonly decimal: string;
}

// The data of a notation does not change while the program runs: it is taken
// from the platform once for each notation.
const separatorsByNotation = new Map<string, Separators>();
const daysByNotation = new Map<string, Intl.DateTimeFormat>();

function separatorsOf(notation: string): Separators {
  const known = separatorsByNotation.get(notation);
  if (known !== undefined) {
    return known;
  }
  const parts = new Intl.NumberFormat(notation).formatToParts(SAMPLE_NUMBER);
  const separators = {
    group: parts.find((part) => part.type === 'group')?.value ?? '',
    decimal: parts.find((part) => part.type === 'decimal')?.value ?? '.',
  };
  separatorsByNotation.set(notation, separators);
  return separators;
}

/**
 * The short form of a day in a notation, with the year in four digits, in the
 * Gregorian calendar and with Latin digits.
 */
function dayFormatOf(notation: string): Intl.DateTimeFormat {
  const known = daysByNotation.get(notation);
  if (known !== undefined) {
    return known;
  }
  const format = new Intl.DateTimeFormat(notation, {
    day: '2-digit',
    month: '2-digit',
    year: 'numeric',
    timeZone: UTC,
    calendar: DAY_CALENDAR,
    numberingSystem: DAY_DIGITS,
  });
  daysByNotation.set(notation, format);
  return format;
}

/**
 * A number of the draft as the user reads it: the separators of the notation
 * put into its text, decimal places filled up to `places`, never cut.
 *
 * | Draft                  | Places | Shown (`de-DE`)              |
 * | ---------------------- | ------ | ---------------------------- |
 * | `1234.5`               | 2      | `1.234,50`                   |
 * | `496`                  | 2      | `496,00`                     |
 * | `1234.567`             | 2      | `1.234,567`: never rounded   |
 * | `12.125`               | 0      | `12,125`                     |
 * | `-12.5`                | 0      | `-12,5`                      |
 * | `12345678901234567.89` | 2      | `12.345.678.901.234.567,89`: no digit lost |
 * | `1500`                 | 0      | `1500`: one group and no decimals would read two ways |
 * | `150000`               | 0      | `150000`                     |
 * | `1500000`              | 0      | `1.500.000`                  |
 * | `abc`, ``, `1,5`       | any    | unchanged: no number of the draft |
 *
 * What is shown is read back as it is (`readNumber`): a whole number with a
 * single group of thousands is what the reading refuses as ambiguous, so
 * such a number is shown without grouping.
 */
export function showNumber(text: string, notation: string, places = 0): string {
  const match = DRAFT_NUMBER.exec(text);
  if (match === null) {
    return text;
  }
  const [, sign = '', whole = '', decimals = ''] = match;
  const { group, decimal } = separatorsOf(notation);
  const filled = decimals.padEnd(places, '0');
  const ungrouped = filled === '' && whole.length <= UNGROUPED_DIGITS;
  const grouped = ungrouped ? whole : whole.replace(/\B(?=(\d{3})+(?!\d))/g, group);
  return filled === '' ? `${sign}${grouped}` : `${sign}${grouped}${decimal}${filled}`;
}

/** What reading a typed number gave. */
export type ReadNumber =
  | { readonly kind: 'number'; readonly value: string }
  | { readonly kind: 'ambiguous' }
  | { readonly kind: 'unreadable' };

function escaped(text: string): string {
  return text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

/**
 * A number the user typed, in the notation of the user, as a number of the
 * draft. Only what can be read without guessing is read.
 *
 * | Typed (`de-DE`)        | Result                                          |
 * | ---------------------- | ----------------------------------------------- |
 * | `1.234,50`             | `1234.50`                                       |
 * | `1234,5`               | `1234.5`                                        |
 * | `1234`                 | `1234`                                          |
 * | `-12,5`                | `-12.5`                                         |
 * | ` 1.234,50 `           | `1234.50`: the edges do not count               |
 * | `1.234.567`            | `1234567`: several groups are thousands         |
 * | `1.234`                | ambiguous: thousands, or a decimal point typed  |
 * |                        | out of habit                                    |
 * | `12.34`                | unreadable: a group has three digits            |
 * | `1234.5`               | unreadable: the form of the draft is not taken  |
 * | `1,234.50`             | unreadable: the other notation                  |
 * | `1.234,5,6`            | unreadable                                      |
 * | `1 234,50`             | unreadable: no space groups digits in `de-DE`   |
 * | `€ 1.234,50`           | unreadable: no sign of a currency in a number   |
 * | ``, `-`, `,5`          | unreadable                                      |
 *
 * | Typed, other notations | Result                                          |
 * | ---------------------- | ----------------------------------------------- |
 * | `1,234.50` (`en-US`)   | `1234.50`                                       |
 * | `1,234` (`en-US`)      | ambiguous                                       |
 * | `1.234`, read strictly | `1234`: the notation was chosen by the user     |
 * | `1'234.50` (`de-CH`)   | `1234.50`: the straight apostrophe for the typographic one |
 * | `1 234,50` (`fr-FR`)   | `1234.50`: the plain space for the narrow one   |
 */
export function readNumber(typed: string, notation: string, strict = false): ReadNumber {
  const text = typed.trim();
  const { group, decimal } = separatorsOf(notation);
  const groups = [group, ...(TYPED_FOR[group] ?? [])].map(escaped).join('|');
  const decimalMark = escaped(decimal);
  const plain = new RegExp(`^(-?)(\\d+)(?:${decimalMark}(\\d+))?$`, 'u');
  const grouped = new RegExp(
    `^(-?)(\\d{1,3}(?:(?:${groups})\\d{${String(GROUP_SIZE)}})+)(?:${decimalMark}(\\d+))?$`,
    'u',
  );
  const match = plain.exec(text) ?? grouped.exec(text);
  if (match === null) {
    return { kind: 'unreadable' };
  }
  const [, sign = '', whole = '', decimals] = match;
  const runs = whole.split(/\D+/);
  // One group mark and no decimals: thousands in the notation, but a decimal
  // mark to someone used to the other one.
  // A notation the user chose is read strictly: there, it is thousands.
  if (decimals === undefined && runs.length === 2 && !strict) {
    return { kind: 'ambiguous' };
  }
  const digits = runs.join('');
  return {
    kind: 'number',
    value: decimals === undefined ? `${sign}${digits}` : `${sign}${digits}.${decimals}`,
  };
}

/** The parts of a day in the order and with the marks of a notation. */
function dayParts(notation: string): Intl.DateTimeFormatPart[] {
  return dayFormatOf(notation).formatToParts(SAMPLE_DAY);
}

/**
 * A day of the draft as the user reads it, in the short form of the notation
 * with the year in four digits.
 *
 * | Draft          | Shown                              |
 * | -------------- | ---------------------------------- |
 * | `2026-11-21`   | `21.11.2026` (`de-DE`), `21/11/2026` (`en-GB`), `11/21/2026` (`en-US`) |
 * | `2026-11-21`   | `21/11/2026` (`th-TH`), `2026/11/21` (`fa-IR`): the year of the draft, not that of another calendar, in Latin digits |
 * | `2026-02-30`   | unchanged: no such day             |
 * | `21.11.2026`, `abc`, `` | unchanged: no day of the draft |
 */
export function showDay(text: string, notation: string): string {
  const day = dayOf(text);
  if (day === undefined) {
    return text;
  }
  return dayFormatOf(notation).format(day);
}

/** The day a text of the draft names, if it names one that exists. */
function dayOf(text: string): Date | undefined {
  const match = DRAFT_DAY.exec(text);
  if (match === null) {
    return undefined;
  }
  const day = new Date(`${text}T00:00:00Z`);
  return Number.isNaN(day.getTime()) || !day.toISOString().startsWith(text) ? undefined : day;
}

/**
 * What is typed for the mark between the parts of a day: the mark itself and
 * nothing for a mark of the writing direction. A space of the mark may be any
 * of the spaces, and may be left out where the mark holds another character
 * as well: `21.11.2026` for `21. 11. 2026`.
 */
function markPattern(mark: string): string {
  const characters = Array.from(mark.replace(DIRECTION_MARKS, ''));
  const onlySpaces = characters.every((character) => DAY_SPACES.includes(character));
  return characters
    .map((character) => {
      if (!DAY_SPACES.includes(character)) {
        return escaped(character);
      }
      return onlySpaces ? `[${DAY_SPACES}]` : `[${DAY_SPACES}]?`;
    })
    .join('');
}

/** What reading a typed day gave. */
export type ReadDay =
  { readonly kind: 'day'; readonly value: string } | { readonly kind: 'unreadable' };

/**
 * A day the user typed, in the short form of the notation, as a day of the
 * draft. What has the shape of the notation is read as the notation means
 * it, and only so. The form of the draft is taken where the notation has
 * another shape.
 *
 * | Typed                        | Result                                |
 * | ---------------------------- | ------------------------------------- |
 * | `21.11.2026` (`de-DE`)       | `2026-11-21`                          |
 * | `1.2.2026` (`de-DE`)         | `2026-02-01`: day and month may have one digit |
 * | `05/06/2026` (`en-GB`)       | `2026-06-05`                          |
 * | `05/06/2026` (`en-US`)       | `2026-05-06`                          |
 * | `21/11/2026` (`th-TH`)       | `2026-11-21`: the year is taken as typed |
 * | `21/11/2569` (`th-TH`)       | `2569-11-21`: likewise, no calendar is guessed |
 * | `2026-11-21` (`de-DE`)       | `2026-11-21`: the form of the draft   |
 * | `2026-02-01` (`ky`)          | `2026-01-02`: the notation writes year, day, month with hyphens, and it goes first |
 * | `2026-11-21` (`ky`)          | unreadable: no month 21, and the form of the draft is not tried after the notation |
 * | `30.02.2026`                 | unreadable: no such day               |
 * | `21.11.26`                   | unreadable: the year has four digits  |
 * | `21/11/2026` (`de-DE`)       | unreadable: not the mark of the notation |
 * | `21. November 2026`, `abc`, `` | unreadable                          |
 * | `21.11.2026 г.` (`bg-BG`)    | `2026-11-21`, with any of the spaces  |
 * | `21.11.2026` (`bg-BG`)       | `2026-11-21`: what stands after the last number may be left out |
 * | `2026. 11. 21` (`ko-KR`)     | `2026-11-21`: likewise                |
 * | `21.11.2026` (`cs-CZ`), `2026.11.21` (`ko-KR`) | `2026-11-21`: the space of a mark may be left out |
 * | `21/11/2026` (`ar-EG`)       | `2026-11-21`: with or without the marks of the writing direction |
 * | what `showDay` shows (any)   | the day it was shown for              |
 */
export function readDay(typed: string, notation: string): ReadDay {
  const text = typed.replace(DIRECTION_MARKS, '').trim();
  const order: string[] = [];
  const parts = dayParts(notation);
  const pattern = parts
    .map((part, index) => {
      if (part.type === 'literal') {
        const between = index > 0 && index < parts.length - 1;
        return between ? markPattern(part.value) : `(?:${markPattern(part.value)})?`;
      }
      order.push(part.type);
      return part.type === 'year' ? '(\\d{4})' : '(\\d{1,2})';
    })
    .join('');
  const match = new RegExp(`^${pattern}$`, 'u').exec(text);
  if (match === null) {
    return dayOf(text) === undefined ? { kind: 'unreadable' } : { kind: 'day', value: text };
  }
  const value = (type: string): string => {
    const at = order.indexOf(type);
    return (match[at + 1] ?? '').padStart(type === 'year' ? 4 : 2, '0');
  };
  const iso = `${value('year')}-${value('month')}-${value('day')}`;
  return dayOf(iso) === undefined ? { kind: 'unreadable' } : { kind: 'day', value: iso };
}
