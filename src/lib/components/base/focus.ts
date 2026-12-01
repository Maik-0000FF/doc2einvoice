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
