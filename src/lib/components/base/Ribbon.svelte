<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts" generics="Item">
  // The one ribbon of the interface: the dark row at the top of the window,
  // for what its owner puts there (`lead`, `trail`), a row of tabs, after the
  // ARIA pattern "tabs", and below it the toolbar of the tab chosen, its
  // groups named (RibbonRow.svelte, where they also give way in a narrow
  // window).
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
     * What leads the dark row above the tabs, such as the file menu.
     */
    lead?: Snippet;
    /**
     * What stands after it in that row, in the room it leaves, such as the
     * tabs of the open documents.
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
  {#if lead !== undefined || trail !== undefined}
    <div class="ribbon__bar" data-bar>
      {@render lead?.()}
      {#if trail !== undefined}
        <div class="ribbon__trail">{@render trail()}</div>
      {/if}
    </div>
  {/if}
  <div class="ribbon__head">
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
          data-control="tab"
          data-label={entry.label}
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
        <RibbonRow label={tab.label} groups={tab.groups} {item} {entryOf} {onpick} {texts} />
      {/key}
    </div>
  {/if}
</div>

<style>
  .ribbon {
    display: flex;
    flex-direction: column;
    background: var(--color-ground);
    border-bottom: var(--ribbon-border-bottom);
  }

  /* The dark row at the top: what stands in it takes its colours (states.css,
     `data-bar`). */
  .ribbon__bar {
    display: flex;
    align-items: center;
    gap: var(--ribbon-bar-gap);
    height: var(--ribbon-bar-height);
    padding: var(--ribbon-bar-padding);
    background: var(--color-bar);
    color: var(--color-on-bar);
  }

  .ribbon__head {
    display: flex;
    align-items: center;
    gap: var(--ribbon-head-gap);
    height: var(--ribbon-head-height);
    padding: var(--ribbon-head-padding);
    border-bottom: var(--ribbon-head-border-bottom);
  }

  /* What stands last takes the room that is left. */
  .ribbon__trail {
    display: flex;
    flex: 1;
    min-width: 0;
  }

  .ribbon__tabs {
    display: flex;
    gap: var(--ribbon-tabs-gap);
  }

  /* A tab at rest; under the pointer and chosen, states.css draws it (kind
     `tab`). Its name stands there a second time in bold, unseen, so that a
     tab keeps its width as it is chosen. */
  .control-tab {
    display: inline-flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    height: var(--ribbon-tab-height);
    padding: var(--ribbon-tab-padding);
    border-style: none;
    border-radius: var(--ribbon-tab-radius);
    font-size: var(--ribbon-tab-font-size);
    --control-ink: var(--color-text);
  }

  .control-tab::after {
    height: 0;
    overflow: hidden;
    visibility: hidden;
    content: attr(data-label) / '';
    font-weight: var(--ribbon-tab-chosen-font-weight);
  }

  .ribbon__panel {
    padding: var(--ribbon-panel-padding);
  }
</style>
