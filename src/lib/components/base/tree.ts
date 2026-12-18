// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What a key does to rows that stand in each other (rows.ts), after the ARIA
// pattern "tree view": the rows are a flat list in the order they are shown, each with its
// depth, and the rows within a closed row are not among them.

import type { KeyPress } from './actions.ts';
import { KEY } from './keys.ts';

/** A row of a tree, as far as the keys need it. */
export interface TreeRowInfo {
  readonly label: string;
  /**
   * What a character typed finds the row by beside its label, where that
   * begins with something else than its name, such as a number.
   */
  readonly typedAs?: string | undefined;
  /** How deep the row stands, counted from zero. */
  readonly depth: number;
  /** Whether rows stand within it. */
  readonly expandable: boolean;
  /** Whether those rows are shown. */
  readonly open: boolean;
}

/** What the tree does about a key. */
export type TreeOutcome =
  /** Nothing: the key is left to the window. */
  | { readonly kind: 'none' }
  /** Taken, nothing changes. */
  | { readonly kind: 'stay' }
  /** The focus moves to the row `at`. */
  | { readonly kind: 'focus'; readonly at: number }
  /** The row `at` is opened or closed. */
  | { readonly kind: 'toggle'; readonly at: number; readonly open: boolean }
  /** The row `at` is chosen: the tree leads to what it stands for. */
  | { readonly kind: 'choose'; readonly at: number }
  /** The menu of the row `at` is opened, as a right click opens it. */
  | { readonly kind: 'menu'; readonly at: number }
  /** The rows `at` lists are opened: the closed rows beside the row with the focus. */
  | { readonly kind: 'open'; readonly at: readonly number[] };

/**
 * What a key does to the tree, the focus on the row `at`.
 *
 * | Key                       | Row                         | Outcome                       |
 * | ------------------------- | --------------------------- | ----------------------------- |
 * | ArrowDown / ArrowUp       | any                         | next / previous row; stay at  |
 * |                           |                             | the last / the first          |
 * | Home / End                | any                         | first / last row              |
 * | ArrowRight                | closed, rows within it      | opened                        |
 * | ArrowRight                | open, rows within it        | its first row                 |
 * | ArrowRight                | no rows within it           | stay                          |
 * | ArrowLeft                 | open, rows within it        | closed                        |
 * | ArrowLeft                 | closed, or no rows within   | the row it stands in; stay    |
 * |                           |                             | where it stands in none       |
 * | Enter, Space              | any                         | chosen                        |
 * | ContextMenu, Shift+F10    | any                         | its menu opened               |
 * | *                         | any                         | every closed row beside it    |
 * |                           |                             | that holds rows opened, in    |
 * |                           |                             | the one it stands in; stay if |
 * |                           |                             | there is none                 |
 * | a letter or a digit       | any                         | next row starting with it,    |
 * |                           |                             | or with the name it is typed  |
 * |                           |                             | as, round; stay if none does  |
 * | with Ctrl, Command or Alt | any                         | none: the keys of the window  |
 * | any                       | no row, or `at` outside     | none                          |
 */
export function treeKey(pressed: KeyPress, at: number, rows: readonly TreeRowInfo[]): TreeOutcome {
  const row = rows[at];
  if (pressed.ctrlKey || pressed.metaKey || pressed.altKey || row === undefined) {
    return { kind: 'none' };
  }
  const last = rows.length - 1;
  switch (pressed.key) {
    case KEY.ArrowDown:
      return at === last ? { kind: 'stay' } : { kind: 'focus', at: at + 1 };
    case KEY.ArrowUp:
      return at === 0 ? { kind: 'stay' } : { kind: 'focus', at: at - 1 };
    case KEY.Home:
      return { kind: 'focus', at: 0 };
    case KEY.End:
      return { kind: 'focus', at: last };
    case KEY.ArrowRight:
      if (!row.expandable) {
        return { kind: 'stay' };
      }
      return row.open ? { kind: 'focus', at: at + 1 } : { kind: 'toggle', at, open: true };
    case KEY.ArrowLeft: {
      if (row.expandable && row.open) {
        return { kind: 'toggle', at, open: false };
      }
      const parent = rows.slice(0, at).findLastIndex((before) => before.depth < row.depth);
      return parent < 0 ? { kind: 'stay' } : { kind: 'focus', at: parent };
    }
    case KEY.Enter:
    case KEY.Space:
      return { kind: 'choose', at };
    case KEY.ContextMenu:
      return { kind: 'menu', at };
    case KEY.F10:
      return pressed.shiftKey ? { kind: 'menu', at } : { kind: 'none' };
    case '*':
      return besideClosed(at, rows);
    default:
      return byLetter(pressed.key, at, rows);
  }
}

/**
 * The closed rows that hold rows beside the row `at`, itself among them:
 * those of its depth in the row it stands in, as the ARIA pattern asks of `*`.
 */
function besideClosed(at: number, rows: readonly TreeRowInfo[]): TreeOutcome {
  const { depth } = rows[at] ?? { depth: 0 };
  // The row it stands in ends where a row stands less deep than it.
  const first = rows.slice(0, at).findLastIndex((row) => row.depth < depth) + 1;
  const after = rows.slice(at).findIndex((row) => row.depth < depth);
  const end = after < 0 ? rows.length : at + after;
  const closed = rows
    .map((row, index) => ({ row, index }))
    .slice(first, end)
    .filter(({ row }) => row.depth === depth && row.expandable && !row.open)
    .map(({ index }) => index);
  return closed.length === 0 ? { kind: 'stay' } : { kind: 'open', at: closed };
}

/** The next row whose name starts with a character typed, round from the row after `at`. */
function byLetter(key: string, at: number, rows: readonly TreeRowInfo[]): TreeOutcome {
  if (key.length !== 1) {
    return { kind: 'none' };
  }
  const typed = key.toLocaleLowerCase();
  const starts = (row: TreeRowInfo): boolean =>
    [row.label, row.typedAs].some((name) => name?.toLocaleLowerCase().startsWith(typed) === true);
  const after = rows.findIndex((row, index) => index > at && starts(row));
  const found = after >= 0 ? after : rows.findIndex(starts);
  return found < 0 || found === at ? { kind: 'stay' } : { kind: 'focus', at: found };
}
