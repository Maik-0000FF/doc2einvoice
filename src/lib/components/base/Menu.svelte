<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts" generics="Id">
  // The one menu of the interface: a button that opens a list of entries
  // over the content, after the ARIA pattern "menu button". What the keys do
  // is in menu.ts; here the menu follows it. Where the list stands and what
  // else closes it (a click beside it, the focus leaving) are those of every
  // box over the content (Overlay.svelte).
  //
  // | What happens                         | The menu                          |
  // | ------------------------------------ | --------------------------------- |
  // | click on the button                  | opens, or closes if open          |
  // | click on an entry                    | does it and closes, focus back    |
  // | click on an entry to tick            | ticks it, stays open, focus stays |
  // | the same, the entries one choice     | ticks it and closes, focus back   |
  // | (`single`)                           |                                   |
  // | click on a disabled entry            | stays open                        |
  // | press on the heading of a group, a   | stays open, the focus stays on    |
  // | line between entries or the edge     | its entry: nothing there takes it |
  // | click beside the menu                | closes, focus stays where it went |
  // | the window loses the focus           | closes                            |
  // | the focus leaves the menu            | closes                            |
  // | disabled, a click or a key           | stays closed                      |
  // | opened from outside                  | opens, the focus on its first     |
  // |                                      | entry; stays closed while it is   |
  // |                                      | disabled or has no entry          |
  // | opened from outside, then Escape or  | closes, the focus back where it   |
  // | an entry chosen                      | stood before, if that is still    |
  // |                                      | there, else on the button         |
  // | opened from outside, a click beside  | closes, the focus stays where it  |
  // | it                                   | went                              |
  // | opened from outside while no element | Escape gives the focus to the     |
  // | holds the focus                      | button                            |
  // | opened from outside a second time    | what was remembered the first     |
  // | while open                           | time stays                        |
  // | its entries change while open        | the focus on the entry the keys   |
  // |                                      | are on, drawn anew; on the last   |
  // |                                      | where fewer are left              |
  // | its entries none while open          | closes, the focus back            |
  //
  // A context menu (`opensAt` given) has no button: its owner opens it from
  // outside, at an element of its own, as a tree at the row a right click
  // or a key asked at. It follows the table above, the button aside:
  //
  // | What happens                         | The context menu                  |
  // | ------------------------------------ | --------------------------------- |
  // | opened                               | its list below the element, as a  |
  // |                                      | list below a button               |
  // | closed, the focus going back         | to where it stood before, if that |
  // |                                      | is still there, else to the       |
  // |                                      | element, if that is still there   |
  // | closed, neither is there any more    | nowhere: the owner, told that it  |
  // |                                      | closed, hands it on               |
  // | the window loses the focus           | closes, the focus back as after   |
  // |                                      | Escape, so that coming back to    |
  // |                                      | the window lands there            |
  // | a right click in its list            | taken, no other menu opens        |
  import Check from '@lucide/svelte/icons/check';
  import { untrack } from 'svelte';

  import type { IconDrawing } from './icon.ts';
  import Button from './Button.svelte';
  import Icon from './Icon.svelte';
  import Overlay from './Overlay.svelte';
  import { backInPlace, type Closing } from './overlay.ts';
  import { itemsOf, type MenuEntry, type MenuItem, menuKey } from './menu.ts';

  const {
    label,
    icon,
    compact = false,
    opens = compact ? 'end' : 'start',
    badge,
    layout = 'row',
    size = 'normal',
    hint,
    disabled = false,
    single = false,
    on = false,
    name,
    labels,
    opensAt,
    entries,
    onchoose,
    onclose,
  }: {
    /** The text of the button, or its name and hint where it shows the icon only. */
    label: string;
    icon?: IconDrawing | undefined;
    /** The button shows only its icon, as at the end of a row. */
    compact?: boolean;
    /**
     * Which edge of the button the list keeps to: its start, opening towards
     * the end, or its end, opening back towards the row, as a button at the
     * end of a row needs. A compact button keeps to its end unless told.
     */
    opens?: 'start' | 'end';
    /** A count at the corner of the button, such as the filters set. */
    badge?: number | undefined;
    /** How a button with a text sets it: beside its icon, or below it as in the ribbon. */
    layout?: 'row' | 'stacked';
    /** How large its button is, as that of a button (Button.svelte). */
    size?: 'normal' | 'small';
    /**
     * What the menu is for, shown as a hint of a button with a text; for a
     * button that shows its icon only, what its hint says in place of its
     * name, such as the name with the keys that open it.
     */
    hint?: string | undefined;
    /** The menu cannot be opened: it has nothing to choose from. */
    disabled?: boolean;
    /**
     * The entries are one choice, such as a setting with its values: ticking
     * one closes the menu, as choosing from a list does. Without it, a menu
     * of entries to tick stays open, so that several are set in one go.
     */
    single?: boolean;
    /** The button names a setting in effect and looks on (Button.svelte). */
    on?: boolean;
    /**
     * The name of the button and of its list for assistive technology where
     * its text alone does not say what the menu is for, as where it shows the
     * value of a setting; it contains the text (Button.svelte).
     */
    name?: string | undefined;
    /**
     * Every text the button may show, where it shows a value: it keeps the
     * width of the widest, so that nothing beside it moves when the value
     * changes.
     */
    labels?: readonly string[] | undefined;
    /**
     * The element of the owner a context menu opens at, in place of a
     * button of its own; its name is then the name of its list.
     */
    opensAt?: HTMLElement | undefined;
    entries: readonly MenuEntry<Id>[];
    onchoose: (id: Id) => void;
    /**
     * Told once the menu closed, whatever closed it: after the focus went
     * back where it goes back, and after an entry chosen was done.
     */
    onclose?: (() => void) | undefined;
  } = $props();

  const menuId = $props.id();

  let open = $state(false);
  let at = $state(-1);
  let root = $state<HTMLElement>();
  let list = $state<HTMLElement>();
  // The button, to give the focus back to.
  let button = $state<{ focus: (options?: FocusOptions) => void }>();

  const items = $derived(itemsOf(entries));
  /** What finds an entry of the menu among its elements. */
  const ENTRY = '[data-menu-item]';

  /** The roles of the entries that are ticked: a box of their own, or a choice of a group. */
  const CHECK_ROLES = { box: 'menuitemcheckbox', radio: 'menuitemradio' } as const;

  function show(position: number): void {
    open = true;
    at = position;
  }

  // Where the focus stood when the menu was opened from outside, as by a
  // key: it goes back there, not to the button, which may stand far from it.
  let cameFrom: HTMLElement | undefined;

  // `still`: the focus goes back without scrolling to it (overlay.ts).
  function close(back: boolean, told = true, still = false): void {
    open = false;
    at = -1;
    const origin = cameFrom;
    cameFrom = undefined;
    if (back) {
      giveBack(origin, still);
    }
    if (told) {
      onclose?.();
    }
  }

  // The focus back where it stood before, else on the button, or for a
  // context menu on its element, while that is still there.
  function giveBack(origin: HTMLElement | undefined, still: boolean): void {
    if (origin?.isConnected === true) {
      origin.focus({ preventScroll: still });
    } else if (opensAt === undefined) {
      button?.focus({ preventScroll: still });
    } else if (opensAt.isConnected) {
      opensAt.focus({ preventScroll: still });
    }
  }

  function toggle(): void {
    if (open) {
      close(true);
    } else {
      show(0);
    }
  }

  /**
   * Opens the menu with the focus on its first entry, as a context menu does.
   * Returns whether it opened: not while it is disabled or has no entry.
   */
  export function openMenu(): boolean {
    if (disabled || items.length === 0) {
      return false;
    }
    // Where the focus stood counts only while the menu is still closed, and
    // only where an element held it: opened a second time the focus is in
    // the menu itself, and the page as a whole is nowhere to go back to.
    if (!open) {
      const active = document.activeElement;
      cameFrom =
        active instanceof HTMLElement && active !== document.body && root?.contains(active) !== true
          ? active
          : undefined;
    }
    show(0);
    return true;
  }

  function choose(position: number): void {
    const item = items[position];
    if (item === undefined || item.disabled) {
      return;
    }
    if (item.check === undefined || single) {
      close(true, false);
      onchoose(item.id);
      onclose?.();
      return;
    }
    onchoose(item.id);
  }

  // Entries that change while the menu is open: the keys stay on the last
  // where fewer are left, and a menu left without one closes.
  $effect.pre(() => {
    if (!open) {
      return;
    }
    const count = items.length;
    untrack(() => {
      if (count === 0) {
        close(true);
      } else if (at >= count) {
        at = count - 1;
      }
    });
  });

  // The entry the keys are on takes the focus, once it is drawn, and again
  // when the entries are drawn anew.
  $effect(() => {
    if (open && at >= 0 && items.length > 0) {
      list?.querySelectorAll<HTMLElement>(ENTRY)[at]?.focus();
    }
  });

  function onkeydown(event: KeyboardEvent): void {
    if (disabled) {
      return;
    }
    const outcome = menuKey(event, { open, at }, items);
    switch (outcome.kind) {
      case 'none':
        return;
      case 'close':
        // Tab moves the focus on by itself.
        if (outcome.back) {
          event.preventDefault();
        }
        close(outcome.back);
        return;
      case 'stay':
        event.preventDefault();
        return;
      case 'focus':
        event.preventDefault();
        show(outcome.at);
        return;
      case 'choose':
        event.preventDefault();
        choose(outcome.at);
    }
  }
