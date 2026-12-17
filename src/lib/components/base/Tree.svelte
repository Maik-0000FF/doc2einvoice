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
  // | a press on a row                       | the focus stays where it is, so   |
  // |                                        | that nothing its leaving does     |
  // |                                        | moves the rows under the pointer  |
  // | click on a row                         | the row takes the focus and is    |
  // |                                        | chosen                            |
  // | click on a row a field leaving the     | the row is chosen: what the field |
  // | focus then takes away                  | does is drawn only after the      |
  // |                                        | click                             |
  // | a press with another button, or        | the focus moves as the browser    |
  // | Ctrl+click on macOS                    | moves it                          |
  // | click on the arrow of a row            | the row takes the focus, opens or |
  // |                                        | closes, and is not chosen         |
  // | a key (tree.ts)                        | the focus moves, a row opens,     |
  // |                                        | closes or is chosen               |
  // | Tab into the tree                      | the focus on the row it was on    |
  // |                                        | last, at first on the first       |
  // | the owner names a row to show          | it is scrolled into view within   |
  // |                                        | the area that scrolls around the  |
  // |                                        | tree, and nothing else scrolls;   |
  // |                                        | the focus stays where it is       |
  // | the rows change                        | the Tab stop stays on its row;    |
  // |                                        | where that is gone, on the row    |
  // |                                        | now at its place, or on the last  |
  // |                                        | where the tree is shorter         |
  // | the row with the focus goes, the focus | the focus on the row now at its   |
  // | on no element then                     | place (the same position, or the  |
  // |                                        | last); the owner is told where no |
  // |                                        | row is left                       |
  // | the row with the focus goes, the focus | the focus stays where it is       |
  // | gone elsewhere or to nothing before    |                                   |
  // | the owner gives the tree the focus     | on the row the keys are on: true; |
  // |                                        | without a row, nowhere: false     |
  //
  // The menu of a row. The tree has one, at the row it was asked at. Its
  // entries are made for that row anew whenever what they are made from
  // changes, so that it never offers what the row offered before. It stays
  // open while the tree is drawn anew around it and while its entries only
  // become available or not, as while a change is sent. It closes where
  // its entries take another shape (`shapeOf`), so that no other entry
  // comes to stand where the focus is, and where the owner gives another
  // revision, which says that a key may name another row. Where the focus
  // goes when it closes is the menu's to say (Menu.svelte); the tree hands
  // it on only where the row of the menu went.
  //
  // | What happens                          | The menu                 | The focus             |
  // | ------------------------------------- | ------------------------ | --------------------- |
  // | a right click, Ctrl+click on macOS,   | opens below the row      | on its first entry    |
  // | the key of the context menu or        |                          |                       |
  // | Shift+F10 on a row                    |                          |                       |
  // | the same where the row's entries are  | does not open; the click | stays                 |
  // | none                                  | or key is the window's   |                       |
  // | a right click on another row while it | closes, opens at that    | on its first entry    |
  // | is open                               | row                      |                       |
  // | Ctrl+click on macOS, also on the      | as a right click         | the row not chosen,   |
  // | arrow                                 |                          | not opened or closed  |
  // | a touch                               | none: a press as any     |                       |
  // | Escape, an entry chosen               | closes                   | back on the row       |
  // | the window losing the focus           | closes                   | back on the row       |
  // | a click beside it, the focus leaving  | closes                   | stays where it went   |
  // | it                                    |                          |                       |
  // | the rows or the menu drawn anew, its  | stays open, with the     | on the entry it was   |
  // | row still there                       | entries made anew        | on                    |
  // | its entries available or not anew,    | stays open               | on the entry it was   |
  // | of the same shape                     |                          | on                    |
  // | its entries of another shape, or none | closes                   | back on the row       |
  // | the menu taken away                   | closes                   | back on the row       |
  // | the revision of the rows changed      | closes                   | back on the element   |
  // |                                       |                          | of its row            |
  // | its row gone                          | closes                   | on the row now at its |
  // |                                       |                          | place; the owner is   |
  // |                                       |                          | told where no row is  |
  // |                                       |                          | left                  |
  // | a tree with a menu                    | every row says it has    |                       |
  // |                                       | one                      |                       |
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import { flushSync, tick, untrack } from 'svelte';

  import Icon from './Icon.svelte';
  import Menu from './Menu.svelte';
  import { itemsOf, type MenuEntry } from './menu.ts';
  import { MAC_OS } from './actions.ts';
  import { asksForMenu, MAIN_BUTTON } from './pointer.ts';
  import { scrollIntoArea } from './scroll-area.ts';
  import { rowName, treeKey, type TreeRow } from './tree.ts';
  import Tooltip from './Tooltip.svelte';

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
          /**
           * The entries of the menu of a row. What an entry does (its id)
           * must be plain data that JSON can write, without functions, maps,
           * sets, big integers or cycles: the tree tells by its form in JSON
           * whether the entries kept their shape (`shapeOf`).
           */
          readonly entries: (id: Id) => readonly MenuEntry<Choice>[];
          readonly onchoose: (id: Id, choice: Choice) => void;
          /**
           * What the rows stand for, as a value that changes whenever a key
           * may come to name another row, as keys counted by their place do
           * after a change of what they count. The open menu closes then,
           * so that it never acts on a row that took the key of its own. A
           * number or a text, compared as it is: an object made anew on each
           * drawing would close the menu each time. It must be given, so
           * that an owner decides when a key may name another row; nothing
           * there says that no key ever does.
           */
          readonly revision: string | number | undefined;
        }
      | undefined;
    /** Told where the tree had the focus to hand on and no row is left to take it. */
    onleave?: (() => void) | undefined;
  } = $props();

  // Names the hint of each row, which its label shows, for the row to name it.
  const treeId = $props.id();
  const hintOf = (position: number): string => `${treeId}-hint-${String(position)}`;

  // The menu at the row it was opened at: the key and the element of that
  // row, the row and the menu as they were then, which name it once the
  // owner took them away, the revision of the rows it was opened at, and
  // the shape of its entries then.
  // It is taken from the page only once it closed, a turn later: a menu
  // taken down while open would lose the focus it holds in the middle of
  // being taken down. Closed, it keeps neither the row nor the draft.
  let menuView = $state<{ openMenu: () => boolean }>();
  let menuAt = $state<{
    readonly key: string;
    readonly element: HTMLElement;
    readonly row: TreeRow<Id>;
    readonly menu: NonNullable<typeof menu>;
    readonly revision: string | number | undefined;
    readonly shape: string;
  }>();
  let menuOpen = $state(false);
  // Counts the openings of the menu, so that what its closing leaves for
  // later is done only for the last.
  let openings = 0;

  // The shape of the entries of a menu, as one value: each entry with its
  // name, what it does and whether it is a choice to tick, each heading and
  // group with its name, in their order. Whether an entry is available or
  // ticked is no part of it: ticking keeps a menu open. What an entry does
  // is taken by its form in JSON: an owner may make it anew, as an object
  // of its own, each time the entries are made.
  //
  // | Entries made anew                          | Shape   |
  // | ------------------------------------------ | ------- |
  // | the same, another object for what they do  | same    |
  // | the same, some now unavailable             | same    |
  // | an entry named the same that does another  | differs |
  // | thing                                      |         |
  // | an entry more, fewer, or in another order  | differs |
  // | a heading, a group or a submenu named      | differs |
  // | otherwise                                  |         |
  // | an entry that becomes a choice to tick     | differs |
  function shapeOf(entries: readonly MenuEntry<Choice>[]): string {
    const shape = (entry: MenuEntry<Choice>): unknown[] => {
      switch (entry.kind) {
        case 'item':
          return [entry.kind, entry.label, entry.id, entry.check];
        case 'separator':
          return [entry.kind];
        case 'heading':
          return [entry.kind, entry.label];
        case 'group':
          return [entry.kind, entry.label, entry.items.map(shape)];
        case 'submenu':
          return [entry.kind, entry.label, entry.items.map(shape)];
      }
    };
    return JSON.stringify(entries.map(shape));
  }

  // The row of the open menu as it is drawn now; none where it went, or
  // where its key may name another row since the revision changed.
  const menuRow = $derived(
    menuAt === undefined || menu?.revision !== menuAt.revision
      ? undefined
      : rows.find((row) => row.key === menuAt?.key),
  );

  // The entries of the open menu, made for its row as it is now: none
  // where the row or the menu went or the entries took another shape,
  // which closes it, and none while it is closed, so that no
  // row's entries are made before they are asked for.
  const menuEntries: readonly MenuEntry<Choice>[] = $derived.by(() => {
    if (!menuOpen || menuRow === undefined || menu === undefined) {
      return [];
    }
    const entries = menu.entries(menuRow.id);
    return shapeOf(entries) === menuAt?.shape ? entries : [];
  });

  let list = $state<HTMLElement>();
  // The key of the row the keys are on: it keeps the place of the Tab key;
  // and where it stood, for when that row is gone.
  let onKey = $state<string>();
  let onPosition = 0;

  /** What finds a row of the tree among its elements. */
  const ROW = '[role="treeitem"]';

  // The rows as last drawn, and the key of the row that held the focus right
  // before the rows were drawn anew. It is read from the page then, not from
  // the events of the focus, which the engines send differently when an
  // element with the focus is taken away.
  let drawnRows: readonly TreeRow<Id>[] = [];
  let heldKey: string | undefined;

  $effect.pre(() => {
    const now = rows;
    untrack(() => {
      if (now === drawnRows) {
        return;
      }
      const active = document.activeElement;
      const drawn = [...(list?.querySelectorAll<HTMLElement>(ROW) ?? [])];
      const position = active instanceof HTMLElement ? drawn.indexOf(active) : -1;
      heldKey = position >= 0 ? drawnRows[position]?.key : undefined;
    });
  });

  // The row with the focus went with the rows drawn anew: the focus goes to
  // the row now at its place, or the owner hands it on where no row is
  // left; and only where the focus is on no element then, so that it is
  // never taken from where it went meanwhile.
  $effect(() => {
    const now = rows;
    untrack(() => {
      const key = heldKey;
      heldKey = undefined;
      drawnRows = now;
      if (key === undefined || now.some((row) => row.key === key)) {
        return;
      }
      const active = document.activeElement;
      if ((active === null || active === document.body) && !focus()) {
        onleave?.();
      }
    });
  });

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
   * Gives the focus to the row of the key given, where there is one, else
   * to the row the keys are on, as after what it stood on went. Returns
   * whether a row took it: none does in a tree without rows.
   */
  export function focus(key?: string): boolean {
    const named = key === undefined ? -1 : rows.findIndex((row) => row.key === key);
    const position = named >= 0 ? named : at;
    const row = list?.querySelectorAll<HTMLElement>(ROW)[position];
    if (row === undefined) {
      return false;
    }
    focusRow(position);
    return document.activeElement === row;
  }

  /** The key of the row that holds the focus, if one does. */
  export function keyWithFocus(): string | undefined {
    const active = document.activeElement;
    const drawn = [...(list?.querySelectorAll<HTMLElement>(ROW) ?? [])];
    const position = active instanceof HTMLElement ? drawn.indexOf(active) : -1;
    return position >= 0 ? drawnRows[position]?.key : undefined;
  }

  // Whether a click asks for the menu of its row, as Ctrl+click does on
  // macOS: it neither chooses the row nor opens or closes it then, and the
  // menu opens from the context menu event that follows.
  function asksForRowMenu(event: MouseEvent): boolean {
    return asksForMenu(event, MAC_OS);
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
      menuAt = {
        key: row.key,
        element,
        row,
        menu,
        revision: menu.revision,
        shape: shapeOf(entries),
      };
      menuOpen = true;
    });
    openings += 1;
    // The entries are made again for the menu as it is drawn; where they are
    // none by then, it does not open, and the tree does not take it as open
    // and takes it from the page again.
    if (menuView?.openMenu() !== true) {
      menuOpen = false;
      menuAt = undefined;
      return false;
    }
    return true;
  }

  // The menu closed. It is taken from the page a turn later, unless it
  // opened again by then, and then nothing else is done either: what is
  // left for later is done only for the last opening. Where its row went,
  // the focus it gave back had nowhere to go: it goes to the row the keys
  // are on, which is the row now at its place, or the owner hands it on
  // where no row is left. A row only named anew by a change of the revision
  // is still there and took the focus back itself. Whether the row went is
  // told a turn after the menu closed, and not later: a row an entry takes
  // away only once the core answered, the focus is on that row then, and
  // where it goes when that row leaves is the tree's as for any row with
  // the focus, not the menu's.
  function menuClosed(): void {
    const key = menuAt?.key;
    const opening = openings;
    menuOpen = false;
    void tick().then(() => {
      if (opening !== openings) {
        return;
      }
      menuAt = undefined;
      // Whether the row went is told now, after what an entry chosen did.
      const gone = key !== undefined && !rows.some((row) => row.key === key);
      const active = document.activeElement;
      if (gone && (active === null || active === document.body) && !focus()) {
        onleave?.();
      }
    });
  }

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
    if (outcome.kind === 'open') {
      for (const index of outcome.at) {
        const closed = rows[index];
        if (closed !== undefined) {
          ontoggle(closed.id, true);
        }
      }
      return;
    }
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
        const element = list?.querySelectorAll<HTMLElement>(ROW)[position];
        if (element !== undefined) {
          scrollIntoArea(element);
        }
      }
    });
  });
