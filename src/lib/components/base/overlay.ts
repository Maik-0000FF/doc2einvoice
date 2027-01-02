// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What lies over the content (Overlay.svelte): where it stands beside the
// element it belongs to, and what closes it. Menu, hint and help popover all
// take both from here, so that each is solved once.

import { KEY } from './keys.ts';

/** A box on the screen, in CSS pixels from the top left of the window. */
export interface ScreenBox {
  readonly left: number;
  readonly top: number;
  readonly width: number;
  readonly height: number;
}

/** A width and a height, in CSS pixels. */
export interface Size {
  readonly width: number;
  readonly height: number;
}

/**
 * Which edge of its anchor an overlay keeps to: the start, opening towards
 * the end; the end, opening back towards the row, as at the end of a row;
 * or a point, as where the pointer is on a wide row.
 */
export type Align = 'start' | 'end' | { readonly at: number };

/** Where an overlay stands in the window, how high it may be, and whether above its anchor. */
export interface Placed {
  readonly left: number;
  readonly top: number;
  /** Its own height where it fits; else the room on its side, and it scrolls within. */
  readonly height: number;
  readonly above: boolean;
}

/**
 * Where an overlay of the given size stands for its anchor, in a window of
 * the given size, `gap` apart from the anchor: below it where it fits, else
 * above it where it fits, else on the side with more room, as high as that
 * room and no higher, so that no part of it lies outside the window; from
 * the edge it keeps to, moved left as far as it would reach past the right
 * edge of the window, never past its left edge.
 *
 * | Anchor (left, top, w × h) | Overlay (w × h) | Align  | Window    | At (left, top), height              | Above |
 * | ------------------------- | --------------- | ------ | --------- | ----------------------------------- | ----- |
 * | 10, 100, 50 × 20          | 100 × 40        | start  | 800 × 600 | 10, 124, 40                         | no    |
 * | 10, 540, 50 × 20          | 100 × 40        | start  | 800 × 600 | 10, 496, 40                         | yes   |
 * | 10, 20, 50 × 20           | 100 × 700       | start  | 800 × 600 | 10, 44, 556: fits nowhere, more room below, cut to it | no |
 * | 10, 560, 50 × 20          | 100 × 700       | start  | 800 × 600 | 10, 0, 556: fits nowhere, more room above, cut to it  | yes |
 * | 10, 290, 50 × 20          | 100 × 400       | start  | 800 × 600 | 10, 314, 286: equal room, below     | no    |
 * | 10, 700, 50 × 20 (beyond) | 100 × 40        | start  | 800 × 600 | 10, 656, 40: follows its anchor out | yes   |
 * | 10, 0, 50 × 30            | 100 × 40        | start  | 800 × 30  | 10, 34, 0: no room on either side   | no    |
 * | 750, 100, 40 × 20         | 100 × 40        | start  | 800 × 600 | 700, 124, 40: moved left            | no    |
 * | -20, 100, 40 × 20         | 100 × 40        | start  | 800 × 600 | 0, 124, 40: never past the left     | no    |
 * | 10, 100, 40 × 20          | 900 × 40        | start  | 800 × 600 | 0, 124, 40: wider than the window   | no    |
 * | 10, 100, 600 × 20         | 100 × 40        | at 300 | 800 × 600 | 300, 124, 40: at the point          | no    |
 * | 10, 100, 600 × 20         | 100 × 40        | at 750 | 800 × 600 | 700, 124, 40: moved left            | no    |
 * | 600, 100, 40 × 20         | 200 × 40        | end    | 800 × 600 | 440, 124, 40: right edges meet      | no    |
 * | 20, 100, 40 × 20          | 200 × 40        | end    | 800 × 600 | 0, 124, 40: never past the left     | no    |
 */
