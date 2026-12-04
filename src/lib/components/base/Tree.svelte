<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts" generics="Id, Choice">
  // The one tree of the interface, after the ARIA pattern "tree view" and as
  // the model draws it: rows of one height, each standing in by its depth, an
  // arrow before a row that holds others, the row chosen on the soft accent
  // and in bold, a bar down the side of the row the user is at and a fainter
  // one at the rows that lead to it. What the keys do is in tree.ts. The rows
  // come as a flat list in the order they are shown; which are open is the
  // owner's to keep, so that it can open the way to a row from outside.
  //
  // | What happens                           | The tree                          |
  // | -------------------------------------- | --------------------------------- |
  // | click on a row                         | the row is chosen                 |
  // | click on the arrow of a row            | the row opens or closes, and is   |
  // |                                        | not chosen                        |
  // | a key (tree.ts)                        | the focus moves, a row opens,     |
  // |                                        | closes or is chosen               |
  // | Tab into the tree                      | the focus on the row it was on    |
  // |                                        | last, at first on the first       |
  // | the owner names a row to show          | it is scrolled into view; the     |
  // |                                        | focus stays where it is           |
  // | the rows change                        | the focus stays on its row; where |
  // |                                        | that is gone, on the row now at   |
  // |                                        | its place, or on the last where   |
  // |                                        | the tree is shorter               |
  // | the owner gives the tree the focus     | on the row the keys are on: true; |
  // |                                        | without a row, nowhere: false     |
  //
  // The menu of a row. The tree has one, drawn only while it is open, at
  // the row it was asked at; the tree keeps the key of that row alone and
  // reads the row afresh, so that its entries and what is chosen are those
  // of the row as it stands now. Where the focus goes when the menu closes
  // is the menu's to say (Menu.svelte); the tree hands it on only where the
  // menu was taken away under it.
  //
  // | What happens                           | The menu                 | The focus           |
  // | -------------------------------------- | ------------------------ | ------------------- |
  // | a right click, Ctrl+click on macOS,    | opens below the row, its | on its first entry  |
  // | the key of the context menu or         | entries made now         |                     |
  // | Shift+F10 on a row                     |                          |                     |
  // | the same on a row that offers nothing  | does not open; the click | stays               |
  // |                                        | or key is the window's   |                     |
  // | the same on its row while it is open   | stays open               | stays in it: the    |
  // |                                        |                          | press does not move |
  // |                                        |                          | it                  |
  // | the same on another row while open     | opens at that row        | on its first entry  |
  // | Escape, or an entry chosen             | closes, taken down       | back on the row     |
  // | a click beside it, the focus leaving   | closes, taken down       | stays where it went |
  // | it, the window losing the focus        |                          |                     |
  // | its entries fewer or none while open   | as Menu.svelte says      | as Menu.svelte says |
  // | the draft changes while it is open     | entries and choice of    | stays               |
  // |                                        | the row as it stands now |                     |
  // | its row goes while it is open          | taken down               | on the row now at   |
  // |                                        |                          | its place           |
  // | the tree has no menu any more while it | taken down               | on the row now at   |
  // | is open                                |                          | its place           |
  // | a row that offers something            | it says so to assistive  |                     |
  // |                                        | technology               |                     |
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import { flushSync, tick, untrack } from 'svelte';

  import Icon from './Icon.svelte';
  import Menu from './Menu.svelte';
  import type { MenuEntry } from './menu.ts';
  import { MAC_OS } from './actions.ts';
  import { asksForMenu } from './pointer.ts';
  import { rowName, treeKey, type TreeRow } from './tree.ts';

  const {
    label,
    rows,
    selected,
    shown,
    ontoggle,
    onchoose,
    menu,
  }: {
    /** The name of the tree for assistive technology. */
    label: string;
    rows: readonly TreeRow<Id>[];
    /** The key of the row that is chosen, if one is. */
    selected?: string | undefined;
    /** The key of a row to scroll into view, as often as it changes. */
    shown?: string | undefined;
    ontoggle: (id: Id, open: boolean) => void;
    onchoose: (id: Id) => void;
    /** What can be done with a row, from its menu; the tree has none without. */
    menu?:
      | {
          /** The name of the menu of a row, for assistive technology. */
          readonly label: (row: TreeRow<Id>) => string;
          /**
           * Whether a row offers anything, asked before its entries are
           * made; every row does where this is not given.
           */
          readonly offers?: (id: Id) => boolean;
          readonly entries: (id: Id) => readonly MenuEntry<Choice>[];
          readonly onchoose: (id: Id, choice: Choice) => void;
        }
      | undefined;
  } = $props();

  // The menu while it is open, the key of its row, and the elements of the
  // rows by their keys, to open the menu below one; a row taken down leaves
  // null behind.
  let menuView = $state<{ openMenu: () => void }>();
  let menuKey = $state<string>();
  const rowElements: Record<string, HTMLElement | null | undefined> = $state({});
  const menuRow = $derived(
    menuKey === undefined ? undefined : rows.find((row) => row.key === menuKey),
  );
  const menuAt = $derived(menuRow === undefined ? undefined : rowElements[menuRow.key]);

  function offers(row: TreeRow<Id>): boolean {
    return menu !== undefined && (menu.offers?.(row.id) ?? true);
  }

  let list = $state<HTMLElement>();
  // The key of the row the keys are on: it keeps the place of the Tab key;
  // and where it stood, for when that row is gone.
  let onKey = $state<string>();
  let onPosition = 0;

  /** What finds a row of the tree among its elements. */
  const ROW = '[role="treeitem"]';

  // The position of the row the keys are on; where it is gone, the row now
  // at its place, or the last.
  const at = $derived.by(() => {
    const found = rows.findIndex((row) => row.key === onKey);
    return found >= 0 ? found : Math.max(0, Math.min(onPosition, rows.length - 1));
  });

  function standOn(position: number): void {
    onKey = rows[position]?.key;
    onPosition = position;
  }

  // Where the row the keys were on is gone, the row that took its place
  // is the one they are on from then on: the row that went does not take
  // the place back when it comes again.
  $effect.pre(() => {
    if (onKey !== undefined && !rows.some((row) => row.key === onKey)) {
      untrack(() => {
        standOn(at);
      });
    }
  });

  function focusRow(position: number): void {
    standOn(position);
    list?.querySelectorAll<HTMLElement>(ROW)[position]?.focus();
  }

  /**
   * Gives the focus to the row the keys are on, as after what it stood on
   * went. Returns whether a row took it: none does in a tree without rows.
   */
  export function focus(): boolean {
    if (rows[at] === undefined) {
      return false;
    }
    focusRow(at);
    return true;
  }

  // Opens the menu at a row, with the focus first on the row, so that the
  // menu gives it back there. Returns whether the row has a menu: where it
  // offers nothing, the click or the key is left to the window.
  function openMenuAt(position: number): boolean {
    const row = rows[position];
    if (row === undefined || !offers(row)) {
      return false;
    }
    if (menuKey === row.key) {
      return true;
    }
    focusRow(position);
    // The menu is drawn at the row at once, so that it opens in the same
    // turn as the click or the key.
    flushSync(() => {
      menuKey = row.key;
    });
    menuView?.openMenu();
    return true;
  }

  // The menu was taken away under the focus, its row gone or the menu of
  // the tree: the focus goes to the row now at its place, where it went
  // nowhere.
  async function menuTakenAway(): Promise<void> {
    menuKey = undefined;
    await tick();
    const active = document.activeElement;
    if (active === null || active === document.body) {
      focus();
    }
  }

  $effect.pre(() => {
    if (menuKey !== undefined && (menu === undefined || menuAt === undefined || menuAt === null)) {
      untrack(() => {
        void menuTakenAway();
      });
    }
  });

  function onkeydown(event: KeyboardEvent): void {
    const outcome = treeKey(event, at, rows);
    if (outcome.kind === 'none') {
      return;
    }
    if (outcome.kind === 'menu') {
      if (openMenuAt(outcome.at)) {
        event.preventDefault();
      }
      return;
    }
    event.preventDefault();
    const row = outcome.kind === 'stay' ? undefined : rows[outcome.at];
    if (row === undefined) {
      return;
    }
    switch (outcome.kind) {
      case 'focus':
        focusRow(outcome.at);
        return;
      case 'toggle':
        ontoggle(row.id, outcome.open);
        return;
      case 'choose':
        onchoose(row.id);
    }
  }

  // The row the owner names is brought into view, without the focus: when
  // the owner names another, not each time the rows are drawn anew, as on
  // every change of a value.
  $effect(() => {
    if (shown === undefined) {
      return;
    }
    untrack(() => {
      const position = rows.findIndex((row) => row.key === shown);
      if (position >= 0) {
        list?.querySelectorAll<HTMLElement>(ROW)[position]?.scrollIntoView({ block: 'nearest' });
      }
    });
  });
