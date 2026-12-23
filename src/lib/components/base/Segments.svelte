<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts" generics="Value extends string">
  // The one row of segments of the interface: a choice of a few values side by
  // side, as the model draws its segmented buttons, after the ARIA pattern
  // "radio group" (← / → choose the next, Pos1 / Ende the first and last).
  // The segment chosen is "on" (states.css, `aria-checked`).
  //
  // | A segment that cannot be chosen (`unavailable`) | Then                 |
  // | ----------------------------------------------- | -------------------- |
  // | pointed at                                      | its hint says why    |
  // | clicked                                         | nothing              |
  // | next by the keys                                | passed over          |
  // | becomes so with the focus on it                 | keeps the focus: it  |
  // |                                                 | is the same element  |
  import { tabKey } from './tabs.ts';
  import Tooltip from './Tooltip.svelte';

  let {
    id,
    labelledBy,
    label,
    options,
    value = $bindable(),
  }: {
    id?: string | undefined;
    /** The element that names the group. */
    labelledBy?: string | undefined;
    /** The name of the group, where no element names it. */
    label?: string | undefined;
    options: readonly {
      readonly value: Value;
      readonly label: string;
      /** Why it cannot be chosen just now; none where it can. */
      readonly unavailable?: string | undefined;
    }[];
    value: Value;
  } = $props();

  let group = $state<HTMLElement>();

  function onkeydown(event: KeyboardEvent): void {
    const free = options.filter((option) => option.unavailable === undefined);
    const at = free.findIndex((option) => option.value === value);
    const to = tabKey(event, at, free.length);
    const option = to === undefined ? undefined : free[to];
    if (option !== undefined) {
      event.preventDefault();
      value = option.value;
      group?.querySelectorAll<HTMLElement>('[role="radio"]')[options.indexOf(option)]?.focus();
    }
  }
</script>

{#snippet segment(option: (typeof options)[number], at: number, describedBy?: string)}
  <button
    class="control-segment"
    class:control-segment--first={at === 0}
    class:control-segment--last={at === options.length - 1}
    data-control="surface"
    type="button"
    role="radio"
    aria-checked={option.value === value}
    aria-disabled={option.unavailable === undefined ? undefined : true}
    aria-describedby={describedBy}
    tabindex={option.value === value ? 0 : -1}
    onclick={() => {
      if (option.unavailable === undefined) {
        value = option.value;
      }
    }}
  >
    {option.label}
  </button>
{/snippet}

<div
  {id}
  class="segments"
  role="radiogroup"
  aria-labelledby={labelledBy}
  aria-label={label}
  tabindex="-1"
  bind:this={group}
  {onkeydown}
>
  {#each options as option, at (option.value)}
    <Tooltip text={option.unavailable ?? ''} quiet={option.unavailable === undefined}>
      {#snippet children(describedBy: string)}
        {@render segment(option, at, option.unavailable === undefined ? undefined : describedBy)}
      {/snippet}
    </Tooltip>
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

    height: var(--segment-height);
    padding: var(--segment-padding);
    border-width: var(--segment-border-width);
    border-style: solid;
    font-size: var(--segment-font-size);
  }

  .control-segment:not(.control-segment--first) {
    margin-left: var(--segment-next-margin-left);
  }

  .control-segment--first {
    border-radius: var(--segment-first-radius);
  }

  .control-segment--last {
    border-radius: var(--segment-last-radius);
  }
</style>
