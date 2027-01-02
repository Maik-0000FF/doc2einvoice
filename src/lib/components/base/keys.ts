// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The names of the keys, as an event of the keyboard names them
// (`KeyboardEvent.key`): written once, here, and taken from here wherever a
// key is compared, told apart in a switch or bound to an action. A check
// holds to that (eslint.config.js). A key that writes a sign of its own, as
// a letter, a digit or a plus, has that sign for its name: it is written
// where it is bound, in the table of its actions.

/**
 * Every key the program names, by the name the standard of the events of a
 * keyboard gives it. A key the program comes to name is added here.
 */
export const KEY = {
  // What takes, leaves or opens something.
  Enter: 'Enter',
  Escape: 'Escape',
  Tab: 'Tab',
  /** The space bar, which writes the space it is named by. */
  Space: ' ',
  Delete: 'Delete',
  Insert: 'Insert',
  /** The key that asks for a context menu. */
  ContextMenu: 'ContextMenu',
  // What moves.
  ArrowUp: 'ArrowUp',
  ArrowDown: 'ArrowDown',
  ArrowLeft: 'ArrowLeft',
  ArrowRight: 'ArrowRight',
  Home: 'Home',
  End: 'End',
  PageUp: 'PageUp',
  PageDown: 'PageDown',
  // The function keys the program binds.
  F1: 'F1',
  F2: 'F2',
  F3: 'F3',
  F4: 'F4',
  F10: 'F10',
  // What is held or switched along with others, every one the standard
  // names.
  /** The key that draws a selection on from where it began. */
  Shift: 'Shift',
  /** The key held for the commands of a program, on most systems. */
  Control: 'Control',
  Alt: 'Alt',
  AltGraph: 'AltGraph',
  CapsLock: 'CapsLock',
  Fn: 'Fn',
  FnLock: 'FnLock',
  Hyper: 'Hyper',
  Meta: 'Meta',
  NumLock: 'NumLock',
  ScrollLock: 'ScrollLock',
  Super: 'Super',
  Symbol: 'Symbol',
  SymbolLock: 'SymbolLock',
  /**
   * What an engine names a key it cannot tell: among them a key held along
   * with others, as one engine names the Fn key.
   */
  Unidentified: 'Unidentified',
} as const;

/**
 * The keys held or switched along with others: pressed alone, they do
 * nothing by themselves. With the one for the third letters of a key and
 * the locks, which a list of the four common ones would miss.
 */
const MODIFIER_KEYS: ReadonlySet<string> = new Set([
  KEY.Shift,
  KEY.Control,
  KEY.Alt,
  KEY.AltGraph,
  KEY.CapsLock,
  KEY.Fn,
  KEY.FnLock,
  KEY.Hyper,
  KEY.Meta,
  KEY.NumLock,
  KEY.ScrollLock,
  KEY.Super,
  KEY.Symbol,
  KEY.SymbolLock,
]);

/**
 * Whether `key`, as an event of the keyboard names it, may be held along
 * with others and do nothing by itself: a press of it tells nothing of
 * what the user does with the pointer meanwhile.
 *
 * | Key                                      | May be held along            |
 * | ---------------------------------------- | ---------------------------- |
 * | a modifier the standard names, as Shift, | yes                          |
 * | Meta or Super                            |                              |
 * | one the engine cannot tell               | yes: it may be a modifier,   |
 * |                                          | whatever else engines name   |
 * |                                          | so, as a key an input method |
 * |                                          | takes in one of them         |
 * | a dead key, which begins a letter with   | no: it is typed              |
 * | an accent                                |                              |
 * | a key an input method takes, named so    | no: it is typed              |
 * | `OS`, an old name of the Meta key        | no: no engine the program    |
 * |                                          | runs in names a key so       |
 * | a letter, a digit, Enter, Escape         | no                           |
 * | no name at all                           | no                           |
 */
export function mayBeHeldAlong(key: string): boolean {
  return MODIFIER_KEYS.has(key) || key === KEY.Unidentified;
}
