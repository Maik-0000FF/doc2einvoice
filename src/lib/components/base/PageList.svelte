<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts" generics="Id extends string">
  // The one list of pages of a dialog: a column of the pages to choose from,
  // as the settings of the model show them on their left, after the ARIA
  // pattern "tabs" set upright (↑ / ↓, Pos1, Ende). The page chosen is "on"
  // (states.css, kind `page`); what it shows, the owner draws beside it.
  import Icon from './Icon.svelte';
  import type { IconDrawing } from './icon.ts';
  import { tabKey } from './tabs.ts';

  let {
    label,
    pages,
    chosen = $bindable(),
    panel,
  }: {
    /** The name of the list for assistive technology. */
    label: string;
    pages: readonly { readonly id: Id; readonly label: string; readonly icon: IconDrawing }[];
    chosen: Id;
    /** The id of the element that shows the page chosen. */
    panel: string;
  } = $props();

  let list = $state<HTMLElement>();

  function onkeydown(event: KeyboardEvent): void {
    const at = pages.findIndex((page) => page.id === chosen);
    const to = tabKey(event, at, pages.length, true);
    const page = to === undefined ? undefined : pages[to];
    if (page !== undefined) {
      event.preventDefault();
      chosen = page.id;
      list?.querySelectorAll<HTMLElement>('[role="tab"]')[to ?? 0]?.focus();
    }
  }
</script>

<div
  class="page-list"
  role="tablist"
  aria-label={label}
  aria-orientation="vertical"
  tabindex="-1"
  bind:this={list}
  {onkeydown}
>
  {#each pages as page (page.id)}
    <button
      class="control-page-tab"
      data-control="page"
      type="button"
      role="tab"
      aria-selected={page.id === chosen}
      aria-controls={panel}
      tabindex={page.id === chosen ? 0 : -1}
      onclick={() => {
        chosen = page.id;
      }}
    >
      <Icon drawing={page.icon} size="sm" />
      <span class="page-list__label one-line">{page.label}</span>
    </button>
  {/each}
</div>

<style>
  /* The column of the model: a quiet ground, a line on its right, rows of
     one height with a small gap. */
  .page-list {
    display: flex;
    flex-direction: column;
    gap: var(--page-list-gap);
    box-sizing: border-box;
    width: var(--page-list-width);
    min-width: var(--page-list-least-width);
    padding: var(--page-list-padding);
    border-right: var(--page-list-border-right);
    background: var(--color-ground);
  }

  .control-page-tab {
    display: flex;
    align-items: center;
    gap: var(--page-tab-gap);
    height: var(--page-tab-height);
    padding: var(--page-tab-padding);
    border-style: none;
    border-radius: var(--page-tab-radius);
    font-size: var(--page-tab-font-size);
    text-align: start;
  }

  .page-list__label {
    min-width: 0;
  }
</style>
