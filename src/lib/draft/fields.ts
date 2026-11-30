// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// How the field of a business term shows its value and reads what is typed
// into it, by the data type of the term: days and numbers in the notation of
// the user, everything else as it is. The draft keeps its own form; what the
// field cannot read without guessing, it refuses itself, with the reason.

import type { Message } from '#lib/file/summary.ts';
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

/** A value of a type that is written as the page prints it. */
const AS_IT_IS: FieldForm = {
  show: (value) => value,
  read: (typed) => ({ value: typed }),
};

function numberForm(notation: string, places: number): FieldForm {
  const example = showNumber(EXAMPLE_NUMBER, notation, AMOUNT_PLACES);
  return {
    show: (value) => showNumber(value, notation, places),
    read: (typed) => {
      const read = readNumber(typed, notation);
      switch (read.kind) {
        case 'number':
          return { value: read.value };
        case 'ambiguous':
          return {
            refused: {
              name: 'draft.read.ambiguousNumber',
              // Digits without grouping read the same in every notation.
              values: { example, whole: EXAMPLE_WHOLE },
            },
          };
        case 'unreadable':
          return { refused: { name: 'draft.read.unreadableNumber', values: { example } } };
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
        : { refused: { name: 'draft.read.unreadableDay', values: { example } } };
    },
  };
}

/**
 * How the field of a term of the data type shows and reads its value.
 *
 * | Data type                                 | Shown and read                    |
 * | ----------------------------------------- | --------------------------------- |
 * | amount                                    | a number, at least two decimals   |
 * | price of one unit, quantity, percentage   | a number, its decimals as written |
 * | date                                      | a day in the short form           |
 * | code, identifier, text, reference, file   | as it is                          |
 * | none: a number that is no business term   | as it is                          |
 */
export function fieldForm(dataType: DataTypeKind | undefined, notation: string): FieldForm {
  switch (dataType) {
    case 'amount':
      return numberForm(notation, AMOUNT_PLACES);
    case 'unitPriceAmount':
    case 'quantity':
    case 'percentage':
      return numberForm(notation, 0);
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
