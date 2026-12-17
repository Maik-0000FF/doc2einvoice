<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // A text with what a search found in it marked: on the ground of the
  // highlighter, as a viewer marks what it found, the ink left as it is.
  const {
    text,
    found,
  }: {
    text: string;
    /** The places of the first and after the last letter found; none marks nothing. */
    found?: { readonly start: number; readonly end: number } | undefined;
  } = $props();
</script>

<!-- prettier-ignore -->
{#if found === undefined}{text}{:else}{text.slice(0, found.start)}<mark class="found-text">{text.slice(found.start, found.end)}</mark>{text.slice(found.end)}{/if}

<style>
  .found-text {
    background: var(--color-search-found);
    color: inherit;
  }
</style>
