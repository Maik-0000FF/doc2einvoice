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
  /** Whether nothing can be done now, as while a change is sent. */
  readonly busy: boolean;
  /** The names of the entries in the language shown. */
  readonly names: {
    readonly discard: string;
    readonly remove: string;
    readonly restore: string;
    /** What says that nothing can be added, where nothing else is offered. */
    readonly nothing: string;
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
 * |                                          | disabled where the field's own      |
 * |                                          | button is                           |
 * | any, while busy                          | as above, every entry disabled      |
 */
export function outlineEntries(
  target: OutlineTarget,
  parts: OutlineMenuParts,
): MenuEntry<OutlineChoice>[] {
  const { busy, names } = parts;
  if (target.kind === 'field') {
    const { slot } = target;
    return [
      {
        kind: 'item',
        id: { kind: 'restore' },
        label: names.restore,
        disabled: busy || !restorable(slot),
      },
      {
        kind: 'item',
        id: { kind: 'remove' },
        label: names.remove,
        disabled: busy || !removable(slot),
      },
    ];
  }
  const added = mapEntries(
    parts.additions(target.section),
    (places): OutlineChoice => ({ kind: 'add', places }),
    busy,
  );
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
    disabled: busy,
  };
  return offers ? [...added, { kind: 'separator' }, discard] : [discard];
}
