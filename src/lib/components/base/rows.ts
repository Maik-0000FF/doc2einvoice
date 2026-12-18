// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The keys of the panel whose sections are rows (RowSection.svelte): from row
// to row, into the fields of one and back to it. They are those of a tree
// (tree.ts), though the rows are headings that open and close, as fields may
// stand between them.
//
// | Key                        | The focus on a row        | in a field of it    |
// | -------------------------- | ------------------------- | ------------------- |
// | the arrows, Home, End, a   | as in a tree              | the field's own     |
// | letter, *                  |                           |                     |
// | Enter                      | opens it, the focus into  | the field's own     |
// |                            | its first field; on the   |                     |
// |                            | row where it has none     |                     |
// | Space                      | opens or closes it        | the field's own     |
// | ContextMenu, Shift+F10     | opens its menu, where it  | the field's own     |
// |                            | has one                   |                     |
// | Delete                     | reported, to delete what  | the field's own     |
// |                            | it stands for             |                     |
// | Escape                     | nothing                   | gives up what is    |
// |                            |                           | typed or was        |
// |                            |                           | refused, or closes  |
// |                            |                           | its list; with none |
// |                            |                           | of them, back to    |
// |                            |                           | the row             |

import { tick } from 'svelte';
import type { Attachment } from 'svelte/attachments';

import {
  FIELD_VALUE_ATTRIBUTE,
  focusFieldAt,
  REFUSED_ATTRIBUTE,
  TYPING_ATTRIBUTE,
} from './fields.ts';
import { KEY } from './keys.ts';
import { treeKey, type TreeRowInfo } from './tree.ts';

/**
 * The rows start closed, so that a draft is seen at a glance: the rows say
 * their main values and what is missing.
 */
export const ROWS_START_OPEN = false;

/** What marks the row of a section, with its key. */
export const ROW_ATTRIBUTE = 'data-row';
/** How deep the row stands, counted from zero. */
export const ROW_DEPTH_ATTRIBUTE = 'data-row-depth';
/** The name of the row, as its letter finds it. */
export const ROW_NAME_ATTRIBUTE = 'data-row-name';
/** What marks the place of the menu of a row. */
export const ROW_MENU_ATTRIBUTE = 'data-row-menu';

const ROW = `[${ROW_ATTRIBUTE}]`;
const SECTION = '[data-section-key]';

function infoOf(row: HTMLElement): TreeRowInfo {
  return {
    label: row.getAttribute(ROW_NAME_ATTRIBUTE) ?? '',
    depth: Number(row.getAttribute(ROW_DEPTH_ATTRIBUTE)),
    expandable: true,
    open: row.getAttribute('aria-expanded') === 'true',
  };
}

const keyOf = (row: HTMLElement | undefined): string | undefined =>
  row?.getAttribute(ROW_ATTRIBUTE) ?? undefined;

const rowsIn = (area: Element | undefined): HTMLElement[] => [
  ...(area?.querySelectorAll<HTMLElement>(ROW) ?? []),
];

/** The position of the row with a key among those drawn, counted from zero; -1 for none. */
export function rowPosition(area: Element | undefined, key: string): number {
  return rowsIn(area).findIndex((row) => keyOf(row) === key);
}

/**
 * Gives the row at a position the focus, or the last one where there are
 * fewer: the row that took the place of one that went. Returns whether a
 * row took it; none for a negative position, or without rows.
 */
export function focusRowAt(area: Element | undefined, position: number): boolean {
  const rows = rowsIn(area);
  const row = position < 0 ? undefined : (rows[position] ?? rows.at(-1));
  row?.focus();
  return row !== undefined;
}

/** What the keys do but move the focus, by the key of the row: the owner of the rows does it. */
export interface RowActions {
  /** Opens or closes a row. */
  readonly setOpen: (key: string, open: boolean) => void;
  /** Delete was pressed on a row. */
  readonly ondelete: (key: string) => void;
}

/** Follows the keys in an area of rows. */
export function rowKeys({ setOpen, ondelete }: RowActions): Attachment<HTMLElement> {
  return (area) => {
    async function enter(row: HTMLElement): Promise<void> {
      const key = keyOf(row);
      if (key === undefined) {
        return;
      }
      // An open row stays as it is, and so do the rows within it.
      if (!infoOf(row).open) {
        setOpen(key, true);
        await tick();
      }
      focusFieldAt(row.closest(SECTION) ?? undefined, 0);
    }

    function onRow(event: KeyboardEvent, row: HTMLElement): void {
      const all = rowsIn(area);
      const at = all.indexOf(row);
      const key = keyOf(row);
      if (event.key === KEY.Delete && key !== undefined) {
        event.preventDefault();
        ondelete(key);
        return;
      }
      // Space presses the row, as it does any button.
      if (event.key === KEY.Space) {
        return;
      }
      const outcome = treeKey(event, at, all.map(infoOf));
      switch (outcome.kind) {
        case 'none':
          return;
        case 'stay':
          break;
        case 'focus':
          all[outcome.at]?.focus();
          break;
        case 'toggle':
          setOpen(key ?? '', outcome.open);
          break;
        case 'choose':
          void enter(row);
          break;
        case 'menu': {
          const menu = row
            .closest(SECTION)
            ?.querySelector<HTMLElement>(`[${ROW_MENU_ATTRIBUTE}] button`);
          if (menu === null || menu === undefined) {
            return;
          }
          menu.click();
          break;
        }
        case 'open':
          for (const each of outcome.at) {
            setOpen(keyOf(all[each]) ?? '', true);
          }
          break;
      }
      event.preventDefault();
    }

    function onkeydown(event: KeyboardEvent): void {
      const row = event.target instanceof Element ? event.target.closest<HTMLElement>(ROW) : null;
      if (row !== null && !event.defaultPrevented) {
        onRow(event, row);
      }
    }

    // Before the field has the key: it takes every Escape, also one that
    // gives nothing up.
    function onescape(event: KeyboardEvent): void {
      const field = event.target;
      if (
        event.key !== KEY.Escape ||
        !(field instanceof HTMLElement) ||
        !field.hasAttribute(FIELD_VALUE_ATTRIBUTE) ||
        field.hasAttribute(TYPING_ATTRIBUTE) ||
        field.hasAttribute(REFUSED_ATTRIBUTE) ||
        field.getAttribute('aria-expanded') === 'true'
      ) {
        return;
      }
      const row = field.closest(SECTION)?.querySelector<HTMLElement>(ROW);
      if (row !== null && row !== undefined) {
        event.preventDefault();
        event.stopPropagation();
        row.focus();
      }
    }

    area.addEventListener('keydown', onescape, { capture: true });
    area.addEventListener('keydown', onkeydown);
    return () => {
      area.removeEventListener('keydown', onescape, { capture: true });
      area.removeEventListener('keydown', onkeydown);
    };
  };
}
