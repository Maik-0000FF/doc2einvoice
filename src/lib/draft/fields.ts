// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// How the field of a business term shows its value and reads what is typed
// into it, by the data type of the term: days and numbers in the notation of
// the user, everything else as it is. The draft keeps its own form; what the
// field cannot read without guessing, it refuses itself, with the reason.

import type { Message } from '#lib/file/summary.ts';
import type { MessageKey } from '#lib/i18n/translate.ts';
import { AMOUNT_PLACES, readDay, readNumber, showDay, showNumber } from '#lib/i18n/notation.ts';
import type { DataTypeKind } from '#lib/ipc/bindings/DataTypeKind.ts';

/** How a field shows a value and reads what is typed. */
export interface FieldForm {
  readonly show: (value: string) => string;
  readonly read: (typed: string) => { value: string } | { refused: Message };
}

/** A number and a whole number the texts of a refusal show as examples. */
const EXAMPLE_NUMBER = '1234.5';
const EXAMPLE_WHOLE = '1234';
/** A day the text of a refusal shows as an example. */
const EXAMPLE_DAY = '2026-11-21';

/**
 * Why a field refuses what was typed, before the core is asked. A refusal
 * depends on the notation: once it changes, these are dropped with the text
 * they concern, never read again in the other one.
 */
const REFUSAL = {
  ambiguousNumber: 'draft.read.ambiguousNumber',
  unreadableNumber: 'draft.read.unreadableNumber',
  unreadableDay: 'draft.read.unreadableDay',
} as const satisfies Record<string, MessageKey>;

/** Whether a message is a refusal of a field, made in the notation of that moment. */
export function isFieldRefusal(message: Message): boolean {
  return (Object.values(REFUSAL) as string[]).includes(message.name);
}

/** A value of a type that is written as the page prints it. */
const AS_IT_IS: FieldForm = {
  show: (value) => value,
  read: (typed) => ({ value: typed }),
};

function numberForm(notation: string, places: number, strict: boolean): FieldForm {
  const example = showNumber(EXAMPLE_NUMBER, notation, AMOUNT_PLACES);
  return {
    show: (value) => showNumber(value, notation, places),
    read: (typed) => {
      const read = readNumber(typed, notation, strict);
      switch (read.kind) {
        case 'number':
          return { value: read.value };
        case 'ambiguous':
          return {
            refused: {
              name: REFUSAL.ambiguousNumber,
              // Digits without grouping read the same in every notation.
              values: { example, whole: EXAMPLE_WHOLE },
            },
          };
        case 'unreadable':
          return { refused: { name: REFUSAL.unreadableNumber, values: { example } } };
      }
    },
  };
}

function dayForm(notation: string): FieldForm {
  const example = showDay(EXAMPLE_DAY, notation);
  return {
    show: (value) => showDay(value, notation),
    read: (typed) => {
      const read = readDay(typed, notation);
      return read.kind === 'day'
        ? { value: read.value }
        : { refused: { name: REFUSAL.unreadableDay, values: { example } } };
    },
  };
}

/**
 * How the field of a term of the data type shows and reads its value.
 *
 * | Data type                                 | Shown and read                    |
 * | ----------------------------------------- | --------------------------------- |
 * | amount                                    | a number, at least two decimals   |
 * | price of one unit                         | likewise: it is money, and no rule |
 * |                                           | sets how many decimals it has; one |
 * |                                           | with more shows them all          |
 * | quantity, percentage                      | a number, its decimals as written |
 * | date                                      | a day in the short form           |
 * | code, identifier, text, reference, file   | as it is                          |
 * | none: a number that is no business term   | as it is                          |
 */
export function fieldForm(
  dataType: DataTypeKind | undefined,
  notation: string,
  strict = false,
): FieldForm {
  switch (dataType) {
    case 'amount':
    case 'unitPriceAmount':
      return numberForm(notation, AMOUNT_PLACES, strict);
    case 'quantity':
    case 'percentage':
      return numberForm(notation, 0, strict);
    case 'date':
      return dayForm(notation);
    case 'code':
    case 'identifier':
    case 'text':
    case 'documentReference':
    case 'binaryObject':
    case undefined:
      return AS_IT_IS;
  }
}
