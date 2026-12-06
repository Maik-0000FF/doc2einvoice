// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// How a dialog grows and shrinks while an edge or a corner of it is dragged.
// The dialog stays in the middle of the window, so that it grows on both
// sides alike: the edge dragged follows the pointer, the one across from it
// moves as far the other way.
//
// | Dragged                                  | Size                            |
// | ---------------------------------------- | ------------------------------- |
// | the right edge 10 px out                 | 20 px wider, as high            |
// | the left edge 10 px out (to the left)    | 20 px wider, as high            |
// | the right edge 10 px in                  | 20 px narrower                  |
// | the bottom edge 10 px down               | 20 px higher, as wide           |
// | the top edge 10 px up                    | 20 px higher                    |
// | a corner out on both axes                | wider and higher                |
// | an edge along itself (right edge, up)    | unchanged                       |
// | in below the least size                  | the least size on that axis     |
// | the size at the start below the least,   | the least size: it never goes   |
// | as in a low window                       | below it                        |
// | fractions of a pixel                     | whole pixels                    |

/** A size in CSS pixels. */
export interface DialogSize {
  readonly width: number;
  readonly height: number;
}

/**
 * An edge or a corner that can be dragged: which way it moves its axes. -1
 * for the left or the top edge, 1 for the right or the bottom one, 0 for an
 * axis it does not move.
 */
export interface Grip {
  readonly name: string;
  readonly x: -1 | 0 | 1;
  readonly y: -1 | 0 | 1;
}

/** The edges and corners of a dialog, named as the compass names them. */
export const GRIPS: readonly Grip[] = [
  { name: 'n', x: 0, y: -1 },
  { name: 'e', x: 1, y: 0 },
  { name: 's', x: 0, y: 1 },
  { name: 'w', x: -1, y: 0 },
  { name: 'ne', x: 1, y: -1 },
  { name: 'se', x: 1, y: 1 },
  { name: 'sw', x: -1, y: 1 },
  { name: 'nw', x: -1, y: -1 },
];

/** The edges both move, as the dialog stays in the middle. */
const SIDES_MOVED = 2;

/** The size a dialog takes as `grip` is dragged from `from` to `to`. */
export function sizeAt(
  start: DialogSize,
  grip: Grip,
  from: { readonly x: number; readonly y: number },
  to: { readonly x: number; readonly y: number },
  least: DialogSize,
): DialogSize {
  return {
    width: Math.max(least.width, Math.round(start.width + grip.x * SIDES_MOVED * (to.x - from.x))),
    height: Math.max(
      least.height,
      Math.round(start.height + grip.y * SIDES_MOVED * (to.y - from.y)),
    ),
  };
}
