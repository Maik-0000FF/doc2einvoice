<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one splitter of the interface: the gutter between two sides, after the
  // ARIA pattern "window splitter". Dragged, it moves the line between them;
  // the keys move it in steps (split.ts); a double click puts it back where
  // it starts (`home`). Once the line is set, it reports so (`onsettle`):
  // when a drag ends, on a double click, and a moment after the last key. It
  // stands in the middle track of a grid of three, the sides left and right
  // of it (`across`) or above and below it (`down`), and measures that grid.
  // Its look in every state comes from states.css (kind `gutter`).
  //
  // | What happens                                  | Share                        |
  // | --------------------------------------------- | ---------------------------- |
  // | pressed and dragged                           | follows the pointer, once a  |
  // |                                               | frame at most                |
  // | let go                                        | stays                        |
  // | Escape while dragged, the focus anywhere      | back to where the drag began |
  // | the pointer lost, the window loses the focus  | stays where it was, the drag |
  // |                                               | ends                         |
  // | an arrow key, Home or End with the focus      | moves (split.ts)             |
  // | a double click                                | back to `home`               |
  // | the grid narrower than the least widths allow | the PDF keeps its least      |
  // |                                               | width, as `clamp` in CSS     |
  // | the least widths given change                 | its bounds measured anew     |
  import { onDestroy } from 'svelte';

  import { MAIN_BUTTON } from './pointer.ts';
  import {
    shareAt,
    shareBounds,
    shareOfKey,
    SPLIT_SETTLE_MS,
    type SplitAxis,
    type SplitSpan,
  } from './split.ts';
  import { KEY } from './keys.ts';

  let {
    share = $bindable(),
    home,
    axis = 'across',
    least: given,
    label,
    onsettle,
  }: {
    /** The share of the first side in the length both sides take. */
    share: number;
    /** The share a double click puts the line back to. */
    home: number;
    /** Whether the sides stand side by side, or one above the other. */
    axis?: SplitAxis;
    /**
     * The least lengths of the sides in pixels, where the tokens cannot give
     * them: a sum in CSS is handed back unworked. Without them the tokens
     * are read.
     */
    least?: { readonly first: number; readonly second: number } | undefined;
    /** The name of the splitter for assistive technology. */
    label: string;
    /** Reports the share once the line is set. */
    onsettle?: (share: number) => void;
  } = $props();

  /** The tokens that give the least widths of the sides; they stand in px. */
  const LEAST_FIRST = '--split-min-first';
  const LEAST_SECOND = '--split-min-second';
  const PERCENT = 100;
  /**
   * How the line runs, as the pattern names it: up and down between sides
   * side by side, from left to right between sides one above the other.
   */
  const ORIENTATION: Readonly<Record<SplitAxis, 'vertical' | 'horizontal'>> = {
    across: 'vertical',
    down: 'horizontal',
  };

  let gutter = $state<HTMLElement>();

  /** Whether the line holds the focus, as for its owner before it goes. */
  export function hasFocus(): boolean {
    return gutter !== undefined && document.activeElement === gutter;
  }

  /** Gives the focus to the line. */
  export function focus(): void {
    gutter?.focus();
  }
  let dragging = $state(false);
  // Where the drag began, to go back to on Escape.
  let before = share;
  // The wait after a key before the line counts as set.
  let settling: ReturnType<typeof setTimeout> | undefined;

  function settle(): void {
    clearTimeout(settling);
    settling = undefined;
    onsettle?.(share);
  }

  onDestroy(() => {
    if (settling !== undefined) {
      settle();
    }
  });
  // The share asked for by the latest move, set once a frame.
  let pending: number | undefined;
  let frame: number | undefined;
  // The share the line can take at the width the grid has now, named to
  // assistive technology; measured anew whenever the grid changes size.
  let least = $state(0);
  let most = $state(1);
  // Where the line stands as seen: the share held within the bounds the
  // grid has now. The share asked for stays, so that the line comes back
  // when the window is made wider again.
  const shown = $derived(Math.min(most, Math.max(least, share)));

  function measureBounds(): void {
    const sides = span();
    if (sides !== undefined) {
      ({ least, most } = shareBounds(sides));
    }
  }

  // Least widths given anew, as when a pane beside is shown or hidden, or
  // none given any more, do not change the size of the grid: the bounds are
  // measured anew here, as the measuring reads them.
  $effect(() => {
    measureBounds();
  });

  $effect(() => {
    const grid = gutter?.parentElement;
    if (grid === null || grid === undefined) {
      return undefined;
    }
    const watch = new ResizeObserver(measureBounds);
    watch.observe(grid);
    return () => {
      watch.disconnect();
    };
  });

  /** Where the sides stand now: measured on the grid the gutter stands in. */
  function span(): SplitSpan | undefined {
    const grid = gutter?.parentElement;
    if (gutter === undefined || grid === null || grid === undefined) {
      return undefined;
    }
    const box = grid.getBoundingClientRect();
    const across = axis === 'across';
    const ownBox = gutter.getBoundingClientRect();
    const own = across ? ownBox.width : ownBox.height;
    const style = getComputedStyle(gutter);
    return {
      start: across ? box.left : box.top,
      length: (across ? box.width : box.height) - own,
      gutter: own,
      minFirst: given?.first ?? (Number.parseFloat(style.getPropertyValue(LEAST_FIRST)) || 0),
      minSecond: given?.second ?? (Number.parseFloat(style.getPropertyValue(LEAST_SECOND)) || 0),
    };
  }

  function stop(): void {
    const wasDragging = dragging;
    dragging = false;
    if (frame !== undefined) {
      cancelAnimationFrame(frame);
      frame = undefined;
    }
    if (pending !== undefined) {
      share = pending;
      pending = undefined;
    }
    if (wasDragging && share !== before) {
      settle();
    }
  }

  function onpointerdown(event: PointerEvent): void {
    if (event.button !== MAIN_BUTTON) {
      return;
    }
    before = share;
    dragging = true;
    gutter?.setPointerCapture(event.pointerId);
    event.preventDefault();
  }

  function onpointermove(event: PointerEvent): void {
    const sides = span();
    if (!dragging || sides === undefined) {
      return;
    }
    pending = shareAt(axis === 'across' ? event.clientX : event.clientY, sides);
    frame ??= requestAnimationFrame(() => {
      frame = undefined;
      if (pending !== undefined) {
        share = pending;
        pending = undefined;
      }
    });
  }

  // Escape ends a drag wherever the focus is: a drag with the mouse gives the
  // gutter none.
  function onwindowkeydown(event: KeyboardEvent): void {
    if (dragging && event.key === KEY.Escape) {
      event.preventDefault();
      event.stopPropagation();
      pending = undefined;
      share = before;
      stop();
    }
  }

  function onkeydown(event: KeyboardEvent): void {
    if (dragging) {
      return;
    }
    const sides = span();
    const moved = sides === undefined ? undefined : shareOfKey(event, share, sides, axis);
    if (moved !== undefined) {
      event.preventDefault();
      share = moved;
      clearTimeout(settling);
      settling = setTimeout(settle, SPLIT_SETTLE_MS);
    }
  }
