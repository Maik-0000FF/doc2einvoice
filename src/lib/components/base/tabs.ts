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
 * | ArrowUp, ArrowDown     | none                             |
 * | with Ctrl/Command/Alt/Shift | none: the keys of the window |
 * | any, no tab (count 0)  | none                             |
 * | any, `at` outside      | none                             |
 */
export function tabKey(pressed: KeyPress, at: number, count: number): number | undefined {
  if (pressed.ctrlKey || pressed.metaKey || pressed.altKey || pressed.shiftKey) {
    return undefined;
  }
  if (at < 0 || at >= count) {
    return undefined;
  }
  const last = count - 1;
  switch (pressed.key) {
    case 'ArrowRight':
      return at === last ? 0 : at + 1;
    case 'ArrowLeft':
      return at === 0 ? last : at - 1;
    case 'Home':
      return 0;
    case 'End':
      return last;
    default:
      return undefined;
  }
}
