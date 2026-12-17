// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What a key does to a menu that opens from a button (Menu.svelte), after
// the ARIA pattern "menu button": the keys open it, go through its entries,
// choose one or close it, and the focus goes back to the button.

import type { KeyPress, Say } from './actions.ts';
import type { IconDrawing } from './icon.ts';
import { KEY } from './keys.ts';

/** The token of the pause before a submenu opens under the pointer, or another takes its place. */
export const SUBMENU_DELAY_TOKEN = '--menu-submenu-delay';

/** An entry of a menu that can be chosen. */
export interface MenuItem<Id> {
  readonly kind: 'item';
  readonly id: Id;
  readonly label: string;
  readonly icon?: IconDrawing | undefined;
  /** The keys that do the same, as the hint names them. */
  readonly keys?: string | undefined;
  readonly disabled: boolean;
  /**
   * An entry that is ticked or not: a box of its own, or one choice of a
   * group. Choosing it changes it and leaves the menu open, so that several
   * can be set in one go.
   */
  readonly check?: 'box' | 'radio' | undefined;
  readonly checked?: boolean | undefined;
  /** What it would give, said on the right, such as a number of hits. */
  readonly count?: string | undefined;
  /** What tells it from the others beside its name, said on the right, such as an identifier. */
  readonly note?: string | undefined;
  /**
   * The entries that are done with it when it is chosen: they are marked
   * while it is the one pointed at or the keys are on, so that it is seen
   * before what it takes along. Its name or note says so in words.
   */
  readonly takes?: readonly Id[] | undefined;
}

/** A line between groups of entries. */
export interface MenuSeparator {
  readonly kind: 'separator';
}

/** The name of the group of entries that follows; not an entry itself. */
export interface MenuHeading {
  readonly kind: 'heading';
  readonly label: string;
}

/**
 * What a submenu holds: entries, the lines and names between them, and
 * submenus of its own, such as the fields of one line among the lines.
 */
export type SubmenuEntry<Id> = MenuItem<Id> | MenuSeparator | MenuHeading | MenuSubmenu<Id>;

/** An entry that opens a menu of its own beside it, such as the fields of a section. */
export interface MenuSubmenu<Id> {
  readonly kind: 'submenu';
  readonly label: string;
  /** How many it holds, said on the right, as an entry says its count. */
  readonly count?: string | undefined;
  readonly items: readonly SubmenuEntry<Id>[];
}

/** An entry of a menu, a line between groups of entries, a named group, or a submenu. */
export type MenuEntry<Id> =
  | MenuItem<Id>
  | MenuSeparator
  | MenuHeading
  /** Entries that belong together under a name, such as the choices of one setting. */
  | { readonly kind: 'group'; readonly label: string; readonly items: readonly MenuItem<Id>[] }
  | MenuSubmenu<Id>;

/**
 * The entries of a menu, or how they are put together: a menu of many is
 * asked for them only as it opens, and again while it is open and what they
 * depend on changes.
 */
export type MenuSource<Id> = readonly MenuEntry<Id>[] | (() => readonly MenuEntry<Id>[]);

/** What a search finds. */
export interface MenuFound<Id> {
  readonly entries: readonly MenuEntry<Id>[];
  /** Whether there is more than these. */
  readonly more: boolean;
}

/** A field at the top of a menu that searches what can be chosen. */
export interface MenuSearch<Id> {
  /** The name of the field for assistive technology. */
  readonly label: string;
  /** What the field shows while it is empty. */
  readonly placeholder: string;
  /** The entries for a query that is not empty, in place of those of the menu. */
  readonly find: (query: string) => MenuFound<Id>;
  /** How many were found, or more than how many, as it is said beside the field. */
  readonly found: (count: number, more: boolean) => string;
  /** How the field gets the texts of its own menu. */
  readonly say: Say;
}

/** The entries a menu is given, put together where they are not yet. */
export function entriesOf<Id>(source: MenuSource<Id>): readonly MenuEntry<Id>[] {
  return typeof source === 'function' ? source() : source;
}

