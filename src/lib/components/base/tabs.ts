// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What a key does to a row of tabs (Ribbon.svelte), after the ARIA pattern
// "tabs" with automatic activation: the tab the keys go to is chosen at once.

import type { KeyPress } from './actions.ts';

/**
 * The tab a key chooses, or none: the key is left to the window then.
 *
 * | Key                    | Moves to                         |
 * | ---------------------- | -------------------------------- |
 * | ArrowRight             | next tab, round from the last    |
 * | ArrowLeft              | previous tab, round from the first |
 * | Home / End             | first / last tab                 |
 * | ArrowUp, ArrowDown     | none (row); as left and right    |
 * |                        | in a column (`vertical`)         |
 * | with Ctrl/Command/Alt/Shift | none: the keys of the window |
 * | any, no tab (count 0)  | none                             |
 * | any, `at` outside      | none                             |
 */
export function tabKey(
  pressed: KeyPress,
  at: number,
  count: number,
  vertical = false,
): number | undefined {
  if (pressed.ctrlKey || pressed.metaKey || pressed.altKey || pressed.shiftKey) {
    return undefined;
  }
  if (at < 0 || at >= count) {
    return undefined;
  }
  const last = count - 1;
  const forward = vertical ? 'ArrowDown' : 'ArrowRight';
  const backward = vertical ? 'ArrowUp' : 'ArrowLeft';
  switch (pressed.key) {
    case forward:
      return at === last ? 0 : at + 1;
    case backward:
      return at === 0 ? last : at - 1;
    case 'Home':
      return 0;
    case 'End':
      return last;
    default:
      return undefined;
  }
}
