<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // What the window shows while nothing is open: a tile for each way to
  // begin, taken from the one table of actions (app/actions.ts). What a tile
  // does, the window says with `onaction`, and where it stands, with `states`.
  import {
    APP_ACTIONS,
    type AppAction,
    type AppActionStates,
    canStart,
    START_TILES,
  } from '#lib/app/actions.ts';
  import { i18n } from '#lib/i18n/i18n.svelte.ts';

  import Tile from './base/Tile.svelte';

  const {
    states,
    onaction,
  }: {
    states: AppActionStates;
    onaction: (action: AppAction) => void;
  } = $props();
</script>

<section class="start" aria-label={i18n.t('app.start')}>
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

<style>
  .start {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: var(--space-md);
    padding: var(--space-lg) 0;
  }
</style>
