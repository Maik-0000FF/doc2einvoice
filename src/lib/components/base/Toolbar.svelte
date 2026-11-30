<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts" generics="Item">
  // The one toolbar of the interface: a row of controls in groups, the groups
  // set apart by a wider gap. What stands in it, and in which order, its owner
  // says with `groups`; how each item is drawn, with `item`.
  import type { Snippet } from 'svelte';

  const {
    label,
    groups,
    item,
  }: {
    /** The name of the toolbar for assistive technology. */
    label: string;
    groups: readonly (readonly Item[])[];
    item: Snippet<[Item]>;
  } = $props();
</script>

<div class="toolbar" role="group" aria-label={label}>
  <!-- The groups and their items never change order. -->
  {#each groups as group, index (index)}
    <div class="toolbar__group">
      {#each group as entry, position (position)}
        {@render item(entry)}
      {/each}
    </div>
  {/each}
</div>

<style>
  .toolbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-xs) var(--space-lg);
  }

  .toolbar__group {
    display: flex;
    align-items: center;
    gap: var(--space-xs);
  }
</style>
