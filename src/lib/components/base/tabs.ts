// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What a key does to a row of tabs (Ribbon.svelte), after the ARIA pattern
// "tabs" with automatic activation: the tab the keys go to is chosen at once.

import type { KeyPress } from './actions.ts';
import { KEY } from './keys.ts';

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
  const forward = vertical ? KEY.ArrowDown : KEY.ArrowRight;
  const backward = vertical ? KEY.ArrowUp : KEY.ArrowLeft;
  switch (pressed.key) {
    case forward:
      return at === last ? 0 : at + 1;
    case backward:
      return at === 0 ? last : at - 1;
    case KEY.Home:
      return 0;
    case KEY.End:
      return last;
    default:
      return undefined;
  }
}

/** Which tabs of a row stand in it: from `first`, `count` of them. */
export interface TabWindow {
  readonly first: number;
  readonly count: number;
}

/**
 * The tabs a row shows in `room`, given the width each takes: all where they
 * fit; else as many as fit beside the button that lists the others
 * (`more`), always with the tab on, and as many before it as fit, then after
 * it, as tabs before the one on are what was open longer.
 *
 * | Tabs                                     | Shown                          |
 * | ---------------------------------------- | ------------------------------ |
 * | none                                     | none                           |
 * | all fit                                  | all                            |
 * | not all fit                              | a run with the one on, leaving |
 * |                                          | room for the button            |
 * | the one on alone wider than the room     | the one on alone               |
 */
export function tabWindow(
  widths: readonly number[],
  on: number,
  room: number,
  more: number,
): TabWindow {
  const count = widths.length;
  const total = widths.reduce((sum, width) => sum + width, 0);
  if (count === 0 || total <= room) {
    return { first: 0, count };
  }
  const at = Math.min(Math.max(on, 0), count - 1);
  const left = room - more;
  let first = at;
  let last = at;
  let used = widths[at] ?? 0;
  const fits = (index: number): boolean => used + (widths[index] ?? 0) <= left;
  while (first > 0 && fits(first - 1)) {
    first -= 1;
    used += widths[first] ?? 0;
  }
  while (last < count - 1 && fits(last + 1)) {
    last += 1;
    used += widths[last] ?? 0;
  }
  return { first, count: last - first + 1 };
}

/**
 * The place among the tabs shown for a tab dragged so that its left edge
 * stands at `left`: the place whose left edge is nearest, the others keeping
 * their order. `lefts` are the left edges the places have once the dragged
 * tab is taken out, with the end of the last as one more place.
 *
 * | Left edge of the dragged tab             | Place                          |
 * | ---------------------------------------- | ------------------------------ |
 * | before the first                         | the first                      |
 * | nearest the edge of a place              | that place                     |
 * | past the end of the last                 | after the last                 |
 */
export function dropPlace(left: number, lefts: readonly number[]): number {
  let best = 0;
  let distance = Number.POSITIVE_INFINITY;
  lefts.forEach((edge, place) => {
    const off = Math.abs(left - edge);
    if (off < distance) {
      best = place;
      distance = off;
    }
  });
  return best;
}