/** An entry the keys stop at in a menu: one to choose, or one that opens a submenu. */
export type MenuRow<Id> = MenuItem<Id> | MenuSubmenu<Id>;

/**
 * The entries that can be chosen, in their order, those of groups and of
 * submenus included.
 */
export function itemsOf<Id>(
  entries: readonly (MenuEntry<Id> | SubmenuEntry<Id>)[],
): MenuItem<Id>[] {
  return entries.flatMap((entry): MenuItem<Id>[] => {
    switch (entry.kind) {
      case 'item':
        return [entry];
      case 'group':
        return [...entry.items];
      case 'submenu':
        return itemsOf(entry.items);
      default:
        return [];
    }
  });
}

/**
 * The entries the keys stop at in a menu or a submenu, in their order: those
 * to choose, those of groups, and those that open a submenu, not what is in
 * it.
 */
export function rowsOf<Id>(entries: readonly (MenuEntry<Id> | SubmenuEntry<Id>)[]): MenuRow<Id>[] {
  return entries.flatMap((entry): MenuRow<Id>[] => {
    switch (entry.kind) {
      case 'item':
      case 'submenu':
        return [entry];
      case 'group':
        return [...entry.items];
      default:
        return [];
    }
  });
}

/**
 * The entries with what each item stands for turned into another kind, as
 * where a menu holds the entries of another among its own.
 */
export function mapEntries<From, To>(
  entries: readonly MenuEntry<From>[],
  to: (id: From) => To,
): MenuEntry<To>[] {
  const item = (each: MenuItem<From>): MenuItem<To> => ({
    ...each,
    id: to(each.id),
    takes: each.takes?.map(to),
  });
  const submenu = (each: MenuSubmenu<From>): MenuSubmenu<To> => ({
    ...each,
    items: each.items.map((inner): SubmenuEntry<To> => {
      switch (inner.kind) {
        case 'item':
          return item(inner);
        case 'submenu':
          return submenu(inner);
        default:
          return inner;
      }
    }),
  });
  return entries.map((entry): MenuEntry<To> => {
    switch (entry.kind) {
      case 'item':
        return item(entry);
      case 'group':
        return { ...entry, items: entry.items.map(item) };
      case 'submenu':
        return submenu(entry);
      default:
        return entry;
    }
  });
}

/** What the menu shows: closed, or open with the focus on an entry. */
export interface MenuState {
  readonly open: boolean;
  /** The position of the entry with the focus among the entries, not counting lines. */
  readonly at: number;
  /** The keys are in a submenu: its entries are those given. */
  readonly within?: boolean | undefined;
}

/** An entry, as far as the keys need it. */
export interface MenuItemInfo {
  readonly label: string;
  readonly disabled: boolean;
  /** It opens a submenu. */
  readonly opens?: boolean | undefined;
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
  | { readonly kind: 'close'; readonly back: boolean }
  /** Opens the submenu of the entry `at`, the focus on its first entry. */
  | { readonly kind: 'open'; readonly at: number }
  /** Closes the submenu the keys are in, the focus back on its entry. */
  | { readonly kind: 'back' };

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
 * | open   | ArrowRight, Enter, Space | open its submenu, focus on its first entry |
 * |        | on an entry with one     |                                            |
 * | open   | the same, it is disabled | stay                                       |
 * | open   | ArrowLeft / ArrowRight   | stay                                       |
 * |        | elsewhere                |                                            |
 * | in a   | ArrowLeft, Escape        | back: the submenu closes, focus on its     |
 * | submenu|                          | entry                                      |
 * | in a   | Tab                      | close, all menus, the focus moves on       |
 * | submenu|                          |                                            |
 * | in a   | any other                | as in the menu, among its own entries      |
 * | submenu|                          |                                            |
 * | any    | with Ctrl, Command, Alt  | none: the keys of the window               |
 */
export function menuKey(
  pressed: KeyPress,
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
    if (key === KEY.Enter || key === KEY.Space || key === KEY.ArrowDown) {
      return { kind: 'focus', at: 0 };
    }
    return key === KEY.ArrowUp ? { kind: 'focus', at: last } : { kind: 'none' };
  }
  const at = Math.min(Math.max(state.at, 0), last);
  if (state.within === true) {
    if (key === KEY.ArrowLeft || key === KEY.Escape) {
      return { kind: 'back' };
    }
  }
  if (
    items[at]?.opens === true &&
    (key === KEY.ArrowRight || key === KEY.Enter || key === KEY.Space)
  ) {
    return items[at].disabled ? { kind: 'stay' } : { kind: 'open', at };
  }
  switch (key) {
    case KEY.ArrowDown:
      return { kind: 'focus', at: at === last ? 0 : at + 1 };
    case KEY.ArrowUp:
      return { kind: 'focus', at: at === 0 ? last : at - 1 };
    case KEY.Home:
      return { kind: 'focus', at: 0 };
    case KEY.End:
      return { kind: 'focus', at: last };
    case KEY.Enter:
    case KEY.Space:
      return items[at]?.disabled === true ? { kind: 'stay' } : { kind: 'choose', at };
    case KEY.Escape:
      return { kind: 'close', back: true };
    case KEY.Tab:
      return { kind: 'close', back: false };
    default:
      return key.length === 1 ? startingWith(key, at, items) : { kind: 'stay' };
  }
}

