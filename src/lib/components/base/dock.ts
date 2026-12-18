// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Two panes in one place (Dock.svelte): the main one, and one beside it on
// any of its four sides, which the user moves by dragging either of them by
// its title row to an edge, or by choosing the edge in the menu of the title
// row. Either folds to a strip at its edge, one at a time. The rules here
// work without the page, so that they are tested on their own.
//
// | What is done                      | What follows                            |
// | --------------------------------- | --------------------------------------- |
// | a pane dragged to an edge         | it stands at that edge, the other at    |
// |                                   | the edge across, taking the rest        |
// | a pane folded                     | it is a strip at its edge; the other    |
// |                                   | opens, if it was the folded one         |
// | a pane opened                     | both stand open                         |

import Minimize2 from '@lucide/svelte/icons/minimize-2';
import type { Attachment } from 'svelte/attachments';

import type { IconDrawing } from './icon.ts';
import type { ScreenBox } from './overlay.ts';
import type { SplitAxis } from './split.ts';

/** An edge of the place, where a pane stands. */
export type DockEdge = 'left' | 'right' | 'top' | 'bottom';

/** The way the two panes stand: side by side (`across`), or one above the other (`down`). */
export type DockAxis = SplitAxis;

/** One of the two panes: the main one, or the one beside it. */
export type DockPane = 'main' | 'aside';

/** Which pane is folded to a strip, if any. */
export type DockFold = 'none' | DockPane;

/** The edges in the order they are offered and in which a tie is settled. */
export const DOCK_EDGES: readonly DockEdge[] = ['left', 'right', 'top', 'bottom'];

/**
 * How far the pointer goes with the button held before a press on a title row
 * counts as a drag, in CSS pixels: a click that trembles moves nothing.
 */
export const DRAG_START_DISTANCE = 6;

const ACROSS: Readonly<Record<DockEdge, DockEdge>> = {
  left: 'right',
  right: 'left',
  top: 'bottom',
  bottom: 'top',
};

/**
 * The way the panes stand where one is at `edge`.
 *
 * | Edge          | Axis     |
 * | ------------- | -------- |
 * | left, right   | across   |
 * | top, bottom   | down     |
 */
export function axisOf(edge: DockEdge): DockAxis {
  return edge === 'left' || edge === 'right' ? 'across' : 'down';
}

/** The edge across from `edge`: left and right, top and bottom. */
export function edgeAcross(edge: DockEdge): DockEdge {
  return ACROSS[edge];
}

/**
 * The edge a pane stands at, where the one beside stands at `place`.
 *
 * | Pane   | Place  | Edge   |
 * | ------ | ------ | ------ |
 * | aside  | right  | right  |
 * | main   | right  | left   |
 * | main   | top    | bottom |
 */
export function edgeOf(pane: DockPane, place: DockEdge): DockEdge {
  return pane === 'aside' ? place : edgeAcross(place);
}

/**
 * Where the pane beside stands once `pane` is taken to `edge`.
 *
 * | Pane   | Edge   | Place of the pane beside |
 * | ------ | ------ | ------------------------ |
 * | aside  | top    | top                      |
 * | main   | top    | bottom                   |
 * | main   | left   | right                    |
 */
export function placeFor(pane: DockPane, edge: DockEdge): DockEdge {
  return pane === 'aside' ? edge : edgeAcross(edge);
}

/**
 * Whether the pane beside comes first, as the screen shows them and the keys
 * go through them: where it stands left or above.
 */
export function asideFirst(place: DockEdge): boolean {
  return place === 'left' || place === 'top';
}

/**
 * Which pane stands folded, from what is kept (`saved`), whether the owner
 * gives a pane beside, whether both find room open, and what the user
 * folded or opened while they did not (`forced`, held for as long only):
 * whoever wrote what is kept, the dock shows what can stand.
 *
 * | Kept  | A pane beside | Both fit | Forced | Folded                         |
 * | ----- | ------------- | -------- | ------ | ------------------------------ |
 * | any   | no            | any      | any    | none: the main one stands      |
 * |       |               |          |        | alone                          |
 * | none  | yes           | yes      | any    | none: with room, what is kept  |
 * | main  | yes           | yes      | any    | main                           |
 * | aside | yes           | yes      | any    | aside                          |
 * | any   | yes           | no       | main   | main: as the user chose        |
 * | any   | yes           | no       | aside  | aside                          |
 * | none  | yes           | no       | none   | aside: it gives way to a strip |
 * |       |               |          |        | and opens again with the room  |
 * | main  | yes           | no       | none   | main                           |
 * | aside | yes           | no       | none   | aside                          |
 */
