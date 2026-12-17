<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts" generics="Item">
  // The row of a tab of the ribbon: its groups side by side, each with its
  // name below it. It keeps its height at every width: where it is too
  // narrow, its groups give way as ribbon-fit.ts says, and nothing is lost.
  //
  // | A group                       | Drawn                                      |
  // | ----------------------------- | ------------------------------------------ |
  // | of one button                 | the button, its name below                 |
  // | of several, all or some shown | these, its name below as a button that     |
  // |                               | opens the list of all it holds             |
  // | with room for one button only | one button with its icon that opens the    |
  // |                               | same list, its name below                  |
  // | without room                  | in the menu at the end of the row, as a    |
  // |                               | submenu; one of a single button as an entry |
  //
  // Every button is drawn at all times: one that is not shown stands unseen
  // beside the row, out of reach of the pointer and the keys, so that its
  // width is known once there is room for it again. What opens the list it
  // is found in is given to it as the place that stands in for it, so that
  // a menu opened by its key opens there.
  import ChevronsRight from '@lucide/svelte/icons/chevrons-right';
  import { type Snippet, tick, untrack } from 'svelte';

  import Menu from './Menu.svelte';
  import type { MenuEntry, MenuItem } from './menu.ts';
  import type { RibbonGroup, RibbonTexts } from './ribbon.ts';
  import { fitGroups, type GroupFit } from './ribbon-fit.ts';
  import { evenGap, offTheTurn, pixelDensity, whenDensityChanges } from './screen.ts';
  import Toolbar from './Toolbar.svelte';
  import { AWAY_ATTRIBUTE } from './toolbar.ts';

  const {
    label,
    groups,
    item,
    entryOf,
    onpick,
    texts,
  }: {
    /** The name of the row for assistive technology. */
    label: string;
    groups: readonly RibbonGroup<Item>[];
    item: Snippet<[Item, HTMLElement | undefined]>;
    entryOf: (item: Item) => MenuItem<Item>;
    onpick: (item: Item) => void;
    texts: RibbonTexts;
  } = $props();

  /** What finds the parts of the row that are measured. */
  const PART = '[data-ribbon-part]';

  /** The token of the least gap between the buttons of a group. */
  const BUTTONS_GAP = '--ribbon-row-buttons-gap';

  let row = $state<HTMLElement>();
  // How each group is shown; none before the row is measured: then all is.
  let fits = $state.raw<readonly GroupFit[]>([]);

  // The gap between the buttons of each group, which are alike in width: so
  // wide that it is drawn alike between all of them, at every size of the
  // interface. None before the row is measured: then it is that of the style.
  let gaps = $state.raw<readonly number[]>([]);
  // How far each group is moved so that its edges round alike (screen.ts).
  let moves = $state.raw<readonly number[]>([]);

  // The elements that open the lists: the names of the groups, their single
  // buttons, and the menu at the end of the row.
  const names: Record<number, HTMLElement | undefined> = $state({});
  const lists: Record<number, HTMLElement | undefined> = $state({});
  let menu = $state<HTMLElement>();

  function fitOf(at: number): GroupFit {
    return fits[at] ?? { kind: 'buttons', shown: groups[at]?.items.length ?? 0 };
  }

  function shows(at: number, position: number): boolean {
    const fit = fitOf(at);
    return fit.kind === 'buttons' && position < fit.shown;
  }

  /** What opens the list an item is found in while its button is not shown. */
  function standIn(at: number, position: number): HTMLElement | undefined {
    if (shows(at, position)) {
      return undefined;
    }
    const fit = fitOf(at);
    return fit.kind === 'menu' ? menu : fit.kind === 'list' ? lists[at] : names[at];
  }

  const inMenu = $derived(groups.filter((_, at) => fitOf(at).kind === 'menu'));
  const menuEntries = $derived(
    inMenu.map((group): MenuEntry<Item> => {
      const entries = group.items.map(entryOf);
      const [only] = entries;
      return entries.length === 1 && only !== undefined
        ? only
        : { kind: 'submenu', label: group.label, items: entries };
    }),
  );

  // What is measured of the row: its parts as wide as they are drawn, and
  // the room between them as the style sets it.
  function measure(): void {
    if (row === undefined) {
      return;
    }
    const widthOf = (part: Element | undefined): number => part?.getBoundingClientRect().width ?? 0;
    const pixels = (value: string): number => Number.parseFloat(value) || 0;
    const boxes = [...row.querySelectorAll('[data-ribbon-group]')];
    const style = getComputedStyle(row);
    const [first] = boxes;
    const inner = first === undefined ? undefined : getComputedStyle(first);
    const density = pixelDensity();
    const least = pixels(style.getPropertyValue(BUTTONS_GAP));
    const even = boxes.map((box) =>
      evenGap(widthOf(box.querySelector(PART) ?? undefined), least, density),
    );
    const next = fitGroups(
      groups.map((group, at) => {
        const parts = [...(boxes[at]?.querySelectorAll(PART) ?? [])];
        return {
          buttons: group.items.map((_, position) => widthOf(parts[position])),
          list: widthOf(parts[group.items.length]),
          stays: group.stays ?? 0,
        };
      }),
      widthOf(row),
      {
        buttons: Math.max(least, ...even),
        groups:
          pixels(style.columnGap) +
          (inner === undefined ? 0 : pixels(inner.paddingRight) + pixels(inner.borderRightWidth)),
        menu: widthOf(menu),
      },
    );
    // Read for the focus alone: how the groups stand does not ask for
    // another measuring.
    untrack(() => {
      gaps = even;
      show(next);
      void tick().then(settle);
    });
  }

  // Once the groups stand where their gaps put them: moved by less than a
  // pixel of the screen, which takes no room and moves nothing beside them.
  // How far a group is moved already is read from where it stands: two
  // measurings may follow each other before the first one is drawn.
  function settle(): void {
    const density = pixelDensity();
    moves = [...(row?.querySelectorAll('[data-ribbon-buttons]') ?? [])].map((buttons) => {
      const box = buttons.querySelector(PART)?.getBoundingClientRect();
      const moved = Number.parseFloat(getComputedStyle(buttons).marginLeft) || 0;
      return box === undefined ? 0 : offTheTurn(box.left - moved, box.width, density);
    });
  }

  // Measured again whenever the row or a button of it changes its width, as
  // with the window, the language or the value a button shows.
  $effect(() => {
    const element = row;
    if (element === undefined || typeof ResizeObserver === 'undefined') {
      return undefined;
    }
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(element);
    for (const part of element.querySelectorAll(PART)) {
      watch.observe(part);
    }
    const stop = whenDensityChanges(measure);
    return () => {
      watch.disconnect();
      stop();
    };
  });

  // Where the focus is as the groups change: in which group, or in the menu
  // at the end, which stands for the first group in it. Afterwards it is
  // where that group is now, unless it is still seen where it was.
  //
  // | The focus on                   | The group then         | The focus goes to     |
  // | ------------------------------ | ---------------------- | --------------------- |
  // | a button still shown           | any                    | nowhere: it stays     |
  // | a list still open              | any                    | nowhere: it stays     |
  // | a button that gives way        | shows others           | its name              |
  // | a button, its name             | is one button          | that button           |
  // | any of these                   | is in the menu         | the menu at the end   |
  // | its one button                 | shows several          | its name              |
  // | the menu at the end, now gone  | shows its buttons      | its name, or its only |
  // |                                |                        | button                |
  // | a place that takes no focus    | its only button cannot | the first control     |
  // |                                | be used                |                       |
  function heldGroup(): number | undefined {
    const focused = document.activeElement;
    if (row === undefined || focused === null || !row.contains(focused)) {
      return undefined;
    }
    const at = [...row.querySelectorAll('[data-ribbon-group]')].indexOf(
      focused.closest('[data-ribbon-group]') ?? row,
    );
    return at >= 0 ? at : fits.findIndex((fit) => fit.kind === 'menu');
  }

  function handOn(at: number): void {
    const held = document.activeElement;
    const lost =
      held === null || held === document.body || (row?.contains(held) === true && !isSeen(held));
    if (!lost || row === undefined) {
      return;
    }
    const group = row.querySelectorAll('[data-ribbon-group]')[at];
    const opener = { buttons: names[at], list: lists[at], menu }[fitOf(at).kind];
    const places = [
      opener?.querySelector('button'),
      ...(group?.querySelectorAll('button') ?? []),
      ...row.querySelectorAll('button'),
    ];
    for (const place of places) {
      place?.focus();
      if (place !== undefined && place === document.activeElement) {
        return;
      }
    }
  }

  function isSeen(element: Element): boolean {
    return getComputedStyle(element).visibility !== 'hidden';
  }

  function show(next: readonly GroupFit[]): void {
    const held = heldGroup();
    // A list open at what goes, the name of a group, its one button or the
    // menu at the end, is left first, so that it closes as ever: it would
    // else be taken down while open, or stay without a button to go back to.
    const focused = document.activeElement;
    if (held !== undefined && focused instanceof HTMLElement) {
      const kind = next[held]?.kind;
      const going = [
        kind === 'buttons' ? undefined : names[held],
        kind === 'list' ? undefined : lists[held],
        next.some((fit) => fit.kind === 'menu') ? undefined : menu,
      ];
      if (going.some((opener) => opener?.contains(focused) === true)) {
        focused.blur();
      }
    }
    fits = next;
    if (held !== undefined) {
      void tick().then(() => {
        handOn(held);
      });
    }
  }
