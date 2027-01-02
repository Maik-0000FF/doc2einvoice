<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The bar at the top of the window: the file menu, and the ribbon with the
  // main actions in named groups on tabs. Both, and the keys of the window,
  // are taken from the one table of actions (app/actions.ts); what an action
  // does, the window says with `onaction`, and where it stands, with `states`.
  // The ribbon also holds menus, such as the one that adds to a draft: what
  // they list the window says with `menus`, and what was chosen it hears
  // with `onmenu`.
  import { tick } from 'svelte';

  import {
    APP_ACTIONS,
    type AppAction,
    type AppActionStates,
    appActionOfKey,
    canStart,
    FILE_MENU,
    isRibbonMenu,
    RECENT_ACTION,
    RECENT_MENU_COUNT,
    UNSAVED_MARK,
    RIBBON,
    RIBBON_MENUS,
    type RibbonChoice,
    type RibbonMenu,
    type RibbonMenus,
    ribbonMenuOfKey,
    tabOfMenu,
    undoWayOfKey,
  } from '#lib/app/actions.ts';
  import {
    type ActionButton,
    type ActionDefinition,
    keysOf,
    MAC_OS,
  } from '#lib/components/base/actions.ts';
  import type { HintParts } from '#lib/components/base/hint.ts';
  import { keepsUndo } from '#lib/components/base/fields.ts';
  import {
    type HistoryChoice,
    historyEntries,
    type HistoryLists,
    type HistoryWay,
  } from '#lib/draft/steps.ts';
  import type { MenuEntry, MenuItem, MenuSearch } from '#lib/components/base/menu.ts';
  import type { TabChoice } from '#lib/app/documents.ts';
  import { say } from '#lib/i18n/i18n.svelte.ts';
  import type { RecentEntry } from '#lib/ipc/bindings/RecentEntry.ts';

  import Button from './base/Button.svelte';
  import DocumentTab from './base/DocumentTab.svelte';
  import Menu from './base/Menu.svelte';
  import { isDialogOpen } from './base/overlay.ts';
  import Ribbon from './base/Ribbon.svelte';
  import RoomText from './base/RoomText.svelte';

  /** The lists while no draft is seen. */
  const NO_HISTORY: HistoryLists = { undo: [], redo: [] };

  const {
    states,
    onaction,
    recent,
    onrecent,
    menus,
    onmenu,
    history = NO_HISTORY,
    onhistory,
    documents = [],
    ondocument,
    onclosedocument,
    tabMenuOf,
    ontabmenu,
    onmovedocument,
  }: {
    states: AppActionStates;
    onaction: (action: AppAction) => void;
    /** The files opened last; the menu names the first few. */
    recent: readonly RecentEntry[];
    onrecent: (entry: RecentEntry) => void;
    /**
     * What each menu of the ribbon lists now: what can be added to the draft,
     * the tax laws it can be checked against with the one chosen.
     */
    menus: RibbonMenus;
    onmenu: (choice: RibbonChoice) => void;
    /**
     * The changes of the draft seen that can be taken back and done again
     * one by one, the newest first.
     */
    history?: HistoryLists | undefined;
    /** An entry was chosen in one of those lists: the last action, or a change alone. */
    onhistory?: ((way: HistoryWay, choice: HistoryChoice) => void) | undefined;
    /**
     * The documents open, in the order of their tabs, each by its key, its
     * name, whether it is seen, and whether it has changes that are not
     * saved; none while none is open.
     */
    documents?: readonly OpenTab[];
    /** The tab of a document was chosen: it is to be seen. */
    ondocument?: (key: number) => void;
    /** A document is to be closed. */
    onclosedocument?: (key: number) => void;
    /** The entries of the menu of the tab of a document. */
    tabMenuOf?: ((key: number) => readonly MenuEntry<TabChoice>[]) | undefined;
    /** An entry of the menu of the tab of a document was chosen. */
    ontabmenu?: ((key: number, choice: TabChoice) => void) | undefined;
    /** The tab of a document was dragged to another place in the row. */
    onmovedocument?: ((key: number, place: number) => void) | undefined;
  } = $props();

  /** A document open, as its tab names it. */
  interface OpenTab {
    readonly key: number;
    readonly name: string;
    readonly on: boolean;
    readonly unsaved: boolean;
  }

  /** What an entry of the menu does: an action, or opening a file again. */
  type Choice = AppAction | RecentEntry;

  /** The button of an action: as things stand now, or that of the table. */
  function buttonOf(action: AppAction): ActionButton | undefined {
    return states[action].button ?? APP_ACTIONS[action].button;
  }

  function labelOf(action: AppAction): string {
    const button = buttonOf(action);
    return button === undefined ? action : say(button.label);
  }

  function recentEntries(): MenuEntry<Choice>[] {
    const shown = recent.slice(0, RECENT_MENU_COUNT);
    if (shown.length === 0) {
      return [];
    }
    return [
      { kind: 'heading', label: say('app.recent') },
      ...shown.map((entry): MenuEntry<Choice> => {
        const action = RECENT_ACTION[entry.kind];
        return {
          kind: 'item',
          id: entry,
          label: entry.fileName,
          icon: APP_ACTIONS[action].button?.icon,
          disabled: entry.missing || !canStart(states[action]),
        };
      }),
      { kind: 'separator' },
    ];
  }

  const menuEntries = $derived(
    FILE_MENU.flatMap((entry): MenuEntry<Choice>[] => {
      if (entry === 'separator') {
        return [{ kind: 'separator' }];
      }
      if (entry === 'recent') {
        return recentEntries();
      }
      return [
        {
          kind: 'item',
          id: entry,
          label: labelOf(entry),
          icon: APP_ACTIONS[entry].button?.icon,
          keys: keysOf(APP_ACTIONS[entry], say, MAC_OS),
          disabled: !canStart(states[entry]),
        },
      ];
    }),
  );

  function choose(choice: Choice): void {
    if (typeof choice === 'string') {
      onaction(choice);
    } else {
      onrecent(choice);
    }
  }

  const tabs = $derived(
    RIBBON.map((tab) => ({
      label: say(tab.label),
      groups: tab.groups.map((group) => ({
        label: say(group.label),
        icon: group.icon,
        items: group.items,
        stays: group.stays,
      })),
    })),
  );

  // A dialog that is open has the keys to itself (Dialog.svelte opens with
  // `showModal`).
  // The ribbon, to choose the tab of a menu a key opens.
  let ribbon = $state<{ chooseTab: (position: number) => void }>();
  // The menus of the ribbon that are drawn, by their names; undoing and
  // doing again open a list as well.
  const ribbonMenus: Partial<Record<RibbonMenu | HistoryWay, { openMenu: () => void }>> = $state(
    {},
  );

  function isHistoryWay(entry: AppAction | RibbonMenu): entry is HistoryWay {
    return entry === 'undo' || entry === 'redo';
  }

  /** Whether the button of an action can be used: a list has something to offer. */
  function usable(action: AppAction): boolean {
    return canStart(states[action]) || (isHistoryWay(action) && history[action].length > 0);
  }

  // An item of the ribbon in the list of its group, in a narrow window as in
  // a wide one: a switch is ticked while it is on, a menu names its value.
  function entryOf(entry: AppAction | RibbonMenu): MenuItem<AppAction | RibbonMenu> {
    if (isRibbonMenu(entry)) {
      return {
        kind: 'item',
        id: entry,
        label: valueName(entry) ?? say(RIBBON_MENUS[entry].button.label),
        icon: RIBBON_MENUS[entry].button.icon,
        keys: keysOf(RIBBON_MENUS[entry], say, MAC_OS),
        disabled: !filled(entry),
      };
    }
    const { pressed } = states[entry];
    return {
      kind: 'item',
      id: entry,
      label: labelOf(entry),
      // The tick stands in the place of the icon.
      ...(pressed === undefined
        ? { icon: buttonOf(entry)?.icon }
        : { check: 'box', checked: pressed }),
      keys: keysOf(APP_ACTIONS[entry], say, MAC_OS),
      disabled: !usable(entry),
    };
  }

  // An item chosen in such a list does what its button does: one that opens
  // a list opens it, where its group stands.
  function pick(entry: AppAction | RibbonMenu): void {
    if (isRibbonMenu(entry) || isHistoryWay(entry)) {
      ribbonMenus[entry]?.openMenu();
    } else {
      onaction(entry);
    }
  }

  // The name of a menu that shows a value on its button, as assistive
  // technology says it: what the menu is for, then the value; none where
  // the button shows the name of the menu itself.
  function valueName(menu: RibbonMenu): string | undefined {
    const value = menus[menu].label;
    return value === undefined
      ? undefined
      : say('app.menuValue', { menu: say(RIBBON_MENUS[menu].button.label), value });
  }

  // The texts the button of a menu may show where it shows a value: its own
  // name, shown while there is no value, and every value.
  function roomFor(menu: RibbonMenu): readonly string[] {
    return [say(RIBBON_MENUS[menu].button.label), ...(menus[menu].labels ?? [])];
  }

  // The texts the buttons of a group may show: each button keeps the room of
  // them all, so that those of a group are alike in width, however many of
  // them are seen.
  function roomBeside(item: AppAction | RibbonMenu): readonly string[] {
    const group = RIBBON.flatMap((tab) => tab.groups).find((each) => each.items.includes(item));
    return (group?.items ?? []).flatMap((each) =>
      isRibbonMenu(each) ? roomFor(each) : [labelOf(each)],
    );
  }

  // The field that searches a menu of the ribbon, where it can be searched.
  function searchOf(menu: RibbonMenu): MenuSearch<RibbonChoice> | undefined {
    const { find } = menus[menu];
    return find === undefined
      ? undefined
      : {
          label: say('app.addSearch'),
          placeholder: say('app.addSearchShort'),
          find,
          found: (count, more) =>
            more
              ? say('app.addFoundMore', { count })
              : count === 0
                ? say('draft.search.foundNone')
                : say('draft.search.found', { count }),
          say,
        };
  }

  // The hint of a button of the ribbon, as a card: its icon, its name, its
  // keys, and what it does, or what else is to be said of it (`instead`).
  //
  // | The button                              | Says                          |
  // | --------------------------------------- | ----------------------------- |
  // | can be used                             | what it does                  |
  // | cannot be used                          | why                           |
  // | is on, its effect not seen for want of  | why that is not seen          |
  // | room                                    |                               |
  // | undoes or does again                    | which change its key takes    |
  function cardOf(
    definition: ActionDefinition,
    instead?: string,
    button: ActionButton | undefined = definition.button,
  ): HintParts {
    return {
      name: button === undefined ? undefined : say(button.label),
      icon: button?.icon,
      keys: keysOf(definition, say, MAC_OS),
      text: instead ?? (button === undefined ? '' : say(button.hint)),
    };
  }

  // What is said of an action in place of what it does.
  function insteadOf(action: AppAction): string | undefined {
    const { available, reason, note } = states[action];
    const said = available ? note : reason;
    return said === undefined ? undefined : say(said);
  }

  // Whether a menu of the ribbon has anything to list.
  function filled(menu: RibbonMenu): boolean {
    const { entries } = menus[menu];
    return typeof entries === 'function' || entries.length > 0;
  }

  // Opens a menu of the ribbon by its key: its tab is chosen first, since a
  // menu is drawn only while its tab is.
  async function openRibbonMenu(menu: RibbonMenu): Promise<void> {
    ribbon?.chooseTab(tabOfMenu(menu));
    await tick();
    ribbonMenus[menu]?.openMenu();
  }

  function onkeydown(event: KeyboardEvent): void {
    // A part of the window that took the key for itself keeps it, as the PDF
    // takes those of the zoom.
    if (event.defaultPrevented) {
      return;
    }
    const dialogOpen = isDialogOpen();
    // Undoing: the field typed in takes back its typing itself, a dialog
    // keeps its keys, and else the window has the key, also where nothing is
    // left to undo.
    const way = undoWayOfKey(event);
    if (way !== undefined && !dialogOpen) {
      if (keepsUndo(event.target, way)) {
        return;
      }
      event.preventDefault();
    }
    const action = appActionOfKey(event, states, dialogOpen);
    if (action !== undefined) {
      event.preventDefault();
      onaction(action);
      return;
    }
    const menu = ribbonMenuOfKey(event, filled, dialogOpen);
    if (menu !== undefined) {
      event.preventDefault();
      void openRibbonMenu(menu);
    }
  }