export function placeOver(
  anchor: ScreenBox,
  overlay: Size,
  gap: number,
  window: Size,
  align: Align = 'start',
): Placed {
  const roomBelow = Math.max(0, window.height - (anchor.top + anchor.height + gap));
  const roomAbove = Math.max(0, anchor.top - gap);
  const fitsBelow = overlay.height <= roomBelow;
  const above = !fitsBelow && (overlay.height <= roomAbove || roomAbove > roomBelow);
  const height = Math.min(overlay.height, above ? roomAbove : roomBelow);
  const top = above ? anchor.top - gap - height : anchor.top + anchor.height + gap;
  const wanted =
    align === 'start'
      ? anchor.left
      : align === 'end'
        ? anchor.left + anchor.width - overlay.width
        : align.at;
  const left = Math.max(0, Math.min(wanted, window.width - overlay.width));
  return { left, top, height, above };
}

/** The side of its anchor an overlay stands at. */
export type Side = 'left' | 'right';

/** The side of an anchor with more room, the right where both have the same. */
export function roomierSide(anchor: ScreenBox, window: Size): Side {
  return anchor.left > window.width - (anchor.left + anchor.width) ? 'left' : 'right';
}

/**
 * Where an overlay of the given size stands beside its anchor, as a submenu
 * beside its entry: at the side it is to go to first, the right unless told,
 * where it fits, else at the other where it fits, else at the side with more
 * room, moved in as far as it would reach past the window; its top at the top
 * of the anchor, moved up as far as it would reach past the bottom of the
 * window, never past its top, and as high as the window and no higher.
 *
 * | Anchor (left, top, w × h) | Overlay (w × h) | Window    | At (left, top), height           |
 * | ------------------------- | --------------- | --------- | -------------------------------- |
 * | 100, 100, 200 × 30        | 150 × 200       | 800 × 600 | 300, 100, 200: on the right      |
 * | 500, 100, 200 × 30        | 150 × 200       | 800 × 600 | 350, 100, 200: on the left       |
 * | 300, 100, 400 × 30        | 350 × 200       | 800 × 600 | 0, 100, 200: fits on neither     |
 * |                           |                 |           | side, more room on the left,     |
 * |                           |                 |           | moved in                         |
 * | 100, 500, 200 × 30        | 150 × 200       | 800 × 600 | 300, 400, 200: moved up, its     |
 * |                           |                 |           | bottom at the window's           |
 * | 300, 100, 200 × 30        | 150 × 200       | 800 × 600 | 150, 100, 200: on the left where |
 * |                           |                 |           | it is to go there first          |
 * | 100, 100, 200 × 30        | 150 × 200       | 800 × 600 | 300, 100, 200: the same, no room |
 * |                           |                 |           | on the left                      |
 * | 100, 100, 200 × 30        | 150 × 700       | 800 × 600 | 300, 0, 600: higher than the     |
 * |                           |                 |           | window, cut to it                |
 */
export function placeBeside(
  anchor: ScreenBox,
  overlay: Size,
  window: Size,
  first: Side = 'right',
): Placed {
  const roomRight = window.width - (anchor.left + anchor.width);
  const roomLeft = anchor.left;
  const fits = { left: overlay.width <= roomLeft, right: overlay.width <= roomRight };
  const right =
    fits.left && fits.right
      ? first === 'right'
      : fits.right || (!fits.left && roomRight >= roomLeft);
  const wanted = right ? anchor.left + anchor.width : anchor.left - overlay.width;
  const left = Math.max(0, Math.min(wanted, window.width - overlay.width));
  const height = Math.min(overlay.height, window.height);
  const top = Math.max(0, Math.min(anchor.top, window.height - height));
  return { left, top, height, above: false };
}

/** What the user scrolls with, as against the program scrolling: the wheel and a swipe. */
export const SCROLLED_BY_USER = ['wheel', 'touchmove'] as const;

/** Why an overlay closes, and whether the focus goes back to where it was opened. */
export interface Closing {
  readonly why: 'beside' | 'blur' | 'focus-left' | 'escape' | 'scrolled' | 'out-of-sight';
  /**
   * The focus goes back to the element that opened it: after Escape, and
   * where it was in the overlay as its anchor went out of sight.
   */
  readonly back: boolean;
}

