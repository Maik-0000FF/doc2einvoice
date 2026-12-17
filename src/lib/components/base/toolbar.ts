// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Where the arrow keys move the focus in a toolbar (Toolbar.svelte): one
// control of the toolbar is in the tab order, the arrows go from control to
// control, and a field keeps the keys it needs itself.

import type { KeyPress } from './actions.ts';
import { SELECT_ATTRIBUTE } from './select.ts';
import { KEY } from './keys.ts';

/** What kind of control has the focus: a field keeps some keys. */
export type ToolbarControl = 'button' | 'select' | 'text';

/** Where the caret of a text field stands. */
export interface Caret {
  /** The caret stands before the first character, nothing selected. */
  readonly atStart: boolean;
  /** The caret stands after the last character, nothing selected. */
  readonly atEnd: boolean;
}

/** Where the focus stands: which of how many controls, of what kind. */
export interface ToolbarFocus {
  /** The position of the control with the focus, -1 if none of the toolbar has it. */
  readonly at: number;
  readonly count: number;
  readonly control: ToolbarControl;
  /** Where the caret stands, for a text field. */
  readonly caret?: Caret | undefined;
}

const NOWHERE = { atStart: false, atEnd: false } as const satisfies Caret;

/**
 * The control the focus moves to, or none: the key is left to the control
 * or the window then. Disabled controls are not counted; the toolbar leaves
 * them out before it asks.
 *
 * | Control | Key                        | Caret           | Moves to          |
 * | ------- | -------------------------- | --------------- | ----------------- |
 * | button  | ArrowRight                 | -               | next, none at end |
 * | button  | ArrowLeft                  | -               | previous, none at 0 |
 * | button  | Home / End                 | -               | first / last      |
 * | button  | ArrowUp / ArrowDown        | -               | none              |
 * | select  | ArrowRight / ArrowLeft     | -               | next / previous   |
 * | select  | ArrowUp, ArrowDown, Home, End | -            | none: the choice  |
 * | text    | ArrowLeft                  | at start        | previous          |
 * | text    | ArrowRight                 | at end          | next              |
 * | text    | ArrowLeft / ArrowRight     | inside or range | none: the caret   |
 * | text    | Home, End, ArrowUp/Down    | any             | none: the caret   |
 * | any     | arrow with Ctrl/Alt/Shift/Meta | any         | none: the window  |
 * | any     | Tab, a letter              | any             | none              |
 * | any     | any, focus outside (at -1) | any             | none              |
 * | any     | any, no control (count 0)  | any             | none              |
 */
export function toolbarMove(pressed: KeyPress, focus: ToolbarFocus): number | undefined {
  const { at, count, control } = focus;
  if (at < 0 || at >= count) {
    return undefined;
  }
  if (pressed.ctrlKey || pressed.metaKey || pressed.altKey || pressed.shiftKey) {
    return undefined;
  }
  const caret = focus.caret ?? NOWHERE;
  const last = count - 1;
  const previous = at > 0 ? at - 1 : undefined;
  const next = at < last ? at + 1 : undefined;
  switch (pressed.key) {
    case KEY.ArrowLeft:
      return control === 'text' && !caret.atStart ? undefined : previous;
    case KEY.ArrowRight:
      return control === 'text' && !caret.atEnd ? undefined : next;
    case KEY.Home:
      return control === 'button' ? 0 : undefined;
    case KEY.End:
      return control === 'button' ? last : undefined;
    default:
      return undefined;
  }
}

/** What kind of control an element of a toolbar is. */
export function controlOf(element: Element): ToolbarControl {
  if (element.hasAttribute(SELECT_ATTRIBUTE)) {
    return 'select';
  }
  if (element instanceof HTMLInputElement) {
    return 'text';
  }
  return 'button';
}

/** Where the caret of a text field stands; a selected range stands at neither end. */
export function caretOf(field: HTMLInputElement): Caret {
  const { selectionStart, selectionEnd, value } = field;
  if (selectionStart === null || selectionEnd === null || selectionStart !== selectionEnd) {
    return NOWHERE;
  }
  return { atStart: selectionStart === 0, atEnd: selectionEnd === value.length };
}

/**
 * What a part of a toolbar carries while it is not shown for want of room:
 * its controls are none the keys go to.
 */
export const AWAY_ATTRIBUTE = 'data-away';

/** The controls of a toolbar, in their order, disabled or not. */
export const TOOLBAR_CONTROLS = 'button, select, input';
