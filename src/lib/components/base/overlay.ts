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

/** Where an overlay stands in the window, and whether above its anchor. */
export interface Placed {
  readonly left: number;
  readonly top: number;
  readonly above: boolean;
}

/**
 * Where an overlay of the given size stands for its anchor, in a window of
 * the given size, `gap` apart from the anchor: below it where it fits, else
 * above it where it fits, else on the side with more room; from the edge it
 * keeps to, moved left as far as it would reach past the right edge of the
 * window, never past its left edge.
 *
 * | Anchor (left, top, w × h) | Overlay (w × h) | Align    | Window    | At (left, top)               | Above |
 * | ------------------------- | --------------- | -------- | --------- | ---------------------------- | ----- |
 * | 10, 100, 50 × 20          | 100 × 40        | start    | 800 × 600 | 10, 124                      | no    |
 * | 10, 540, 50 × 20          | 100 × 40        | start    | 800 × 600 | 10, 496                      | yes   |
 * | 10, 20, 50 × 20           | 100 × 700       | start    | 800 × 600 | 10, 44: more room below      | no    |
 * | 750, 100, 40 × 20         | 100 × 40        | start    | 800 × 600 | 700, 124: moved left         | no    |
 * | -20, 100, 40 × 20         | 100 × 40        | start    | 800 × 600 | 0, 124: never past the left  | no    |
 * | 10, 100, 40 × 20          | 900 × 40        | start    | 800 × 600 | 0, 124: wider than the window | no   |
 * | 10, 100, 600 × 20         | 100 × 40        | at 300   | 800 × 600 | 300, 124: at the point       | no    |
 * | 10, 100, 600 × 20         | 100 × 40        | at 750   | 800 × 600 | 700, 124: moved left         | no    |
 * | 600, 100, 40 × 20         | 200 × 40        | end      | 800 × 600 | 440, 124: right edges meet   | no    |
 * | 20, 100, 40 × 20          | 200 × 40        | end      | 800 × 600 | 0, 124: never past the left  | no    |
 */
export function placeOver(
  anchor: ScreenBox,
  overlay: Size,
  gap: number,
  window: Size,
  align: Align = 'start',
): Placed {
  const roomBelow = window.height - (anchor.top + anchor.height + gap);
  const roomAbove = anchor.top - gap;
  const above =
    overlay.height > roomBelow && (overlay.height <= roomAbove || roomAbove > roomBelow);
  const top = above ? anchor.top - gap - overlay.height : anchor.top + anchor.height + gap;
  const wanted =
    align === 'start'
      ? anchor.left
      : align === 'end'
        ? anchor.left + anchor.width - overlay.width
        : align.at;
  const left = Math.max(0, Math.min(wanted, window.width - overlay.width));
  return { left, top, above };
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
    view.removeEventListener('pointerdown', onpointerdown);
    view.removeEventListener('blur', onblur);
    around.removeEventListener('focusout', onfocusout);
    around.removeEventListener('keydown', onkeydown);
  };
}
