<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The narrow head above the outline, as common outlines have one: a field
  // that searches the outline while the user types, and the buttons that act
  // on all sections (SectionTools.svelte). The search acts in the outline
  // only, the buttons in the form as well.
  //
  // Where the outline is narrow, the buttons go below the field.
  //
  // | Done                                  | Done to                         |
  // | ------------------------------------- | ------------------------------- |
  // | typed into the field                  | the query, the outline narrows  |
  // | Escape in the field                   | the query emptied               |
  // | arrow down in the field               | the outline takes the focus     |
  import type { Snippet } from 'svelte';

  import { i18n, say } from '#lib/i18n/i18n.svelte.ts';

  import SearchField from './base/SearchField.svelte';
  import { KEY } from './base/keys.ts';

  let {
    query = $bindable(''),
    found,
    tools,
    ondown,
  }: {
    /** What the outline is searched for. */
    query?: string;
    /** How many rows the search found; none while there is no query. */
    found?: number | undefined;
    /** The buttons beside the field. */
    tools: Snippet;
    /** The arrow down in the field: the outline is to take the focus. */
    ondown: () => void;
  } = $props();

  const aside = $derived(
    found === undefined
      ? undefined
      : found === 0
        ? i18n.t('draft.outline.foundNone')
        : i18n.t('draft.outline.found', { count: found }),
  );
</script>

<div class="outline-head pane-head">
  <div class="outline-head__search">
    <SearchField
      {say}
      bind:value={query}
      label={i18n.t('draft.outline.search')}
      placeholder={i18n.t('draft.outline.searchShort')}
      {aside}
      onkeydown={(event: KeyboardEvent) => {
        if (event.key === KEY.ArrowDown) {
          event.preventDefault();
          ondown();
        }
      }}
    />
  </div>
  <div class="outline-head__tools">{@render tools()}</div>
</div>

<style>
  /* The field takes the room the buttons leave, at least its least width;
     below that, the buttons go to the next line. Field and buttons stand as
     far apart as the buttons among themselves. */
  .outline-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--icon-button-gap);
    min-height: var(--pane-head-height);
    padding: var(--outline-head-padding);
  }

  .outline-head__search {
    flex: 1 1 var(--outline-search-least);
    min-width: 0;
  }

  .outline-head__tools {
    display: flex;
    flex: none;
    gap: var(--icon-button-gap);
  }
</style>
