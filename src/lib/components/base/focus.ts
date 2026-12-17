// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What the focus did after it left a part of the window for no element: a
// click where nothing takes it, or a switch to another window. Only the first
// leaves the part; after the second the focus comes back to where it was.
// Which it was shows once the focus has settled.

/**
 * Calls `left` once the focus has settled, if it left `region` within the
 * window.
 *
 * | Once settled, the focus is ...        | `left`     |
 * | ------------------------------------- | ---------- |
 * | in the window, outside the region     | called     |
 * | in the window, back in the region     | not called |
 * | in another window                     | not called |
 * | the region is gone                    | called, if the window has the focus |
 */
export function whenFocusLeft(region: () => Element | undefined, left: () => void): void {
  setTimeout(() => {
    const away = !document.hasFocus();
    const back = region()?.contains(document.activeElement) === true;
    if (!away && !back) {
      left();
    }
  });
}

/**
 * Calls `left` with the element the focus went to, if it went out of
 * `region`, the moment a `focusout` in it says so; where it went to no
 * element, once it has settled (`whenFocusLeft`).
 *
 * | The focus went to ...                | `left`                         |
 * | ------------------------------------ | ------------------------------ |
 * | an element in the region             | not called                     |
 * | an element outside the region        | called with it, at once        |
 * | no element                           | as `whenFocusLeft`, with none  |
 */
export function whenFocusLeaves(
  event: FocusEvent,
  region: () => Element | undefined,
  left: (movedTo: Element | null) => void,
): void {
  const next = event.relatedTarget;
  if (next === null) {
    whenFocusLeft(region, () => {
      left(null);
    });
  } else if (!(next instanceof Element && region()?.contains(next) === true)) {
    left(next instanceof Element ? next : null);
  }
}

/**
 * What the root of the page carries while the keyboard was used last, not
 * the pointer. The styles draw the focus of the keyboard by it as well as by
 * `:focus-visible` (base.css, states.css): an engine decides for itself when
 * a focus counts as one of the keyboard, and one draws none where the keys
 * move it by a script after a click.
 */
export const KEYBOARD_ATTRIBUTE = 'data-keyboard';

/**
 * Keeps `KEYBOARD_ATTRIBUTE` on `root` from a key pressed until a pointer is
 * pressed. Returns what stops it.
 *
 * | What happens                    | `root` carries the attribute |
 * | ------------------------------- | ---------------------------- |
 * | at the start                    | no                           |
 * | a key pressed, a modifier too   | yes                          |
 * | a pointer pressed               | no                           |
 * | a key, then a pointer, then a   | yes                          |
 * | key                             |                              |
 * | stopped                         | no, and nothing changes it   |
 */
export function followKeyboard(root: HTMLElement = document.documentElement): () => void {
  const keys = (): void => {
    root.setAttribute(KEYBOARD_ATTRIBUTE, '');
  };
  const pointer = (): void => {
    root.removeAttribute(KEYBOARD_ATTRIBUTE);
  };
  // Seen first, before what is pressed acts and moves the focus.
  window.addEventListener('keydown', keys, { capture: true });
  window.addEventListener('pointerdown', pointer, { capture: true });
  return () => {
    window.removeEventListener('keydown', keys, { capture: true });
    window.removeEventListener('pointerdown', pointer, { capture: true });
    pointer();
  };
}

/** Whether the keyboard was used last, not the pointer (`followKeyboard`). */
export function keyboardInUse(): boolean {
  return document.documentElement.hasAttribute(KEYBOARD_ATTRIBUTE);
}

/** What marks the part of the window that takes the focus when a control goes. */
const FOCUS_TARGET = '[data-focus-target]';

/**
 * Gives the focus to the part of the window that takes it when the control
 * that held it goes: the one around an element, else the first there is.
 */
export function focusWindowPart(within?: Element): void {
  const part =
    within?.closest<HTMLElement>(FOCUS_TARGET) ?? document.querySelector<HTMLElement>(FOCUS_TARGET);
  part?.focus();
}