</script>

<svelte:window {onkeydown} />

{#snippet menuControl(menu: RibbonMenu, standIn: HTMLElement | undefined)}
  <!-- A menu with nothing to list stays where it is, and says why. A menu
       that names what is chosen shows it on its button. Each choice closes
       the menu, a ticked one as well: a menu of the ribbon is one choice. -->
  <Menu
    bind:this={ribbonMenus[menu]}
    label={menus[menu].label ?? say(RIBBON_MENUS[menu].button.label)}
    icon={RIBBON_MENUS[menu].button.icon}
    layout="stacked"
    hint={cardOf(
      RIBBON_MENUS[menu],
      filled(menu) ? undefined : say(menus[menu].reason ?? RIBBON_MENUS[menu].empty),
    )}
    disabled={!filled(menu)}
    entries={menus[menu].entries}
    search={searchOf(menu)}
    on={menus[menu].on ?? false}
    labels={roomBeside(menu)}
    name={valueName(menu)}
    single
    {standIn}
    onchoose={onmenu}
  />
{/snippet}

<!-- The button opens the list: the last action first, as its key takes it,
     then the changes, each taken back or done again alone. With nothing in
     it the button is disabled, and keeps the focus where its list closed. -->
{#snippet historyControl(way: HistoryWay, standIn: HTMLElement | undefined)}
  {@const entries = historyEntries(
    way,
    { can: canStart(states[way]), keys: keysOf(APP_ACTIONS[way], say, MAC_OS) },
    history[way],
    say,
  )}
  <Menu
    bind:this={ribbonMenus[way]}
    label={labelOf(way)}
    icon={APP_ACTIONS[way].button?.icon}
    layout="stacked"
    hint={cardOf(
      APP_ACTIONS[way],
      usable(way) ? say(way === 'undo' ? 'app.undoChoose' : 'app.redoChoose') : insteadOf(way),
    )}
    disabled={!usable(way)}
    labels={roomBeside(way)}
    {entries}
    {standIn}
    onchoose={(choice: HistoryChoice) => onhistory?.(way, choice)}
  />
{/snippet}

{#snippet item(entry: AppAction | RibbonMenu, standIn: HTMLElement | undefined)}
  {#if isRibbonMenu(entry)}
    {@render menuControl(entry, standIn)}
  {:else if isHistoryWay(entry)}
    {@render historyControl(entry, standIn)}
  {:else}
    {@render control(entry)}
  {/if}
{/snippet}

{#snippet control(action: AppAction)}
  {@const state = states[action]}
  <Button
    layout="stacked"
    icon={buttonOf(action)?.icon}
    hint={cardOf(APP_ACTIONS[action], insteadOf(action), buttonOf(action))}
    disabled={!state.available}
    busy={state.running}
    pressed={state.pressed}
    onclick={() => {
      onaction(action);
    }}
  >
    <RoomText text={labelOf(action)} rooms={roomBeside(action)} />
  </Button>
{/snippet}

{#snippet documentTab()}
  {#if documents.length > 0}
    <DocumentTab
      tabs={documents.map((document) => ({
        key: document.key,
        name: document.name,
        hint: document.unsaved ? say('app.unsaved', { name: document.name }) : document.name,
        on: document.on,
        mark: document.unsaved ? UNSAVED_MARK : undefined,
        closeLabel: say('app.closeDocument', { name: document.name }),
      }))}
      label={say('app.documents')}
      startLabel={say('app.startPage')}
      startHint={say('app.startPageHint')}
      moreLabel={(count: number) => say('app.moreTabs', { count })}
      moreHint={say('app.moreTabsHint')}
      menuOf={tabMenuOf}
      onmenu={ontabmenu}
      onmove={onmovedocument}
      onselect={(key: number) => ondocument?.(key)}
      onclose={(key: number) => onclosedocument?.(key)}
      onstart={() => {
        onaction('start');
      }}
    />
  {/if}
{/snippet}

{#snippet fileMenu()}
  <Menu label={say('app.menu')} entries={menuEntries} onchoose={choose} />
{/snippet}

<!-- The file menu leads the row of the tabs, so that the toolbar below
     reaches from the left edge of the window. -->
<header>
  <Ribbon
    bind:this={ribbon}
    label={say('app.ribbon')}
    {tabs}
    {item}
    {entryOf}
    onpick={pick}
    texts={{
      listHint: (group: string) => say('app.ribbonList', { group }),
      menu: say('app.ribbonMore'),
      menuHint: say('app.ribbonMoreHint'),
    }}
    lead={fileMenu}
    trail={documentTab}
  />
</header>
