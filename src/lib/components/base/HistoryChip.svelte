<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // One step of the history of a draft, as the model draws a chip of its
  // timeline: a tile with the icon of what the step changed, at its place
  // among the steps (HistoryBar.svelte).
  //
  // | The step                          | Drawn                                   |
  // | --------------------------------- | --------------------------------------- |
  // | made                              | the ground of a step, a fine frame      |
  // | behind the marker, or left out    | faint (states.css)                      |
  // | left out                          | also a line through its icon            |
  // | not made, its place gone          | the ground and frame of danger, a mark  |
  // |                                   | at the upper right corner               |
  // | under the pointer, or lit         | the ground of hover, framed in the      |
  // |                                   | accent (states.css)                     |
  // | the last one made                 | a dot below it                          |
  // | chosen                            | the ground of the accent, framed in it  |
  // |                                   | (states.css)                            |
  // | dragged                           | the same in the accent of dragging      |
  //
  // Its hint names the change, its values and why it is not made; assistive
  // technology hears the same as its description.
  import CircleAlert from '@lucide/svelte/icons/circle-alert';

  import Icon from './Icon.svelte';
  import type { IconDrawing } from './icon.ts';
  import type { HintParts } from './hint.ts';
  import Tooltip from './Tooltip.svelte';

  const {
    at,
    icon,
    hint,
    faint,
    struck,
    failed,
    lit,
    last,
    chosen,
    dragged,
    focusable,
    onclick,
    ondblclick,
    oncontextmenu,
    onpointerdown,
    onpoint,
    onfocus,
    onkeydown,
  }: {
    /** Its place among the steps, from 0. */
    at: number;
    icon: IconDrawing;
    /** Its name and what is said of it. */
    hint: HintParts;
    /** Not made: behind the marker, or left out. */
    faint: boolean;
    /** Left out though it stands before the marker. */
    struck: boolean;
    /** Not made, as its place does not exist where it stands. */
    failed: boolean;
    /** Lit, as what it changed is under the pointer or the focus elsewhere. */
    lit: boolean;
    /** The last step made: a dot below it. */
    last: boolean;
    /** Chosen, as for its menu. */
    chosen: boolean;
    /** Being dragged to another place. */
    dragged: boolean;
    /** Whether it is the one step the keys reach in the bar. */
    focusable: boolean;
    onclick: (event: MouseEvent) => void;
    ondblclick: () => void;
    oncontextmenu: (event: MouseEvent) => void;
    onpointerdown: (event: PointerEvent) => void;
    /** The pointer came onto it, or left it. */
    onpoint: (on: boolean) => void;
    onfocus: () => void;
    onkeydown: (event: KeyboardEvent) => void;
  } = $props();

  let element = $state<HTMLButtonElement>();

  /** Puts the focus on the step, as the keys of the bar move it. */
  export function focus(): void {
    element?.focus();
  }
</script>

<div class="history-chip" style:--history-at={at}>
  <Tooltip text={hint}>
    {#snippet children(describedBy: string)}
      <button
        bind:this={element}
        class="control-history-step"
        class:control-history-step--failed={failed}
        data-control="step"
        data-lit={lit ? '' : undefined}
        data-faint={faint ? '' : undefined}
        data-failed={failed ? '' : undefined}
        data-dragged={dragged ? '' : undefined}
        aria-pressed={chosen}
        type="button"
        tabindex={focusable ? 0 : -1}
        aria-label={hint.name}
        aria-describedby={describedBy}
        {onclick}
        {ondblclick}
        {oncontextmenu}
        {onpointerdown}
        {onfocus}
        {onkeydown}
        onpointerenter={() => {
          onpoint(true);
        }}
        onpointerleave={() => {
          onpoint(false);
        }}
      >
        <Icon drawing={icon} size="md" />
        {#if struck}
          <svg class="history-chip__struck" viewBox="0 0 1 1" aria-hidden="true">
            <line x1="0" y1="1" x2="1" y2="0" />
          </svg>
        {/if}
        {#if failed}
          <span class="history-chip__badge" aria-hidden="true">
            <Icon drawing={CircleAlert} size="xs" />
          </span>
        {/if}
      </button>
    {/snippet}
  </Tooltip>
  {#if last}
    <span class="history-chip__dot" aria-hidden="true"></span>
  {/if}
</div>

<style>
  .history-chip {
    position: absolute;
    top: var(--history-step-top);
    left: calc(var(--history-gutter) + var(--history-at) * var(--history-pitch));
    width: var(--history-step);
    height: var(--history-step);
  }

  .history-chip :global(.tooltip) {
    display: flex;
    width: 100%;
    height: 100%;
  }

  .control-history-step {
    --control-ground: var(--history-step-ground);
    --control-border: var(--history-step-edge);

    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    box-sizing: border-box;
    width: 100%;
    height: 100%;
    padding: 0;
    border-width: var(--history-step-border-width);
    border-style: solid;
    border-radius: var(--history-step-radius);
  }

  .control-history-step :global(.app-icon) {
    width: var(--history-step-icon);
    height: var(--history-step-icon);
  }

  .control-history-step--failed {
    --control-ground: var(--history-step-failed-ground);
    --control-border: var(--history-step-failed-edge);
  }

  /* A line through the icon, from its lower left to its upper right. */
  .history-chip__struck {
    position: absolute;
    width: var(--history-step-icon);
    height: var(--history-step-icon);
    overflow: visible;
  }

  .history-chip__struck line {
    stroke: var(--history-step-struck-ink);
    stroke-width: var(--history-step-struck-width);
    vector-effect: non-scaling-stroke;
  }

  .history-chip__badge {
    position: absolute;
    top: 0;
    right: 0;
    display: flex;
    width: var(--history-step-badge);
    height: var(--history-step-badge);
    color: var(--history-step-badge-ink);
  }

  .history-chip__badge :global(.app-icon) {
    width: 100%;
    height: 100%;
  }

  .history-chip__dot {
    position: absolute;
    top: calc(100% + var(--history-dot-gap) - var(--history-dot));
    left: calc(50% - var(--history-dot));
    width: calc(2 * var(--history-dot));
    height: calc(2 * var(--history-dot));
    border-radius: 50%;
    background: var(--history-dot-ink);
  }
</style>
