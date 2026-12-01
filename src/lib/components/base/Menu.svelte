<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts" generics="Id">
  // The one menu of the interface: a button that opens a list of entries
  // over the content, after the ARIA pattern "menu button". What the keys do
  // is in menu.ts; here the menu follows it, and closes as well when a click
  // lands beside it or the window loses the focus.
  //
  // | What happens                         | The menu                          |
  // | ------------------------------------ | --------------------------------- |
  // | click on the button                  | opens, or closes if open          |
  // | click on an entry                    | does it and closes, focus back    |
  // | click on an entry to tick            | ticks it, stays open, focus stays |
  // | click on a disabled entry            | stays open                        |
  // | click beside the menu                | closes, focus stays where it went |
  // | the window loses the focus           | closes                            |
  // | the focus leaves the menu            | closes                            |
  import { scrollArea } from './scroll-area.ts';
  import Check from '@lucide/svelte/icons/check';

  import type { IconDrawing } from './icon.ts';
  import Button from './Button.svelte';
  import Icon from './Icon.svelte';
  import { itemsOf, type MenuEntry, type MenuItem, menuKey } from './menu.ts';

  const {
    label,
    icon,
    compact = false,
    opens = compact ? 'end' : 'start',
    badge,
    entries,
    onchoose,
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
    entries: readonly MenuEntry<Id>[];
    onchoose: (id: Id) => void;
  } = $props();

  const menuId = $props.id();

  let open = $state(false);
  let at = $state(-1);
  let root = $state<HTMLElement>();
  let list = $state<HTMLElement>();
  // The button, to give the focus back to.
  let button = $state<{ focus: () => void }>();

  const items = $derived(itemsOf(entries));
  /** The roles of the entries that are ticked: a box of their own, or a choice of a group. */
  const CHECK_ROLES = { box: 'menuitemcheckbox', radio: 'menuitemradio' } as const;

  function show(position: number): void {
    open = true;
    at = position;
  }

  function close(back: boolean): void {
    open = false;
    at = -1;
    if (back) {
      button?.focus();
    }
  }

  function toggle(): void {
    if (open) {
      close(true);
    } else {
      show(0);
    }
  }

  /** Opens the menu with the focus on its first entry, as a context menu does. */
  export function openMenu(): void {
    show(0);
  }

  function choose(position: number): void {
    const item = items[position];
    if (item === undefined || item.disabled) {
      return;
    }
    if (item.check === undefined) {
      close(true);
    }
    onchoose(item.id);
  }

  // The entry the keys are on takes the focus, once it is drawn.
  $effect(() => {
    if (open && at >= 0) {
      list?.querySelectorAll<HTMLElement>('[data-menu-item]')[at]?.focus();
    }
  });

  function onkeydown(event: KeyboardEvent): void {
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

  function onfocusout(event: FocusEvent): void {
    const next = event.relatedTarget;
    if (open && !(next instanceof Node && root?.contains(next) === true)) {
      close(false);
    }
  }

  function onpointerdown(event: PointerEvent): void {
    if (open && !(event.target instanceof Node && root?.contains(event.target) === true)) {
      close(false);
    }
  }

  function onblur(): void {
    if (open) {
      close(false);
    }
  }
</script>

<svelte:window {onpointerdown} {onblur} />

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
    {#if entry.keys !== undefined}
      <span class="menu__keys">{entry.keys}</span>
    {/if}
  </li>
{/snippet}

<!-- The keys of button and entries both reach the menu here. -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="menu" bind:this={root} {onkeydown} {onfocusout}>
  {#if compact}
    <Button
      bind:this={button}
      {icon}
      {label}
      hint={label}
      {badge}
      menu={{ id: menuId, open }}
      onclick={toggle}
    />
  {:else}
    <Button bind:this={button} {icon} {badge} menu={{ id: menuId, open }} onclick={toggle}>
      {label}
    </Button>
  {/if}
  {#if open}
    <ul
      class="menu__list"
      {@attach scrollArea('y')}
      class:menu__list--end={opens === 'end'}
      id={menuId}
      role="menu"
      aria-label={label}
      bind:this={list}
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
    </ul>
  {/if}
</div>

<style>
  .menu {
    position: relative;
    display: inline-block;
  }

  .menu__list {
    position: absolute;
    top: 100%;
    left: 0;
    z-index: var(--layer-menu);
    min-width: var(--menu-min-width);
    max-height: var(--menu-max-height);
    margin: var(--space-xxs) 0 0;
    padding: var(--space-xs) 0;
    list-style: none;
    border: var(--border-width) solid var(--color-border);
    border-radius: var(--radius-md);
    background: var(--color-surface);
    box-shadow: var(--menu-shadow);
  }

  /* A menu at the end of a row opens towards the row, not past the window. */
  .menu__list--end {
    right: 0;
    left: auto;
  }

  /* An entry at rest; under the pointer, with the focus of the keyboard and
     disabled as every row (states.css, kind `item`). */
  .control-menu-item {
    display: flex;
    align-items: center;
    gap: var(--space-sm);
    padding: var(--space-xs) var(--space-md);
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
