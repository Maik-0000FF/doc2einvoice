<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The title row of a pane, as the model draws one: its name, a count
  // beside it that can be pressed, and its tools at the end. Below it stands
  // what its tools bring, such as a search, as rows of its own. A pane that
  // can be moved (Dock.svelte) is dragged by its name: six dots stand before
  // it, and the two are lit as one under the pointer.
  import type { Snippet } from 'svelte';
  import type { Attachment } from 'svelte/attachments';

  import Tooltip from './Tooltip.svelte';

  const {
    title,
    count,
    grab,
    dragging = false,
    middle,
    middleWhole = false,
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
    /** What takes the pane along when its name is dragged; none where it stays. */
    grab?: Attachment<HTMLElement> | undefined;
    /** Whether the pane is being dragged. */
    dragging?: boolean;
    /** What stands between the name and the tools, taking the room they leave. */
    middle?: Snippet | undefined;
    /**
     * Whether that keeps its width, so that the name is cut short first; what
     * can do with less room, as tools that fold into a menu, does without.
     */
    middleWhole?: boolean;
    tools: Snippet;
    below?: Snippet | undefined;
  } = $props();
</script>

{#snippet name()}
  <h2 class="pane-title__name one-line">{title}</h2>
{/snippet}

<div class="pane-title pane-head" class:pane-title--grip={grab !== undefined}>
  {#if grab === undefined}
    {@render name()}
  {:else}
    <!-- Not reached by the keys: the menu of the pane among its tools moves
         it the same way. -->
    <div
      class="control-pane-grip"
      data-control="grip"
      data-dragging={dragging ? '' : undefined}
      {@attach grab}
    >
      <span class="pane-title__dots" aria-hidden="true"></span>
      {@render name()}
    </div>
  {/if}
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
  {#if middle !== undefined}
    <div class="pane-title__middle" class:pane-title__middle--whole={middleWhole}>
      {@render middle()}
    </div>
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

  .pane-title--grip {
    padding-inline-start: var(--pane-title-grip-padding-start);
  }

  .pane-title__name {
    min-width: 0;
    font-size: var(--pane-title-font-size);
    font-weight: var(--pane-title-font-weight);
  }

  /* The handle is the six dots and the name: what stands beside them keeps
     its own clicks. */
  .control-pane-grip {
    display: flex;
    flex: 0 1 auto;
    align-self: stretch;
    align-items: center;
    gap: var(--pane-grip-gap);
    min-width: 0;
    padding: var(--pane-grip-padding);
    border-radius: var(--pane-grip-radius);
    touch-action: none;
    user-select: none;
  }

  .pane-title__middle {
    display: flex;
    flex: 1;
    min-width: 0;
  }

  .pane-title__middle--whole {
    flex: 1 0 auto;
  }

  .pane-title__dots {
    flex: none;
    width: var(--pane-grip-dots-width);
    height: var(--pane-grip-dots-height);
    background-image: radial-gradient(
      circle,
      var(--color-text-muted) var(--pane-grip-dot-radius),
      transparent calc(var(--pane-grip-dot-radius) + var(--pane-grip-dot-edge))
    );
    background-size: var(--pane-grip-dot-step) var(--pane-grip-dot-step);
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
