<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts" generics="Value extends string">
  // The one row of segments of the interface: a choice of a few values side by
  // side, as the model draws its segmented buttons, after the ARIA pattern
  // "radio group" (← / → choose the next, Pos1 / Ende the first and last).
  // The segment chosen is "on" (states.css, `aria-checked`).
  import { tabKey } from './tabs.ts';

  let {
    id,
    labelledBy,
    options,
    value = $bindable(),
    disabled = false,
  }: {
    id?: string | undefined;
    /** The element that names the group. */
    labelledBy?: string | undefined;
    options: readonly { readonly value: Value; readonly label: string }[];
    value: Value;
    /** The choice is kept, but cannot be changed, as while what it sets is off. */
    disabled?: boolean;
  } = $props();

  let group = $state<HTMLElement>();

  function onkeydown(event: KeyboardEvent): void {
    if (disabled) {
      return;
    }
    const at = options.findIndex((option) => option.value === value);
    const to = tabKey(event, at, options.length);
    const option = to === undefined ? undefined : options[to];
    if (option !== undefined) {
      event.preventDefault();
      value = option.value;
      group?.querySelectorAll<HTMLElement>('[role="radio"]')[to ?? 0]?.focus();
    }
  }
</script>

<div
  {id}
  class="segments"
  role="radiogroup"
  aria-labelledby={labelledBy}
  tabindex="-1"
  bind:this={group}
  {onkeydown}
>
  {#each options as option (option.value)}
    <button
      class="control-segment"
      data-control="surface"
      type="button"
      role="radio"
      aria-checked={option.value === value}
      tabindex={option.value === value ? 0 : -1}
      {disabled}
      onclick={() => {
        value = option.value;
      }}
    >
      {option.label}
    </button>
  {/each}
</div>

<style>
  .segments {
    display: inline-flex;
  }

  /* Side by side, sharing their edges, as the model's: each as wide as its
     word and a margin. */
  .control-segment {
    --control-ground: var(--color-control-fill);
    --control-border: var(--color-control-border);

    height: var(--settings-row-height);
    padding: 0 var(--space-sm);
    border-width: var(--border-width);
    border-style: solid;
    font-size: var(--font-size-sm);
  }

  .control-segment + .control-segment {
    margin-left: calc(-1 * var(--border-width));
  }

  .control-segment:first-child {
    border-radius: var(--radius-md) 0 0 var(--radius-md);
  }

  .control-segment:last-child {
    border-radius: 0 var(--radius-md) var(--radius-md) 0;
  }
</style>
