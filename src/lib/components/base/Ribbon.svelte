<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts" generics="Item">
  // The one ribbon of the interface: a row of tabs, after the ARIA pattern
  // "tabs", and below it the toolbar of the tab chosen, its groups named.
  // What stands on which tab its owner says with `tabs`; how each item is
  // drawn, with `item`. The keys of the tabs are in tabs.ts, those of the
  // toolbar in toolbar.ts.
  //
  // | What happens                      | The ribbon                            |
  // | --------------------------------- | ------------------------------------- |
  // | it is drawn                       | the first tab chosen, in tab order    |
  // | click on a tab                    | that tab chosen, its toolbar shown    |
  // | arrow keys on a tab               | the next tab chosen and focused       |
  // | Tab from the chosen tab           | into the toolbar of that tab          |
  import type { Snippet } from 'svelte';

  import { tabKey } from './tabs.ts';
  import Toolbar from './Toolbar.svelte';

  /** A tab: its name, and its groups with their names and items. */
  interface RibbonTab {
    readonly label: string;
    readonly groups: readonly { readonly label: string; readonly items: readonly Item[] }[];
  }

  const {
    label,
    tabs,
    item,
    lead,
  }: {
    /** The name of the ribbon for assistive technology. */
    label: string;
    tabs: readonly RibbonTab[];
    item: Snippet<[Item]>;
    /**
     * What stands before the tabs, in their row, such as the file menu; the
     * toolbar below then reaches from the left edge as the tabs' row does.
     */
    lead?: Snippet;
  } = $props();

  const id = $props.id();

  let chosen = $state(0);
  let tabList = $state<HTMLElement>();

  const tab = $derived(tabs[chosen]);

  function choose(position: number, focus: boolean): void {
    chosen = position;
    if (focus) {
      tabList?.querySelectorAll<HTMLElement>('[role="tab"]')[position]?.focus();
    }
  }

  function onkeydown(event: KeyboardEvent): void {
    const to = tabKey(event, chosen, tabs.length);
    if (to !== undefined) {
      event.preventDefault();
      choose(to, true);
    }
  }
</script>

<div class="ribbon">
  <div class="ribbon__head">
    {#if lead !== undefined}
      <div class="ribbon__lead">{@render lead()}</div>
    {/if}
    <div
      class="ribbon__tabs"
      role="tablist"
      aria-label={label}
      tabindex="-1"
      bind:this={tabList}
      {onkeydown}
    >
      {#each tabs as entry, position (position)}
        <button
          class="ribbon__tab"
          type="button"
          role="tab"
          id="{id}-tab-{position}"
          aria-selected={position === chosen}
          aria-controls="{id}-panel"
          tabindex={position === chosen ? 0 : -1}
          onclick={() => {
            choose(position, false);
          }}
        >
          {entry.label}
        </button>
      {/each}
    </div>
  </div>
  {#if tab !== undefined}
    <div class="ribbon__panel" role="tabpanel" id="{id}-panel" aria-labelledby="{id}-tab-{chosen}">
      {#key chosen}
        <Toolbar
          label={tab.label}
          groups={tab.groups.map((group) => group.items)}
          names={tab.groups.map((group) => group.label)}
          {item}
        />
      {/key}
    </div>
  {/if}
</div>

<style>
  .ribbon {
    display: flex;
    flex-direction: column;
    background: var(--color-surface);
    border-bottom: var(--border-width) solid var(--color-border);
  }

  /* The row of the tabs, led by what the owner puts before them. */
  .ribbon__head {
    display: flex;
    align-items: center;
    gap: var(--space-sm);
    padding: 0 var(--space-sm);
    border-bottom: var(--border-width) solid var(--color-border);
  }

  .ribbon__tabs {
    display: flex;
    gap: var(--space-xs);
  }

  .ribbon__tab {
    padding: var(--space-xs) var(--space-md);
    border: none;
    border-bottom: var(--focus-ring-width) solid transparent;
    background: transparent;
    color: var(--color-text);
    cursor: pointer;
  }

  .ribbon__tab:hover:not([aria-selected='true']) {
    background: var(--color-hover);
  }

  /* The tab chosen: a soft ground and a line in the accent below. */
  .ribbon__tab[aria-selected='true'] {
    border-bottom-color: var(--color-accent);
    background: var(--color-accent-soft);
  }

  .ribbon__panel {
    padding: var(--space-xs) var(--space-sm);
  }
</style>
