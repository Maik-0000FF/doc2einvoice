// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Where the thumb of a slider stands (Slider.svelte), and what the keys and
// the pointer make of it, after the ARIA pattern "slider".

import type { KeyPress } from './actions.ts';
import { KEY } from './keys.ts';

/** The values a slider goes through, from the least to the most in whole steps. */
export interface SliderRange {
  readonly least: number;
  readonly most: number;
  readonly step: number;
}

/** How many steps a page goes. */
export const PAGE_STEPS = 5;

/**
 * A value as the slider can stand on: on a step, within its range; one that
 * is no number stands at the least.
 *
 * | Value (3 to 30, step 1) | Stands at |
 * | ----------------------- | --------- |
 * | 6                       | 6         |
 * | 6.4                     | 6         |
 * | 1, 99                   | 3, 30     |
 * | NaN                     | 3         |
 */
export function onStep(value: number, { least, most, step }: SliderRange): number {
  if (!Number.isFinite(value)) {
    return least;
  }
  const stepped = least + Math.round((value - least) / step) * step;
  return Math.min(most, Math.max(least, stepped));
}

/** How far along a value stands, from 0 to 1; 0 in a range of one value. */
export function shareOf(value: number, { least, most }: SliderRange): number {
  return most > least ? (value - least) / (most - least) : 0;
}

/**
 * The value under the pointer, along the track from its left edge.
 *
 * | Pointer (track from 100, 270 wide, 3 to 30) | Value |
 * | ------------------------------------------- | ----- |
 * | 100                                         | 3     |
 * | 130                                         | 6     |
 * | 50, 500 (beyond the track)                  | 3, 30 |
 * | on a track without a width                  | 3     |
 */
export function valueAt(
  pointerX: number,
  track: { readonly left: number; readonly width: number },
  range: SliderRange,
): number {
  const share = track.width > 0 ? (pointerX - track.left) / track.width : 0;
  return onStep(range.least + share * (range.most - range.least), range);
}

/**
 * The value a key goes to, or none: the key is left alone.
 *
 * | Key                              | Goes to                  |
 * | -------------------------------- | ------------------------ |
 * | ArrowRight, ArrowUp              | a step more              |
 * | ArrowLeft, ArrowDown             | a step less              |
 * | PageUp, PageDown                 | `PAGE_STEPS` more, less  |
 * | Home, End                        | the least, the most      |
 * | beyond the range                 | stays at its end         |
 * | any other, or with Ctrl, Command, | none                    |
 * | Alt or Shift                     |                          |
 */
export function valueOfKey(
  pressed: KeyPress,
  value: number,
  range: SliderRange,
): number | undefined {
  if (pressed.ctrlKey || pressed.metaKey || pressed.altKey || pressed.shiftKey) {
    return undefined;
  }
  const by = (steps: number): number => onStep(value + steps * range.step, range);
  switch (pressed.key) {
    case KEY.ArrowRight:
    case KEY.ArrowUp:
      return by(1);
    case KEY.ArrowLeft:
    case KEY.ArrowDown:
      return by(-1);
    case KEY.PageUp:
      return by(PAGE_STEPS);
    case KEY.PageDown:
      return by(-PAGE_STEPS);
    case KEY.Home:
      return range.least;
    case KEY.End:
      return range.most;
    default:
      return undefined;
  }
}
