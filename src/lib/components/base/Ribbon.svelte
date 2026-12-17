<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts" generics="Item">
  // The one ribbon of the interface: a row of tabs, after the ARIA pattern
  // "tabs", and below it the toolbar of the tab chosen, its groups named
  // (RibbonRow.svelte, where they also give way in a narrow window).
  // What stands on which tab its owner says with `tabs`; how each item is
  // drawn, with `item`, and as an entry of a list, with `entryOf`. The keys
  // of the tabs are in tabs.ts, those of the toolbar in toolbar.ts.
  //
  // | What happens                      | The ribbon                            |
  // | --------------------------------- | ------------------------------------- |
  // | it is drawn                       | the first tab chosen, in tab order    |
  // | click on a tab                    | that tab chosen, its toolbar shown    |
  // | arrow keys on a tab               | the next tab chosen and focused       |
  // | Tab from the chosen tab           | into the toolbar of that tab          |
  // | a tab chosen from outside         | that tab chosen, the focus where it is |
  import type { Snippet } from 'svelte';

  import { tabKey } from './tabs.ts';
  import type { MenuItem } from './menu.ts';
  import type { RibbonTab, RibbonTexts } from './ribbon.ts';
  import RibbonRow from './RibbonRow.svelte';

  const {
    label,
    tabs,
    item,
    entryOf,
    onpick,
    texts,
    lead,
    trail,
  }: {
    /** The name of the ribbon for assistive technology. */
    label: string;
    tabs: readonly RibbonTab<Item>[];
    /**
     * Draws the button of an item; while that is not shown, it is given the
     * element that stands in for it, where a menu of it opens instead.
     */
    item: Snippet<[Item, HTMLElement | undefined]>;
    /** An item as an entry of the list of its group. */
    entryOf: (item: Item) => MenuItem<Item>;
    /** An item was chosen in such a list. */
    onpick: (item: Item) => void;
    texts: RibbonTexts;
    /**
     * What stands before the tabs, in their row, such as the file menu; the
     * toolbar below then reaches from the left edge as the tabs' row does.
     */
    lead?: Snippet;
    /**
     * What stands after the tabs, in their row, in the room they leave, such
     * as the tab of the open document.
     */
    trail?: Snippet;
  } = $props();

  const id = $props.id();

  let chosen = $state(0);
  let tabList = $state<HTMLElement>();

  const tab = $derived(tabs[chosen]);

  /**
   * Chooses the tab at a position, counted from zero, as a click on it does:
   * what stands on it is drawn then, such as a menu a key is to open.
   */
  export function chooseTab(position: number): void {
    if (position >= 0 && position < tabs.length) {
      choose(position, false);
    }
  }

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
          class="control-tab"
          data-control="surface"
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
    {#if trail !== undefined}
      <div class="ribbon__trail">{@render trail()}</div>
    {/if}
  </div>
  {#if tab !== undefined}
    <div class="ribbon__panel" role="tabpanel" id="{id}-panel" aria-labelledby="{id}-tab-{chosen}">
      {#key chosen}
        <RibbonRow label={tab.label} groups={tab.groups} {item} {entryOf} {onpick} {texts} />
      {/key}
    </div>
  {/if}
</div>

<style>
  .ribbon {
    display: flex;
    flex-direction: column;
    padding-top: var(--ribbon-padding-top);
    background: var(--color-surface);
    border-bottom: var(--ribbon-border-bottom);
  }

  /* The row of the tabs, led by what the owner puts before them. */
  .ribbon__head {
    display: flex;
    align-items: center;
    gap: var(--ribbon-head-gap);
    padding: var(--ribbon-head-padding);
    border-bottom: var(--ribbon-head-border-bottom);
  }

  /* What stands after the tabs takes the room they leave, apart from them. */
  .ribbon__trail {
    display: flex;
    flex: 1;
    min-width: 0;
    padding-left: var(--ribbon-trail-padding-left);
  }

  .ribbon__tabs {
    display: flex;
    gap: var(--ribbon-tabs-gap);
  }

  /* A tab at rest: a line below that the tab chosen colours in the accent
     (states.css, kind `surface`). */
  .control-tab {
    padding: var(--ribbon-tab-padding);
    border-style: none none solid;
    border-width: 0 0 var(--focus-ring-width);
    --control-ink: var(--color-text);
  }

  .ribbon__panel {
    padding: var(--ribbon-panel-padding);
  }
</style>
