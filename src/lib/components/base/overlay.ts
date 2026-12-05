// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What lies over the content (Overlay.svelte): where it stands beside the
// element it belongs to, and what closes it. Menu, hint and help popover all
// take both from here, so that each is solved once.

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

/** Why an overlay closes, and whether the focus goes back to where it was opened. */
export interface Closing {
  readonly why: 'beside' | 'blur' | 'focus-left' | 'escape';
  /** The focus goes back to the element that opened it: only after Escape. */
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
 * The focus leaving `around` for no element named is one of several
 * things: the window losing it, which is seen as that first and only then
 * as the window's own event; the focus sent to nothing; the element with
 * the focus taken from the page, as when its list is drawn anew; or the
 * focus sent on to another element in the same turn. Which one is told
 * once the current turn is done, by where the focus stands then; so the
 * overlay is also never closed while the page is being drawn.
 *
 * | What happens                                   | Closing                     |
 * | ---------------------------------------------- | --------------------------- |
 * | pointer pressed beside `around`                | beside, focus not back      |
 * | pointer pressed inside `around`                | none                        |
 * | the window loses the focus                     | blur, focus not back        |
 * | the focus goes to an element beside `around`   | focus-left, focus not back  |
 * | the focus moves inside `around`                | none                        |
 * | the focus leaves for no element named; after   |                             |
 * | the turn:                                      |                             |
 * |   the window has no focus                      | blur, focus not back        |
 * |   the focus is inside `around` again, as     | none                        |
 * |   after its element was drawn anew             |                             |
 * |   the focus is on no element                   | blur, focus not back        |
 * |   the focus is on an element beside `around`   | focus-left, focus not back  |
 * |   the watching was stopped                     | none                        |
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
  let stopped = false;
  // Where the focus stands once the turn of a leave for no element named
  // is done, by the rows "after the turn" of the table above.
  const settle = (): void => {
    const document = around.ownerDocument;
    const active = document.activeElement;
    if (stopped) {
      return;
    }
    if (!document.hasFocus() || active === null || active === document.body) {
      close({ why: 'blur', back: false });
    } else if (!around.contains(active)) {
      close({ why: 'focus-left', back: false });
    }
  };
  const onfocusout = (event: FocusEvent): void => {
    const next = event.relatedTarget;
    if (next === null) {
      queueMicrotask(settle);
    } else if (!(next instanceof Node && around.contains(next))) {
      close({ why: 'focus-left', back: false });
    }
  };
  const onkeydown = (event: KeyboardEvent): void => {
    const plain = !(event.ctrlKey || event.metaKey || event.altKey || event.shiftKey);
    if (escape && plain && event.key === 'Escape' && !event.defaultPrevented) {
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
    stopped = true;
    view.removeEventListener('pointerdown', onpointerdown);
    view.removeEventListener('blur', onblur);
    around.removeEventListener('focusout', onfocusout);
    around.removeEventListener('keydown', onkeydown);
  };
}
