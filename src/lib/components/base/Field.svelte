<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one field of a form: its name above it as its label, the identifier
  // small beside the name and where the value came from on the right; below,
  // the control with its actions beside it, and below that what the owner
  // says of the value. The labels of settings stand on the left instead
  // (SettingsRow.svelte); a field of the form takes the whole width, as its
  // names are long. It reports when the pointer or the focus comes to it;
  // the area of fields reports when they leave (FieldArea.svelte).
  import type { Snippet } from 'svelte';

  const {
    name,
    identifier,
    meta,
    onpoint,
    onfocus,
    control,
    actions,
    children,
  }: {
    /** The visible name, which labels the control. */
    name: string;
    /** The identifier of what the field is for, such as `BT-27`. */
    identifier: string;
    /** Where the value came from, such as "read · page 1". */
    meta?: string | undefined;
    /** Reports that the pointer came to the field. */
    onpoint?: () => void;
    /** Reports that the focus came into the field. */
    onfocus?: () => void;
    /** The control, given the identifier the name labels. */
    control: Snippet<[string]>;
    /** The actions beside the control. */
    actions?: Snippet;
    /** What is said of the value below the control. */
    children?: Snippet;
  } = $props();

  const id = $props.id();
</script>

<div
  class="field"
  onpointerenter={onpoint}
  onfocusin={onfocus}
  role="group"
  aria-labelledby="{id}-name"
>
  <div class="field__head">
    <label class="field__name" id="{id}-name" for={id}>{name}</label>
    <span class="field__identifier">{identifier}</span>
    {#if meta !== undefined}
      <span class="field__meta">{meta}</span>
    {/if}
  </div>
  <div class="field__row">
    <div class="field__control">{@render control(id)}</div>
    {#if actions !== undefined}
      <div class="field__actions">{@render actions()}</div>
    {/if}
  </div>
  {#if children !== undefined}
    <div class="field__notes">{@render children()}</div>
  {/if}
</div>

<style>
  .field {
    display: flex;
    flex-direction: column;
    gap: var(--space-xxs);
  }

  .field__head {
    display: flex;
    align-items: baseline;
    gap: var(--space-sm);
    min-width: 0;
  }

  .field__name {
    color: var(--color-text);
    font-size: var(--font-size-sm);
    overflow-wrap: anywhere;
  }

  .field__identifier,
  .field__meta {
    flex: none;
    color: var(--color-text-muted);
    font-size: var(--font-size-xs);
  }

  .field__meta {
    margin-left: auto;
  }

  .field__row {
    display: flex;
    align-items: flex-start;
    gap: var(--space-xs);
  }

  .field__control {
    flex: 1;
    min-width: 0;
  }

  .field__actions {
    display: flex;
    flex: none;
    gap: var(--space-xxs);
  }

  .field__notes {
    display: flex;
    flex-direction: column;
    gap: var(--space-xxs);
  }
</style>
