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
  // order they stand here. The control is described by these two and not by
  // the card: of an element unseen that describes another, as the card is
  // when the focus comes, parts marked as hidden are read as well.
  import type { HintParts } from './hint.ts';
  import Icon from './Icon.svelte';
  import Key from './Key.svelte';

  const {
    name,
    icon,
    keys,
    text,
    id,
  }: HintParts & {
    /** The identifier of what describes the control: the text and the keys. */
    id: string;
  } = $props();
</script>

<span class="hint-card" class:hint-card--keyed={keys !== undefined}>
  {#if icon !== undefined}
    <Icon drawing={icon} size="card" />
  {/if}
  <strong class="hint-card__name" aria-hidden="true">{name}</strong>
  <span class="hint-card__description" {id}>
    <!-- A card with nothing to say beyond its name, as a step of the
         history that changed no value, keeps no empty row for it. -->
    {#if text !== ''}
      <span class="hint-card__text">{text}</span>
    {/if}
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
    /* A text of several lines keeps them. */
    white-space: pre-line;
  }

  /* The keys take a column of their own, where there are any. */
  .hint-card--keyed {
    grid-template-columns: auto 1fr auto;
  }

  .hint-card__name {
    grid-area: 1 / 2;
    font-size: var(--tooltip-card-name-size);
    white-space: nowrap;
  }

  /* Only for what it says: its parts stand in the grid of the card. */
  .hint-card__description {
    display: contents;
  }

  .hint-card__keys {
    display: inline-flex;
    grid-area: 1 / 3;
    margin-inline-start: var(--hint-card-keys-margin-inline-start);
    font-size: var(--tooltip-card-name-size);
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
