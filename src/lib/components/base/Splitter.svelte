<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one splitter of the interface: the gutter between two sides, after the
  // ARIA pattern "window splitter". Dragged, it moves the line between them;
  // the keys move it in steps (split.ts); a double click puts it back where
  // it started. It stands in the middle column of a grid of three, the sides
  // left and right of it, and measures that grid. Its look in every state
  // comes from states.css (kind `gutter`).
  //
  // | What happens                                  | Share                        |
  // | --------------------------------------------- | ---------------------------- |
  // | pressed and dragged                           | follows the pointer, once a  |
  // |                                               | frame at most                |
  // | let go                                        | stays                        |
  // | Escape while dragged                          | back to where the drag began |
  // | the pointer lost, the window loses the focus  | stays where it was, the drag |
  // |                                               | ends                         |
  // | an arrow key, Home or End with the focus      | moves (split.ts)             |
  // | a double click                                | back to where it started     |
  // | the grid narrower than the least widths allow | held to the middle           |
  import { shareAt, shareOfKey, SPLIT_DEFAULT, type SplitSpan } from './split.ts';

  let {
    share = $bindable(SPLIT_DEFAULT),
    label,
  }: {
    /** The share of the first side in the width both sides take. */
    share?: number;
    /** The name of the splitter for assistive technology. */
    label: string;
  } = $props();

  /** The tokens that give the least widths of the sides, in pixels. */
  const LEAST_FIRST = '--split-min-first';
  const LEAST_SECOND = '--split-min-second';
  const PERCENT = 100;

  let gutter = $state<HTMLElement>();
  let dragging = $state(false);
  // Where the drag began, to go back to on Escape.
  let before = SPLIT_DEFAULT;
  // The share asked for by the latest move, set once a frame.
  let pending: number | undefined;
  let frame: number | undefined;

  /** Where the sides stand now: measured on the grid the gutter stands in. */
  function span(): SplitSpan | undefined {
    const grid = gutter?.parentElement;
    if (gutter === undefined || grid === null || grid === undefined) {
      return undefined;
    }
    const box = grid.getBoundingClientRect();
    const own = gutter.getBoundingClientRect().width;
    const style = getComputedStyle(gutter);
    return {
      left: box.left,
      width: box.width - own,
      gutter: own,
      minFirst: Number.parseFloat(style.getPropertyValue(LEAST_FIRST)) || 0,
      minSecond: Number.parseFloat(style.getPropertyValue(LEAST_SECOND)) || 0,
    };
  }

  function stop(): void {
    dragging = false;
    if (frame !== undefined) {
      cancelAnimationFrame(frame);
      frame = undefined;
    }
    if (pending !== undefined) {
      share = pending;
      pending = undefined;
    }
  }

  function onpointerdown(event: PointerEvent): void {
    if (event.button !== 0) {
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
    pending = shareAt(event.clientX, sides);
    if (frame !== undefined) {
      return;
    }
    const run = { passed: false };
    const scheduled = requestAnimationFrame(() => {
      run.passed = true;
      frame = undefined;
      if (pending !== undefined) {
        share = pending;
        pending = undefined;
      }
    });
    // A frame that already passed has set the share; only one still to come
    // is waited for.
    if (!run.passed) {
      frame = scheduled;
    }
  }

  function onkeydown(event: KeyboardEvent): void {
    if (dragging && event.key === 'Escape') {
      event.preventDefault();
      pending = undefined;
      stop();
      share = before;
      return;
    }
    const sides = span();
    const moved = sides === undefined ? undefined : shareOfKey(event, share, sides);
    if (moved !== undefined) {
      event.preventDefault();
      share = moved;
    }
  }
</script>

<svelte:window onblur={stop} />

<!-- The gutter is a control the keyboard reaches, as the pattern asks. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  bind:this={gutter}
  class="control-splitter"
  data-control="gutter"
  data-dragging={dragging ? '' : undefined}
  role="separator"
  tabindex="0"
  aria-label={label}
  aria-orientation="vertical"
  aria-valuenow={Math.round(share * PERCENT)}
  aria-valuemin={0}
  aria-valuemax={PERCENT}
  {onpointerdown}
  {onpointermove}
  onpointerup={stop}
  onlostpointercapture={stop}
  {onkeydown}
  ondblclick={() => {
    share = SPLIT_DEFAULT;
  }}
></div>

<style>
  /* The gutter at rest: as wide as the gutter of the model, round at the
     corners where it is lit; it takes the pointer a little beyond its edges
     without looking wider. */
  .control-splitter {
    position: relative;
    width: var(--split-gutter);
    border-radius: var(--radius-xs);
    touch-action: none;
  }

  .control-splitter::before {
    position: absolute;
    inset: 0 calc(-1 * var(--split-reach));
    content: '';
  }
</style>