</script>

{#snippet part(shown: boolean, content: Snippet)}
  <div class="ribbon-row__part" data-ribbon-part {...{ [AWAY_ATTRIBUTE]: shown ? undefined : '' }}>
    {@render content()}
  </div>
{/snippet}

<Toolbar {label}>
  <div class="ribbon-row" bind:this={row}>
    {#each groups as group, at (at)}
      {@const fit = fitOf(at)}
      {@const several = group.items.length > 1}
      <div
        class="ribbon-row__group"
        class:ribbon-row__group--away={fit.kind === 'menu'}
        class:ribbon-row__group--last={at === groups.length - 1}
        role="group"
        aria-label={group.label}
        data-ribbon-group
      >
        <div
          class="ribbon-row__buttons"
          data-ribbon-buttons
          style:margin-inline={(moves[at] ?? 0) === 0
            ? undefined
            : `${String(moves[at])}px ${String(-(moves[at] ?? 0))}px`}
          style:column-gap={gaps[at] === undefined ? undefined : `${String(gaps[at])}px`}
        >
          {#each group.items as entry, position (position)}
            {#snippet button()}{@render item(entry, standIn(at, position))}{/snippet}
            {@render part(shows(at, position), button)}
          {/each}
          {#if several}
            {#snippet list()}
              <span class="ribbon-row__opener" bind:this={lists[at]}>
                <Menu
                  label={group.label}
                  icon={group.icon}
                  layout="stacked"
                  caret="only"
                  hint={texts.listHint(group.label)}
                  single
                  entries={() => group.items.map(entryOf)}
                  onchoose={onpick}
                />
              </span>
            {/snippet}
            {@render part(fit.kind === 'list', list)}
          {/if}
        </div>
        {#if fit.kind !== 'menu'}
          <!-- The name takes no width of its own, so that a long one does not
               make its group wider than its buttons: it is cut short. -->
          <div class="ribbon-row__name">
            {#if several && fit.kind === 'buttons'}
              <span class="ribbon-row__opener" bind:this={names[at]}>
                <Menu
                  label={group.label}
                  size="small"
                  caret="after"
                  hint={texts.listHint(group.label)}
                  single
                  entries={() => group.items.map(entryOf)}
                  onchoose={onpick}
                />
              </span>
            {:else}
              <span class="one-line" aria-hidden="true">{group.label}</span>
            {/if}
          </div>
        {/if}
      </div>
    {/each}
    <div
      class="ribbon-row__part"
      bind:this={menu}
      {...{ [AWAY_ATTRIBUTE]: inMenu.length > 0 ? undefined : '' }}
    >
      <Menu
        label={texts.menu}
        icon={ChevronsRight}
        compact
        hint={texts.menuHint}
        single
        entries={menuEntries}
        onchoose={onpick}
      />
    </div>
  </div>
</Toolbar>

<style>
  /* The frame of what is not shown (`ribbon-row__part`): it stands at the
     left edge, never past the right one. The groups stand close, a line
     between them: the room goes to their buttons. */
  .ribbon-row {
    position: relative;
    display: flex;
    flex: 1;
    align-items: center;
    gap: var(--ribbon-group-gap);
    min-width: 0;
  }

  /* A group: its name small below it, a line between it and the next. */
  .ribbon-row__group {
    display: flex;
    flex: none;
    flex-direction: column;
    padding-right: var(--ribbon-group-gap);
    border-right: var(--ribbon-row-group-border-right);
  }

  .ribbon-row__group--last {
    padding-right: 0;
    border-right: none;
  }

  .ribbon-row__buttons {
    display: flex;
    align-items: center;
    gap: var(--ribbon-row-buttons-gap);
  }

  /* In the menu at the end: no box of it is left in the row, which would
     keep the room beside it. */
  .ribbon-row__group--away,
  .ribbon-row__group--away > .ribbon-row__buttons {
    display: contents;
  }

  /* As wide as its button, whose name stays on one line. */
  .ribbon-row__part {
    flex: none;
    width: max-content;
    white-space: nowrap;
  }

  /* Not shown, yet laid out: its width is known once there is room. */
  .ribbon-row__part[data-away] {
    position: absolute;
    top: 0;
    left: 0;
    visibility: hidden;
  }

  .ribbon-row__opener {
    display: inline-flex;
    min-width: 0;
    max-width: 100%;
  }

  .ribbon-row__name {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 0;
    min-width: 100%;
    height: var(--ribbon-row-name-height);
    color: var(--color-text-muted);
    font-size: var(--ribbon-row-name-font-size);
  }
</style>