export function effectiveFold(
  saved: DockFold,
  asideGiven: boolean,
  fits: boolean,
  forced: DockFold = 'none',
): DockFold {
  if (!asideGiven) {
    return 'none';
  }
  if (fits) {
    return saved;
  }
  if (forced !== 'none') {
    return forced;
  }
  return saved === 'none' ? 'aside' : saved;
}

/**
 * What a dock holds of the folding: what the user folded with room for both
 * (`kept`, which is reported and starts the next draft), and what the user
 * folded or opened without (`forced`, held only until there is room).
 */
export interface FoldState {
  readonly kept: DockFold;
  readonly forced: DockFold;
}

/** What changes the folding. */
export type FoldEvent =
  /** The user folds or opens a pane, by its title row, its strip or a key. */
  | { readonly kind: 'fold' | 'open'; readonly pane: DockPane }
  /** The owner takes the pane beside away, as Ctrl+B hides the PDF. */
  | { readonly kind: 'hide' }
  /** Both find room again, as the window is made larger. */
  | { readonly kind: 'room' };

const OTHER: Readonly<Record<DockPane, DockPane>> = { main: 'aside', aside: 'main' };

/**
 * The folding after `event`, `fits` telling whether both find room open and
 * `asideGiven` whether the owner gives a pane beside. What stands folded
 * follows from it (`effectiveFold`). Nothing that only the room forced is
 * ever kept, and no fold kept from before comes back unasked.
 *
 * | Event          | Both fit | Before (kept, forced)  | After (kept, forced)     |
 * | -------------- | -------- | ---------------------- | ------------------------ |
 * | fold P         | yes      | any                    | P, none                  |
 * | fold P         | no       | kept P                 | P, P                     |
 * | fold P         | no       | kept none or the other | none, P: the other's     |
 * |                |          |                        | fold would come back     |
 * |                |          |                        | with the room            |
 * | open P         | yes      | kept P                 | none, none               |
 * | open P         | yes      | kept none or the other | as before, forced none   |
 * | open P, shown  | no       | any                    | none, the other: it      |
 * | folded         |          |                        | folds in P's place, for  |
 * |                |          |                        | as long as room lacks    |
 * | open P, shown  | no       | kept P (unseen, the    | none, as before          |
 * | open           |          | other hidden)          |                          |
 * | open P, shown  | no       | otherwise              | as before                |
 * | open           |          |                        |                          |
 * | hide           | any      | kept main              | none, none: the main one |
 * |                |          |                        | alone stands open, and   |
 * |                |          |                        | stays so as the other    |
 * |                |          |                        | comes back               |
 * | hide           | any      | otherwise              | as before, forced none   |
 * | room           | yes      | any                    | as before, forced none   |
 */
export function foldStep(
  state: FoldState,
  event: FoldEvent,
  fits: boolean,
  asideGiven: boolean,
): FoldState {
  switch (event.kind) {
    case 'hide':
      return { kept: state.kept === 'main' ? 'none' : state.kept, forced: 'none' };
    case 'room':
      return { kept: state.kept, forced: 'none' };
    case 'fold':
      if (fits) {
        return { kept: event.pane, forced: 'none' };
      }
      return { kept: state.kept === event.pane ? event.pane : 'none', forced: event.pane };
    case 'open': {
      if (fits) {
        return { kept: state.kept === event.pane ? 'none' : state.kept, forced: 'none' };
      }
      const folded = effectiveFold(state.kept, asideGiven, fits, state.forced);
      if (folded === event.pane) {
        return { kept: 'none', forced: OTHER[event.pane] };
      }
      return state.kept === event.pane ? { kept: 'none', forced: state.forced } : state;
    }
  }
}

/**
 * Whether the pointer has gone far enough from where it was pressed for a
 * drag, `dx` and `dy` from there in CSS pixels.
 *
 * | dx, dy     | A drag |
 * | ---------- | ------ |
 * | 0, 0       | no     |
 * | 3, 4       | no: 5  |
 * | 6, 0       | yes    |
 * | -6, 0      | yes    |
 * | NaN, 10    | no     |
 */
export function dragStarted(dx: number, dy: number): boolean {
  return Math.hypot(dx, dy) >= DRAG_START_DISTANCE;
}

/**
 * How near an edge the pointer must be for a pane to go there, as a share of
 * the side it runs along: the middle between is neutral, and a pane let go
 * there stays where it was.
 */
export const DOCK_EDGE_REACH = 0.25;

function within(x: number, y: number, box: ScreenBox): boolean {
  return x >= box.left && x <= box.left + box.width && y >= box.top && y <= box.top + box.height;
}

