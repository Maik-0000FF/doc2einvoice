<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one button of the interface: every button is this element, so its
  // look and its behaviour are set here and nowhere else.
  import type { Snippet } from 'svelte';

  import Icon from './Icon.svelte';
  import Tooltip from './Tooltip.svelte';

  import type { IconDrawing } from './icon.ts';

  const {
    children,
    icon,
    emphasis = 'secondary',
    type = 'button',
    disabled = false,
    busy = false,
    label,
    hint,
    onclick,
  }: {
    /** The visible text; a button with only an icon has none and needs a `label`. */
    children?: Snippet;
    /** The icon before the text, or the button itself where it has no text. */
    icon?: IconDrawing;
    /** A primary button is the main action of its view; there is one at most. */
    emphasis?: 'primary' | 'secondary';
    /** A submit button closes the dialog whose form it is in. */
    type?: 'button' | 'submit';
    disabled?: boolean;
    /** The action of the button is running; it cannot be pressed meanwhile. */
    busy?: boolean;
    /**
     * The name of the button for assistive technology, where its visible
     * text is the same on many buttons ("Restore" in every row). It has to
     * contain the visible text, so that a user who speaks that text still
     * finds the button (WCAG 2.5.3, label in name).
     */
    label?: string;
    /** What pressing the button does, shown as a hint where its text does not say it. */
    hint?: string;
    onclick?: () => void;
  } = $props();
</script>

{#snippet control(describedBy: string | undefined)}
  <button
    class="button button--{emphasis}"
    class:button--icon={children === undefined}
    class:button--busy={busy}
    {type}
    disabled={disabled || busy}
    aria-label={label}
    aria-describedby={describedBy}
    {onclick}
  >
    {#if icon !== undefined}
      <Icon drawing={icon} />
    {/if}
    {@render children?.()}
  </button>
{/snippet}

{#if hint === undefined}
  {@render control(undefined)}
{:else}
  <Tooltip text={hint}>
    {#snippet children(id: string)}{@render control(id)}{/snippet}
  </Tooltip>
{/if}

<style>
  .button {
    display: inline-flex;
    align-items: center;
    gap: var(--space-xs);
    border: var(--border-width) solid var(--color-control-border);
    border-radius: var(--radius-md);
    background: var(--color-control-fill);
    cursor: pointer;
  }

  .button--primary {
    padding: var(--space-sm) var(--space-lg);
    font-weight: var(--font-weight-bold);
    border-color: var(--color-accent);
    background: var(--color-accent);
    color: var(--color-on-accent);
  }

  .button--secondary {
    padding: var(--space-xs) var(--space-md);
  }

  /* A button that is only an icon is as high as one with text, and square. */
  .button--icon {
    padding: var(--space-xs);
  }

  .button:disabled {
    color: var(--color-text-muted);
    cursor: not-allowed;
  }

  /* A main action that cannot be pressed looks like any other that cannot. */
  .button--primary:disabled {
    border-color: var(--color-control-border);
    background: var(--color-control-fill);
  }

  .button--busy:disabled {
    cursor: progress;
  }
</style>
