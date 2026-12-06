<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one status bar of the window, as the model draws it: a narrow row at
  // the bottom over the whole width, on the ground of the toolbars, a fine
  // line above it, small letters. What it says stands at its right end, each
  // item set apart from the one before by a short upright line; its owner
  // gives the items, a menu among them opens above it where it has no room
  // below.
  import type { Snippet } from 'svelte';

  const {
    label,
    children,
  }: {
    /** The name of the bar for assistive technology. */
    label: string;
    /** The items, from left to right. */
    children: Snippet;
  } = $props();
</script>

<footer class="status-bar" aria-label={label}>
  <div class="status-bar__items">{@render children()}</div>
</footer>

<style>
  .status-bar {
    display: flex;
    flex: none;
    justify-content: flex-end;
    align-items: center;
    box-sizing: border-box;
    height: var(--status-bar-height);
    padding: 0 var(--space-sm);
    border-top: var(--border-width) solid var(--color-border);
    background: var(--color-ground);
    font-size: var(--font-size-xs);
  }

  .status-bar__items {
    display: flex;
    align-items: center;
    gap: var(--space-sm);
    min-width: 0;
  }

  /* A short upright line before every item but the first. */
  .status-bar__items > :global(* + *) {
    padding-left: var(--space-sm);
    border-left: var(--border-width) solid var(--color-border);
  }
</style>
