<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one row of a setting, as the model draws it: its name on the left in
  // a column of one width, the control on the right, and a quiet line below
  // the control that says what the setting does. The control is given the
  // identifier its name labels (`control`).
  import type { Snippet } from 'svelte';

  const {
    label,
    hint,
    control,
  }: {
    label: string;
    hint?: string | undefined;
    control: Snippet<[string]>;
  } = $props();
  const id = $props.id();
</script>

<div class="settings-row">
  <label class="settings-row__label one-line" for={id} id="{id}-label">{label}</label>
  <div class="settings-row__control">
    {@render control(id)}
    {#if hint !== undefined}
      <span class="settings-row__hint">{hint}</span>
    {/if}
  </div>
</div>

<style>
  .settings-row {
    display: grid;
    grid-template-columns: var(--settings-label-width) minmax(0, 1fr);
    align-items: start;
    gap: var(--space-md);
  }

  .settings-row__label {
    display: flex;
    align-items: center;
    min-height: var(--settings-row-height);
    color: var(--color-text);
    font-size: var(--font-size-sm);
  }

  .settings-row__control {
    display: flex;
    flex-direction: column;
    gap: var(--space-xxs);
    min-width: 0;
  }

  .settings-row__hint {
    color: var(--color-text-muted);
    font-size: var(--font-size-xs);
  }
</style>
