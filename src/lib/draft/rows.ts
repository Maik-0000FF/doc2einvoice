// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What the rows of the form need beside its sections: where a search finds
// its query in a name, and what the menu of a row offers.

import { itemsOf, mapEntries, type MenuEntry } from '#lib/components/base/menu.ts';

import type { Addition } from './additions.ts';
import type { FormSection } from './sections.ts';

/** Where a query stands in a text, by the places of its first and after its last unit. */
export interface Found {
  readonly start: number;
  readonly end: number;
}

/**
 * The text in small letters, with the place in the text of each of its
 * units, and one more for the end: a letter may become longer in small
 * letters ("İ" becomes "i̇"), so that the places differ.
 */
function folded(text: string): { readonly small: string; readonly from: readonly number[] } {
  let small = '';
  const from: number[] = [];
  let at = 0;
  for (const letter of text) {
    const lowered = letter.toLocaleLowerCase();
    small += lowered;
    from.push(...new Array<number>(lowered.length).fill(at));
    at += letter.length;
  }
  from.push(text.length);
  return { small, from };
}

/**
 * Where a query first stands in a text, without regard to case; the space
 * around the query does not count.
 *
 * | Text            | Query        | Found                                   |
 * | --------------- | ------------ | --------------------------------------- |
 * | "Seller name"   | "name"       | 7 to 11                                 |
 * | "Seller name"   | "NAME"       | the same: case does not count           |
 * | "Seller name"   | "  name "    | the same: the space around goes         |
 * | "Seller name"   | "ler na"     | 3 to 9: space within counts             |
 * | "name, name"    | "name"       | 0 to 4: the first place                 |
 * | "Seller name"   | "buyer"      | none                                    |
 * | any             | "" or spaces | none: there is no query                 |
 * | "Straße"        | "strasse"    | none: letters are compared as they are  |
 * | "İl"            | "l"          | 1 to 2: the places are those of the     |
 * |                 |              | text, though "İ" is longer in small     |
 * |                 |              | letters                                 |
 * | "BT-1"          | "bt-1"       | 0 to 4                                  |
 */
export function findIn(text: string, query: string): Found | undefined {
  const wanted = query.trim().toLocaleLowerCase();
  if (wanted === '') {
    return undefined;
  }
  const { small, from } = folded(text);
  const at = small.indexOf(wanted);
  if (at < 0) {
    return undefined;
  }
  const last = from[at + wanted.length - 1];
  const start = from[at];
  return start === undefined || last === undefined ? undefined : { start, end: last + 1 };
}

/** Every section, those within others as well, to open or close them all. */
export function everySection(sections: readonly FormSection[]): FormSection[] {
  return sections.flatMap((section) => [section, ...everySection(section.sections)]);
}

/** What can be done with a section, from the menu of its row. */
export type RowChoice =
  { readonly kind: 'add'; readonly places: Addition } | { readonly kind: 'discard' };

/** What the menu of a row is made of, beside its section. */
export interface RowMenuParts {
  /** What adding offers in a section, as the menu "Add" does there. */
  readonly additions: (section: FormSection) => readonly MenuEntry<Addition>[];
  /** Whether a section is an occurrence that can be deleted whole. */
  readonly discardable: (section: FormSection) => boolean;
  /** The name of the entry that deletes it. */
  readonly discard: string;
}

/**
 * The entries of the menu of a row; none where nothing is offered, so that
 * only a row with something to do has a menu.
 *
 * | Section                                  | Entries                             |
 * | ---------------------------------------- | ----------------------------------- |
 * | something can be added, it can go        | that; after a line, deleting it     |
 * | something can be added, it cannot go     | that                                |
 * | nothing can be added, it can go          | deleting it                         |
 * | offered only headings or empty groups    | as where nothing can be added       |
 * | nothing can be added, it cannot go       | none                                |
 */
export function rowEntries(section: FormSection, parts: RowMenuParts): MenuEntry<RowChoice>[] {
  const added = mapEntries(parts.additions(section), (places): RowChoice => ({
    kind: 'add',
    places,
  }));
  // Only an entry that can be chosen counts: a heading or an empty group
  // offers nothing.
  const offered = itemsOf(added).length > 0 ? added : [];
  if (!parts.discardable(section)) {
    return offered;
  }
  const discard: MenuEntry<RowChoice> = {
    kind: 'item',
    id: { kind: 'discard' },
    label: parts.discard,
    disabled: false,
  };
  return offered.length > 0 ? [...offered, { kind: 'separator' }, discard] : [discard];
}
