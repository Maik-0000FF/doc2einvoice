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
// |                            |                           | typed or closes its |
// |                            |                           | list; with neither, |
// |                            |                           | back to the row     |

import { tick } from 'svelte';
import type { Attachment } from 'svelte/attachments';

import { FIELD_VALUE_ATTRIBUTE, focusFieldAt, TYPING_ATTRIBUTE } from './fields.ts';
import { KEY } from './keys.ts';
import { openSections, setSectionOpen } from './sections.svelte.ts';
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

/** Gives the first row of an area the focus, as the arrow down in its search does. */
export function focusFirstRow(area: Element | undefined): void {
  area?.querySelector<HTMLElement>(ROW)?.focus();
}

/**
 * Follows the keys in an area of rows; `ondelete` is told the key of the row
 * Delete was pressed on.
 */
export function rowKeys(ondelete?: (key: string) => void): Attachment<HTMLElement> {
  return (area) => {
    const rows = (): HTMLElement[] => [...area.querySelectorAll<HTMLElement>(ROW)];

    async function enter(row: HTMLElement): Promise<void> {
      const key = keyOf(row);
      if (key === undefined) {
        return;
      }
      setSectionOpen(key, true);
      await tick();
      focusFieldAt(row.closest(SECTION) ?? undefined, 0);
    }

    function onRow(event: KeyboardEvent, row: HTMLElement): void {
      const all = rows();
      const at = all.indexOf(row);
      const key = keyOf(row);
      if (event.key === KEY.Delete && key !== undefined && ondelete !== undefined) {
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
          setSectionOpen(key ?? '', outcome.open);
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
          openSections(
            outcome.at.map((each) => keyOf(all[each])).filter((each) => each !== undefined),
          );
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
