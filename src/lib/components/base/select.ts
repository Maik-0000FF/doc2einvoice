// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What a key does to a choice list (Select.svelte). It follows the keys of
// the ARIA pattern "select-only combobox": the keys open its options, go
// through them, choose one or close it again. Unlike that pattern, the focus
// goes onto the option the keys are on, as in the menus of the program
// (Menu.svelte), and back onto the list once it closes.

import type { KeyPress } from './actions.ts';
import { KEY } from './keys.ts';

/** How many options Page Up and Page Down go by, as the ARIA pattern says. */
export const PAGE_STEP = 10;

/**
 * How long a pause in typing is before what was typed starts anew, in
 * milliseconds: within it, the characters typed make one text to look for.
 */
export const TYPING_PAUSE_MS = 1000;

/** What marks the control of a choice list, for the parts that find it by its kind. */
export const SELECT_ATTRIBUTE = 'data-select';

export interface SelectState {
  readonly open: boolean;
  /** The position of the option the keys are on while open; the one chosen while closed. */
  readonly at: number;
  /** What was typed before this key, within the pause; empty if nothing. */
  readonly typed: string;
}

/** What the list does about a key. */
export type SelectOutcome =
  /** Nothing: the key is left to the window. */
  | { readonly kind: 'none' }
  /** Taken, nothing changes; `typed` is what was typed so far, where the key was typed. */
  | { readonly kind: 'stay'; readonly typed?: string }
  /**
   * Opens, or moves the keys, to the option `at`; `typed` is what was typed
   * so far, where the key was typed.
   */
  | { readonly kind: 'move'; readonly at: number; readonly typed?: string }
  /**
   * Chooses the option `at` and closes; with `onward`, the focus moves on
   * as Tab moves it, else it goes back onto the list.
   */
  | { readonly kind: 'choose'; readonly at: number; readonly onward: boolean }
  /** Closes without a choice, the focus back onto the list. */
  | { readonly kind: 'close' };

/**
 * What a key does to the list. A key that is not typed ends what was typed.
 *
 * | List   | Key                            | Outcome                                   |
 * | ------ | ------------------------------ | ----------------------------------------- |
 * | closed | ArrowDown, ArrowUp, Enter,     | open, the keys on the option chosen       |
 * |        | Space, Alt+ArrowDown           |                                           |
 * | closed | Home / End                     | open, the keys on the first / last        |
 * | any    | a character, nothing typed     | open, the keys on the next option after   |
 * |        | before                         | `at` that starts with it, round           |
 * | any    | a character after others       | open, the keys on the first option from   |
 * |        | typed within the pause         | `at` on, round, that starts with all of   |
 * |        |                                | them                                      |
 * | any    | the same character again and   | the next option after `at` starting with  |
 * |        | again                          | it, round                                 |
 * | any    | Space after others typed       | a character of what is typed, as an       |
 * |        |                                | option may have a space in its text       |
 * | any    | characters no option starts    | stay, what was typed kept                 |
 * |        | with                           |                                           |
 * | closed | any other                      | none                                      |
 * | any    | the list has no option         | none                                      |
 * | open   | ArrowDown / ArrowUp            | next / previous; stay at the last / first |
 * | open   | PageDown / PageUp              | ten on / back, at most to the last /      |
 * |        |                                | first                                     |
 * | open   | Home / End                     | first / last                              |
 * | open   | Enter, Space, Alt+ArrowUp      | choose the option, close                  |
 * | open   | Tab, Shift+Tab                 | choose the option, close, the focus moves |
 * |        |                                | on                                        |
 * | open   | Escape                         | close, nothing chosen                     |
 * | open   | ArrowLeft, ArrowRight, any     | stay                                      |
 * |        | other without a modifier       |                                           |
 * | any    | with Ctrl or Command, or Alt   | none: the keys of the window              |
 * |        | with another than an arrow     |                                           |
 * | any    | `at` outside the options       | taken as the nearest one                  |
 */
export function selectKey(
  pressed: KeyPress,
  state: SelectState,
  labels: readonly string[],
): SelectOutcome {
  const count = labels.length;
  if (pressed.ctrlKey || pressed.metaKey || count === 0) {
    return { kind: 'none' };
  }
  const { key } = pressed;
  const last = count - 1;
  const at = Math.min(Math.max(state.at, 0), last);
  if (pressed.altKey) {
    if (!state.open && key === KEY.ArrowDown) {
      return { kind: 'move', at };
    }
    return state.open && key === KEY.ArrowUp
      ? { kind: 'choose', at, onward: false }
      : { kind: 'none' };
  }
  const typing = key.length === 1 && (key !== KEY.Space || state.typed !== '');
  if (typing) {
    return typedTo(`${state.typed}${key}`, at, labels);
  }
  if (!state.open) {
    switch (key) {
      case KEY.ArrowDown:
      case KEY.ArrowUp:
      case KEY.Enter:
      case KEY.Space:
        return { kind: 'move', at };
      case KEY.Home:
        return { kind: 'move', at: 0 };
      case KEY.End:
        return { kind: 'move', at: last };
      default:
        return { kind: 'none' };
    }
  }
  switch (key) {
    case KEY.ArrowDown:
      return { kind: 'move', at: Math.min(at + 1, last) };
    case KEY.ArrowUp:
      return { kind: 'move', at: Math.max(at - 1, 0) };
    case KEY.PageDown:
      return { kind: 'move', at: Math.min(at + PAGE_STEP, last) };
    case KEY.PageUp:
      return { kind: 'move', at: Math.max(at - PAGE_STEP, 0) };
    case KEY.Home:
      return { kind: 'move', at: 0 };
    case KEY.End:
      return { kind: 'move', at: last };
    case KEY.Enter:
    case KEY.Space:
      return { kind: 'choose', at, onward: false };
    case KEY.Tab:
      return { kind: 'choose', at, onward: true };
    case KEY.Escape:
      return { kind: 'close' };
    default:
      return { kind: 'stay' };
  }
}

/**
 * The option that what was typed leads to. One character, or the same one
 * again and again, goes to the next option after `at` that starts with it;
 * more characters look for the first option from `at` on that starts with
 * all of them, so that typing on keeps to the option found.
 */
function typedTo(typed: string, at: number, labels: readonly string[]): SelectOutcome {
  const wanted = typed.toLocaleLowerCase();
  const first = wanted.charAt(0);
  const again = wanted.replaceAll(first, '') === '';
  const prefix = again ? first : wanted;
  const from = again ? 1 : 0;
  for (let step = from; step < labels.length + from; step += 1) {
    const position = (at + step) % labels.length;
    if (labels[position]?.toLocaleLowerCase().startsWith(prefix) === true) {
      return { kind: 'move', at: position, typed };
    }
  }
  return { kind: 'stay', typed };
}
