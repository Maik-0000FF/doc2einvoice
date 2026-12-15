// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The outline of a draft: its sections and their fields as the rows of a
// tree, in the order the form shows them, to go to one of them. It is made
// from the sections of the form, so that it shows the same fields under the
// same filters and counts the same problems.

import { itemsOf, mapEntries, type MenuEntry } from '#lib/components/base/menu.ts';
import type { DraftSlot } from '#lib/ipc/bindings/DraftSlot.ts';

import type { Addition } from './additions.ts';
import type { FormSection } from './sections.ts';
import { keyOf, removable, restorable } from './slots.ts';

/** What a row of the outline stands for: a section of the form, or a field. */
export type OutlineTarget =
  | { readonly kind: 'section'; readonly section: FormSection }
  | { readonly kind: 'field'; readonly slot: DraftSlot; readonly section: FormSection };

/** A row of the outline, before it is named. */
export interface OutlineRow {
  /** What tells the row from every other of the draft. */
  readonly key: string;
  readonly target: OutlineTarget;
  /** How deep it stands, counted from zero. */
  readonly depth: number;
  /** Whether rows stand within it: a section does, a field does not. */
  readonly expandable: boolean;
  readonly open: boolean;
}

/** What stands at the end of the row of a field with a problem. */
export const PROBLEM_MARK = '!';

/** What begins the key of the row of a section, and that of a field. */
const SECTION_ROW = 'section ';
const FIELD_ROW = 'field ';

/** The key of the row of a section, by the key of the section. */
export function sectionRowKey(section: string): string {
  return `${SECTION_ROW}${section}`;
}

/** The key of the row of a field, by the key of its place. */
export function fieldRowKey(place: string): string {
  return `${FIELD_ROW}${place}`;
}

/**
 * The rows of the outline, in the order they are shown. A row within a
 * closed row is not among them.
 *
 * | Sections of the form                      | Rows                                    |
 * | ----------------------------------------- | --------------------------------------- |
 * | none                                      | none                                    |
 * | the invoice with fields                   | its row, then one for each field, a     |
 * |                                           | step deeper                             |
 * | a group with a group within it            | its row, its fields, then the row of    |
 * |                                           | the group within, each a step deeper    |
 * | a closed section                          | its row alone                           |
 * | a section without a field and a group     | its row, with nothing to open           |
 */
export function outlineRows(
  sections: readonly FormSection[],
  isOpen: (section: FormSection) => boolean,
  depth = 0,
): OutlineRow[] {
  return sections.flatMap((section) => {
    const open = isOpen(section);
    const row: OutlineRow = {
      key: sectionRowKey(section.key),
      target: { kind: 'section', section },
      depth,
      expandable: section.slots.length > 0 || section.sections.length > 0,
      open,
    };
    if (!open) {
      return [row];
    }
    return [
      row,
      ...section.slots.map((slot): OutlineRow => ({
        key: fieldRowKey(keyOf(slot)),
        target: { kind: 'field', slot, section },
        depth: depth + 1,
        expandable: false,
        open: false,
      })),
      ...outlineRows(section.sections, isOpen, depth + 1),
    ];
  });
}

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

/**
 * The rows of the outline that a search leaves: the rows that match, each
 * under the sections it stands in, whether those are open or closed. A
 * section is shown open and cannot be closed while the search lasts, so
 * that what the user opened and closed stays as it was.
 *
 * | Sections and what matches                | Rows                               |
 * | ---------------------------------------- | ---------------------------------- |
 * | nothing matches                          | none                               |
 * | a field                                  | the sections it stands in, then    |
 * |                                          | the field, each a step deeper      |
 * | a field in a closed section              | the same: closed counts for nothing|
 * | a section, nothing in it                 | that section, under those it       |
 * |                                          | stands in; nothing of its content  |
 * | a section and a field in it              | the section, then the field        |
 * | two fields of one section                | the section once, both fields in   |
 * |                                          | their order                        |
 * | a field of a group within a group        | both groups, then the field        |
 */
