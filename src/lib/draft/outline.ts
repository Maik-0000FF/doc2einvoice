// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The outline of a draft: its sections and their fields as the rows of a
// tree, in the order the form shows them, to go to one of them. It is made
// from the sections of the form, so that it shows the same fields under the
// same filters and counts the same problems.

import type { DraftSlot } from '#lib/ipc/bindings/DraftSlot.ts';

import type { FormSection } from './sections.ts';
import { keyOf } from './slots.ts';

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
