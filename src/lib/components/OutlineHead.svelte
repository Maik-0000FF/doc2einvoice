<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The narrow head above the outline, as common outlines have one: a field
  // that searches the outline while the user types, buttons that open and
  // close every section, and the filter for problems. The filter is the one
  // of the form, so that both never differ; the search acts in the outline
  // only. Opening and closing act in the form as well: both share which
  // sections are open.
  //
  // One button opens and closes all, to take little room: it closes while a
  // section is open, as common outlines close first, and opens once all are
  // closed; its picture and its name say what it does next.
  //
  // Where the outline is narrow, the buttons go below the field.
  //
  // | Done                                  | Done to                         |
  // | ------------------------------------- | ------------------------------- |
  // | typed into the field                  | the query, the outline narrows  |
  // | Escape in the field                   | the query emptied               |
  // | arrow down in the field               | the outline takes the focus     |
  // | the button to fold, a section open    | every section closed, in form   |
  // |                                       | and outline                     |
  // | the button to fold, every section     | every section opened            |
  // | closed                                |                                 |
  // | the filter for problems               | the filter of the form switched |
  import ListChevronsDownUp from '@lucide/svelte/icons/list-chevrons-down-up';
  import ListChevronsUpDown from '@lucide/svelte/icons/list-chevrons-up-down';
  import TriangleAlert from '@lucide/svelte/icons/triangle-alert';

  import { i18n, say } from '#lib/i18n/i18n.svelte.ts';

  import Button from './base/Button.svelte';
  import SearchField from './base/SearchField.svelte';
  import { KEY } from './base/keys.ts';

  let {
    query = $bindable(''),
    found,
    problems,
    onproblems,
    anyOpen,
    onfold,
    ondown,
  }: {
    /** What the outline is searched for. */
    query?: string;
    /** How many rows the search found; none while there is no query. */
    found?: number | undefined;
    /** Whether the filter for problems is on, in the form and the outline. */
    problems: boolean;
    onproblems: () => void;
    /** Whether a section is open: the button to fold then closes all. */
    anyOpen: boolean;
    /** Opens every section, or closes every one. */
    onfold: (open: boolean) => void;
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
  <div class="outline-head__buttons">
    <Button
      icon={anyOpen ? ListChevronsDownUp : ListChevronsUpDown}
      label={i18n.t(anyOpen ? 'draft.outline.collapseAll' : 'draft.outline.expandAll')}
      hint={i18n.t(anyOpen ? 'draft.outline.collapseAllHint' : 'draft.outline.expandAllHint')}
      onclick={() => {
        onfold(!anyOpen);
      }}
    />
    <Button
      icon={TriangleAlert}
      label={i18n.t('draft.filter.problems')}
      hint={i18n.t('draft.outline.problemsHint')}
      pressed={problems}
      onclick={onproblems}
    />
  </div>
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
    padding: var(--space-xs);
  }

  .outline-head__search {
    flex: 1 1 var(--outline-search-least);
    min-width: 0;
  }

  .outline-head__buttons {
    display: flex;
    flex: none;
    gap: var(--icon-button-gap);
  }
</style>
