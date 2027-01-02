<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // A folder of steps in the history of a draft, as the model draws the chip
  // of a group in its timeline: an icon, its name, how many steps it holds,
  // and past a line the arrow that says whether they are shown. A click shows
  // or hides them.
  //
  // | The folder                        | Drawn                                   |
  // | --------------------------------- | --------------------------------------- |
  // | folded                            | the ground and frame of a step          |
  // | open, or folded with a step       | the ground of the accent, framed in it  |
  // | chosen in it                      | (states.css)                            |
  // | under the pointer, or a step in   | the ground of hover, framed in the      |
  // | it lit                            | accent (states.css)                     |
  // | all its steps behind the marker   | faint (states.css)                      |
  // | a step in it not made, its place  | the ground and frame of danger, a mark  |
  // | gone                              | beside its icon                         |
  // | folded, the last step made in it  | a dot below it                          |
  // | a long name                       | cut; its hint says it whole             |
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import CircleAlert from '@lucide/svelte/icons/circle-alert';
  import Folder from '@lucide/svelte/icons/folder';

  import type { HintParts } from './hint.ts';
  import Icon from './Icon.svelte';
  import Tooltip from './Tooltip.svelte';

  const {
    start,
    name,
    count,
    hint,
    open,
    faint,
    failed,
    lit,
    last,
    chosen,
    focusable,
    onwidth,
    onclick,
    oncontextmenu,
    onfocus,
    onkeydown,
  }: {
    /** Where it begins in the bar, in pixels. */
    start: number;
    name: string;
    /** How many steps it holds, those of the folders in it among them. */
    count: number;
    hint: HintParts;
    open: boolean;
    /** None of its steps is made: all are behind the marker. */
    faint: boolean;
    /** A step in it is not made, as its place does not exist where it stands. */
    failed: boolean;
    /** What a step in it changed is under the pointer or the focus elsewhere. */
    lit: boolean;
    /** The last step made is hidden in it. */
    last: boolean;
    /** A step hidden in it is chosen. */
    chosen: boolean;
    /** Whether it is the one tile the keys reach in the bar. */
    focusable: boolean;
    /** Tells how wide it is drawn, in pixels. */
    onwidth: (width: number) => void;
    onclick: () => void;
    oncontextmenu: (event: MouseEvent) => void;
    onfocus: () => void;
    onkeydown: (event: KeyboardEvent) => void;
  } = $props();

  let element = $state<HTMLButtonElement>();
  // Its size to the fraction of a pixel: the steps after it stand right beside.
  let size = $state<readonly ResizeObserverSize[]>();

  $effect(() => {
    const width = size?.[0]?.inlineSize;
    if (width !== undefined) {
      onwidth(width);
    }
  });

  /** Puts the focus on the folder, as the keys of the bar move it. */
  export function focus(): void {
    element?.focus();
  }
</script>

<div class="history-folder" style:left="{start}px" bind:borderBoxSize={size}>
  <Tooltip text={hint}>
    {#snippet children(describedBy: string)}
      <button
        bind:this={element}
        class="control-history-folder"
        class:control-history-folder--failed={failed}
        data-control="folder"
        data-lit={lit ? '' : undefined}
        data-faint={faint ? '' : undefined}
        data-failed={failed ? '' : undefined}
        data-chosen={open || chosen ? '' : undefined}
        aria-expanded={open}
        type="button"
        tabindex={focusable ? 0 : -1}
        aria-label={name}
        aria-describedby={describedBy}
        {onclick}
        {oncontextmenu}
        {onfocus}
        {onkeydown}
      >
        <span class="history-folder__icon">
          <Icon drawing={Folder} size="md" />
          {#if failed}
            <span class="history-folder__badge" aria-hidden="true">
              <Icon drawing={CircleAlert} size="xs" />
            </span>
          {/if}
        </span>
        <span class="history-folder__name">{name}</span>
        <span class="history-folder__count">{count}</span>
        <span class="history-folder__arrow">
          <span class="history-folder__well" data-well>
            <Icon drawing={open ? ChevronDown : ChevronRight} size="xs" />
          </span>
        </span>
      </button>
    {/snippet}
  </Tooltip>
  {#if last}
    <span class="history-folder__dot" aria-hidden="true"></span>
  {/if}
</div>

<style>
  .history-folder {
    position: absolute;
    top: var(--history-step-top);
    width: max-content;
    height: var(--history-step);
  }

  .history-folder :global(.tooltip) {
    display: flex;
    height: 100%;
  }

  .control-history-folder {
    --control-ground: var(--history-step-ground);
    --control-border: var(--history-step-edge);

    display: flex;
    align-items: center;
    box-sizing: border-box;
    height: 100%;
    padding: 0;
    border-width: var(--history-step-border-width);
    border-style: solid;
    border-radius: var(--history-step-radius);
    font-size: var(--history-folder-font-size);
  }

  .control-history-folder--failed {
    --control-ground: var(--history-step-failed-ground);
    --control-border: var(--history-step-failed-edge);
  }

  .history-folder__icon {
    position: relative;
    display: flex;
    flex: none;
    padding-inline: var(--history-folder-icon-inset) var(--history-folder-icon-gap);
  }

  .history-folder__icon > :global(.app-icon) {
    width: var(--history-step-icon);
    height: var(--history-step-icon);
  }

  .history-folder__badge {
    position: absolute;
    top: 0;
    right: 0;
    display: flex;
    width: var(--history-step-badge);
    height: var(--history-step-badge);
    color: var(--history-step-badge-ink);
  }

  .history-folder__badge :global(.app-icon) {
    width: 100%;
    height: 100%;
  }

  .history-folder__name {
    overflow: hidden;
    max-width: var(--history-folder-name-width);
    margin-inline-end: var(--history-folder-name-gap);
    white-space: nowrap;
  }

  .history-folder__count {
    margin-inline-end: var(--history-folder-count-gap);
    color: var(--history-folder-count-ink);
  }

  /* The arrow in a well of its own, past a line. */
  .history-folder__arrow {
    display: flex;
    flex: none;
    align-items: center;
    height: calc(100% - 2 * var(--history-folder-rule-inset));
    padding-inline: var(--history-folder-arrow-start) var(--history-folder-arrow-end);
    border-inline-start: var(--history-step-border-width) solid var(--history-step-edge);
  }

  .history-folder__well {
    display: flex;
    align-items: center;
    justify-content: center;
    width: var(--history-folder-well);
    height: var(--history-folder-well);
    border-radius: var(--history-step-radius);
  }

  .history-folder__dot {
    position: absolute;
    top: calc(100% + var(--history-dot-gap) - var(--history-dot));
    left: calc(50% - var(--history-dot));
    width: calc(2 * var(--history-dot));
    height: calc(2 * var(--history-dot));
    border-radius: 50%;
    background: var(--history-dot-ink);
  }
</style>
