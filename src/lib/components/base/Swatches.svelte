<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts" generics="Value extends string">
  // The one row of colour fields of the interface, as the model draws its
  // swatches: a field of the colour in a frame, the one chosen ringed in the
  // accent (states.css, kind `swatch`), its name on hover. After the ARIA
  // pattern "radio group": ← / → choose the next, Pos1 / Ende the first and
  // last. A colour seen through is shown over the paper it lies on.
  import { tabKey } from './tabs.ts';
  import Tooltip from './Tooltip.svelte';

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
    /** Each colour: its value, its name, and the colour itself (a CSS colour). */
    options: readonly { readonly value: Value; readonly label: string; readonly color: string }[];
    value: Value;
    /** The choice is kept, but cannot be changed, as while what it colours is off. */
    disabled?: boolean;
  } = $props();

  let group = $state<HTMLElement>();

  function onkeydown(event: KeyboardEvent): void {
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
  class="swatches"
  role="radiogroup"
  aria-labelledby={labelledBy}
  tabindex="-1"
  bind:this={group}
  {onkeydown}
>
  {#each options as option (option.value)}
    <Tooltip text={option.label}>
      <button
        class="control-swatch"
        data-control="swatch"
        type="button"
        role="radio"
        aria-checked={option.value === value}
        aria-label={option.label}
        tabindex={option.value === value ? 0 : -1}
        {disabled}
        onclick={() => {
          value = option.value;
        }}
      >
        <span class="swatches__colour" style:--swatch-colour={option.color}></span>
      </button>
    </Tooltip>
  {/each}
</div>

<style>
  .swatches {
    display: flex;
    flex-wrap: wrap;
    gap: var(--swatches-gap);
  }

  /* A field of 34 pixels, the colour inset by 2, as the model draws it. */
  .control-swatch {
    display: block;
    width: var(--swatch-size);
    height: var(--swatch-size);
    padding: var(--swatch-inset);
    border-style: none;
    border-radius: var(--swatch-radius);
  }

  .swatches__colour {
    display: block;
    width: 100%;
    height: 100%;
    box-sizing: border-box;
    border: var(--swatches-colour-border);
    border-radius: var(--swatches-colour-radius);
    background: linear-gradient(var(--swatch-colour), var(--swatch-colour)), var(--color-paper);
  }
</style>
