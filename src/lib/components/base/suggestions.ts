// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What a text field suggests while the user types into it (TextField.svelte):
// the codes of a list that match what is typed, by code or by name.

/** A code a field suggests: the code, its name if it has one, and what is said of it. */
export interface Suggestion {
  readonly code: string;
  readonly name?: string | undefined;
  readonly note?: string | undefined;
}

/** A suggestion with the texts it is searched by, written once in lower case. */
export interface Prepared extends Suggestion {
  readonly codeKey: string;
  readonly nameKey: string;
}

/**
 * The most suggestions shown at once. A list of thousands, such as the
 * units, is never drawn whole: beyond this, the user types on to narrow it.
 */
export const MOST_SUGGESTIONS = 50;

/** The suggestions prepared for searching, in the order they are offered. */
export function prepare(suggestions: readonly Suggestion[]): Prepared[] {
  return suggestions.map((suggestion) => ({
    ...suggestion,
    codeKey: suggestion.code.toLocaleLowerCase(),
    nameKey: (suggestion.name ?? '').toLocaleLowerCase(),
  }));
}

/**
 * The suggestions for what is typed, at most `most`, and whether there are
 * more. Those whose code begins with it come first, then those whose name
 * contains it, each in the order they were offered. Case does not count,
 * neither for the search nor for what is taken: a code taken is written as
 * the list writes it, what is typed is never changed.
 *
 * | Typed     | Suggestions                                              |
 * | --------- | -------------------------------------------------------- |
 * | nothing   | the first ones, in the order offered                     |
 * | spaces    | as nothing                                               |
 * | `c6`      | codes beginning with `C6` (`C62` …), then names with `c6` |
 * | `kilo`    | codes beginning with `KILO` (none), then names containing it |
 * | `KGM`     | `KGM`, found by its code in any case                     |
 * | `zz-x`    | none                                                     |
 * | more than `most` match | the first `most`, and `more` is set         |
 */
export function suggest(
  prepared: readonly Prepared[],
  typed: string,
  most: number = MOST_SUGGESTIONS,
): { items: Prepared[]; more: boolean } {
  const key = typed.trim().toLocaleLowerCase();
  const matches =
    key === ''
      ? [...prepared]
      : [
          ...prepared.filter((entry) => entry.codeKey.startsWith(key)),
          ...prepared.filter(
            (entry) => !entry.codeKey.startsWith(key) && entry.nameKey.includes(key),
          ),
        ];
  return { items: matches.slice(0, most), more: matches.length > most };
}

/**
 * Where a list that scrolls stands so that a row of it is wholly seen,
 * moved as little as it takes: the row at the top where it lies above,
 * at the bottom where it lies below, else where the list stands.
 *
 * | Scrolled | Seen | Row (top, height) | Scrolled then        |
 * | -------- | ---- | ----------------- | -------------------- |
 * | 0        | 100  | 40, 20            | 0: wholly seen       |
 * | 0        | 100  | 90, 20            | 10: brought up       |
 * | 50       | 100  | 20, 20            | 20: brought down     |
 * | 50       | 100  | 50, 20            | 50: at the top edge  |
 * | 0        | 100  | 0, 200            | 0: higher than seen, its top kept |
 */
export function keptInView(
  scrolled: number,
  seen: number,
  rowTop: number,
  rowHeight: number,
): number {
  if (rowTop < scrolled || rowHeight > seen) {
    return rowTop;
  }
  return rowTop + rowHeight > scrolled + seen ? rowTop + rowHeight - seen : scrolled;
}
