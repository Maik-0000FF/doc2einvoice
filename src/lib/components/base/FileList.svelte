<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts" generics="Item">
  // The one list of files: a framed box with a line between its rows, each
  // drawn by the owner (`row`, a FileRow); a sentence stands in its place
  // while it is empty.
  import type { Snippet } from 'svelte';

  const {
    items,
    key,
    row,
    empty,
  }: {
    items: readonly Item[];
    key: (item: Item) => string | number;
    row: Snippet<[Item]>;
    /** What stands while there is no file. */
    empty: string;
  } = $props();
</script>

{#if items.length === 0}
  <p class="file-list__empty">{empty}</p>
{:else}
  <ul class="file-list">
    {#each items as item (key(item))}
      <li class="file-list__item">{@render row(item)}</li>
    {/each}
  </ul>
{/if}

<style>
  /* The rows reach the frame on every side, as their lit ground does; the
     frame clips that ground at its round corners, so no gap of the ground
     around shows as a second frame. */
  .file-list {
    margin: 0;
    padding: 0;
    overflow: hidden;
    list-style: none;
    border: var(--border-width) solid var(--color-border);
    border-radius: var(--radius-xl);
    background: var(--color-surface);
  }

  .file-list__item + .file-list__item {
    border-top: var(--border-width) solid var(--color-border);
  }

  .file-list__empty {
    margin: 0;
    color: var(--color-text-muted);
  }
</style>