</script>

<svelte:window onblur={stop} onkeydowncapture={onwindowkeydown} />

<!-- The gutter is a control the keyboard reaches, as the pattern asks. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  bind:this={gutter}
  class="control-splitter"
  class:control-splitter--down={axis === 'down'}
  data-control="gutter"
  data-dragging={dragging ? '' : undefined}
  role="separator"
  tabindex="0"
  aria-label={label}
  aria-orientation={ORIENTATION[axis]}
  aria-valuenow={Math.round(shown * PERCENT)}
  aria-valuemin={Math.round(least * PERCENT)}
  aria-valuemax={Math.round(most * PERCENT)}
  {onpointerdown}
  {onpointermove}
  onpointerup={stop}
  onlostpointercapture={stop}
  {onkeydown}
  ondblclick={() => {
    share = home;
    settle();
  }}
></div>

<style>
  /* The gutter at rest: as wide as the gutter of the model, round at the
     corners where it is lit; it takes the pointer a little beyond its edges
     without looking wider. */
  .control-splitter {
    position: relative;
    width: var(--split-gutter);
    border-radius: var(--splitter-radius);
    transition: background var(--splitter-fade);
    touch-action: none;
  }

  .control-splitter::before {
    position: absolute;
    inset: 0 calc(-1 * var(--split-reach));
    content: '';
  }

  /* Between sides one above the other, it lies across. */
  .control-splitter--down {
    width: auto;
    height: var(--split-gutter);
  }

  .control-splitter--down::before {
    inset: calc(-1 * var(--split-reach)) 0;
  }
</style>
