// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What the row of a section says of its fields while it is closed: its main
// values, and which required values are missing. Open, the row says neither:
// the values stand in the fields below it, where they are edited.

import type { DraftSlot } from '#lib/ipc/bindings/DraftSlot.ts';

import { type FormSection, placesOf } from './sections.ts';
import { isMissingValue } from './summary.ts';

/**
 * The main values of each group, by the identifiers of their terms: what
 * tells one seller, line or payment from another at a glance. Values in one
 * list belong together and are said as one, as a post code and its city, with
 * a space between them or what `JOINED_BY` says. They are looked for in the
 * groups within as well. A group not named here shows no values.
 */
const MAIN_VALUES: Readonly<Record<string, readonly (readonly string[])[]>> = {
  // Who: the name, and where.
  'BG-4': [['BT-27'], ['BT-37']],
  'BG-7': [['BT-44'], ['BT-52']],
  'BG-10': [['BT-59']],
  'BG-11': [['BT-62'], ['BT-66']],
  'BG-6': [['BT-41']],
  'BG-9': [['BT-56']],
  // An address: the street, then the post code with the city.
  'BG-5': [['BT-35'], ['BT-38', 'BT-37']],
  'BG-8': [['BT-50'], ['BT-53', 'BT-52']],
  'BG-12': [['BT-64'], ['BT-67', 'BT-66']],
  'BG-15': [['BT-75'], ['BT-78', 'BT-77']],
  // When.
  'BG-13': [['BT-70'], ['BT-72']],
  'BG-14': [['BT-73'], ['BT-74']],
  'BG-26': [['BT-134'], ['BT-135']],
  // How it is paid.
  'BG-16': [['BT-84']],
  'BG-17': [['BT-84']],
  'BG-18': [['BT-87']],
  'BG-19': [['BT-89']],
  // How much.
  'BG-20': [['BT-97'], ['BT-92']],
  'BG-21': [['BT-104'], ['BT-99']],
  'BG-22': [['BT-112']],
  'BG-23': [['BT-119'], ['BT-117']],
  'BG-27': [['BT-139'], ['BT-136']],
  'BG-28': [['BT-144'], ['BT-141']],
  // What was sold: the row of a line is named by its item already.
  'BG-25': [['BT-129', 'BT-146'], ['BT-131']],
  'BG-29': [['BT-146']],
  'BG-30': [['BT-152']],
  'BG-31': [['BT-153']],
  'BG-32': [['BT-160'], ['BT-161']],
  // What it goes with.
  'BG-1': [['BT-22']],
  'BG-3': [['BT-25']],
  'BG-24': [['BT-122']],
};

/** What stands between values said as one, by the first of them, where it is no space. */
const JOINED_BY: Readonly<Record<string, string>> = { 'BT-129': ' × ' };
const SPACE = ' ';

/** The main values of the invoice itself, which is in no group: its number and day. */
const MAIN_OF_INVOICE: readonly (readonly string[])[] = [['BT-1'], ['BT-2']];

/** How many missing values a row names at most; the count beside them says all. */
export const MISSING_NAMED = 2;

/** Values of a closed row that are said as one. */
export interface BriefValue {
  readonly slots: readonly DraftSlot[];
  /** What stands between them. */
  readonly joinedBy: string;
}

/** What a closed row says of its section. */
export interface Brief {
  /** The main values there are, in their order. */
  readonly values: readonly BriefValue[];
  /** The places whose required value is missing, in the order of the form. */
  readonly missing: readonly DraftSlot[];
  /** The places with any other problem: a value that is wrong or was refused. */
  readonly wrong: readonly DraftSlot[];
}

/**
 * What the row of a section says. Which places have a problem the caller
 * tells, as the form also counts what a field refused. A place counts once:
 * as missing, or else as wrong.
 *
 * | The section                              | Values           | Missing             |
 * | ---------------------------------------- | ---------------- | ------------------- |
 * | the invoice with number and day          | number; day      | none                |
 * | a seller, its city in the address within | name; city       | none                |
 * | a post code without a city               | the post code    | the city, if asked  |
 * | a main value that is missing or emptied  | the others       | it, if asked for    |
 * | a line with quantity and price           | both with ×      | none                |
 * |                                          | between them;    |                     |
 * |                                          | the net amount   |                     |
 * | the row of the lines                     | none             | each missing one    |
 * | two lines of one name in it              | the first of it  | each missing one    |
 * | a group without main values              | none             | those in it         |
 * | a problem that is no missing value       | the value as any | none; it is wrong   |
 */
export function briefOf(section: FormSection, hasProblem: (slot: DraftSlot) => boolean): Brief {
  const places = placesOf(section);
  const lacks = (slot: DraftSlot): boolean => slot.problems.some(isMissingValue);
  const held = (identifier: string): DraftSlot | undefined =>
    places.find(
      (slot) =>
        slot.term?.identifier === identifier &&
        slot.entries.some((entry) => entry.text.trim() !== ''),
    );
  // The row of the lines (`gathered`) says what is missing in them, not
  // the values of one.
  const main =
    section.gathers === true
      ? []
      : section.step === undefined
        ? MAIN_OF_INVOICE
        : (MAIN_VALUES[section.step.groupIdentifier] ?? []);
  return {
    values: main
      .map((terms) => ({
        slots: terms.map(held).filter((slot) => slot !== undefined),
        joinedBy: JOINED_BY[terms[0] ?? ''] ?? SPACE,
      }))
      .filter((value) => value.slots.length > 0),
    missing: places.filter(lacks),
    wrong: places.filter((slot) => hasProblem(slot) && !lacks(slot)),
  };
}

/** Every term a row may show, to be checked against those the standard knows. */
export const MAIN_TERMS: readonly string[] = [
  ...MAIN_OF_INVOICE,
  ...Object.values(MAIN_VALUES).flat(),
].flat();

/** Every group that shows main values, for the same check. */
export const MAIN_GROUPS: readonly string[] = Object.keys(MAIN_VALUES);
