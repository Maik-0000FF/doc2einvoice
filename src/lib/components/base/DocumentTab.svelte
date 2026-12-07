<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts" generics="Key extends string | number">
  // The tabs of the open documents, as common editors draw them in their
  // bar, one for each file: the name of its file, cut short with "…" where it
  // is long, a mark after it where its owner gives one (a dot while changes
  // are not saved), its full name as the hint, a button that closes it, and
  // after the row the button that opens the start page for another file. A
  // tab is "on" while its document is seen, as a page of a list is
  // (states.css, kind `page`). The keys move between the tabs after the ARIA
  // pattern "tabs": only the tab on takes the focus by Tab.
  //
  // | Done                                     | Done to                      |
  // | ---------------------------------------- | ---------------------------- |
  // | a click on a tab, Enter or Space on it   | its document shown           |
  // |                                          | (`onselect`)                 |
  // | ArrowLeft, ArrowRight, Home, End on a    | the tab the key leads to     |
  // | tab                                      | shown, and given the focus   |
  // | a click with the middle button           | its document closed          |
  // |                                          | (`onclose`)                  |
  // | a click on its ×                         | its document closed, and not |
  // |                                          | shown first                  |
  // | Delete on a tab                          | its document closed, as the  |
  // |                                          | ARIA pattern "tabs" closes a |
  // |                                          | tab                          |
  // | a tab neither on, nor under the pointer, | its × not seen; the keyboard |
  // | nor with the focus                       | closes by Delete instead     |
  // | a click on "+"                           | the start page (`onstart`)   |
  import Plus from '@lucide/svelte/icons/plus';
  import X from '@lucide/svelte/icons/x';
  import { tick } from 'svelte';

  import Button from './Button.svelte';
  import Icon from './Icon.svelte';
  import { tabKey } from './tabs.ts';
  import Tooltip from './Tooltip.svelte';

  /** A tab, as its owner describes it. */
  interface Tab {
    /** What names the document to the owner. */
    readonly key: Key;
    /** The name of the document, as its file is named. */
    readonly name: string;
    /** What the hint of the tab says, such as the full name. */
    readonly hint: string;
    /** Whether the document is seen. */
    readonly on: boolean;
    /**
     * A sign after the name, never cut short with it, such as the dot of a
     * document not saved; the hint has to say in words what it means, for
     * assistive technology as well.
     */
    readonly mark?: string | undefined;
    /** The name of the button that closes the document. */
    readonly closeLabel: string;
  }

  const {
    tabs,
    label,
    startLabel,
    startHint,
    onselect,
    onclose,
    onstart,
  }: {
    tabs: readonly Tab[];
    /** The name of the list of documents for assistive technology. */
    label: string;
    /** The name of the button that opens the start page. */
    startLabel: string;
    /** What that button does, as its hint says it. */
    startHint: string;
    onselect: (key: Key) => void;
    onclose: (key: Key) => void;
    onstart: () => void;
  } = $props();

  /** The button of a pointer that closes a tab where it is pressed: the middle one. */
  const MIDDLE_BUTTON = 1;
  /** The keys that choose a tab, as they press a button. */
  const CHOOSING_KEYS: readonly string[] = ['Enter', ' '];
  /** The key that closes a tab, as the ARIA pattern "tabs" has it. */
  const CLOSING_KEY = 'Delete';

  let list = $state<HTMLElement>();

  // The tab that takes the focus by Tab: the one on, else the first.
  const focusable = $derived(
    Math.max(
      0,
      tabs.findIndex((each) => each.on),
    ),
  );

  /** Shows the tab at `at` and gives it the focus, once it is drawn as on. */
  async function moveTo(at: number): Promise<void> {
    const tab = tabs[at];
    if (tab === undefined) {
      return;
    }
    onselect(tab.key);
    await tick();
    list?.querySelectorAll<HTMLElement>('[role="tab"]')[at]?.focus();
  }

  function onkeydown(event: KeyboardEvent, at: number, tab: Tab): void {
    if (event.target !== event.currentTarget) {
      return;
    }
    if (CHOOSING_KEYS.includes(event.key)) {
      event.preventDefault();
      onselect(tab.key);
      return;
    }
    if (event.key === CLOSING_KEY) {
      event.preventDefault();
      onclose(tab.key);
      return;
    }
    const to = tabKey(event, at, tabs.length);
    if (to !== undefined) {
      event.preventDefault();
      void moveTo(to);
    }
  }
</script>

<div class="document-tabs">
  <div class="document-tabs__list" role="tablist" aria-label={label} bind:this={list}>
    {#each tabs as tab, at (tab.key)}
      <Tooltip text={tab.hint}>
        {#snippet children(describedBy: string)}
          <div
            class="control-document-tab"
            data-control="page"
            role="tab"
            tabindex={at === focusable ? 0 : -1}
            aria-selected={tab.on}
            aria-describedby={describedBy}
            onclick={() => {
              onselect(tab.key);
            }}
            onauxclick={(event: MouseEvent) => {
              if (event.button === MIDDLE_BUTTON) {
                event.preventDefault();
                onclose(tab.key);
              }
            }}
            onkeydown={(event: KeyboardEvent) => {
              onkeydown(event, at, tab);
            }}
          >
            <span class="document-tab__name">{tab.name}</span>
            {#if tab.mark !== undefined}
              <span class="document-tab__mark" aria-hidden="true">{tab.mark}</span>
            {/if}
            <button
              class="control-document-close"
              data-control="item"
              type="button"
              tabindex="-1"
              aria-label={tab.closeLabel}
              onclick={(event: MouseEvent) => {
                event.stopPropagation();
                onclose(tab.key);
              }}
            >
              <span class="document-tab__close" class:document-tab__close--shown={tab.on}>
                <Icon drawing={X} size="xs" />
              </span>
            </button>
          </div>
        {/snippet}
      </Tooltip>
    {/each}
  </div>
  <Button icon={Plus} label={startLabel} hint={startHint} size="small" onclick={onstart} />
</div>

<style>
  .document-tabs {
    display: flex;
    align-items: center;
    gap: var(--document-tab-gap);
    min-width: 0;
  }

  .document-tabs__list {
    display: flex;
    min-width: 0;
  }

  /* The tab: its name, and its × over its end. Whether it is lit, under the
     pointer or with the focus (states.css), the × reads from here. */
  .control-document-tab {
    --document-tab-lit: var(--control-lit);

    position: relative;
    display: flex;
    align-items: center;
    min-width: var(--document-tab-least);
    height: var(--document-tab-height);
    padding: 0 calc(var(--document-tab-close) + var(--document-tab-inset)) 0
      var(--document-tab-inset);
    border-radius: var(--radius-md);
    font-size: var(--font-size-sm);
  }

  /* A long name is cut short; the hint says it in full. */
  .document-tab__name {
    max-width: var(--document-tab-name-most);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* The mark stays seen however short the name is cut. */
  .document-tab__mark {
    flex: none;
    padding-left: var(--space-xs);
  }

  .control-document-close {
    position: absolute;
    right: var(--document-tab-close-inset);
    display: flex;
    align-items: center;
    justify-content: center;
    width: var(--document-tab-close);
    height: var(--document-tab-close);
    padding: 0;
    border-style: none;
    border-radius: var(--radius-sm);
  }

  /* The × is seen while the tab is on, or lit. */
  .document-tab__close {
    display: flex;
    opacity: var(--document-tab-lit);
  }

  .document-tab__close--shown {
    opacity: 1;
  }
</style>
