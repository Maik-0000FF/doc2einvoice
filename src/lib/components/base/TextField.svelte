<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script module lang="ts">
  /** How the user gave up what was typed: Escape, or the shown value typed again. */
  export type RevertedBy = 'escape' | 'unchanged';
</script>

<script lang="ts" generics="Reason">
  // The one text field of the interface. It shows the value its owner holds.
  // What is typed is reported when the field is left or Enter is pressed, and
  // once the owner has answered, the field shows what the owner holds then:
  // the text if the owner took it over, the old value if not. Escape brings
  // the value of the owner back and reports only that the typing was given up.
  //
  // What the user is typing is never overwritten: a value the owner sets
  // meanwhile is shown once the field is left alone, and the end of a report
  // resets the field only while it still holds the text that was reported.
  import { tick } from 'svelte';

  import Tooltip from './Tooltip.svelte';

  const {
    value,
    id,
    label,
    placeholder,
    hint,
    disabled = false,
    show = (shown: string): string => shown,
    read = (typed: string): { value: string } => ({ value: typed }),
    onrefuse,
    onrevert,
    oncommit,
  }: {
    value: string;
    /** What the field shows while it is empty: an example of the form a value takes. */
    placeholder?: string | undefined;
    /** What belongs into the field, shown as a hint on hover and focus. */
    hint?: string | undefined;
    disabled?: boolean;
    /**
     * How the value of the owner is shown, as the user reads it; the value
     * itself if not given.
     */
    show?: (value: string) => string;
    /**
     * How what the user typed is read as a value of the owner: the value, or
     * why it cannot be read. Taken as it is if not given.
     */
    read?: (typed: string) => { value: string } | { refused: Reason };
    /** Reports why a typed text cannot be read; nothing is reported to `oncommit` then. */
    onrefuse?: (reason: Reason) => void;
    /**
     * Reports that the user gave up what was typed, and how: Escape, or the
     * shown value typed again and left or confirmed.
     */
    onrevert?: (how: RevertedBy) => void;
    /** Reports a value; the field waits until the owner has answered. */
    oncommit: (value: string) => Promise<void>;
  } & (
    | {
        /** Lets a visible label name the field (`<label for>`). */
        id: string;
        label?: never;
      }
    | {
        id?: never;
        /** The name of the field for assistive technology, where no label names it. */
        label: string;
      }
  ) = $props();

  // What the field shows of the value of the owner. Every comparison with
  // what is typed is made with this, never with the value itself: a value
  // shown as `1.234,50` and typed again as `1.234,50` is no change.
  const shownValue = $derived(show(value));

  // `value` is read once here on purpose: the effect below follows it.
  // svelte-ignore state_referenced_locally
  let text = $state(show(value));
  // The user typed since the field last showed the value of the owner.
  let typed = $state(false);
  // The text reported last, until the owner has answered it.
  let pending: string | undefined;

  $effect(() => {
    if (!typed) {
      text = shownValue;
    }
  });

  function showValue(): void {
    text = shownValue;
    typed = false;
  }

  async function commit(): Promise<void> {
    if (!typed || text === pending) {
      return;
    }
    if (text === shownValue) {
      typed = false;
      onrevert?.('unchanged');
      return;
    }
    const result = read(text);
    if ('refused' in result) {
      // What cannot be read stays in the field, to be corrected.
      onrefuse?.(result.refused);
      return;
    }
    const reported = text;
    pending = reported;
    try {
      await oncommit(result.value);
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
    class="control-text-field"
    data-control="field"
    type="text"
    {id}
    aria-label={id === undefined ? label : undefined}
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
        onrevert?.('escape');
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
  /* A field at rest; focus and disabled come from states.css (kind
     `field`). */
  .control-text-field {
    --control-ground: var(--color-control-fill);
    --control-border: var(--color-control-border);

    box-sizing: border-box;
    width: 100%;
    padding: var(--space-xs) var(--space-sm);
    border-width: var(--border-width);
    border-style: solid;
    border-radius: var(--radius-md);
    font: inherit;
  }

  .control-text-field::placeholder {
    color: var(--color-text-muted);
  }
</style>
