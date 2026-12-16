<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The narrow head above the outline, as common outlines have one: a field
  // that searches the outline while the user types. The search acts in the
  // outline only. What acts in the form as well stands above the form, where
  // it is in reach whether the outline is shown or not.
  //
  // | Done                                  | Done to                         |
  // | ------------------------------------- | ------------------------------- |
  // | typed into the field                  | the query, the outline narrows  |
  // | Escape in the field                   | the query emptied               |
  // | arrow down in the field               | the outline takes the focus     |
  import { i18n, say } from '#lib/i18n/i18n.svelte.ts';

  import SearchField from './base/SearchField.svelte';
  import { KEY } from './base/keys.ts';

  let {
    query = $bindable(''),
    found,
    ondown,
  }: {
    /** What the outline is searched for. */
    query?: string;
    /** How many rows the search found; none while there is no query. */
    found?: number | undefined;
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

<div class="outline-head">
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
</div>

<style>
  .outline-head {
    display: flex;
    align-items: center;
    min-height: var(--pane-head-height);
    padding: var(--space-xs);
  }

  .outline-head__search {
    flex: 1;
    min-width: 0;
  }
</style>
