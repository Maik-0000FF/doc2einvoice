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
  // the row it was asked at, with the entries made for that row then. It
  // closes as soon as the rows or the menu change, so that it never offers
  // what a row offered before. Where the focus goes when it closes is the
  // menu's to say (Menu.svelte); the tree hands it on only where it took
  // the menu away itself.
  //
  // | What happens                          | The menu                 | The focus             |
  // | ------------------------------------- | ------------------------ | --------------------- |
  // | a right click, Ctrl+click on macOS,   | opens below the row      | on its first entry    |
  // | the key of the context menu or        |                          |                       |
  // | Shift+F10 on a row                    |                          |                       |
  // | the same where the row's entries are  | does not open; the click | stays                 |
  // | none                                  | or key is the window's   |                       |
  // | the same on a row while it is open    | closes, opens at that    | on its first entry    |
  // |                                       | row                      |                       |
  // | Ctrl+click on macOS                   | as a right click         | the row not chosen    |
  // | a touch                               | none: a press as any     |                       |
  // | Escape, an entry chosen               | closes                   | back on the row       |
  // | the window losing the focus           | closes                   | back on the row       |
  // | a click beside it, the focus leaving  | closes                   | stays where it went   |
  // | it                                    |                          |                       |
  // | the rows or the menu change while it  | closes                   | where it was in it:   |
  // | is open                               |                          | on its row, else the  |
  // |                                       |                          | row now at its place; |
  // |                                       |                          | the owner is told     |
  // |                                       |                          | where no row is left  |
  // | a tree with a menu                    | every row says it has    |                       |
  // |                                       | one                      |                       |
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import { flushSync, tick, untrack } from 'svelte';

  import Icon from './Icon.svelte';
  import Menu from './Menu.svelte';
  import { itemsOf, type MenuEntry } from './menu.ts';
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
    onleave,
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
          readonly entries: (id: Id) => readonly MenuEntry<Choice>[];
          readonly onchoose: (id: Id, choice: Choice) => void;
        }
      | undefined;
    /** Told where the tree had the focus to hand on and no row is left to take it. */
    onleave?: (() => void) | undefined;
  } = $props();

  // The menu while it is open: the row it was opened at with its element,
  // the entries made for it, and the rows and the menu it was opened with.
  let menuView = $state<{ openMenu: () => void; holdsFocus: () => boolean }>();
  let menuAt = $state<{
    readonly row: TreeRow<Id>;
    readonly element: HTMLElement;
    readonly entries: readonly MenuEntry<Choice>[];
    readonly rows: readonly TreeRow<Id>[];
    readonly menu: NonNullable<typeof menu>;
  }>();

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
    const row = list?.querySelectorAll<HTMLElement>(ROW)[at];
    if (row === undefined) {
      return false;
    }
    focusRow(at);
    return document.activeElement === row;
  }

  // Opens the menu at a row, with the focus first on the row, so that the
  // menu gives it back there. Returns whether it opened: where the row's
  // entries are none, the click or the key is left to the window.
  function openMenuAt(position: number): boolean {
    const row = rows[position];
    const element = list?.querySelectorAll<HTMLElement>(ROW)[position];
    if (menu === undefined || row === undefined || element === undefined) {
      return false;
    }
    const entries = menu.entries(row.id);
    if (itemsOf(entries).length === 0) {
      return false;
    }
    focusRow(position);
    // The menu is drawn at the row at once, so that it opens in the same
    // turn as the click or the key.
    flushSync(() => {
      menuAt = { row, element, entries, rows, menu };
    });
    menuView?.openMenu();
    return true;
  }

  // The rows or the menu changed while the menu is open: it closes. Where
  // the focus was in it, it goes to the row the keys are on, which is the
  // row of the menu, or the row now at its place.
  $effect.pre(() => {
    const now = { rows, menu };
    untrack(() => {
      if (menuAt === undefined || (now.rows === menuAt.rows && now.menu === menuAt.menu)) {
        return;
      }
      const held = menuView?.holdsFocus() === true;
      menuAt = undefined;
      if (held) {
        void tick().then(() => {
          if (!focus()) {
            onleave?.();
          }
        });
      }
    });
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
      onclick={(event: MouseEvent) => {
        // Ctrl+click on macOS asks for the menu, not for the row.
        if (asksForMenu(event, MAC_OS)) {
          return;
        }
        standOn(position);
        onchoose(row.id);
      }}
      aria-haspopup={menu === undefined ? undefined : 'menu'}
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
{#if menuAt !== undefined}
  {@const opened = menuAt}
  <Menu
    bind:this={menuView}
    label={opened.menu.label(opened.row)}
    opensAt={opened.element}
    entries={opened.entries}
    onchoose={(choice: Choice) => {
      opened.menu.onchoose(opened.row.id, choice);
    }}
    onclose={() => {
      menuAt = undefined;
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
