<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // What the window shows while nothing is open: a tile for each way to
  // begin, taken from the one table of actions (app/actions.ts), and below
  // them the files opened last. What a tile does, the window says with
  // `onaction`, and where it stands, with `states`; what is done with the
  // list, it says with `recent`.
  import {
    APP_ACTIONS,
    type AppAction,
    type AppActionStates,
    canStart,
    START_TILES,
  } from '#lib/app/actions.ts';
  import { i18n } from '#lib/i18n/i18n.svelte.ts';
  import type { RecentEntry } from '#lib/ipc/bindings/RecentEntry.ts';

  import Tile from './base/Tile.svelte';
  import RecentList from './RecentList.svelte';

  const {
    states,
    onaction,
    recent,
  }: {
    states: AppActionStates;
    onaction: (action: AppAction) => void;
    recent: {
      readonly entries: readonly RecentEntry[];
      readonly onopen: (entry: RecentEntry) => void;
      readonly onforget: (entry: RecentEntry) => void;
      readonly onforgetall: () => void;
    };
  } = $props();
</script>

<div class="start">
  <section class="start__tiles" aria-label={i18n.t('app.start')}>
    {#each START_TILES as action (action)}
      {@const button = APP_ACTIONS[action].button}
      {#if button !== undefined}
        <Tile
          icon={button.icon}
          title={i18n.t(button.label)}
          text={i18n.t(button.hint)}
          disabled={!states[action].available}
          busy={states[action].running}
          onclick={() => {
            if (canStart(states[action])) {
              onaction(action);
            }
          }}
        />
      {/if}
    {/each}
  </section>
  <RecentList
    entries={recent.entries}
    {states}
    onopen={recent.onopen}
    onforget={recent.onforget}
    onforgetall={recent.onforgetall}
  />
</div>

<style>
  .start {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-lg);
    width: 100%;
  }

  .start__tiles {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: var(--space-md);
    padding-top: var(--space-lg);
  }
</style>