/**
 * Closes an open overlay when the user turns away from it, and calls
 * `close`. `around` holds both the element that
 * opens the overlay and the overlay itself: what happens inside it keeps
 * the overlay open. One turn can call `close` twice (the window losing the
 * focus also takes it from `around`), so `close` leaves a closed overlay as
 * it is. Returns what stops the watching.
 *
 * | What happens                                   | Closing                     |
 * | ---------------------------------------------- | --------------------------- |
 * | pointer pressed beside `around`                | beside, focus not back      |
 * | pointer pressed inside `around`                | none                        |
 * | the window loses the focus                     | blur, focus not back        |
 * | the focus goes to an element beside `around`   | focus-left, focus not back  |
 * | the focus moves inside `around`                | none                        |
 * | Escape inside, `escape` set, not yet taken     | escape, focus back; the key goes no further |
 * | Escape inside, already taken by a handler      | none                        |
 * | Escape inside, `escape` not set                | none: the owner reads keys itself |
 * | Escape with Ctrl, Command, Alt or Shift        | none                        |
 * | any other key                                  | none                        |
 * | after the returned stop                        | nothing is watched any more |
 */
export function closeOnLeave(
  around: HTMLElement,
  close: (closing: Closing) => void,
  escape: boolean,
): () => void {
  const view = around.ownerDocument.defaultView;
  if (view === null) {
    return () => undefined;
  }
  const onpointerdown = (event: PointerEvent): void => {
    if (!(event.target instanceof Node && around.contains(event.target))) {
      close({ why: 'beside', back: false });
    }
  };
  const onblur = (): void => {
    close({ why: 'blur', back: false });
  };
  const onfocusout = (event: FocusEvent): void => {
    const next = event.relatedTarget;
    if (!(next instanceof Node && around.contains(next))) {
      close({ why: 'focus-left', back: false });
    }
  };
  const onkeydown = (event: KeyboardEvent): void => {
    const plain = !(event.ctrlKey || event.metaKey || event.altKey || event.shiftKey);
    if (escape && plain && event.key === KEY.Escape && !event.defaultPrevented) {
      event.preventDefault();
      event.stopPropagation();
      close({ why: 'escape', back: true });
    }
  };
  view.addEventListener('pointerdown', onpointerdown);
  view.addEventListener('blur', onblur);
  around.addEventListener('focusout', onfocusout);
  around.addEventListener('keydown', onkeydown);
  return () => {
    view.removeEventListener('pointerdown', onpointerdown);
    view.removeEventListener('blur', onblur);
    around.removeEventListener('focusout', onfocusout);
    around.removeEventListener('keydown', onkeydown);
  };
}

/**
 * What an open menu or the open options of a list carry (Overlay.svelte):
 * no hint shows while one is open (Tooltip.svelte), as in common programs,
 * so that none lies over what is being chosen.
 */
export const COVERING_ATTRIBUTE = 'data-covering';

/** Whether a menu or the options of a list are open in the page. */
export function somethingCovers(): boolean {
  return document.querySelector(`[${COVERING_ATTRIBUTE}]`) !== null;
}

