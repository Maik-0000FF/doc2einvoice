<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one field to search with: a magnifier before the text, what the
  // search found said small at its end, and the box of every field
  // (base.css, `field-box`). It searches while the user types; what it
  // searches, its owner decides with the text it binds.
  //
  // | Done                                 | The field                         |
  // | ------------------------------------ | --------------------------------- |
  // | a letter typed                       | the text grows, the owner sees it |
  // | Escape, text in it                   | emptied; the key goes no further, |
  // |                                      | so that no dialog or menu around  |
  // |                                      | it closes                         |
  // | Escape, nothing in it                | handed on                         |
  // | another key                          | handed to the owner (`onkeydown`) |
  // | what was found given (`aside`)       | said at its end, the text keeps   |
  // |                                      | clear of it                       |
  import Search from '@lucide/svelte/icons/search';

  import Icon from './Icon.svelte';

  let {
    value = $bindable(''),
    label,
    aside,
    onkeydown,
  }: {
    /** The text searched for. */
    value?: string;
    /** The name of the field, also shown in it while it is empty. */
    label: string;
    /** What the search found, such as a count, said small at the end. */
    aside?: string | undefined;
    /** A key the field does not take itself, such as an arrow down to a list. */
    onkeydown?: ((event: KeyboardEvent) => void) | undefined;
  } = $props();

  let input = $state<HTMLInputElement>();

  /** Gives the field the focus. */
  export function focus(): void {
    input?.focus();
  }

  function keydown(event: KeyboardEvent): void {
    if (event.key === 'Escape' && value !== '') {
      event.preventDefault();
      event.stopPropagation();
      value = '';
      return;
    }
    onkeydown?.(event);
  }
</script>

<div class="search-field">
  <span class="search-field__icon"><Icon drawing={Search} size="sm" /></span>
  <!-- A text field said to be a search, not one of type search: the system
       would draw a button of its own in it that empties it. -->
  <input
    bind:this={input}
    bind:value
    class="control-search-field field-box"
    class:control-search-field--aside={aside !== undefined}
    data-control="field"
    type="text"
    role="searchbox"
    aria-label={label}
    placeholder={label}
    spellcheck="false"
    autocomplete="off"
    onkeydown={keydown}
  />
  {#if aside !== undefined}
    <span class="search-field__aside">{aside}</span>
  {/if}
</div>

<style>
  .search-field {
    position: relative;
    display: flex;
    align-items: center;
    min-width: 0;
  }

  /* The magnifier stands in the box, before the text, and takes no press:
     a press on it reaches the field. */
  .search-field__icon {
    position: absolute;
    left: var(--space-sm);
    display: flex;
    color: var(--color-text-muted);
    pointer-events: none;
  }

  .control-search-field {
    padding-inline-start: calc(var(--space-sm) + var(--icon-size-sm) + var(--space-xs));
  }

  .control-search-field--aside {
    padding-inline-end: var(--search-aside-room);
  }

  .search-field__aside {
    position: absolute;
    right: var(--space-sm);
    color: var(--color-text-muted);
    font-size: var(--font-size-xs);
    pointer-events: none;
  }
</style>
