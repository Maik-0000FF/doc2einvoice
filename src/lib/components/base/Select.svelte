<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts" generics="Value extends string">
  // The one choice list of the interface. It shows the value its owner holds:
  // a choice is reported, and it stays shown only if the owner takes it over.
  // An owner that disables the control instead is acting on the choice; once
  // it enables the control again, a choice it did not take over is withdrawn.
  //
  // An option may have a short text: closed, the list shows that of the
  // value chosen, open it shows the full text of every option, so that a
  // narrow list still says in full what can be chosen.
  //
  // | Options                         | Closed, the list shows       |
  // | ------------------------------- | ---------------------------- |
  // | without a short text            | the text of the value        |
  // | the value with a short text     | the short text               |
  // | the value without one, others   | the text of the value        |
  // | with one                        |                              |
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
    options: readonly { value: Value; label: string; short?: string | undefined }[];
    disabled?: boolean;
    /** What the choice decides, shown as a hint on hover and focus. */
    hint?: string;
    onchange: (value: Value) => void;
  } = $props();

  let control = $state<HTMLSelectElement>();

  // Whether an option has a short text: only then does the list stand in a
  // frame of its own that holds it, so that every other list is laid out as
  // before.
  const shortens = $derived(options.some((option) => option.short !== undefined));
  // The short text the closed list shows, where the value chosen has one.
  const short = $derived(options.find((option) => option.value === value)?.short);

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
  {#if shortens}
    <span class="select">
      {@render choice(describedBy)}
      {#if short !== undefined}
        <!-- Drawn over the closed list in place of its own text, which is
             hidden; the list is named and read by the option chosen. -->
        <span class="select__short" class:select__short--disabled={disabled} aria-hidden="true">
          {short}
        </span>
      {/if}
    </span>
  {:else}
    {@render choice(describedBy)}
  {/if}
{/snippet}

{#snippet choice(describedBy: string | undefined)}
  <select
    class="control-select"
    class:control-select--short={short !== undefined}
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

  .select {
    position: relative;
    display: block;
  }

  /* With a short text, the list hides its own and the short one stands over
     it; the options of the open list keep the ink of the text. */
  .control-select--short {
    --control-ink: transparent;

    width: 100%;
  }

  .control-select--short option {
    color: var(--color-text);
  }

  .select__short {
    position: absolute;
    inset-block: 0;
    left: calc(var(--space-sm) + var(--border-width));
    display: flex;
    align-items: center;
    color: var(--color-text);
    pointer-events: none;
  }

  /* As half opaque as the list it stands over, while that is disabled. */
  .select__short--disabled {
    opacity: var(--disabled-opacity);
  }
</style>