export function searchedRows(
  sections: readonly FormSection[],
  matches: (target: OutlineTarget) => boolean,
  depth = 0,
): OutlineRow[] {
  return sections.flatMap((section) => {
    const fields = section.slots
      .filter((slot) => matches({ kind: 'field', slot, section }))
      .map((slot): OutlineRow => ({
        key: fieldRowKey(keyOf(slot)),
        target: { kind: 'field', slot, section },
        depth: depth + 1,
        expandable: false,
        open: false,
      }));
    const within = searchedRows(section.sections, matches, depth + 1);
    const target: OutlineTarget = { kind: 'section', section };
    if (fields.length === 0 && within.length === 0 && !matches(target)) {
      return [];
    }
    const row: OutlineRow = {
      key: sectionRowKey(section.key),
      target,
      depth,
      expandable: false,
      open: true,
    };
    return [row, ...fields, ...within];
  });
}

/** Every section, those within others as well, to open or close them all. */
export function everySection(sections: readonly FormSection[]): FormSection[] {
  return sections.flatMap((section) => [section, ...everySection(section.sections)]);
}

/** What can be done with a row of the outline, from its menu. */
export type OutlineChoice =
  | { readonly kind: 'add'; readonly places: Addition }
  | { readonly kind: 'discard' }
  | { readonly kind: 'remove' }
  | { readonly kind: 'restore' };

/** What the menu of a row is made of, beside the row itself. */
export interface OutlineMenuParts {
  /** What adding offers in a section, as the menu "Add" does there. */
  readonly additions: (section: FormSection) => readonly MenuEntry<Addition>[];
  /** Whether a section is an occurrence that can be deleted whole. */
  readonly discardable: (section: FormSection) => boolean;
  /** The names of the entries in the language shown. */
  readonly names: {
    readonly discard: string;
    readonly remove: string;
    readonly restore: string;
    /** What says that nothing can be added, where nothing else is offered. */
    readonly nothing: string;
    /** What says that a field offers nothing, where it can be neither restored nor deleted. */
    readonly noActions: string;
  };
}

/**
 * The entries of the menu of a row of the outline.
 *
 * | Row                                      | Entries                             |
 * | ---------------------------------------- | ----------------------------------- |
 * | a section                                | what adding offers there; then,     |
 * |                                          | after a line, deleting it where it  |
 * |                                          | can go                              |
 * | a section nothing can be added to, and   | that nothing can be added, disabled |
 * | that cannot go                           | so every row has a menu             |
 * | a section offered only headings or empty | as one nothing is offered at        |
 * | groups                                   |                                     |
 * | a field                                  | restoring it and deleting it, each  |
 * |                                          | only where the field offers it      |
 * | a field that stays once its value goes   | restoring it alone: it is never     |
 * | (`removal`)                              | deleted, as its own buttons offer   |
 * | a field with nothing to restore or       | that no action is offered, disabled |
 * | delete                                   | so every row has a menu             |
 */
export function outlineEntries(
  target: OutlineTarget,
  parts: OutlineMenuParts,
): MenuEntry<OutlineChoice>[] {
  const { names } = parts;
  if (target.kind === 'field') {
    const { slot } = target;
    const offered: MenuEntry<OutlineChoice>[] = [
      ...(restorable(slot)
        ? [
            {
              kind: 'item' as const,
              id: { kind: 'restore' as const },
              label: names.restore,
              disabled: false,
            },
          ]
        : []),
      ...(slot.removal === 'deletes' && removable(slot)
        ? [
            {
              kind: 'item' as const,
              id: { kind: 'remove' as const },
              label: names.remove,
              disabled: false,
            },
          ]
        : []),
    ];
    return offered.length > 0
      ? offered
      : [{ kind: 'item', id: { kind: 'restore' }, label: names.noActions, disabled: true }];
  }
  const added = mapEntries(parts.additions(target.section), (places): OutlineChoice => ({
    kind: 'add',
    places,
  }));
  // Only an entry that can be chosen counts: a heading or an empty group
  // offers nothing.
  const offers = itemsOf(added).length > 0;
  if (!parts.discardable(target.section)) {
    return offers
      ? added
      : [{ kind: 'item', id: { kind: 'add', places: [] }, label: names.nothing, disabled: true }];
  }
  const discard: MenuEntry<OutlineChoice> = {
    kind: 'item',
    id: { kind: 'discard' },
    label: names.discard,
    disabled: false,
  };
  return offers ? [...added, { kind: 'separator' }, discard] : [discard];
}
