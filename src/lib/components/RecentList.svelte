<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The files opened last, as the start screen lists them: each opens again
  // with the action it was opened with (`RECENT_ACTION`), and can be taken
  // out of the list. A file that is no longer there is marked and can only
  // be taken out. The list itself is kept by the application core; what the
  // user does, the window says with `onopen`, `onforget` and `onforgetall`.
  import X from '@lucide/svelte/icons/x';

  import { APP_ACTIONS, type AppActionStates, canStart, RECENT_ACTION } from '#lib/app/actions.ts';
  import { formatMoment } from '#lib/i18n/format.ts';
  import { i18n } from '#lib/i18n/i18n.svelte.ts';
  import type { RecentEntry } from '#lib/ipc/bindings/RecentEntry.ts';

  import Button from './base/Button.svelte';
  import Note from './base/Note.svelte';
  import SectionHeading from './base/SectionHeading.svelte';
  import Table from './base/Table.svelte';
  import type { TableColumn } from './base/table.ts';

  const {
    entries,
    states,
    onopen,
    onforget,
    onforgetall,
  }: {
    entries: readonly RecentEntry[];
    states: AppActionStates;
    onopen: (entry: RecentEntry) => void;
    onforget: (entry: RecentEntry) => void;
    onforgetall: () => void;
  } = $props();

  const columns: readonly TableColumn<RecentEntry>[] = $derived([
    { heading: i18n.t('app.recentFile'), cell: fileCell, wrap: 'anywhere' },
    { heading: i18n.t('app.recentFolder'), cell: folderCell, wrap: 'anywhere' },
    { heading: i18n.t('app.recentOpened'), cell: openedCell, wrap: 'never' },
    { heading: '', cell: forgetCell, wrap: 'never' },
  ]);
</script>

{#snippet fileCell(entry: RecentEntry)}
  {@const action = RECENT_ACTION[entry.kind]}
  <Button
    icon={APP_ACTIONS[action].button?.icon}
    disabled={entry.missing || !canStart(states[action])}
    onclick={() => {
      onopen(entry);
    }}
  >
    {entry.fileName}
  </Button>
  {#if entry.missing}
    <Note tone="warning">{i18n.t('app.recentMissing')}</Note>
  {/if}
{/snippet}

{#snippet folderCell(entry: RecentEntry)}{entry.folderName}{/snippet}

{#snippet openedCell(entry: RecentEntry)}{formatMoment(entry.openedAt, i18n.locale)}{/snippet}

{#snippet forgetCell(entry: RecentEntry)}
  <Button
    icon={X}
    label={i18n.t('app.recentForget', { name: entry.fileName })}
    hint={i18n.t('app.recentForget', { name: entry.fileName })}
    onclick={() => {
      onforget(entry);
    }}
  />
{/snippet}

{#if entries.length > 0}
  <section class="recent" aria-label={i18n.t('app.recent')}>
    <SectionHeading text={i18n.t('app.recent')} />
    <Table {columns} rows={entries} key={(entry: RecentEntry) => entry.id} />
    <Button onclick={onforgetall}>{i18n.t('app.recentForgetAll')}</Button>
  </section>
{/if}

<style>
  .recent {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-sm);
    width: min(var(--content-width), 100%);
  }
</style>
