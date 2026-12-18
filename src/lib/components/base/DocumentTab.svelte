<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts" generics="Key extends string | number, Choice">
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
  // | a right click, the context key or        | the menu of that tab, as its |
  // | Shift+F10 on a tab                       | owner gives it (`menuOf`)    |
  // | a tab dragged along the row              | it follows the pointer, the  |
  // |                                          | others make room; let go, it |
  // |                                          | is moved there (`onmove`);   |
  // |                                          | Escape puts it back          |
  // | more tabs than fit in the row            | those around the tab on are  |
  // |                                          | shown, the others listed     |
  // |                                          | behind a button at the end   |
  // | a click on "+"                           | the start page (`onstart`)   |
  import ChevronsRight from '@lucide/svelte/icons/chevrons-right';
  import Plus from '@lucide/svelte/icons/plus';
  import X from '@lucide/svelte/icons/x';
  import { flushSync, tick } from 'svelte';

  import Button from './Button.svelte';
  import Icon from './Icon.svelte';
  import Menu from './Menu.svelte';
  import { type MenuEntry, itemsOf } from './menu.ts';
  import { dropPlace, tabKey, tabWindow } from './tabs.ts';
  import Tooltip from './Tooltip.svelte';
  import { KEY } from './keys.ts';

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
    moreLabel,
    moreHint,
    menuOf,
    onselect,
    onclose,
    onmove,
    onmenu,
    onstart,
  }: {
    tabs: readonly Tab[];
    /** The name of the list of documents for assistive technology. */
    label: string;
    /** The name of the button that opens the start page. */
    startLabel: string;
    /** What that button does, as its hint says it. */
    startHint: string;
    /** The name of the button that lists the tabs out of the row, by their count. */
    moreLabel: (count: number) => string;
    /** What that button does, as its hint says it. */
    moreHint: string;
    /** The entries of the menu of a tab; none where it has no menu. */
    menuOf?: ((key: Key) => readonly MenuEntry<Choice>[]) | undefined;
    onselect: (key: Key) => void;
    onclose: (key: Key) => void;
    /** A tab was dragged to another place in the row, counted from the first. */
    onmove?: ((key: Key, place: number) => void) | undefined;
    /** An entry of the menu of a tab was chosen. */
    onmenu?: ((key: Key, choice: Choice) => void) | undefined;
    onstart: () => void;
  } = $props();

  /** The button of a pointer that closes a tab where it is pressed: the middle one. */
  const MIDDLE_BUTTON = 1;
  /** The button of a pointer that drags a tab: the main one. */
  const MAIN_BUTTON = 0;
  /** How far, in pixels, a tab is moved before it counts as dragged, not clicked. */
  const DRAG_THRESHOLD = 4;
  /** The keys that choose a tab, as they press a button. */
  const CHOOSING_KEYS: readonly string[] = [KEY.Enter, KEY.Space];
  /** The key that closes a tab, as the ARIA pattern "tabs" has it. */
  const CLOSING_KEY = KEY.Delete;
  /** The keys that open the menu of a tab, as on every desktop. */
  const MENU_KEY = KEY.ContextMenu;
  const MENU_KEY_WITH_SHIFT = KEY.F10;

  let bar = $state<HTMLElement>();
  let list = $state<HTMLElement>();
  let start = $state<HTMLElement>();
  let more = $state<HTMLElement>();
  // What the row is measured to: the width each tab takes with the gap
  // after it, the room for the tabs, and that of the button that lists the
  // others.
  let widths = $state<readonly number[]>([]);
  let room = $state(Number.POSITIVE_INFINITY);
  let moreWidth = $state(0);

  // The tab on, by its place; the first where none is.
  const onAt = $derived(
    Math.max(
      0,
      tabs.findIndex((each) => each.on),
    ),
  );
  const shown = $derived(tabWindow(widths, onAt, room, moreWidth));
  const inRow = (at: number): boolean => at >= shown.first && at < shown.first + shown.count;
  const outside = $derived(tabs.filter((_, at) => !inRow(at)));
  // The tab that takes the focus by Tab: the one on.
  const focusable = $derived(onAt);

  /** The gap between two tabs, as the style sets it. */
  function gapOf(element: HTMLElement): number {
    return Number.parseFloat(getComputedStyle(element).columnGap) || 0;
  }

  function measure(): void {
    if (bar === undefined || list === undefined) {
      return;
    }
    const gap = gapOf(list);
    widths = [...list.querySelectorAll<HTMLElement>('[role="tab"]')].map(
      (each) => each.offsetWidth + gap,
    );
    const barGap = gapOf(bar);
    room = bar.clientWidth - (start?.offsetWidth ?? 0) - barGap;
    moreWidth = (more?.offsetWidth ?? 0) + barGap;
  }

  // Measured whenever the room or the tabs change; a name cut shorter or a
  // mark added changes the width of its tab.
  $effect(() => {
    if (bar === undefined) {
      return undefined;
    }
    const watch = new ResizeObserver(measure);
    watch.observe(bar);
    return () => {
      watch.disconnect();
    };
  });
  $effect(() => {
    void tabs.map((each) => `${each.name}${each.mark ?? ''}`).join('\n');
    void tick().then(measure);
  });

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

  // The menu of a tab: the tab it was asked at, and the element it opens at.
  let menuAt = $state<{ key: Key; element: HTMLElement }>();
  let menuView = $state<{ openMenu: () => boolean }>();
  const menuEntries = $derived(menuAt === undefined ? [] : (menuOf?.(menuAt.key) ?? []));

  /** Opens the menu of a tab at its element, if it has one. Returns whether it opened. */
  function openMenu(tab: Tab, element: HTMLElement): boolean {
    if (menuOf === undefined || itemsOf(menuOf(tab.key)).length === 0) {
      return false;
    }
    flushSync(() => {
      menuAt = { key: tab.key, element };
    });
    if (menuView?.openMenu() !== true) {
      menuAt = undefined;
      return false;
    }
    return true;
  }

  // A tab being dragged: where it was taken, how far it moved, and the
  // place it would be dropped at; none while no tab is dragged.
  let drag = $state<{ from: number; startX: number; offset: number; moved: boolean }>();
  // A click that ends a drag does not choose the tab.
  let dragEnded = false;

  /** The left edges of the places of the row, the dragged tab taken out. */
  function placeLefts(from: number): number[] {
    const lefts: number[] = [];
    let at = 0;
    for (let index = shown.first; index < shown.first + shown.count; index += 1) {
      if (index === from) {
        continue;
      }
      lefts.push(at);
      at += widths[index] ?? 0;
    }
    lefts.push(at);
    return lefts;
  }

  /** The left edge of the tab at `index` in the row, as drawn before a drag. */
  function leftOf(index: number): number {
    return widths.slice(shown.first, index).reduce((sum, width) => sum + width, 0);
  }

  // The place the dragged tab would go to, counted from the first shown.
  const dropAt = $derived(
    drag?.moved === true
      ? dropPlace(leftOf(drag.from) + drag.offset, placeLefts(drag.from))
      : undefined,
  );

  /** How far a tab is shifted while another is dragged: to make room for it. */
  function shiftOf(index: number): number {
    if (drag === undefined || dropAt === undefined) {
      return 0;
    }
    if (index === drag.from) {
      return drag.offset;
    }
    const from = drag.from - shown.first;
    const at = index - shown.first;
    const width = widths[drag.from] ?? 0;
    if (from < at && at <= dropAt) {
      return -width;
    }
    if (dropAt <= at && at < from) {
      return width;
    }
    return 0;
  }

  // What the pointer does to a tab:
  //
  // | Pointer                                   | Done                          |
  // | ----------------------------------------- | ----------------------------- |
  // | pressed on a tab                          | the tab holds the pointer, so |
  // |                                           | that letting go anywhere ends |
  // |                                           | the press there               |
  // | moved less than the threshold, let go     | a click: the tab is shown     |
  // | moved past the threshold                  | dragged; the others make room |
  // | let go after a drag                       | moved there; the click that   |
  // |                                           | follows chooses nothing       |
  // | moved with no button held (the press was  | the drag ends, nothing moved  |
  // | lost)                                     |                               |
  // | pressed again                             | a click lost after a drag is  |
  // |                                           | forgotten                     |
  function onpointerdown(event: PointerEvent, index: number): void {
    dragEnded = false;
    if (event.button !== MAIN_BUTTON || onmove === undefined) {
      return;
    }
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    drag = { from: index, startX: event.clientX, offset: 0, moved: false };
  }

  function onpointermove(event: PointerEvent): void {
    if (drag === undefined) {
      return;
    }
    if (event.buttons === 0) {
      drag = undefined;
      return;
    }
    const offset = event.clientX - drag.startX;
    const moved = drag.moved || Math.abs(offset) >= DRAG_THRESHOLD;
    drag = { ...drag, offset, moved };
  }

  function onpointerup(): void {
    const ended = drag;
    const place = dropAt;
    drag = undefined;
    if (ended?.moved !== true) {
      return;
    }
    dragEnded = true;
    const tab = tabs[ended.from];
    if (tab !== undefined && place !== undefined) {
      onmove?.(tab.key, shown.first + place);
    }
  }

  function onkeydown(event: KeyboardEvent, at: number, tab: Tab): void {
    if (event.target !== event.currentTarget) {
      return;
    }
    if (event.key === KEY.Escape && drag !== undefined) {
      event.preventDefault();
      drag = undefined;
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
    if (event.key === MENU_KEY || (event.shiftKey && event.key === MENU_KEY_WITH_SHIFT)) {
      if (openMenu(tab, event.currentTarget as HTMLElement)) {
        event.preventDefault();
      }
      return;
    }
    const to = tabKey(event, at, tabs.length);
    if (to !== undefined) {
      event.preventDefault();
      void moveTo(to);
    }
  }
</script>

<svelte:window
  onkeydown={(event: KeyboardEvent) => {
    // Escape puts a dragged tab back wherever the focus is.
    if (event.key === KEY.Escape && drag !== undefined) {
      event.preventDefault();
      drag = undefined;
    }
  }}
/>

<div class="document-tabs" bind:this={bar}>
  <div class="document-tabs__list" role="tablist" aria-label={label} bind:this={list}>
    {#each tabs as tab, at (tab.key)}
      <Tooltip text={tab.hint}>
        {#snippet children(describedBy: string)}
          <div
            class="control-document-tab"
            class:document-tab--out={!inRow(at)}
            data-dragging={drag?.from === at && drag.moved ? '' : undefined}
            style:translate={shiftOf(at) === 0 ? undefined : `${String(shiftOf(at))}px 0`}
            data-control="page"
            role="tab"
            tabindex={at === focusable ? 0 : -1}
            aria-selected={tab.on}
            aria-describedby={describedBy}
            aria-haspopup={menuOf === undefined ? undefined : 'menu'}
            onclick={() => {
              if (dragEnded) {
                dragEnded = false;
                return;
              }
              onselect(tab.key);
            }}
            onauxclick={(event: MouseEvent) => {
              if (event.button === MIDDLE_BUTTON) {
                event.preventDefault();
                onclose(tab.key);
              }
            }}
            oncontextmenu={(event: MouseEvent) => {
              if (openMenu(tab, event.currentTarget as HTMLElement)) {
                event.preventDefault();
              }
            }}
            onpointerdown={(event: PointerEvent) => {
              onpointerdown(event, at);
            }}
            {onpointermove}
            {onpointerup}
            onpointercancel={() => {
              drag = undefined;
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
              onpointerdown={(event: PointerEvent) => {
                event.stopPropagation();
              }}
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
  <!-- The button that lists the tabs out of the row is measured while it is
       not needed as well, so that the row knows the room it takes. -->
  <span
    class="document-tabs__more"
    class:document-tabs__more--idle={outside.length === 0}
    bind:this={more}
  >
    <Menu
      label={moreLabel(outside.length)}
      icon={ChevronsRight}
      compact
      size="small"
      hint={moreHint}
      entries={outside.map((each) => ({
        kind: 'item' as const,
        id: each.key,
        label: each.mark === undefined ? each.name : `${each.name} ${each.mark}`,
        disabled: false,
      }))}
      onchoose={(key: Key) => {
        onselect(key);
      }}
    />
  </span>
  <span class="document-tabs__start" bind:this={start}>
    <Button icon={Plus} label={startLabel} hint={startHint} size="small" onclick={onstart} />
  </span>
</div>
{#if menuAt !== undefined}
  {@const opened = menuAt}
  <Menu
    bind:this={menuView}
    label={tabs.find((each) => each.key === opened.key)?.name ?? ''}
    opensAt={opened.element}
    entries={menuEntries}
    onchoose={(choice: Choice) => {
      onmenu?.(opened.key, choice);
    }}
    onclose={() => {
      menuAt = undefined;
    }}
  />
{/if}

<style>
  /* The row takes the room its owner gives it, so that it knows how many
     tabs fit; the tabs, the button that lists the others and "+" keep to
     its start. */
  .document-tabs {
    position: relative;
    display: flex;
    flex: 1 1 auto;
    align-items: center;
    gap: var(--document-tab-gap);
    min-width: 0;
  }

  .document-tabs__list {
    display: flex;
    flex: none;
    min-width: 0;
  }

  .document-tabs__more,
  .document-tabs__start {
    display: flex;
    flex: none;
  }

  /* A tab out of the row, and the button that lists such tabs while there
     is none: unseen and out of the flow, but laid out, so that their width
     can be measured. */
  .document-tab--out,
  .document-tabs__more--idle {
    position: absolute;
    visibility: hidden;
    pointer-events: none;
  }

  /* The dragged tab is drawn over the others it passes. */
  .control-document-tab[data-dragging] {
    z-index: var(--layer-grip);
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
    border-radius: var(--document-tab-radius);
    font-size: var(--document-tab-font-size);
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
    padding-left: var(--document-tab-mark-padding-left);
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
    border-radius: var(--document-close-radius);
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
