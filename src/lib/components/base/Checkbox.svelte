<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one checkbox of the interface, as the model draws it: a box of 14
  // pixels, ticked in the accent, its label beside it; a click on the label
  // ticks it as well. After the ARIA pattern "checkbox"; Space ticks it. Its
  // look in every state comes from states.css (kind `check`).
  import Check from '@lucide/svelte/icons/check';

  import Icon from './Icon.svelte';

  let {
    label,
    labelledBy,
    checked = $bindable(),
    disabled = false,
  }: {
    label: string;
    /**
     * What names the checkbox before its own label, where that alone says too
     * little, such as the name of the row it stands in ("Pointed at, Show").
     */
    labelledBy?: string | undefined;
    checked: boolean;
    disabled?: boolean;
  } = $props();

  const id = $props.id();
</script>

<span class="checkbox">
  <button
    {id}
    class="control-checkbox"
    data-control="check"
    type="button"
    role="checkbox"
    aria-checked={checked}
    aria-labelledby={labelledBy === undefined ? undefined : `${labelledBy} ${id}-label`}
    {disabled}
    onclick={() => {
      checked = !checked;
    }}
  >
    <Icon drawing={Check} size="xs" />
  </button>
  <label class="checkbox__label" id="{id}-label" for={id}>{label}</label>
</span>

<style>
  .checkbox {
    display: inline-flex;
    align-items: center;
    gap: var(--checkbox-gap);
  }

  /* The box at rest: the ground and frame of a control; ticked, hover and
     focus come from states.css. */
  .control-checkbox {
    --control-ground: var(--color-control-fill);
    --control-border: var(--color-control-border);

    display: inline-grid;
    place-items: center;
    width: var(--checkbox-size);
    height: var(--checkbox-size);
    padding: 0;
    border-width: var(--checkbox-border-width);
    border-style: solid;
    border-radius: var(--checkbox-radius);
  }

  .checkbox__label {
    font-size: var(--checkbox-label-font-size);
  }
</style>
