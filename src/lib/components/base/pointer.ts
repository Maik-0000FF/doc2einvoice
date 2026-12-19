// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The buttons of a pointer, as `PointerEvent.button` and `MouseEvent.button`
// count them: what drags, pages and clicks, and what asks for a context menu;
// and how its events count the buttons held and the presses in a row.

/** The main button, usually the left: it drags, pages and clicks. */
export const MAIN_BUTTON = 0;

/** The middle button, usually the wheel pressed: it moves the pages of a PDF. */
export const MIDDLE_BUTTON = 1;

/** The secondary button, usually the right: it asks for a context menu. */
export const SECONDARY_BUTTON = 2;

/** No button held, as `MouseEvent.buttons` counts them. */
export const NO_BUTTON_HELD = 0;

/** The main button among those held, as `MouseEvent.buttons` counts them. */
export const MAIN_BUTTON_HELD = 1;

/** The secondary button among those held. */
export const SECONDARY_BUTTON_HELD = 2;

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
