<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The start page: a rail on the left, with a row back to what is open; on
  // the right a title, a line of hint, a section of tiles for each way to
  // begin, and a section of the files opened last. Tiles and rail come from
  // the one table of actions (app/actions.ts); what an action does, the
  // window says with `onaction`, and where it stands, with `states`; what is
  // done with the list, it says with `recent`. Escape goes back, as the row
  // back does, while no dialog or menu takes it.
  import X from '@lucide/svelte/icons/x';

  import {
    APP_ACTIONS,
    type AppAction,
    type AppActionStates,
    canStart,
    RECENT_ACTION,
    RECENT_KIND_LABEL,
    START_RAIL,
    START_TILES,
  } from '#lib/app/actions.ts';
  import { formatAgo } from '#lib/i18n/format.ts';
  import { i18n } from '#lib/i18n/i18n.svelte.ts';
  import type { RecentEntry } from '#lib/ipc/bindings/RecentEntry.ts';

  import Button from './base/Button.svelte';
  import FileList from './base/FileList.svelte';
  import FileRow from './base/FileRow.svelte';
  import PageTitle from './base/PageTitle.svelte';
  import Rail from './base/Rail.svelte';
  import type { RailEntry } from './base/rail.ts';
  import SectionHeading from './base/SectionHeading.svelte';
  import Tile from './base/Tile.svelte';

  const {
    states,
    onaction,
    recent,
    back,
    onback,
  }: {
    states: AppActionStates;
    onaction: (action: AppAction) => void;
    recent: {
      readonly entries: readonly RecentEntry[];
      readonly onopen: (entry: RecentEntry) => void;
      readonly onforget: (entry: RecentEntry) => void;
      readonly onforgetall: () => void;
    };
    /** The name of what is open, to go back to; nothing to go back to without it. */
    back?: string | undefined;
    onback: () => void;
  } = $props();

  /** How often the times of the list are written anew, in milliseconds. */
  const CLOCK_TICK_MS = 60_000;
  const MILLISECONDS_PER_SECOND = 1000;

  const nowSeconds = (): number => Math.floor(Date.now() / MILLISECONDS_PER_SECOND);
  let now = $state(nowSeconds());
  $effect(() => {
    const clock = setInterval(() => {
      now = nowSeconds();
    }, CLOCK_TICK_MS);
    return () => {
      clearInterval(clock);
    };
  });

  function labelOf(action: AppAction): string {
    const button = APP_ACTIONS[action].button;
    return button === undefined ? action : i18n.t(button.label);
  }

  const rail = $derived(
    START_RAIL.map((entry): RailEntry<AppAction> =>
      entry === 'separator'
        ? { kind: 'separator' }
        : {
            kind: 'item',
            id: entry,
            label: labelOf(entry),
            disabled: !canStart(states[entry]),
            current: entry === 'start',
          },
    ),
  );

  function onkeydown(event: KeyboardEvent): void {
    if (
      event.key !== 'Escape' ||
      event.defaultPrevented ||
      back === undefined ||
      document.querySelector('dialog[open]') !== null
    ) {
      return;
    }
    event.preventDefault();
    onback();
  }
</script>

<svelte:window {onkeydown} />

{#snippet recentRow(entry: RecentEntry)}
  {@const action = RECENT_ACTION[entry.kind]}
  {@const icon = APP_ACTIONS[action].button?.icon}
  {#if icon !== undefined}
    <FileRow
      {icon}
      name={entry.fileName}
      folder={entry.folder}
      when={formatAgo(entry.openedAt, now, i18n.locale)}
      kind={i18n.t(RECENT_KIND_LABEL[entry.kind])}
      missing={entry.missing ? i18n.t('app.recentMissing') : undefined}
      disabled={!canStart(states[action])}
      onopen={() => {
        recent.onopen(entry);
      }}
    >
      {#snippet end()}
        <Button
          icon={X}
          label={i18n.t('app.recentForget', { name: entry.fileName })}
          hint={i18n.t('app.recentForget', { name: entry.fileName })}
          onclick={() => {
            recent.onforget(entry);
          }}
        />
      {/snippet}
    </FileRow>
  {/if}
{/snippet}

<div class="start">
  <Rail
    label={i18n.t('app.startPage')}
    back={back === undefined ? undefined : i18n.t('app.back', { name: back })}
    entries={rail}
    onchoose={(action: AppAction) => {
      if (action !== 'start') {
        onaction(action);
      }
    }}
    {onback}
  />
  <div class="start__content">
    <PageTitle text={i18n.t('app.start')} hint={i18n.t('app.startHint')} />

    <section class="start__section" aria-label={i18n.t('app.startActions')}>
      <SectionHeading text={i18n.t('app.startActions')} />
      <div class="start__tiles">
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
      </div>
    </section>

    <section class="start__section" aria-label={i18n.t('app.recent')}>
      <div class="start__section-head">
        <SectionHeading text={i18n.t('app.recent')} />
        {#if recent.entries.length > 0}
          <Button onclick={recent.onforgetall}>{i18n.t('app.recentForgetAll')}</Button>
        {/if}
      </div>
      <FileList
        items={recent.entries}
        key={(entry: RecentEntry) => entry.id}
        row={recentRow}
        empty={i18n.t('app.recentEmpty')}
      />
    </section>
  </div>
</div>

<style>
  .start {
    display: flex;
    flex: 1;
    min-height: 0;
  }

  .start__content {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--start-section-gap);
    min-width: 0;
    padding: var(--space-lg);
    overflow: auto;
  }

  .start__section-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--space-md);
  }

  /* Tiles from the left, as many to a row as fit at their least width. */
  .start__tiles {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(var(--tile-min-width), 1fr));
    gap: var(--start-grid-gap);
  }
</style>
