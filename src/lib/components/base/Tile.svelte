<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one tile of the interface: a large button with an icon on the left,
  // a title and up to two lines that say what it does, as on a start page.
  // The pointer or the keyboard on it lights its ground; a hint repeats title
  // and text, since the text may be cut. Its look and its behaviour are set
  // here and nowhere else.
  import Icon from './Icon.svelte';
  import Tooltip from './Tooltip.svelte';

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
    /** What the tile does, below the title. */
    text: string;
    disabled?: boolean;
    /** The action of the tile is running; it cannot be pressed meanwhile. */
    busy?: boolean;
    onclick: () => void;
  } = $props();
</script>

<Tooltip text={`${title}\n${text}`} wide>
  {#snippet children(describedBy: string)}
    <button
      class="tile"
      class:tile--busy={busy}
      type="button"
      disabled={disabled || busy}
      aria-busy={busy}
      aria-describedby={describedBy}
      {onclick}
    >
      <Icon drawing={icon} size="lg" />
      <span class="tile__words">
        <span class="tile__title">{title}</span>
        <span class="tile__text">{text}</span>
      </span>
    </button>
  {/snippet}
</Tooltip>

<style>
  .tile {
    display: flex;
    align-items: center;
    gap: var(--space-md);
    box-sizing: border-box;
    width: 100%;
    height: var(--tile-height);
    padding: var(--space-md);
    border: var(--border-width) solid var(--color-border);
    border-radius: var(--radius-lg);
    background: var(--color-surface);
    color: var(--color-text);
    text-align: start;
    cursor: pointer;
  }

  .tile:hover:not(:disabled),
  .tile:focus-visible {
    background: var(--color-hover);
  }

  .tile:focus-visible {
    border-color: var(--color-accent);
  }

  .tile__words {
    display: flex;
    flex-direction: column;
    gap: var(--space-xxs);
    min-width: 0;
  }

  .tile__title {
    overflow: hidden;
    font-size: var(--font-size-sm);
    font-weight: var(--font-weight-bold);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* Two lines at most; what is cut stands in the hint. */
  .tile__text {
    display: -webkit-box;
    overflow: hidden;
    color: var(--color-text-muted);
    font-size: var(--font-size-xs);
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
  }

  .tile:disabled {
    color: var(--color-text-muted);
    cursor: not-allowed;
  }

  .tile--busy:disabled {
    cursor: progress;
  }
</style>
