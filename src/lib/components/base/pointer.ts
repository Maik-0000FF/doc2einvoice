// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The buttons of a pointer, as `PointerEvent.button` and `MouseEvent.button`
// count them: what drags, pages and clicks, and what asks for a context menu.

/** The main button, usually the left: it drags, pages and clicks. */
export const MAIN_BUTTON = 0;

/** The secondary button, usually the right: it asks for a context menu. */
export const SECONDARY_BUTTON = 2;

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