/** What the field that searches a menu does about a key. */
export type MenuSearchOutcome =
  /** Nothing: the key is left to the field. */
  | { readonly kind: 'none' }
  /** The keys go on in the list, or the entry at hand changes while the field keeps them. */
  | { readonly kind: 'focus'; readonly at: number }
  | { readonly kind: 'choose'; readonly at: number }
  | { readonly kind: 'close'; readonly back: boolean };

/**
 * What a key does in the field that searches a menu, the entries those shown
 * below it. Escape with text in the field empties it and does not come here.
 *
 * | The field | Key                    | Outcome                                  |
 * | --------- | ---------------------- | ---------------------------------------- |
 * | empty     | ArrowDown / ArrowUp    | the first / the last entry takes the     |
 * |           |                        | focus                                    |
 * | empty     | Enter                  | none: nothing is at hand                 |
 * | any       | Escape                 | close, focus back                        |
 * | any       | Tab                    | close, the focus moves on                |
 * | with text | ArrowDown / ArrowUp    | the next / the previous entry is at      |
 * |           |                        | hand, round from the end                 |
 * | with text | Enter                  | choose the entry at hand                 |
 * | any       | any other, as a letter | none: it is typed, or moves the caret    |
 * | any       | an arrow or Enter, no  | none                                     |
 * |           | entry                  |                                          |
 * | any       | with Ctrl, Command,    | none                                     |
 * |           | Alt                    |                                          |
 */
export function menuSearchKey(
  pressed: KeyPress,
  state: { readonly at: number; readonly searching: boolean },
  count: number,
): MenuSearchOutcome {
  if (pressed.ctrlKey || pressed.metaKey || pressed.altKey) {
    return { kind: 'none' };
  }
  const { key } = pressed;
  if (key === KEY.Escape || key === KEY.Tab) {
    return { kind: 'close', back: key === KEY.Escape };
  }
  if (count === 0) {
    return { kind: 'none' };
  }
  const { at, searching } = state;
  switch (key) {
    case KEY.ArrowDown:
      return { kind: 'focus', at: searching ? (at + 1) % count : 0 };
    case KEY.ArrowUp:
      return { kind: 'focus', at: searching && at > 0 ? at - 1 : count - 1 };
    case KEY.Enter:
      return searching && at >= 0 ? { kind: 'choose', at } : { kind: 'none' };
    default:
      return { kind: 'none' };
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

/**
 * Keeps the menu of the web view from opening anywhere in the window: what
 * offers a menu opens one of its own (Menu.svelte, TextMenu.svelte), and
 * elsewhere a right click opens none, as in desktop programs. Returns what
 * stops it.
 */
export function refuseSystemMenus(): () => void {
  const refuse = (event: Event): void => {
    event.preventDefault();
  };
  window.addEventListener('contextmenu', refuse);
  return () => {
    window.removeEventListener('contextmenu', refuse);
  };
}
