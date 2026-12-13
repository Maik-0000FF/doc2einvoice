<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The bar at the top of the window: the file menu, and the ribbon with the
  // main actions in named groups on tabs. Both, and the keys of the window,
  // are taken from the one table of actions (app/actions.ts); what an action
  // does, the window says with `onaction`, and where it stands, with `states`.
  // The ribbon also holds the menu that adds to a draft: what it lists the
  // window says with `additions`, and what was chosen it hears with `onadd`;
  // and the menu of the tax law, with `taxLaw` and `ontaxlaw`.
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
    type RibbonMenu,
    ribbonMenuOfKey,
    tabOfMenu,
  } from '#lib/app/actions.ts';
  import { hintOf, keysOf, MAC_OS } from '#lib/components/base/actions.ts';
  import type { MenuEntry } from '#lib/components/base/menu.ts';
  import type { TabChoice } from '#lib/app/documents.ts';
  import type { Addition } from '#lib/draft/additions.ts';
  import { say } from '#lib/i18n/i18n.svelte.ts';
  import type { RecentEntry } from '#lib/ipc/bindings/RecentEntry.ts';
  import type { TaxLawChoiceView } from '#lib/ipc/bindings/TaxLawChoiceView.ts';

  import Button from './base/Button.svelte';
  import DocumentTab from './base/DocumentTab.svelte';
  import Menu from './base/Menu.svelte';
  import Ribbon from './base/Ribbon.svelte';

  const {
    states,
    onaction,
    recent,
    onrecent,
    additions,
    onadd,
    taxLaw,
    ontaxlaw,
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
    /** What can be added to the draft now, as the entries of the menu that adds. */
    additions: readonly MenuEntry<Addition>[];
    onadd: (places: Addition) => void;
    /**
     * The tax law of the draft shown: the name of the law chosen, and the
     * choices as the entries of its menu; none while no draft is shown.
     */
    taxLaw: { label: string; entries: readonly MenuEntry<TaxLawChoiceView>[] } | undefined;
    ontaxlaw: (choice: TaxLawChoiceView) => void;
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

  function labelOf(action: AppAction): string {
    const button = APP_ACTIONS[action].button;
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
        items: group.items,
      })),
    })),
  );

  // A dialog that is open has the keys to itself (Dialog.svelte opens with
  // `showModal`).
  // The ribbon, to choose the tab of a menu a key opens.
  let ribbon = $state<{ chooseTab: (position: number) => void }>();
  // The menus of the ribbon that are drawn, by their names.
  const ribbonMenus: Partial<Record<RibbonMenu, { openMenu: () => void }>> = $state({});

  // Whether a menu of the ribbon has anything to list: what can be added,
  // or the tax laws of a draft shown.
  function filled(menu: RibbonMenu): boolean {
    return menu === 'add' ? additions.length > 0 : taxLaw !== undefined;
  }

  // Opens a menu of the ribbon by its key: its tab is chosen first, since a
  // menu is drawn only while its tab is.
  async function openRibbonMenu(menu: RibbonMenu): Promise<void> {
    ribbon?.chooseTab(tabOfMenu(menu));
    await tick();
    ribbonMenus[menu]?.openMenu();
  }

  function onkeydown(event: KeyboardEvent): void {
    const dialogOpen = document.querySelector('dialog[open]') !== null;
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

{#snippet menuControl(menu: RibbonMenu)}
  <!-- A menu with nothing to list stays where it is, and says why. The menu
       of the tax law names the law chosen on its button. -->
  {@const hint = filled(menu)
    ? hintOf(RIBBON_MENUS[menu], say, MAC_OS)
    : say(RIBBON_MENUS[menu].empty)}
  {#if menu === 'add'}
    <Menu
      bind:this={ribbonMenus[menu]}
      label={say(RIBBON_MENUS[menu].button.label)}
      icon={RIBBON_MENUS[menu].button.icon}
      layout="stacked"
      {hint}
      disabled={!filled(menu)}
      entries={additions}
      onchoose={onadd}
    />
  {:else}
    <Menu
      bind:this={ribbonMenus[menu]}
      label={taxLaw?.label ?? say(RIBBON_MENUS[menu].button.label)}
      icon={RIBBON_MENUS[menu].button.icon}
      layout="stacked"
      {hint}
      disabled={!filled(menu)}
      entries={taxLaw?.entries ?? []}
      single
      onchoose={ontaxlaw}
    />
  {/if}
{/snippet}

{#snippet item(entry: AppAction | RibbonMenu)}
  {#if isRibbonMenu(entry)}
    {@render menuControl(entry)}
  {:else}
    {@render control(entry)}
  {/if}
{/snippet}

{#snippet control(action: AppAction)}
  {@const state = states[action]}
  {@const hint = hintOf(APP_ACTIONS[action], say, MAC_OS)}
  <Button
    layout="stacked"
    icon={APP_ACTIONS[action].button?.icon}
    hint={state.note === undefined
      ? hint
      : say('action.hintWithNote', { hint, note: say(state.note) })}
    disabled={!state.available}
    busy={state.running}
    pressed={state.pressed}
    onclick={() => {
      onaction(action);
    }}
  >
    {labelOf(action)}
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
    lead={fileMenu}
    trail={documentTab}
  />
</header>