</script>

<!-- The keys of the rows reach the tree here. -->
<ul class="tree" role="tree" aria-label={label} bind:this={list} {onkeydown}>
  {#each rows as row, position (row.key)}
    <!-- A click chooses the row; the keys are those of the tree around it. -->
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <li
      class="control-tree-row"
      class:tree__row--selected={row.key === selected}
      class:tree__row--here={row.mark === 'here'}
      class:tree__row--branch={row.mark === 'branch'}
      data-control="item"
      role="treeitem"
      aria-label={rowName(row)}
      aria-level={row.depth + 1}
      aria-expanded={row.expandable ? row.open : undefined}
      aria-selected={row.key === selected}
      tabindex={position === at ? 0 : -1}
      title={row.hint}
      style:--tree-depth={row.depth}
      onfocus={() => {
        standOn(position);
      }}
      onclick={() => {
        standOn(position);
        onchoose(row.id);
      }}
      aria-haspopup={offers(row) ? 'menu' : undefined}
      bind:this={rowElements[row.key]}
      onpointerdown={(event: PointerEvent) => {
        // A press for the menu on the row of the open menu is no press
        // beside it: the menu stays, and the click that follows keeps it.
        if (menuKey === row.key && asksForMenu(event, MAC_OS)) {
          event.stopPropagation();
        }
      }}
      onmousedown={(event: MouseEvent) => {
        // Nor does it take the focus out of the menu.
        if (menuKey === row.key && asksForMenu(event, MAC_OS)) {
          event.preventDefault();
        }
      }}
      oncontextmenu={(event: MouseEvent) => {
        if (openMenuAt(position)) {
          event.preventDefault();
        }
      }}
    >
      {#if row.expandable}
        <!-- The arrow is a part of the row: the keys of the row open it. -->
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <span
          class="tree__arrow"
          onclick={(event) => {
            event.stopPropagation();
            standOn(position);
            ontoggle(row.id, !row.open);
          }}
        >
          <Icon drawing={row.open ? ChevronDown : ChevronRight} size="xs" />
        </span>
      {:else}
        <span class="tree__arrow"></span>
      {/if}
      <span class="tree__label">{row.label}</span>
      {#if row.aside !== undefined}
        <span class="tree__aside" class:tree__aside--warns={row.warns === true}>{row.aside}</span>
      {/if}
    </li>
  {/each}
</ul>
{#if menu !== undefined && menuRow !== undefined && menuAt !== undefined && menuAt !== null}
  <Menu
    bind:this={menuView}
    label={menu.label(menuRow)}
    opensAt={menuAt}
    entries={menu.entries(menuRow.id)}
    onchoose={(choice: Choice) => {
      menu.onchoose(menuRow.id, choice);
    }}
    onclose={() => {
      menuKey = undefined;
    }}
  />
{/if}

<style>
  .tree {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  /* A row at rest; under the pointer, with the focus of the keyboard and
     chosen as every row (states.css, kind `item`). It stands in by its
     depth, as the model sets a row of its tree. */
  .control-tree-row {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--space-xs);
    height: var(--tree-row-height);
    padding-inline: calc(var(--tree-inset) + var(--tree-depth) * var(--tree-indent)) var(--space-sm);
    border-radius: var(--radius-sm);
    font-size: var(--font-size-sm);
  }

  .tree__row--selected {
    font-weight: var(--font-weight-bold);
  }

  /* The bar down the side of the row the user is at, and the fainter and
     thinner one at the rows that lead to it. */
  .tree__row--here::before,
  .tree__row--branch::before {
    position: absolute;
    inset-block: var(--space-xxs);
    left: 0;
    border-radius: var(--radius-xs);
    background: var(--color-accent);
    content: '';
  }

  .tree__row--here::before {
    width: var(--tree-bar-here);
  }

  .tree__row--branch::before {
    width: var(--tree-bar-branch);
    opacity: var(--tree-bar-branch-opacity);
  }

  .tree__arrow {
    display: flex;
    flex: none;
    align-items: center;
    justify-content: center;
    width: var(--icon-size-xs);
    color: var(--color-text-muted);
  }

  /* A name longer than the row is cut short; the hint says it in full. */
  .tree__label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .tree__aside {
    flex: none;
    color: var(--color-text-muted);
    font-size: var(--font-size-xs);
  }

  .tree__aside--warns {
    color: var(--color-danger);
  }
</style>