/**
 * Whether any part of an anchor is seen: within the window and within each
 * area around it that cuts off what reaches past it (`clips`). An overlay
 * whose anchor is not seen does not stand beside it any more. An anchor
 * without a width or a height is a line or a point, seen where it lies,
 * the edges of an area included: a document without layout gives every box
 * that size, and nothing there is taken for scrolled away.
 *
 * | Anchor (left, top, w × h) | Clips                          | Window    | Seen |
 * | ------------------------- | ------------------------------ | --------- | ---- |
 * | 10, 100, 50 × 20          | none                           | 800 × 600 | yes  |
 * | 10, 100, 50 × 20          | 0, 50, 400 × 300               | 800 × 600 | yes  |
 * | 10, 40, 50 × 20           | 0, 50, 400 × 300: half in it   | 800 × 600 | yes  |
 * | 10, 20, 50 × 20           | 0, 50, 400 × 300: above it     | 800 × 600 | no   |
 * | 10, 30, 50 × 20           | 0, 50, 400 × 300: touches only | 800 × 600 | no   |
 * | 10, 360, 50 × 20          | 0, 50, 400 × 300: below it     | 800 × 600 | no   |
 * | 420, 100, 50 × 20         | 0, 50, 400 × 300: beside it    | 800 × 600 | no   |
 * | 10, 100, 50 × 20          | 0, 0, 800 × 600 and            | 800 × 600 | no   |
 * |                           | 0, 200, 400 × 100: out of the  |           |      |
 * |                           | inner one                      |           |      |
 * | 10, 700, 50 × 20          | none                           | 800 × 600 | no   |
 * | -60, 100, 50 × 20         | none                           | 800 × 600 | no   |
 * | 10, 100, 0 × 0: a point   | 0, 50, 400 × 300               | 800 × 600 | yes  |
 * | 10, 20, 0 × 0: a point    | 0, 50, 400 × 300: above it     | 800 × 600 | no   |
 * | 0, 0, 0 × 0: no layout    | 0, 0, 0 × 0                    | 800 × 600 | yes  |
 */
export function inSight(anchor: ScreenBox, clips: readonly ScreenBox[], window: Size): boolean {
  const view: ScreenBox = { left: 0, top: 0, width: window.width, height: window.height };
  return [view, ...clips].every(
    (clip) =>
      seenAlong(anchor.left, anchor.width, clip.left, clip.width) &&
      seenAlong(anchor.top, anchor.height, clip.top, clip.height),
  );
}

/**
 * Whether a stretch along one axis lies in another, in part: a stretch with
 * a length where they overlap, one without where it lies within, its ends
 * included.
 */
function seenAlong(start: number, length: number, from: number, extent: number): boolean {
  const end = from + extent;
  return length > 0 ? start < end && start + length > from : start >= from && start <= end;
}

/**
 * The inner boxes of the areas around an element that cut off what reaches
 * past them: every element above it whose overflow is not visible, as an
 * area that scrolls, without its border and its bars, up to the first that
 * stands in the window itself (position: fixed), as the box of an overlay
 * does: what lies around that one does not cut off what is in it, as the
 * entry of a submenu in a menu over the status bar.
 *
 * | Above the element                                | Areas that cut     |
 * | ------------------------------------------------ | ------------------ |
 * | none that hides what reaches past it             | none               |
 * | an area that scrolls                             | that one           |
 * | an area that scrolls within one that does        | both               |
 * | a box in the window (fixed) that scrolls, inside | that box alone     |
 * | an area that hides what reaches past it          |                    |
 * | a box in the window that does not scroll, inside | none               |
 * | an area that scrolls                             |                    |
 *
 * An element above that sets transform, filter or contain makes itself the
 * frame a fixed box stands in, and would cut it off after all; no element
 * around an overlay does (Overlay.svelte), so it is left out by decision.
 */
export function clipsAround(element: Element): ScreenBox[] {
  const clips: ScreenBox[] = [];
  for (let at = element.parentElement; at !== null; at = at.parentElement) {
    const { overflowX, overflowY, position } = getComputedStyle(at);
    if (overflowX !== 'visible' || overflowY !== 'visible') {
      // Only what lies within its border and beside its bar is seen.
      const box = at.getBoundingClientRect();
      clips.push({
        left: box.left + at.clientLeft,
        top: box.top + at.clientTop,
        width: at.clientWidth,
        height: at.clientHeight,
      });
    }
    if (position === 'fixed') {
      break;
    }
  }
  return clips;
}

/**
 * Whether the focus goes back without scrolling to where it goes: after the
 * anchor went out of sight as something scrolled, bringing it back into
 * sight would undo that scrolling.
 */
export function backInPlace(closing: Closing): boolean {
  return closing.why === 'out-of-sight';
}

/** Whether a dialog is open: it has the keys of the window to itself. */
export function isDialogOpen(): boolean {
  return document.querySelector('dialog[open]') !== null;
}
