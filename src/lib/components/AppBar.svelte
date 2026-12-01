<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The bar at the top of the window: the file menu, and the ribbon with the
  // main actions in named groups on tabs. Both, and the keys of the window,
  // are taken from the one table of actions (app/actions.ts); what an action
  // does, the window says with `onaction`, and where it stands, with `states`.
  import {
    APP_ACTIONS,
    type AppAction,
    type AppActionStates,
    appActionOfKey,
    canStart,
    FILE_MENU,
    RECENT_ACTION,
    RECENT_MENU_COUNT,
    RIBBON,
  } from '#lib/app/actions.ts';
  import { hintOf, keysOf, MAC_OS } from '#lib/components/base/actions.ts';
  import type { MenuEntry } from '#lib/components/base/menu.ts';
  import { i18n } from '#lib/i18n/i18n.svelte.ts';
  import type { MessageKey, MessageValues } from '#lib/i18n/translate.ts';
  import type { RecentEntry } from '#lib/ipc/bindings/RecentEntry.ts';

  import Button from './base/Button.svelte';
  import Menu from './base/Menu.svelte';
  import Ribbon from './base/Ribbon.svelte';

  const {
    states,
    onaction,
    recent,
    onrecent,
  }: {
    states: AppActionStates;
    onaction: (action: AppAction) => void;
    /** The files opened last; the menu names the first few. */
    recent: readonly RecentEntry[];
    onrecent: (entry: RecentEntry) => void;
  } = $props();

  /** What an entry of the menu does: an action, or opening a file again. */
  type Choice = AppAction | RecentEntry;

  const say = (key: MessageKey, values?: MessageValues): string => i18n.t(key, values);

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
      groups: tab.groups.map((group) => ({ label: say(group.label), items: group.actions })),
    })),
  );

  // A dialog that is open has the keys to itself (Dialog.svelte opens with
  // `showModal`).
  function onkeydown(event: KeyboardEvent): void {
    const action = appActionOfKey(event, states, document.querySelector('dialog[open]') !== null);
    if (action !== undefined) {
      event.preventDefault();
      onaction(action);
    }
  }
</script>

<svelte:window {onkeydown} />

{#snippet control(action: AppAction)}
  {@const state = states[action]}
  <Button
    layout="stacked"
    icon={APP_ACTIONS[action].button?.icon}
    hint={hintOf(APP_ACTIONS[action], say, MAC_OS)}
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

<header class="app-bar">
  <div class="app-bar__menu">
    <Menu label={say('app.menu')} entries={menuEntries} onchoose={choose} />
  </div>
  <div class="app-bar__ribbon">
    <Ribbon label={say('app.ribbon')} {tabs} item={control} />
  </div>
</header>

<style>
  .app-bar {
    display: flex;
    align-items: flex-start;
    gap: var(--space-sm);
    padding: var(--space-xs) var(--space-sm) 0;
    background: var(--color-surface);
    border-bottom: var(--border-width) solid var(--color-border);
  }

  .app-bar__ribbon {
    flex: 1;
  }
</style>
