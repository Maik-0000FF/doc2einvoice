// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What a key does to a menu that opens from a button (Menu.svelte), after
// the ARIA pattern "menu button": the keys open it, go through its entries,
// choose one or close it, and the focus goes back to the button.

import type { IconDrawing } from './icon.ts';

/** An entry of a menu, or a line between groups of entries. */
export type MenuEntry<Id extends string> =
  | {
      readonly kind: 'item';
      readonly id: Id;
      readonly label: string;
      readonly icon?: IconDrawing | undefined;
      /** The keys that do the same, as the hint names them. */
      readonly keys?: string | undefined;
      readonly disabled: boolean;
    }
  | { readonly kind: 'separator' };

/** What the menu shows: closed, or open with the focus on an entry. */
export interface MenuState {
  readonly open: boolean;
  /** The position of the entry with the focus among the entries, not counting lines. */
  readonly at: number;
}

/** An entry, as far as the keys need it. */
export interface MenuItemInfo {
  readonly label: string;
  readonly disabled: boolean;
}

/** A key as it was pressed at the menu or its button. */
export interface MenuKeyPress {
  readonly key: string;
  readonly ctrlKey: boolean;
  readonly metaKey: boolean;
  readonly altKey: boolean;
}

/** What the menu does about a key. */
export type MenuOutcome =
  /** Nothing: the key is left to the window. */
  | { readonly kind: 'none' }
  /** Taken, nothing changes. */
  | { readonly kind: 'stay' }
  /** Opens, or moves the focus, to the entry `at`. */
  | { readonly kind: 'focus'; readonly at: number }
  /** Does the entry `at`, closes, and gives the focus back to the button. */
  | { readonly kind: 'choose'; readonly at: number }
  /** Closes; with `back`, the focus goes back to the button. */
  | { readonly kind: 'close'; readonly back: boolean };

/**
 * What a key does to the menu.
 *
 * | Menu   | Key                      | Outcome                                    |
 * | ------ | ------------------------ | ------------------------------------------ |
 * | closed | Enter, Space, ArrowDown  | open, focus on the first entry             |
 * | closed | ArrowUp                  | open, focus on the last entry              |
 * | closed | any other                | none                                       |
 * | closed | any, menu has no entry   | none                                       |
 * | open   | ArrowDown / ArrowUp      | next / previous entry, round from the end  |
 * | open   | Home / End               | first / last entry                         |
 * | open   | Enter, Space             | choose the entry, close, focus back        |
 * | open   | Enter on a disabled one  | stay                                       |
 * | open   | Escape                   | close, focus back                          |
 * | open   | Tab                      | close, the focus moves on as Tab moves it  |
 * | open   | a letter                 | next entry starting with it, round; stay   |
 * |        |                          | if none does                               |
 * | open   | ArrowLeft / ArrowRight   | stay (no submenus)                         |
 * | any    | with Ctrl, Command, Alt  | none: the keys of the window               |
 */
export function menuKey(
  pressed: MenuKeyPress,
  state: MenuState,
  items: readonly MenuItemInfo[],
): MenuOutcome {
  const count = items.length;
  if (pressed.ctrlKey || pressed.metaKey || pressed.altKey || count === 0) {
    return { kind: 'none' };
  }
  const { key } = pressed;
  const last = count - 1;
  if (!state.open) {
    if (key === 'Enter' || key === ' ' || key === 'ArrowDown') {
      return { kind: 'focus', at: 0 };
    }
    return key === 'ArrowUp' ? { kind: 'focus', at: last } : { kind: 'none' };
  }
  const at = Math.min(Math.max(state.at, 0), last);
  switch (key) {
    case 'ArrowDown':
      return { kind: 'focus', at: at === last ? 0 : at + 1 };
    case 'ArrowUp':
      return { kind: 'focus', at: at === 0 ? last : at - 1 };
    case 'Home':
      return { kind: 'focus', at: 0 };
    case 'End':
      return { kind: 'focus', at: last };
    case 'Enter':
    case ' ':
      return items[at]?.disabled === true ? { kind: 'stay' } : { kind: 'choose', at };
    case 'Escape':
      return { kind: 'close', back: true };
    case 'Tab':
      return { kind: 'close', back: false };
    default:
      return key.length === 1 ? startingWith(key, at, items) : { kind: 'stay' };
  }
}

/** The next entry after `at` whose name starts with the letter, going round. */
function startingWith(letter: string, at: number, items: readonly MenuItemInfo[]): MenuOutcome {
  const wanted = letter.toLocaleLowerCase();
  for (let step = 1; step <= items.length; step += 1) {
    const position = (at + step) % items.length;
    if (items[position]?.label.toLocaleLowerCase().startsWith(wanted) === true) {
      return { kind: 'focus', at: position };
    }
  }
  return { kind: 'stay' };
}