</script>

{#snippet labelOf(row: TreeRow<Id>)}
  <span class="tree__label">
    {#if row.found === undefined}
      {row.label}
    {:else}
      {row.label.slice(0, row.found.start)}<mark class="tree__found">
        {row.label.slice(row.found.start, row.found.end)}
      </mark>{row.label.slice(row.found.end)}
    {/if}
  </span>
{/snippet}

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
      aria-describedby={row.hint === undefined ? undefined : hintOf(position)}
      style:--tree-depth={row.depth}
      onfocus={() => {
        standOn(position);
      }}
      onmousedown={(event: MouseEvent) => {
        // The focus moves with the click instead: where it left a field at
        // the press, what the field does then could move the rows under the
        // pointer, and the click would land on another row or on none. Only
        // for a press that clicks: the other buttons and Ctrl+click on macOS
        // ask for the menu, which gives the row the focus itself.
        if (event.button === MAIN_BUTTON && !asksForRowMenu(event)) {
          event.preventDefault();
        }
      }}
      onclick={(event: MouseEvent) => {
        if (asksForRowMenu(event)) {
          return;
        }
        (event.currentTarget as HTMLElement).focus();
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
          onclick={(event: MouseEvent) => {
            event.stopPropagation();
            if (asksForRowMenu(event)) {
              return;
            }
            // The press took no focus (see the row), so the click gives it.
            (event.currentTarget as HTMLElement).closest<HTMLElement>(ROW)?.focus();
            ontoggle(row.id, !row.open);
          }}
        >
          <Icon drawing={row.open ? ChevronDown : ChevronRight} size="xs" />
        </span>
      {:else}
        <span class="tree__arrow"></span>
      {/if}
      {#if row.hint === undefined}
        {@render labelOf(row)}
      {:else}
        <!-- The hint stands at the label, where the pointer rests on the
             name; the row names it as its description. -->
        <Tooltip text={row.hint} id={hintOf(position)} wide atPointer>
          {@render labelOf(row)}
        </Tooltip>
      {/if}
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
    label={(menu ?? opened.menu).label(menuRow ?? opened.row)}
    opensAt={opened.element}
    entries={menuEntries}
    onchoose={(choice: Choice) => {
      // An entry is chosen only from entries made for the row as it is now.
      if (menuRow !== undefined && menu !== undefined) {
        menu.onchoose(menuRow.id, choice);
      }
    }}
    onclose={menuClosed}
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
    gap: var(--tree-row-gap);
    height: var(--tree-row-height);
    padding-inline: calc(var(--tree-inset) + var(--tree-depth) * var(--tree-indent))
      var(--tree-row-padding-end);
    border-radius: var(--tree-row-radius);
    font-size: var(--tree-row-font-size);
  }

  .tree__row--selected {
    font-weight: var(--tree-row-selected-font-weight);
  }

  /* The bar down the side of the row the user is at, and the fainter and
     thinner one at the rows that lead to it. */
  .tree__row--here::before,
  .tree__row--branch::before {
    position: absolute;
    inset-block: var(--tree-bar-inset-block);
    left: 0;
    border-radius: var(--tree-bar-radius);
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

  /* What a search found in a name: on the ground of the highlighter, as a
     viewer marks what it found, the ink left as it is. */
  .tree__found {
    background: var(--color-search-found);
    color: inherit;
  }

  /* The hint around a label takes its place in the row, so that the label
     is still cut short where the row is too narrow. */
  .control-tree-row > :global(.tooltip) {
    flex: 1;
    min-width: 0;
  }

  /* A name longer than the row is cut short; the hint says it in full. */
  .tree__label {
    display: block;
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .tree__aside {
    flex: none;
    color: var(--color-text-muted);
    font-size: var(--tree-aside-font-size);
  }

  .tree__aside--warns {
    color: var(--color-danger);
  }
</style>