/**
 * The edge of `box` a pane dragged to `x`, `y` goes to: the nearest, where
 * the pointer is within `DOCK_EDGE_REACH` of it. None in the middle, and none
 * while the pointer is still over `start`, the title row it was taken by, so
 * that a short pull moves nothing.
 *
 * | Pointer (box 0, 0, 1000 × 600)        | Edge                              |
 * | ------------------------------------- | --------------------------------- |
 * | 100, 300                              | left                              |
 * | 900, 300                              | right                             |
 * | 500, 50                               | top                               |
 * | 500, 560                              | bottom                            |
 * | 50, 30: 5 % from left and top         | left: a tie goes to the first of  |
 * |                                       | `DOCK_EDGES`                      |
 * | 250, 300: 25 % from the left          | left                              |
 * | 300, 300: 30 % from the left          | none: the middle                  |
 * | 500, 300                              | none: the middle                  |
 * | -20, 300                              | left                              |
 * | 100, 20, a title row 0, 0, 500 × 33   | none: still over the title row    |
 * | 600, 20, the same title row           | top                               |
 * | 500, 300 in a box 0 × 0               | none: no place to drop to         |
 * | NaN, 300                              | none                              |
 */
export function edgeAt(
  x: number,
  y: number,
  box: ScreenBox,
  start?: ScreenBox,
): DockEdge | undefined {
  if (!(box.width > 0 && box.height > 0) || !Number.isFinite(x) || !Number.isFinite(y)) {
    return undefined;
  }
  if (start !== undefined && within(x, y, start)) {
    return undefined;
  }
  // As a share of the side it runs along, so that a wide place does not
  // draw everything to its top and bottom.
  const distance: Readonly<Record<DockEdge, number>> = {
    left: (x - box.left) / box.width,
    right: (box.left + box.width - x) / box.width,
    top: (y - box.top) / box.height,
    bottom: (box.top + box.height - y) / box.height,
  };
  let nearest: DockEdge = 'left';
  for (const edge of DOCK_EDGES) {
    if (distance[edge] < distance[nearest]) {
      nearest = edge;
    }
  }
  return distance[nearest] <= DOCK_EDGE_REACH ? nearest : undefined;
}

/**
 * Where a pane would stand at `edge` of `box`, taking `share` of the length
 * the gutter leaves: what the preview of a drop shows.
 *
 * | Box 0, 0, 1007 × 600, gutter 7 | Share | Preview              |
 * | ------------------------------ | ----- | -------------------- |
 * | left                           | 0.5   | 0, 0, 500 × 600      |
 * | right                          | 0.4   | 607, 0, 400 × 600    |
 * | top (box 0, 0, 1000 × 607)     | 0.5   | 0, 0, 1000 × 300     |
 * | bottom (the same)              | 0.2   | 0, 487, 1000 × 120   |
 * | left                           | 1.5   | as with 1            |
 * | left                           | NaN   | as with 0.5          |
 * | any, a box narrower than the gutter | any | a length of 0    |
 */
export function dropBox(box: ScreenBox, edge: DockEdge, share: number, gutter: number): ScreenBox {
  const held = Number.isFinite(share) ? Math.min(1, Math.max(0, share)) : 1 / 2;
  const across = axisOf(edge) === 'across';
  const whole = across ? box.width : box.height;
  const length = Math.max(0, whole - gutter) * held;
  const start =
    edge === 'right'
      ? box.left + box.width - length
      : edge === 'bottom'
        ? box.top + box.height - length
        : across
          ? box.left
          : box.top;
  return across
    ? { left: start, top: box.top, width: length, height: box.height }
    : { left: box.left, top: start, width: box.width, height: length };
}

/**
 * What a pane is told of its place, to draw its title row by: the handle it
 * is dragged by, where it stands, and what moves and folds it.
 */
export interface DockedPane {
  /**
   * Whether it can be moved and folded: only while the other pane stands
   * beside it. Its title row offers neither otherwise.
   */
  readonly movable: boolean;
  /** What takes the pane along when its title row is dragged. */
  readonly grab: Attachment<HTMLElement>;
  /** Whether it is being dragged. */
  readonly dragging: boolean;
  /** The edge it stands at. */
  readonly edge: DockEdge;
  /** Takes it to `edge`, the other pane to the edge across. */
  readonly moveTo: (edge: DockEdge) => void;
  /** Folds it to a strip at its edge. */
  readonly fold: () => void;
}

/** The icon of what folds a pane: two arrows drawing it in, at every edge. */
export const FOLD_ICON: IconDrawing = Minimize2;
