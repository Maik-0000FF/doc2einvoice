<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // A hint as a card (hint.ts): the icon on the left, beside it the name in
  // bold with the keys at the end of the row, and the text below both over
  // the whole width.
  // The name is for the eye alone: assistive technology has it from the
  // control the hint describes, and hears the text and then the keys, in the
  // order they stand here.
  import type { HintParts } from './hint.ts';
  import Icon from './Icon.svelte';
  import Key from './Key.svelte';

  const { name, icon, keys, text }: HintParts = $props();
</script>

<span class="hint-card">
  {#if icon !== undefined}
    <Icon drawing={icon} size="card" />
  {/if}
  <span class="hint-card__text">{text}</span>
  <span class="hint-card__row">
    <strong aria-hidden="true">{name}</strong>
    {#if keys !== undefined}
      <span class="hint-card__keys"><Key {keys} /></span>
    {/if}
  </span>
</span>

<style>
  .hint-card {
    display: grid;
    grid-template-columns: auto 1fr;
    align-items: center;
    gap: var(--tooltip-card-gap-block) var(--tooltip-card-gap-inline);
    min-width: var(--tooltip-card-width);
    white-space: normal;
  }

  .hint-card__row {
    display: flex;
    grid-area: 1 / 2;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-md);
    font-size: var(--tooltip-card-name-size);
    white-space: nowrap;
  }

  .hint-card__keys {
    display: inline-flex;
    flex: none;
    color: var(--color-text-muted);
  }

  /* It takes the width of the card and gives it none. */
  .hint-card__text {
    grid-area: 2 / 1 / auto / -1;
    width: 0;
    min-width: 100%;
    color: var(--color-text-muted);
  }
</style>
