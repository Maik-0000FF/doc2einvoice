// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// How the field of a business term shows its value and reads what is typed
// into it, by the data type of the term: days and numbers in the notation of
// the user, a code of a list in the letters its list writes it in, everything
// else as it is. The draft keeps its own form; what the field cannot read
// without guessing, it refuses itself, with the reason.
//
// Only what is typed is read here. A value found on a page is never written
// another way: it stands in the draft as it was read.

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

/**
 * A code of a list: shown as it is, and read as its list writes it where
 * what is typed is that code in other letters. The standard takes a code in
 * the letters of its list only, and `de` can mean nothing but `DE`: no
 * list has two codes that differ in their letters alone, which a test holds.
 *
 * A closed list takes nothing but its codes: what is typed outside it is
 * refused at the field. An open one leaves that to the conversion, which
 * names it.
 *
 * | Typed                                      | Read, open list                 | Read, closed list   |
 * | ------------------------------------------ | ------------------------------- | ------------------- |
 * | a code as its list writes it (`DE`)        | that code                       | that code           |
 * | the code in other letters (`de`, `De`)     | the code as the list writes it  | the same            |
 * | the code with spaces around it (` eur `)   | the code, without them          | the same            |
 * | no code of the list (`XX`, `Germany`)      | as it is: the conversion names it | refused           |
 * | a code with a character inside (`D E`)     | as it is                        | refused             |
 * | nothing, or only spaces                    | as it is                        | as it is: the field |
 * |                                            |                                 | is emptied, no code |
 */
function codeForm(codes: readonly string[], closed: boolean): FieldForm {
  const made = CODE_FORMS[closed ? 'closed' : 'open'];
  const known = made.get(codes);
  if (known !== undefined) {
    return known;
  }
  // The codes by their letters without case; not by the rules of a language,
  // under which a letter of a code could turn into another.
  const written = new Map(codes.map((code) => [code.toLowerCase(), code]));
  const form: FieldForm = {
    show: (value) => value,
    read: (typed) => {
      const code = written.get(typed.trim().toLowerCase());
      if (code !== undefined) {
        return { value: code };
      }
      return closed && typed.trim() !== '' ? { refused: { name: UNKNOWN_CODE } } : { value: typed };
    },
  };
  made.set(codes, form);
  return form;
}

/** Why a closed list refuses what was typed; it does not depend on the notation. */
const UNKNOWN_CODE: MessageKey = 'draft.read.unknownCode';

/**
 * The form of each list of codes, made once, open and closed apart: a field
 * asks for its form many times while it is drawn, and a list such as that of
 * the units has thousands of codes. A list is told by itself, not by its
 * codes: the lists of the standard are the same objects as long as the
 * program runs.
 */
const CODE_FORMS = {
  open: new WeakMap<readonly string[], FieldForm>(),
  closed: new WeakMap<readonly string[], FieldForm>(),
};

/**
 * What a number or a day field sends when it is emptied: no value. The core
 * then holds none at its place, and the field stays shown (an emptied field is
 * not a value of spaces, which no number or day is).
 */
const EMPTIED = '';

/** Whether a field was emptied: nothing typed, or only spaces. */
function emptied(typed: string): boolean {
  return typed.trim() === EMPTIED;
}

function numberForm(notation: string, places: number, strict: boolean): FieldForm {
  const example = showNumber(EXAMPLE_NUMBER, notation, AMOUNT_PLACES);
  return {
    show: (value) => showNumber(value, notation, places),
    read: (typed) => {
      if (emptied(typed)) {
        return { value: EMPTIED };
      }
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
      if (emptied(typed)) {
        return { value: EMPTIED };
      }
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
 * | code of a list                            | as its list writes it             |
 * | code without a list, identifier, text,    | as it is                          |
 * | reference, file                           |                                   |
 * | none: a number that is no business term   | as it is                          |
 * | amount, price, quantity, percentage or     | no value: the field is emptied    |
 * | date, with nothing typed or only spaces   |                                   |
 *
 * `codes` are the codes of the list of the term, where it takes codes of one;
 * `closed`, whether the field takes nothing else (`codeForm`).
 */
export function fieldForm(
  dataType: DataTypeKind | undefined,
  notation: string,
  strict = false,
  codes?: readonly string[],
  closed = false,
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
      return codes === undefined ? AS_IT_IS : codeForm(codes, closed);
    case 'identifier':
    case 'text':
    case 'documentReference':
    case 'binaryObject':
    case undefined:
      return AS_IT_IS;
  }
}
