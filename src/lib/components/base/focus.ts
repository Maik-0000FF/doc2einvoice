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
