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
  // |                                      | there and shown, else on the      |
  // |                                      | button                            |
  // | opened from outside, a click beside  | closes, the focus stays where it  |
  // | it                                   | went                              |
  // | opened from outside while no element | Escape gives the focus to the     |
  // | holds the focus                      | button                            |
  // | opened from outside a second time    | what was remembered the first     |
  // | while open                           | time stays                        |
  // | its entries change while open        | the focus on the entry the keys   |
  // |                                      | are on, drawn anew; on the last   |
  // |                                      | where fewer are left              |
  // | its entries none while open          | closes, the focus back; with a    |
  // |                                      | field that searches it stays open |
  // | the pointer rests on an entry that   | its submenu opens beside it, in   |
  // | opens a submenu, in any list         | place of another of that list     |
  // | the pointer rests on another entry   | the submenu open at that list     |
  // | of a list                            | closes, with those within it      |
  // | a submenu is open                    | its entry stays marked, so that   |
  // |                                      | the way to it is seen; in a menu  |
  // |                                      | of several levels the submenu     |
  // |                                      | has its name on top, also while   |
  // |                                      | its entries scroll                |
  //
  // With a field that searches it (`search`), the field stands above the
  // entries and has the focus first. What its keys do is in menu.ts
  // (`menuSearchKey`); while it holds text, it keeps the focus, and the entry
  // at hand is marked below it.
  //
  // | What happens                         | The menu                          |
  // | ------------------------------------ | --------------------------------- |
  // | opened                               | the focus in the field            |
  // | text in the field                    | what is found in place of the     |
  // |                                      | entries, the first at hand        |
  // | Escape, text in the field            | the field empty, the entries back |
  // | a letter typed on an entry           | goes into the field               |
  // | arrow up on the first entry          | the focus back in the field       |
  // | Enter on an entry found that opens a | its submenu opens, the focus in   |
  // | submenu; left or Escape in it        | it; the focus back in the field   |
  // | the field pressed while the keys are | the first found at hand again,    |
  // | on an entry, as of a submenu         | none in the empty field           |
  // | a key its own menu takes, as Enter   | only what that menu does          |
  // | on "Paste"                           |                                   |
  // | closed and opened again              | the field empty                   |
  //
  // A menu whose button is not shown for want of room (`standIn` given)
  // opens at the element that stands in for it, the button that opens the
  // list its own is found in; the focus goes back to that one.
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
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import { untrack } from 'svelte';
  import type { Attachment } from 'svelte/attachments';

  import { millisecondsOf } from '#lib/styles/time.ts';

  import type { Hint } from './hint.ts';
  import type { IconDrawing } from './icon.ts';
  import Button from './Button.svelte';
  import Icon from './Icon.svelte';
  import Overlay from './Overlay.svelte';
  import SearchField from './SearchField.svelte';
  import type { ColorToken } from '#lib/styles/theme.ts';
  import { KEY } from './keys.ts';
  import { backInPlace, type Closing } from './overlay.ts';
  import {
    entriesOf,
    itemsOf,
    type MenuItem,
    type MenuItemInfo,
    menuKey,
    type MenuSearch,
    menuSearchKey,
    type MenuRow,
    type MenuSource,
    type MenuSubmenu,
    rowsOf,
    SUBMENU_DELAY_TOKEN,
  } from './menu.ts';

  const {
    label,
    icon,
    compact = false,
    opens = compact ? 'end' : 'start',
    badge,
    color,
    layout = 'row',
    size = 'normal',
    hint,
    disabled = false,
    single = false,
    on = false,
    name,
    labels,
    caret,
    standIn,
    opensAt,
    entries: source,
    search,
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
    /** The colour of the icon and text of its button, a token of the style (Button.svelte). */
    color?: ColorToken | undefined;
    /** How a button with a text sets it: beside its icon, or below it as in the ribbon. */
    layout?: 'row' | 'stacked';
    /** How large its button is, as that of a button (Button.svelte). */
    size?: 'normal' | 'small';
    /**
     * What the menu is for, shown as a hint of a button with a text; for a
     * button that shows its icon only, what its hint says in place of its
     * name, such as the name with the keys that open it.
     */
    hint?: Hint | undefined;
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
     * A small arrow that says a list opens: after the text of the button, or
     * in its place, the text then being the name of the button alone.
     */
    caret?: 'after' | 'only' | undefined;
    /** What stands in for the button while that is not shown: the list opens there. */
    standIn?: HTMLElement | undefined;
    /**
     * The element of the owner a context menu opens at, in place of a
     * button of its own; its name is then the name of its list.
     */
    opensAt?: HTMLElement | undefined;
    /** Its entries; put together as it opens, it is disabled by its owner where there are none. */
    entries: MenuSource<Id>;
    /** A field above the entries that searches them, as in a menu of many. */
    search?: MenuSearch<Id> | undefined;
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
  // The button, to give the focus back to.
  let button = $state<{ focus: (options?: FocusOptions) => void }>();

  // What the field above the entries holds, and the field.
  let query = $state('');
  let field = $state<{ focus: () => void }>();
  const searching = $derived(search !== undefined && query.trim() !== '');
  /** Where the keys are as the menu opens: in the field, else on the first entry. */
  const start = $derived(search === undefined ? 0 : -1);

  // What is put together only for the open menu is not asked for before.
  const whole = $derived(open || typeof source !== 'function' ? entriesOf(source) : []);
  // The text is read before the search is asked: read only with the question,
  // letters typed after the first went unnoticed in the window.
  const found = $derived.by(() => {
    const wanted = query;
    return search === undefined || wanted.trim() === '' ? undefined : search.find(wanted);
  });
  const entries = $derived(found === undefined ? whole : found.entries);
  const items: readonly MenuRow<Id>[] = $derived(rowsOf(entries));
  // Whether a submenu holds one of its own: three lists stand side by side
  // then, so each keeps to a width and wraps longer names.
  const deep = $derived(
    whole.some(
      (entry) => entry.kind === 'submenu' && entry.items.some((inner) => inner.kind === 'submenu'),
    ),
  );

  /** What marks an entry the keys stop at, with the level of its list. */
  const ENTRY_ATTRIBUTE = 'data-menu-level';
  /** What finds such an entry, in whatever list. */
  const ENTRY = `[${ENTRY_ATTRIBUTE}]`;

  /** What finds the field above the entries, with what stands in it. */
  const SEARCH = '[data-menu-search]';

  // The lists open: the menu is level 0, its submenu level 1, one within that
  // level 2, and so on. `opened` names the submenus open by the position of
  // their entry in the list around each, the outermost first. The keys are on
  // the entry `at` of the list at `level`: where the pointer opened a
  // submenu, they are still in the list around it.
  let opened = $state<readonly number[]>([]);
  let level = $state(0);
  // The elements of the entries that open a submenu, by their list and their
  // position: the submenu stands beside its own.
  const opensFrom: Record<string, HTMLElement | undefined> = $state({});

  // How high the name on top of each submenu is drawn, by its list: an entry
  // the keys go to scrolls into view below it, not behind it. A long name
  // wraps, so the height is measured.
  const titleHeights: Record<number, number | undefined> = $state({});

  /** Keeps the height of the name on top of the submenu at a list. */
  function measured(list: number): Attachment<HTMLElement> {
    return (title) => {
      const measure = (): void => {
        titleHeights[list] = title.offsetHeight;
      };
      measure();
      const watch = typeof ResizeObserver === 'undefined' ? undefined : new ResizeObserver(measure);
      watch?.observe(title);
      return () => {
        watch?.disconnect();
      };
    };
  }

  /** The rows of the open lists, the menu first. */
  const lists: readonly (readonly MenuRow<Id>[])[] = $derived.by(() => {
    const open = [items];
    for (const position of opened) {
      const row = open.at(-1)?.[position];
      if (row?.kind !== 'submenu') {
        break;
      }
      open.push(rowsOf(row.items));
    }
    return open;
  });

  /** What tells an entry from every other of the lists open. */
  function rowKey(list: number, position: number): string {
    return `${String(list)}-${String(position)}`;
  }

  /** A submenu with nothing to choose cannot be opened. */
  function emptySubmenu(row: MenuSubmenu<Id>): boolean {
    return itemsOf(row.items).length === 0;
  }

  /** An entry of the menu, as far as the keys need it. */
  function infoOf(row: MenuRow<Id>): MenuItemInfo {
    return row.kind === 'submenu'
      ? { label: row.label, disabled: emptySubmenu(row), opens: true }
      : row;
  }

  /**
   * Opens the submenu of an entry, in place of one open at its list; with
   * `keys`, the focus goes to its first entry, else to the entry itself, as
   * where the pointer opened it.
   */
  function openSub(list: number, position: number, keys: boolean): void {
    const row = lists[list]?.[position];
    if (row?.kind !== 'submenu' || emptySubmenu(row)) {
      return;
    }
    wait();
    opened = [...opened.slice(0, list), position];
    level = keys ? list + 1 : list;
    at = keys ? 0 : position;
  }

  /**
   * Closes the submenu open at a list, and those within it; keys in one of
   * them go back to the entry it was opened from.
   */
  function closeSub(list: number): void {
    wait();
    const from = opened[list];
    opened = opened.slice(0, list);
    if (level > list && from !== undefined) {
      level = list;
      at = from;
    }
  }

  // What the pointer asked of the submenus and waits to be done: opening
  // one, or closing the one open as the pointer rests on another entry. It
  // waits the pause of the style, so that a pointer passing over an entry
  // on its way into the submenu open does not switch it; reaching the
  // submenu drops it.
  let waiting: ReturnType<typeof setTimeout> | undefined;

  function wait(then?: () => void): void {
    clearTimeout(waiting);
    waiting = undefined;
    if (then === undefined || root === undefined) {
      return;
    }
    const pause = millisecondsOf(getComputedStyle(root).getPropertyValue(SUBMENU_DELAY_TOKEN));
    waiting = setTimeout(() => {
      waiting = undefined;
      then();
    }, pause);
  }

  // A pause still running when the menu goes from the page, as with a
  // draft closed meanwhile, ends with it.
  $effect(() => () => {
    wait();
  });

  // The pointer comes onto an entry of a list.
  function pointedAt(list: number, position: number): void {
    const row = lists[list]?.[position];
    // One with nothing to choose is as an entry without a submenu.
    if (row?.kind === 'submenu' && !emptySubmenu(row)) {
      if (opened[list] === position) {
        wait();
      } else {
        wait(() => {
          openSub(list, position, false);
        });
      }
    } else if (opened.length > list) {
      wait(() => {
        closeSub(list);
      });
    } else {
      wait();
    }
  }

  /** The identifier of the element of an entry. */
  function entryId(list: number, position: number): string {
    return `${menuId}-entry-${rowKey(list, position)}`;
  }

  // Marks the entry at hand while the field that searches keeps the focus.
  function atHand(list: number, position: number): '' | undefined {
    return searching && level === 0 && list === 0 && at === position ? '' : undefined;
  }

  // An entry found comes into view as it is at hand: without the focus,
  // nothing else brings it there.
  $effect(() => {
    if (searching && level === 0 && at >= 0) {
      document.getElementById(entryId(0, at))?.scrollIntoView({ block: 'nearest' });
    }
  });

  /** The pointer moves on an entry: the keys go on from there. */
  function pointAt(list: number, position: number): void {
    level = list;
    at = position;
  }

  // The entries the one at hand takes along when it is chosen.
  const taken: readonly Id[] = $derived.by(() => {
    const row = at < 0 ? undefined : lists[level]?.[at];
    return row?.kind === 'item' ? (row.takes ?? []) : [];
  });

  /** The roles of the entries that are ticked: a box of their own, or a choice of a group. */
  const CHECK_ROLES = { box: 'menuitemcheckbox', radio: 'menuitemradio' } as const;

  function show(position: number): void {
    open = true;
    level = 0;
    at = position;
  }

  // Where the focus stood when the menu was opened from outside, as by a
  // key: it goes back there, not to the button, which may stand far from it.
  let cameFrom: HTMLElement | undefined;

  // `still`: the focus goes back without scrolling to it (overlay.ts).
  function close(back: boolean, told = true, still = false): void {
    closeSub(0);
    query = '';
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
  // context menu on its element, while that is still there. What went from
  // the page or is not shown any more, as a button of a window made
  // narrower, does not take it.
  function giveBack(origin: HTMLElement | undefined, still: boolean): void {
    origin?.focus({ preventScroll: still });
    if (origin !== undefined && document.activeElement === origin) {
      return;
    }
    if (standIn !== undefined) {
      standIn.querySelector('button')?.focus({ preventScroll: still });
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
      show(start);
    }
  }

  /**
   * Opens the menu with the focus on its first entry, as a context menu does.
   * Returns whether it opened: not while it is disabled or has no entry.
   */
  export function openMenu(): boolean {
    if (disabled || rowsOf(entriesOf(source)).length === 0) {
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
    show(start);
    return true;
  }

  // An entry that opens a submenu opens it; any other is done.
  function choose(list: number, position: number): void {
    const row = lists[list]?.[position];
    if (row?.kind === 'submenu') {
      openSub(list, position, false);
      return;
    }
    chooseItem(row);
  }

  function chooseItem(item: MenuItem<Id> | undefined): void {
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
  // where fewer are left, and a menu left without one closes. A submenu
  // whose entry went, or that has nothing left, closes, the focus back in
  // the list around it; in one that keeps fewer entries the keys stay on its
  // last.
  $effect.pre(() => {
    if (!open) {
      return;
    }
    const counts = lists.map((list) => list.length);
    const wanted = opened.length;
    untrack(() => {
      if (items.length === 0 && search === undefined) {
        close(true);
        return;
      }
      // The first submenu that is none any more, or holds nothing.
      const gone = counts.findIndex((count, list) => list > 0 && count === 0);
      const kept = gone < 0 ? counts.length - 1 : gone - 1;
      if (kept < wanted) {
        closeSub(kept);
      }
      at = Math.min(at, (counts[level] ?? 0) - 1);
    });
  });

  // Another text in the field: what it finds is gone through from the first.
  $effect.pre(() => {
    const asked = searching ? query : undefined;
    untrack(() => {
      if (open && search !== undefined) {
        closeSub(0);
        level = 0;
        at = asked === undefined || items.length === 0 ? -1 : 0;
      }
    });
  });

  // The field keeps the focus while it is searched, and has it before the
  // keys go to an entry.
  $effect(() => {
    if (open && level === 0 && (searching || at < 0)) {
      field?.focus();
    }
  });

  // The entry the keys are on takes the focus, once it is drawn, and again
  // when the entries are drawn anew.
  $effect(() => {
    if (searching && level === 0) {
      return;
    }
    if (!open || at < 0 || (lists[level]?.length ?? 0) === 0) {
      return;
    }
    root?.querySelectorAll<HTMLElement>(`[${ENTRY_ATTRIBUTE}="${String(level)}"]`)[at]?.focus();
  });

  /** Whether a key types a letter: a space chooses an entry. */
  function typed(event: KeyboardEvent): boolean {
    const command = event.ctrlKey || event.metaKey || event.altKey;
    return !command && event.key.length === 1 && event.key !== KEY.Space;
  }

  function onsearchkeydown(event: KeyboardEvent): void {
    const outcome = menuSearchKey(event, { at, searching }, items.length);
    switch (outcome.kind) {
      case 'none':
        return;
      case 'close':
        if (outcome.back) {
          event.preventDefault();
        }
        close(outcome.back);
        return;
      case 'focus':
        event.preventDefault();
        closeSub(0);
        at = outcome.at;
        return;
      case 'choose':
        event.preventDefault();
        if (items[outcome.at]?.kind === 'submenu') {
          openSub(0, outcome.at, true);
        } else {
          choose(0, outcome.at);
        }
    }
  }

  // The focus comes into the field: from an entry the pointer was on, as by a
  // press, its keys no longer mean that entry.
  function onsearchfocus(): void {
    if (level > 0 || (!searching && at >= 0)) {
      closeSub(0);
      at = searching && items.length > 0 ? 0 : -1;
    }
  }

  function onkeydown(event: KeyboardEvent): void {
    // A key a menu within this one took, as that of the field that searches,
    // means nothing here.
    if (disabled || event.defaultPrevented) {
      return;
    }
    if (open && search !== undefined && level === 0 && (searching || at < 0)) {
      onsearchkeydown(event);
      return;
    }
    // Typing on an entry goes on in the field, which takes the letter as it
    // has the focus by then.
    if (open && search !== undefined && typed(event)) {
      closeSub(0);
      at = -1;
      field?.focus();
      return;
    }
    // A closed menu opens by a key only where it has an entry.
    const rows = open ? (lists[level] ?? []) : rowsOf(entriesOf(source));
    const outcome = menuKey(event, { open, at, within: level > 0 }, rows.map(infoOf));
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
        if (!open) {
          show(search === undefined ? outcome.at : start);
          return;
        }
        closeSub(level);
        // Up from the first entry is the field, where there is one.
        at =
          search !== undefined && level === 0 && at === 0 && event.key === KEY.ArrowUp
            ? -1
            : outcome.at;
        return;
      case 'choose':
        event.preventDefault();
        choose(level, outcome.at);
        return;
      case 'open':
        event.preventDefault();
        openSub(level, outcome.at, true);
        return;
      case 'back':
        event.preventDefault();
        closeSub(level - 1);
    }
  }
</script>

{#snippet itemOf(entry: MenuItem<Id>, list: number)}
  {@const position = lists[list]?.indexOf(entry) ?? -1}
  <!-- The keys of an entry reach the menu around it. -->
  <li
    class="control-menu-item"
    data-control="item"
    {...{ [ENTRY_ATTRIBUTE]: list }}
    id={entryId(list, position)}
    data-at-hand={atHand(list, position)}
    data-taken={taken.includes(entry.id) ? '' : undefined}
    role={entry.check === undefined ? 'menuitem' : CHECK_ROLES[entry.check]}
    tabindex="-1"
    aria-disabled={entry.disabled}
    aria-checked={entry.check === undefined ? undefined : entry.checked === true}
    onclick={() => {
      choose(list, position);
    }}
    onpointerenter={() => {
      pointedAt(list, position);
    }}
    onpointermove={() => {
      if (!entry.disabled) {
        pointAt(list, position);
      }
    }}
  >
    {@render itemContent(entry)}
  </li>
{/snippet}

{#snippet itemContent(entry: MenuItem<Id>)}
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
{/snippet}

<!-- An entry that opens a submenu beside it, after the ARIA pattern of a
     menu with submenus: the entry names the submenu, which stands in a
     list of its own, and may hold such entries itself. -->
{#snippet submenuOf(entry: MenuSubmenu<Id>, list: number)}
  {@const position = lists[list]?.indexOf(entry) ?? -1}
  {@const key = rowKey(list, position)}
  {@const shown = open && opened[list] === position}
  <li
    class="menu__nested"
    role="none"
    style:--menu-title-height={deep || search !== undefined
      ? `${String(titleHeights[list + 1] ?? 0)}px`
      : undefined}
  >
    <!-- The keys of the entry reach the menu around it, as those of every
         entry do. -->
    <div
      class="control-menu-item"
      data-control="item"
      {...{ [ENTRY_ATTRIBUTE]: list }}
      id={entryId(list, position)}
      data-at-hand={atHand(list, position)}
      role="menuitem"
      tabindex="-1"
      aria-haspopup="menu"
      aria-expanded={shown}
      data-opened={shown ? '' : undefined}
      aria-disabled={emptySubmenu(entry)}
      bind:this={opensFrom[key]}
      onclick={() => {
        choose(list, position);
      }}
      onpointerenter={() => {
        pointedAt(list, position);
      }}
      onpointermove={() => {
        if (!emptySubmenu(entry)) {
          pointAt(list, position);
        }
      }}
    >
      <span class="menu__icon"></span>
      <span class="menu__label">{entry.label}</span>
      {#if entry.count !== undefined}
        <span class="menu__keys">{entry.count}</span>
      {/if}
      <span class="menu__icon"><Icon drawing={ChevronRight} size="sm" /></span>
    </div>
    <Overlay
      kind="menu"
      tag="ul"
      beside={deep ? 'roomier' : true}
      open={shown}
      anchor={opensFrom[key]}
      role="menu"
      aria-labelledby={entryId(list, position)}
      onpointerenter={() => {
        wait();
      }}
    >
      {#if deep}
        <!-- Its name is that of the list already (aria-labelledby). -->
        <li class="menu__title" role="presentation" aria-hidden="true" {@attach measured(list + 1)}>
          {entry.label}
        </li>
      {/if}
      {#each entry.items as inner, index (index)}
        {#if inner.kind === 'separator'}
          <li class="menu__separator" role="separator"></li>
        {:else if inner.kind === 'heading'}
          <li class="menu__heading" role="presentation">{inner.label}</li>
        {:else if inner.kind === 'submenu'}
          {@render submenuOf(inner, list + 1)}
        {:else}
          {@render itemOf(inner, list + 1)}
        {/if}
      {/each}
    </Overlay>
  </li>
{/snippet}

<!-- The keys of button and entries both reach the menu here. -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="menu"
  class:menu--context={opensAt !== undefined}
  class:menu--deep={deep}
  class:menu--search={search !== undefined}
  style:--menu-title-height={search === undefined ? undefined : `${String(titleHeights[0] ?? 0)}px`}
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
      {color}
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
      {color}
      {layout}
      {size}
      {hint}
      {disabled}
      {on}
      label={name ?? (caret === 'only' ? label : undefined)}
      menu={{ id: menuId, open }}
      onclick={toggle}
    >
      {#if caret !== undefined}
        {#if caret === 'after'}<span class="one-line">{label}</span>{/if}
        <span class="menu__caret"><Icon drawing={ChevronDown} size="xs" /></span>
      {:else if labels === undefined}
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
    anchor={opensAt ?? standIn ?? root}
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
    id={menuId}
    role="menu"
    aria-label={name ?? label}
    onpointerdown={(event: PointerEvent) => {
      // What is no entry cannot take the focus; a press on it would send
      // the focus to nothing, which closes the menu as the focus leaving it.
      if (
        !(event.target instanceof Element) ||
        event.target.closest(`${ENTRY}, ${SEARCH}`) === null
      ) {
        event.preventDefault();
      }
    }}
  >
    {#if search !== undefined}
      <li
        class="menu__search"
        role="none"
        data-menu-search
        {@attach measured(0)}
        onfocusin={onsearchfocus}
      >
        <SearchField
          bind:this={field}
          bind:value={query}
          label={search.label}
          placeholder={search.placeholder}
          aside={found === undefined
            ? undefined
            : search.found((found.more ? items : itemsOf(entries)).length, found.more)}
          controls={menuId}
          active={searching && level === 0 && at >= 0 ? entryId(0, at) : undefined}
          say={search.say}
        />
      </li>
    {/if}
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
              {@render itemOf(item, 0)}
            {/each}
          </ul>
        </li>
      {:else if entry.kind === 'submenu'}
        {@render submenuOf(entry, 0)}
      {:else}
        {@render itemOf(entry, 0)}
      {/if}
    {/each}
  </Overlay>
</div>

<style>
  /* A box of its own line would stand higher than the button in it, and
     higher than a button beside it in a toolbar. */
  .menu {
    /* What a menu sets for its lists is its own: one within it, as that of
       the field that searches, takes none of it. */
    --menu-list-least: initial;
    --menu-list-width: initial;
    --menu-title-height: initial;

    display: inline-flex;
  }

  /* As high as a line of text, also where it stands in place of one. */
  .menu__caret {
    display: inline-flex;
    flex: none;
    align-items: center;
    height: calc(1em * var(--line-height-base));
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

  .menu--deep {
    --menu-list-width: var(--menu-deep-width);
  }

  /* What is found changes with every letter: the list keeps its width. */
  .menu--search {
    --menu-list-least: var(--menu-deep-width);
    --menu-list-width: var(--menu-deep-width);
  }

  /* Its submenus are as wide as their names need. */
  .menu__nested {
    --menu-list-least: initial;
  }

  /* The field stays in view while the entries scroll below it, flush with
     the edge of the list as the name of a submenu is. */
  .menu__search {
    position: sticky;
    top: calc(-1 * var(--space-xs));
    margin-top: calc(-1 * var(--space-xs));
    padding: var(--space-xs) var(--space-sm);
    background: var(--color-surface);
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
    flex: none;
    width: var(--icon-size-sm);
  }

  .menu__label {
    flex: 1;
    overflow-wrap: anywhere;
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

  /* Flush with the edge of the list, over the room it leaves above its first
     entry (Overlay.svelte): nothing scrolls through above it. */
  .menu__title {
    position: sticky;
    top: calc(-1 * var(--space-xs));
    margin-top: calc(-1 * var(--space-xs));
    padding: var(--menu-item-padding);
    border-bottom: var(--border-width) solid var(--color-control-border);
    background: var(--color-surface);
    font-weight: var(--font-weight-bold);
    overflow-wrap: anywhere;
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
