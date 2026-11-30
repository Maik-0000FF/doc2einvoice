<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one text field of the interface. It shows the value its owner holds.
  // What is typed is reported when the field is left or Enter is pressed, and
  // once the owner has answered, the field shows what the owner holds then:
  // the text if the owner took it over, the old value if not. Escape brings
  // the value of the owner back without reporting anything.
  //
  // What the user is typing is never overwritten: a value the owner sets
  // meanwhile is shown once the field is left alone, and the end of a report
  // resets the field only while it still holds the text that was reported.
  import { tick } from 'svelte';

  import Tooltip from './Tooltip.svelte';

  const {
    value,
    label,
    placeholder,
    hint,
    disabled = false,
    oncommit,
  }: {
    value: string;
    /** The name of the field for assistive technology; it has no visible label. */
    label: string;
    /** What the field shows while it is empty: an example of the form a value takes. */
    placeholder?: string | undefined;
    /** What belongs into the field, shown as a hint on hover and focus. */
    hint?: string | undefined;
    disabled?: boolean;
    /** Reports a text; the field waits until the owner has answered. */
    oncommit: (text: string) => Promise<void>;
  } = $props();

  // `value` is read once here on purpose: the effect below follows it.
  // svelte-ignore state_referenced_locally
  let text = $state(value);
  // The user typed since the field last showed the value of the owner.
  let typed = $state(false);
  // The text reported last, until the owner has answered it.
  let pending: string | undefined;

  $effect(() => {
    if (!typed) {
      text = value;
    }
  });

  function showValue(): void {
    text = value;
    typed = false;
  }

  async function commit(): Promise<void> {
    if (!typed || text === pending) {
      return;
    }
    if (text === value) {
      typed = false;
      return;
    }
    const reported = text;
    pending = reported;
    try {
      await oncommit(reported);
    } catch {
      // The owner says why at its own place; the field shows its value.
    }
    await tick();
    if (pending === reported) {
      pending = undefined;
    }
    if (text === reported) {
      showValue();
    }
  }
</script>

{#snippet control(describedBy: string | undefined)}
  <input
    class="text-field"
    type="text"
    aria-label={label}
    aria-describedby={describedBy}
    {placeholder}
    value={text}
    {disabled}
    oninput={(event) => {
      text = event.currentTarget.value;
      typed = true;
    }}
    onblur={() => {
      void commit();
    }}
    onkeydown={(event) => {
      if (event.key === 'Enter') {
        event.preventDefault();
        void commit();
      } else if (event.key === 'Escape') {
        event.preventDefault();
        showValue();
      }
    }}
  />
{/snippet}

{#if hint === undefined}
  {@render control(undefined)}
{:else}
  <Tooltip text={hint} wide>
    {#snippet children(id: string)}{@render control(id)}{/snippet}
  </Tooltip>
{/if}

<style>
  .text-field {
    box-sizing: border-box;
    width: 100%;
    padding: var(--space-xs) var(--space-sm);
    border: var(--border-width) solid var(--color-border);
    border-radius: var(--radius-md);
    background: var(--color-surface);
    color: inherit;
    font: inherit;
  }

  .text-field::placeholder {
    color: var(--color-text-muted);
  }

  .text-field:disabled {
    color: var(--color-text-muted);
    cursor: not-allowed;
  }
</style>
