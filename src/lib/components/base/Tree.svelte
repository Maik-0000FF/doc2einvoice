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
  // | a right click on a row, or the key of  | the menu of the row opens, the    |
  // | the context menu or Shift+F10 on it    | focus on its first entry          |
  // | the pointer over a row, or the focus   | the button of its menu at its end |
  // | in it                                  |                                   |
  // | the menu closes, opened any way        | the focus back on the row         |
  // | a key in an open menu                  | the menu's own, not the tree's    |
  // | a right click in an open menu, or the  | nothing: the menu stays open      |
  // | one the browser sends after the key    |                                   |
  // | of the context menu                    |                                   |
  // | the owner gives the tree the focus     | on the row the keys are on        |
  //
  // The entries of a menu are made only when it is opened, not each time
  // the rows are drawn.
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import Ellipsis from '@lucide/svelte/icons/ellipsis';
  import { untrack } from 'svelte';

  import Icon from './Icon.svelte';
  import Menu from './Menu.svelte';
  import type { MenuEntry } from './menu.ts';
  import { treeKey, type TreeRow } from './tree.ts';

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
    /**
     * What can be done with a row, from its menu, which every row then has;
     * the tree has none without.
     */
    menu?:
      | {
          /** The name of the menu of a row, as its button says it. */
          readonly label: (row: TreeRow<Id>) => string;
          readonly entries: (id: Id) => readonly MenuEntry<Choice>[];
          readonly onchoose: (id: Id, choice: Choice) => void;
        }
      | undefined;
  } = $props();

  // The menus of the rows, by the keys of the rows, to open them from a key
  // or a right click.
  const menus: Record<string, { openMenu: () => void } | undefined> = $state({});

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

  /** Gives the focus to the row the keys are on, as after what it stood on went. */
  export function focus(): void {
    focusRow(at);
  }

  /** What finds the menu of a row among its elements. */
  const ROW_MENU = '.tree__menu';

  function onkeydown(event: KeyboardEvent): void {
    // A key in the menu of a row is the menu's.
    if (!(event.target instanceof Element) || !event.target.matches(ROW)) {
      return;
    }
    const outcome = treeKey(event, at, rows);
    if (outcome.kind === 'none') {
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
        return;
      case 'menu':
        menus[row.key]?.openMenu();
    }
  }

  // A right click opens the menu of its row, with the focus first on the
  // row, so that it goes back there when the menu closes.
  function openMenuAt(position: number, event: MouseEvent): void {
    const row = rows[position];
    if (menu === undefined || row === undefined) {
      return;
    }
    event.preventDefault();
    // One in the menu itself, a right click on an entry or the one the
    // browser sends after the key that opened it, leaves the menu open.
    if (event.target instanceof Element && event.target.closest(ROW_MENU) !== null) {
      return;
    }
    focusRow(position);
    menus[row.key]?.openMenu();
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
      aria-label={row.label}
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
      oncontextmenu={(event: MouseEvent) => {
        openMenuAt(position, event);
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
      {#if menu !== undefined}
        <!-- A click in the menu is not one on the row. -->
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <span
          class="tree__menu"
          data-row-actions
          onclick={(event) => {
            event.stopPropagation();
          }}
        >
          <Menu
            bind:this={menus[row.key]}
            label={menu.label(row)}
            icon={Ellipsis}
            compact
            tabStop={false}
            entries={menu.entries(row.id)}
            onchoose={(choice: Choice) => {
              menu.onchoose(row.id, choice);
            }}
            onback={() => {
              focusRow(position);
            }}
          />
        </span>
      {/if}
    </li>
  {/each}
</ul>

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

  /* The button of the menu of a row stands at its end; it is seen as the
     actions of every row are (states.css, `data-row-actions`). */
  .tree__menu {
    display: flex;
    flex: none;
  }
</style>
