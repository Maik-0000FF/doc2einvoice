<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one status bar of the window, as the model draws it: a narrow row at
  // the bottom over the whole width, a fine line above it. What it says
  // stands at its right end, each item set apart from the one before by a
  // short upright line; its owner gives the items, a menu among them opens
  // above it where it has no room below. What only informs, such as where
  // the values came from, stands at its left end, set apart the same way.
  // It takes the tone of what it says, so that a lack or an error is seen at
  // a glance:
  //
  // | Tone      | Drawn                                              |
  // | --------- | -------------------------------------------------- |
  // | neutral   | on the ground of the toolbars                      |
  // | success   | a green ground, its line and letters green         |
  // | warning   | the yellow ground and line of a missing value, as  |
  // |           | at its row and its field, letters in that ink      |
  // | danger    | a red ground, its line and letters red             |
  import type { Snippet } from 'svelte';

  const {
    label,
    tone = 'neutral',
    start,
    children,
  }: {
    /** The name of the bar for assistive technology. */
    label: string;
    /** The tone of what it says. */
    tone?: 'neutral' | 'success' | 'warning' | 'danger';
    /** The items at the left end, from left to right; none where there are none. */
    start?: Snippet | undefined;
    /** The items, from left to right. */
    children: Snippet;
  } = $props();
</script>

<footer class="status-bar status-bar--{tone}" aria-label={label}>
  {#if start !== undefined}
    <div class="status-bar__items status-bar__items--start">{@render start()}</div>
  {/if}
  <div class="status-bar__items status-bar__items--end">{@render children()}</div>
</footer>

<style>
  .status-bar {
    display: flex;
    flex: none;
    align-items: center;
    box-sizing: border-box;
    height: var(--status-bar-height);
    padding: var(--status-bar-padding);
    border-top: var(--status-bar-border-top-width) solid var(--status-bar-line);
    background: var(--status-bar-ground);
    color: var(--status-bar-ink);
    font-size: var(--status-bar-font-size);
  }

  .status-bar--neutral {
    --status-bar-ground: var(--color-ground);
    --status-bar-line: var(--color-border);
    --status-bar-ink: var(--color-text);
  }

  .status-bar--success {
    --status-bar-ground: var(--color-success-ground);
    --status-bar-line: var(--color-success);
    --status-bar-ink: var(--color-success);
  }

  .status-bar--warning {
    --status-bar-ground: var(--color-missing-ground);
    --status-bar-line: var(--color-missing-edge);
    --status-bar-ink: var(--color-warning);
  }

  .status-bar--danger {
    --status-bar-ground: var(--color-danger-ground);
    --status-bar-line: var(--color-danger);
    --status-bar-ink: var(--color-danger);
  }

  .status-bar__items {
    display: flex;
    align-items: center;
    gap: var(--status-bar-items-gap);
    min-width: 0;
  }

  /* What only informs gives way first where the window is narrow, and what
     the bar says stays whole, as the state of the draft weighs more than the
     counts that only tell. An item that no longer fits goes whole: it wraps
     into a second line the bar does not show, as a count cut in half would
     read as another number. */
  .status-bar__items--start {
    flex: 0 1 auto;
    flex-wrap: wrap;
    align-self: stretch;
    overflow: hidden;
  }

  /* Each takes the height of the bar, so that one that wraps goes out of
     sight, and holds what it shows in its middle. */
  .status-bar__items--start > :global(*) {
    align-items: center;
    height: 100%;
  }

  /* What the bar says stands at its right end, with or without items at its
     left, and never shrinks. */
  .status-bar__items--end {
    flex: none;
    margin-left: auto;
  }

  /* A short upright line before every item but the first. */
  .status-bar__items > :global(* + *) {
    padding-left: var(--status-bar-item-padding-left);
    border-left: var(--status-bar-item-border-left-width) solid var(--status-bar-line);
  }
</style>
