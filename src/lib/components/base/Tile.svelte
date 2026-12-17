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
      class="control-tile"
      data-control="surface"
      type="button"
      disabled={disabled || busy}
      aria-busy={busy}
      aria-describedby={describedBy}
      {onclick}
    >
      <Icon drawing={icon} size="lg" />
      <span class="tile__words">
        <span class="tile__title one-line">{title}</span>
        <span class="tile__text">{text}</span>
      </span>
    </button>
  {/snippet}
</Tooltip>

<style>
  /* How it looks at rest; its states come from states.css. */
  .control-tile {
    --control-ground: var(--color-surface);
    --control-border: var(--color-border);

    display: flex;
    align-items: center;
    gap: var(--tile-gap);
    box-sizing: border-box;
    width: 100%;
    height: var(--tile-height);
    padding: var(--tile-padding);
    border-width: var(--tile-border-width);
    border-style: solid;
    border-radius: var(--tile-radius);
    --control-ink: var(--color-text);
    text-align: start;
  }

  .tile__words {
    display: flex;
    flex-direction: column;
    gap: var(--tile-words-gap);
    min-width: 0;
  }

  .tile__title {
    font-size: var(--tile-title-font-size);
    font-weight: var(--tile-title-font-weight);
  }

  /* Two lines at most; what is cut stands in the hint. */
  .tile__text {
    display: -webkit-box;
    overflow: hidden;
    color: var(--color-text-muted);
    font-size: var(--tile-text-font-size);
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
  }
</style>
