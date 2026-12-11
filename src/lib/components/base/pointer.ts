// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The buttons of a pointer, as `PointerEvent.button` and `MouseEvent.button`
// count them: what drags, pages and clicks, and what asks for a context menu;
// how its events count the buttons held and the presses in a row; and the
// keys held along with a press, as an event of the keyboard names them.

/** The main button, usually the left: it drags, pages and clicks. */
export const MAIN_BUTTON = 0;

/** The secondary button, usually the right: it asks for a context menu. */
export const SECONDARY_BUTTON = 2;

/** No button held, as `MouseEvent.buttons` counts them. */
export const NO_BUTTON_HELD = 0;

/** The main button among those held, as `MouseEvent.buttons` counts them. */
export const MAIN_BUTTON_HELD = 1;

/** The secondary button among those held. */
export const SECONDARY_BUTTON_HELD = 2;

/** The key that draws a selection on from where it began. */
export const SHIFT_KEY = 'Shift';

/** The key held for the commands of a program, on most systems. */
export const CONTROL_KEY = 'Control';

/**
 * The keys held or switched along with others, every one the standard of
 * the events of a keyboard names: pressed alone, they do nothing by
 * themselves. With the one for the third letters of a key and the locks,
 * which a list of the four common ones would miss.
 */
const MODIFIER_KEYS: ReadonlySet<string> = new Set([
  SHIFT_KEY,
  CONTROL_KEY,
  'Alt',
  'AltGraph',
  'CapsLock',
  'Fn',
  'FnLock',
  'Hyper',
  'Meta',
  'NumLock',
  'ScrollLock',
  'Super',
  'Symbol',
  'SymbolLock',
]);

/**
 * What an engine names a key it cannot tell: among them a key held along
 * with others, as one engine names the Fn key.
 */
export const UNIDENTIFIED_KEY = 'Unidentified';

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
  return MODIFIER_KEYS.has(key) || key === UNIDENTIFIED_KEY;
}

/** A press that follows no other: `MouseEvent.detail` of a single click. */
export const SINGLE_CLICK = 1;

/** The second press in a row, which selects a word. */
export const DOUBLE_CLICK = 2;

/** The third press in a row, which selects a line. */
export const TRIPLE_CLICK = 3;

/**
 * Whether a press asks for a context menu: the secondary button, or on
 * macOS the main one with Ctrl held, as the system takes it.
 *
 * | Press                          | macOS | Asks for a menu |
 * | ------------------------------ | ----- | --------------- |
 * | the secondary button           | any   | yes             |
 * | the main button with Ctrl      | yes   | yes             |
 * | the main button with Ctrl      | no    | no              |
 * | the main button alone          | any   | no              |
 * | another button                 | any   | no              |
 */
export function asksForMenu(press: Pick<MouseEvent, 'button' | 'ctrlKey'>, mac: boolean): boolean {
  return (
    press.button === SECONDARY_BUTTON || (mac && press.ctrlKey && press.button === MAIN_BUTTON)
  );
}
