<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The tab of the open document, as common editors draw one in their bar:
  // the name of its file, cut short with "…" where it is long, a mark after
  // it where its owner gives one (a dot while changes are not saved), its
  // full name as the hint, a button that closes it, and beside it the button that
  // opens the start page for another file. The tab is "on" while the
  // document is seen, as a page of a list is (states.css, kind `page`).
  //
  // | Done                                     | Done to                      |
  // | ---------------------------------------- | ---------------------------- |
  // | a click on the tab, Enter or Space on it | the document shown           |
  // |                                          | (`onselect`)                 |
  // | a click with the middle button           | the document closed          |
  // |                                          | (`onclose`)                  |
  // | a click on its ×                         | the document closed, and not |
  // |                                          | shown first                  |
  // | Delete on the tab                        | the document closed, as the  |
  // |                                          | ARIA pattern "tabs" closes a |
  // |                                          | tab                          |
  // | the tab neither on, nor under the        | its × not seen; the keyboard |
  // | pointer, nor with the focus              | closes by Delete instead     |
  // | a click on "+"                           | the start page (`onstart`)   |
  import Plus from '@lucide/svelte/icons/plus';
  import X from '@lucide/svelte/icons/x';

  import Button from './Button.svelte';
  import Icon from './Icon.svelte';
  import Tooltip from './Tooltip.svelte';

  const {
    name,
    hint,
    on,
    mark,
    label,
    closeLabel,
    startLabel,
    startHint,
    onselect,
    onclose,
    onstart,
  }: {
    /** The name of the document, as its file is named. */
    name: string;
    /** What the hint of the tab says, such as the full name. */
    hint: string;
    /** Whether the document is seen. */
    on: boolean;
    /**
     * A sign after the name, never cut short with it, such as the dot of a
     * document not saved; the hint has to say in words what it means, for
     * assistive technology as well.
     */
    mark?: string | undefined;
    /** The name of the list of documents for assistive technology. */
    label: string;
    /** The name of the button that closes the document. */
    closeLabel: string;
    /** The name of the button that opens the start page. */
    startLabel: string;
    /** What that button does, as its hint says it. */
    startHint: string;
    onselect: () => void;
    onclose: () => void;
    onstart: () => void;
  } = $props();

  /** The button of a pointer that closes a tab where it is pressed: the middle one. */
  const MIDDLE_BUTTON = 1;
  /** The keys that choose a tab, as they press a button. */
  const CHOOSING_KEYS: readonly string[] = ['Enter', ' '];
  /** The key that closes a tab, as the ARIA pattern "tabs" has it. */
  const CLOSING_KEY = 'Delete';
</script>

<div class="document-tabs">
  <div class="document-tabs__list" role="tablist" aria-label={label}>
    <Tooltip text={hint}>
      {#snippet children(describedBy: string)}
        <div
          class="control-document-tab"
          data-control="page"
          role="tab"
          tabindex="0"
          aria-selected={on}
          aria-describedby={describedBy}
          onclick={onselect}
          onauxclick={(event: MouseEvent) => {
            if (event.button === MIDDLE_BUTTON) {
              event.preventDefault();
              onclose();
            }
          }}
          onkeydown={(event: KeyboardEvent) => {
            if (event.target !== event.currentTarget) {
              return;
            }
            if (CHOOSING_KEYS.includes(event.key)) {
              event.preventDefault();
              onselect();
            } else if (event.key === CLOSING_KEY) {
              event.preventDefault();
              onclose();
            }
          }}
        >
          <span class="document-tab__name">{name}</span>
          {#if mark !== undefined}
            <span class="document-tab__mark" aria-hidden="true">{mark}</span>
          {/if}
          <button
            class="control-document-close"
            data-control="item"
            type="button"
            tabindex="-1"
            aria-label={closeLabel}
            onclick={(event: MouseEvent) => {
              event.stopPropagation();
              onclose();
            }}
          >
            <span class="document-tab__close" class:document-tab__close--shown={on}>
              <Icon drawing={X} size="xs" />
            </span>
          </button>
        </div>
      {/snippet}
    </Tooltip>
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
