<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one row of a setting, as the model draws it: its name on the left in
  // a column of one width, the control on the right, and a quiet line below
  // the control that says what the setting does. Where there is no room for
  // both, the control stands below its name. The control is given the
  // identifier its name labels (`control`).
  //
  // | The control                          | Its name                         |
  // | ------------------------------------ | -------------------------------- |
  // | one control (a list, a field)        | a label of that control: a click |
  // |                                      | on it gives the control the focus |
  // | a group of controls (segments,       | a text the group names itself    |
  // | swatches), `names="group"`           | by (`<id>-label`): a group is    |
  // |                                      | nothing a label can point at     |
  import type { Snippet } from 'svelte';

  const {
    label,
    hint,
    names = 'control',
    control,
  }: {
    label: string;
    hint?: string | undefined;
    /** What the name stands for: one control, or a group of them. */
    names?: 'control' | 'group';
    control: Snippet<[string]>;
  } = $props();
  const id = $props.id();
</script>

<div class="settings-row">
  {#if names === 'group'}
    <span class="settings-row__label one-line" id="{id}-label">{label}</span>
  {:else}
    <label class="settings-row__label one-line" for={id} id="{id}-label">{label}</label>
  {/if}
  <div class="settings-row__control">
    {@render control(id)}
    {#if hint !== undefined}
      <span class="settings-row__hint">{hint}</span>
    {/if}
  </div>
</div>

<style>
  .settings-row {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: var(--settings-row-gap);
  }

  .settings-row__label {
    display: flex;
    flex: 0 1 var(--settings-label-width);
    align-items: center;
    min-height: var(--settings-row-height);
    color: var(--color-text);
    font-size: var(--settings-row-label-font-size);
  }

  .settings-row__control {
    display: flex;
    flex: 1 1 var(--settings-control-least);
    flex-direction: column;
    gap: var(--settings-row-control-gap);
    min-width: 0;
  }

  .settings-row__hint {
    color: var(--color-text-muted);
    font-size: var(--settings-row-hint-font-size);
  }
</style>
