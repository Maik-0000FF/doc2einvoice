<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The title row of a pane, as the model draws one: its name, a count
  // beside it that can be pressed, and its tools at the end. Below it stands
  // what its tools bring, such as a search, as rows of its own.
  import type { Snippet } from 'svelte';

  import Tooltip from './Tooltip.svelte';

  const {
    title,
    count,
    tools,
    below,
  }: {
    title: string;
    /** A count beside the name, such as of what is still open. */
    count?:
      | {
          readonly text: string;
          readonly hint: string;
          /** Whether it stands for something still to do: in the colour of what is missing. */
          readonly open: boolean;
          /** Whether pressing it has anything to show. */
          readonly usable: boolean;
          /** Whether the pane shows only what it counts. */
          readonly pressed: boolean;
          readonly onclick: () => void;
        }
      | undefined;
    tools: Snippet;
    below?: Snippet | undefined;
  } = $props();
</script>

<div class="pane-title pane-head">
  <h2 class="pane-title__name one-line">{title}</h2>
  {#if count !== undefined}
    {@const { text, hint, open, usable, pressed, onclick } = count}
    <Tooltip text={hint}>
      {#snippet children(describedBy: string)}
        <button
          class="control-pane-count"
          class:control-pane-count--open={open}
          data-control="surface"
          type="button"
          disabled={!usable && !pressed}
          aria-pressed={pressed}
          aria-describedby={describedBy}
          {onclick}
        >
          {text}
        </button>
      {/snippet}
    </Tooltip>
  {/if}
  <div class="pane-title__tools">{@render tools()}</div>
</div>
{@render below?.()}

<style>
  .pane-title {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--pane-title-gap);
    box-sizing: border-box;
    min-height: var(--pane-head-height);
    padding: var(--pane-title-padding);
  }

  .pane-title__name {
    min-width: 0;
    font-size: var(--pane-title-font-size);
    font-weight: var(--pane-title-font-weight);
  }

  .control-pane-count {
    --control-ground: transparent;
    --control-ink: var(--color-text-muted);

    flex: none;
    padding: var(--pane-count-padding);
    border-style: none;
    border-radius: var(--pane-count-radius);
    font-size: var(--pane-count-font-size);
    line-height: var(--pane-count-line-height);
  }

  .control-pane-count--open {
    --control-ground: var(--color-missing-ground);
    --control-ink: var(--color-warning);
  }

  .pane-title__tools {
    display: flex;
    flex: none;
    gap: var(--icon-button-gap);
    margin-left: auto;
  }
</style>
