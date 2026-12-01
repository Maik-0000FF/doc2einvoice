<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one tile of the interface: a large button with an icon, a title and
  // a line that says what it does, as on a start screen. Its look and its
  // behaviour are set here and nowhere else.
  import Icon from './Icon.svelte';

  import type { IconDrawing } from './icon.ts';

  const {
    icon,
    title,
    text,
    disabled = false,
    busy = false,
    onclick,
  }: {
    icon: IconDrawing;
    title: string;
    /** What the tile does, in a line below the title. */
    text: string;
    disabled?: boolean;
    /** The action of the tile is running; it cannot be pressed meanwhile. */
    busy?: boolean;
    onclick: () => void;
  } = $props();
</script>

<button
  class="tile"
  class:tile--busy={busy}
  type="button"
  disabled={disabled || busy}
  aria-busy={busy}
  {onclick}
>
  <Icon drawing={icon} />
  <span class="tile__title">{title}</span>
  <span class="tile__text">{text}</span>
</button>

<style>
  .tile {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-xs);
    width: var(--tile-width);
    padding: var(--space-md);
    border: var(--border-width) solid var(--color-control-border);
    border-radius: var(--radius-lg);
    background: var(--color-surface);
    color: var(--color-text);
    text-align: start;
    cursor: pointer;
  }

  .tile:hover:not(:disabled) {
    border-color: var(--color-accent);
  }

  .tile__title {
    font-weight: var(--font-weight-bold);
  }

  .tile__text {
    color: var(--color-text-muted);
    font-size: var(--font-size-sm);
  }

  .tile:disabled {
    color: var(--color-text-muted);
    cursor: not-allowed;
  }

  .tile--busy:disabled {
    cursor: progress;
  }
</style>
