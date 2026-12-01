<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts" generics="Value extends string">
  // The one choice list of the interface. It shows the value its owner holds:
  // a choice is reported, and it stays shown only if the owner takes it over.
  // An owner that disables the control instead is acting on the choice; once
  // it enables the control again, a choice it did not take over is withdrawn.
  import { tick } from 'svelte';

  import Tooltip from './Tooltip.svelte';

  const {
    id,
    label,
    value,
    options,
    disabled = false,
    hint,
    onchange,
  }: {
    /** Lets a label name the control. */
    id: string;
    /** The name of the control for assistive technology, where no label names it. */
    label?: string;
    value: Value;
    options: readonly { value: Value; label: string }[];
    disabled?: boolean;
    /** What the choice decides, shown as a hint on hover and focus. */
    hint?: string;
    onchange: (value: Value) => void;
  } = $props();

  let control = $state<HTMLSelectElement>();

  function showValue(): void {
    if (control !== undefined && !disabled) {
      control.value = value;
    }
  }

  // Waits until the owner has answered the choice, by taking it over or by
  // disabling the control; one that did neither has refused it.
  async function settle(chosen: Value): Promise<void> {
    onchange(chosen);
    await tick();
    showValue();
  }

  $effect(showValue);
</script>

{#snippet list(describedBy: string | undefined)}
  <select
    class="control-select"
    data-control="field"
    bind:this={control}
    {id}
    aria-label={label}
    aria-describedby={describedBy}
    {value}
    {disabled}
    onchange={(event) => {
      // Only a script can put a value that is no option into the element.
      const chosen = options.find((option) => option.value === event.currentTarget.value);
      if (chosen === undefined) {
        showValue();
        return;
      }
      void settle(chosen.value);
    }}
  >
    {#each options as option (option.value)}
      <option value={option.value}>{option.label}</option>
    {/each}
  </select>
{/snippet}

{#if hint === undefined}
  {@render list(undefined)}
{:else}
  <Tooltip text={hint}>
    {#snippet children(describedBy: string)}{@render list(describedBy)}{/snippet}
  </Tooltip>
{/if}

<style>
  /* A choice at rest; focus and disabled come from states.css (kind
     `field`). */
  .control-select {
    --control-ground: var(--color-control-fill);
    --control-border: var(--color-control-border);

    padding: var(--space-xs) var(--space-sm);
    border-width: var(--border-width);
    border-style: solid;
    border-radius: var(--radius-md);
  }
</style>