</script>

{#snippet itemOf(entry: MenuItem<Id>)}
  {@const position = items.indexOf(entry)}
  <!-- The keys of an entry reach the menu around it. -->
  <li
    class="control-menu-item"
    data-control="item"
    data-menu-item
    role={entry.check === undefined ? 'menuitem' : CHECK_ROLES[entry.check]}
    tabindex="-1"
    aria-disabled={entry.disabled}
    aria-checked={entry.check === undefined ? undefined : entry.checked === true}
    onclick={() => {
      choose(position);
    }}
    onpointermove={() => {
      if (!entry.disabled) {
        at = position;
      }
    }}
  >
    <span class="menu__icon">
      {#if entry.icon !== undefined}
        <Icon drawing={entry.icon} size="sm" />
      {:else if entry.check !== undefined && entry.checked === true}
        <Icon drawing={Check} size="sm" />
      {/if}
    </span>
    <span class="menu__label">{entry.label}</span>
    {#if entry.count !== undefined}
      <span class="menu__keys">{entry.count}</span>
    {/if}
    {#if entry.note !== undefined}
      <span class="menu__keys">{entry.note}</span>
    {/if}
    {#if entry.keys !== undefined}
      <span class="menu__keys">{entry.keys}</span>
    {/if}
  </li>
{/snippet}

<!-- The keys of button and entries both reach the menu here. -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="menu"
  class:menu--context={opensAt !== undefined}
  bind:this={root}
  {onkeydown}
  oncontextmenu={(event: MouseEvent) => {
    if (opensAt !== undefined) {
      event.preventDefault();
    }
  }}
>
  {#if opensAt !== undefined}
    <!-- A context menu: opened from outside, no button. -->
  {:else if compact}
    <!-- An icon alone: its name says what the menu is for, and the value of
         a setting where it shows one, in its hint as well; it looks on and
         is disabled as the full form is. -->
    <Button
      bind:this={button}
      {icon}
      label={name ?? label}
      hint={hint ?? name ?? label}
      {badge}
      {on}
      {disabled}
      menu={{ id: menuId, open }}
      onclick={toggle}
    />
  {:else}
    <Button
      bind:this={button}
      {icon}
      {badge}
      {layout}
      {size}
      {hint}
      {disabled}
      {on}
      label={name}
      menu={{ id: menuId, open }}
      onclick={toggle}
    >
      {#if labels === undefined}
        {label}
      {:else}
        <!-- Every text the button may show stands in one cell, the others
             hidden from sight and from assistive technology: the button
             keeps the width of the widest. -->
        <span class="menu__value">
          <span>{label}</span>
          {#each labels as other, index (index)}
            <span class="menu__value-room" aria-hidden="true">{other}</span>
          {/each}
        </span>
      {/if}
    </Button>
  {/if}
  <Overlay
    kind="menu"
    tag="ul"
    {open}
    anchor={opensAt ?? root}
    align={opens}
    around={root}
    escape={false}
    onclose={(closing: Closing) => {
      if (open) {
        // A context menu stands in no place of its own to come back to: the
        // window coming back lands where its menu was asked at.
        close(
          closing.back || (opensAt !== undefined && closing.why === 'blur'),
          true,
          backInPlace(closing),
        );
      }
    }}
    bind:element={list}
    id={menuId}
    role="menu"
    aria-label={name ?? label}
    onpointerdown={(event: PointerEvent) => {
      // What is no entry cannot take the focus; a press on it would send
      // the focus to nothing, which closes the menu as the focus leaving it.
      if (!(event.target instanceof Element) || event.target.closest(ENTRY) === null) {
        event.preventDefault();
      }
    }}
  >
    {#each entries as entry, index (index)}
      {#if entry.kind === 'separator'}
        <li class="menu__separator" role="separator"></li>
      {:else if entry.kind === 'heading'}
        <li class="menu__heading" role="presentation">{entry.label}</li>
      {:else if entry.kind === 'group'}
        <li role="none">
          <span class="menu__heading" id="{menuId}-group-{String(index)}">{entry.label}</span>
          <ul class="menu__group" role="group" aria-labelledby="{menuId}-group-{String(index)}">
            {#each entry.items as item, inner (inner)}
              {@render itemOf(item)}
            {/each}
          </ul>
        </li>
      {:else}
        {@render itemOf(entry)}
      {/if}
    {/each}
  </Overlay>
</div>

<style>
  /* A box of its own line would stand higher than the button in it, and
     higher than a button beside it in a toolbar. */
  .menu {
    display: inline-flex;
  }

  /* The texts a button may show, one over the other: the widest sets the
     width, only the one shown is seen. */
  .menu__value {
    display: inline-grid;
    justify-items: center;
  }

  .menu__value > * {
    grid-area: 1 / 1;
  }

  .menu__value-room {
    visibility: hidden;
  }

  /* A context menu has no button: it takes no place of its own, its list
     stands at the element of its owner. */
  .menu--context {
    display: contents;
  }

  /* An entry at rest; under the pointer, with the focus of the keyboard and
     disabled as every row (states.css, kind `item`). */
  .control-menu-item {
    display: flex;
    align-items: center;
    gap: var(--space-sm);
    padding: var(--menu-item-padding);
  }

  .menu__icon {
    display: inline-flex;
    width: var(--icon-size-sm);
  }

  .menu__label {
    flex: 1;
  }

  .menu__keys {
    color: var(--color-text-muted);
    font-size: var(--font-size-sm);
  }

  .menu__heading {
    padding: var(--space-xs) var(--space-md) var(--space-xxs);
    color: var(--color-text-muted);
    font-size: var(--font-size-xs);
    font-weight: var(--font-weight-bold);
  }

  .menu__group {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .menu__heading {
    display: block;
  }

  .menu__separator {
    margin: var(--space-xs) 0;
    border-top: var(--border-width) solid var(--color-border);
  }
</style>
