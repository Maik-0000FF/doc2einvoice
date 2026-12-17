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
  // | what was found given (`aside`)       | said beside it, as wide as it is; |
  // |                                      | it describes the field, so that a |
  // |                                      | screen reader says it with it     |
  import Search from '@lucide/svelte/icons/search';

  import type { Say } from './actions.ts';
  import { NO_SYSTEM_TEXT_HELP } from './fields.ts';
  import Icon from './Icon.svelte';
  import TextMenu from './TextMenu.svelte';
  import { KEY } from './keys.ts';

  let {
    value = $bindable(''),
    label,
    placeholder = label,
    aside,
    controls,
    active,
    onkeydown,
    say,
  }: {
    /** The text searched for. */
    value?: string;
    /** The name of the field for assistive technology. */
    label: string;
    /** What the field shows while it is empty; without it, its name. */
    placeholder?: string;
    /** What the search found, such as a count, said small beside it. */
    aside?: string | undefined;
    /** The identifier of the list below the field it goes through while it keeps the focus. */
    controls?: string | undefined;
    /** The identifier of the entry of that list at hand. */
    active?: string | undefined;
    /** A key the field does not take itself, such as an arrow down to a list. */
    onkeydown?: ((event: KeyboardEvent) => void) | undefined;
    /** How the field gets the texts of its menu. */
    say: Say;
  } = $props();

  let input = $state<HTMLInputElement>();
  const asideId = $props.id();

  /** Gives the field the focus. */
  export function focus(): void {
    input?.focus();
  }

  function keydown(event: KeyboardEvent): void {
    if (event.key === KEY.Escape && value !== '') {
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
    data-control="field"
    type="text"
    role="searchbox"
    aria-label={label}
    {placeholder}
    aria-controls={controls}
    aria-activedescendant={active}
    aria-describedby={aside === undefined ? undefined : asideId}
    {...NO_SYSTEM_TEXT_HELP}
    onkeydown={keydown}
  />
  <TextMenu field={input} {say} />
  {#if aside !== undefined}
    <span class="search-field__aside" id={asideId}>{aside}</span>
  {/if}
</div>

<style>
  /* The field takes the room that what was found leaves beside it. */
  .search-field {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--search-field-gap);
    min-width: 0;
  }

  /* The magnifier stands in the box, before the text, and takes no press:
     a press on it reaches the field. */
  .search-field__icon {
    position: absolute;
    left: var(--search-field-icon-left);
    display: flex;
    color: var(--color-text-muted);
    pointer-events: none;
  }

  .control-search-field {
    flex: 1;
    min-width: 0;
    padding-inline-start: var(--search-field-padding-inline-start);
  }

  .search-field__aside {
    flex: none;
    color: var(--color-text-muted);
    font-size: var(--search-field-aside-font-size);
    white-space: nowrap;
  }
</style>
