<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one drawing of the keys that do something, such as "Ctrl+S": small
  // letters of one width on a cap with a fine frame. Where it stands on a
  // coloured ground, as on the rail, its owner gives the cap (`--key-ground`,
  // `--key-border`).
  const { keys }: { keys: string } = $props();
</script>

<kbd class="key">{keys}</kbd>

<style>
  .key {
    flex: none;
    display: inline-block;
    padding: var(--key-padding);
    border: var(--key-border-width) solid var(--key-border, var(--color-border));
    border-radius: var(--key-radius);
    background: var(--key-ground, var(--color-ground));
    font-family: var(--key-font-family);
    font-size: var(--tooltip-font-size);
    white-space: nowrap;
  }
</style>
