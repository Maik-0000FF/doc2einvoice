<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The offer, when the program starts, to take up the drafts a program left
  // behind that ended without asking: one row for each backup, the newest
  // first, as the list of files opened last draws its rows. A backup whose
  // draft was saved later says so: what it holds may be older than the file.
  //
  // | Done                                    | The offer, and its owner          |
  // | --------------------------------------- | --------------------------------- |
  // | backups are given                       | shown                             |
  // | a row, or its "Recover"                 | gone; the owner takes it up       |
  // | "Discard" of a row                      | asked first: the backup may be    |
  // |                                         | the only copy of its changes      |
  // | the question confirmed                  | the owner removes it; the others  |
  // |                                         | stay, the offer goes with the     |
  // |                                         | last                              |
  // | the question cancelled, Escape, the ×   | nothing removed                   |
  // | "Later", Escape, the ×                  | gone; the backups stay for the    |
  // |                                         | next start                        |
  import FileArchive from '@lucide/svelte/icons/file-archive';

  import { i18n } from '#lib/i18n/i18n.svelte.ts';
  import { formatAgo } from '#lib/i18n/format.ts';
  import type { BackupEntry } from '#lib/ipc/bindings/BackupEntry.ts';

  import Button from './base/Button.svelte';
  import Dialog from './base/Dialog.svelte';
  import FileList from './base/FileList.svelte';
  import FileRow from './base/FileRow.svelte';
  import Note from './base/Note.svelte';

  let {
    open = $bindable(false),
    entries,
    now,
    onrecover,
    ondiscard,
  }: {
    /** Whether the offer is shown; it opens where backups are given. */
    open?: boolean;
    /** The backups left behind, the newest first. */
    entries: readonly BackupEntry[];
    /** The moment the times are counted back from, in seconds since 1970. */
    now: number;
    /** The user chose to take up a backup. */
    onrecover: (entry: BackupEntry) => void;
    /** The user chose to remove a backup. */
    ondiscard: (entry: BackupEntry) => void;
  } = $props();

  // The backup whose removal is asked about; none while nothing is.
  let discardAsked = $state<BackupEntry>();

  $effect(() => {
    if (entries.length === 0) {
      open = false;
    }
  });
</script>

{#snippet backupRow(entry: BackupEntry)}
  <FileRow
    icon={FileArchive}
    name={entry.name}
    folder=""
    path={entry.name}
    when={formatAgo(entry.writtenAt, now, i18n.locale)}
    kind={i18n.t(entry.savedNewer ? 'app.recovery.savedNewer' : 'app.recovery.kind')}
    onopen={() => {
      open = false;
      onrecover(entry);
    }}
  >
    {#snippet end()}
      <Button
        size="small"
        label={i18n.t('app.recovery.discardOne', { name: entry.name })}
        onclick={() => {
          discardAsked = entry;
        }}
      >
        {i18n.t('app.recovery.discard')}
      </Button>
    {/snippet}
  </FileRow>
{/snippet}

<Dialog bind:open title={i18n.t('app.recovery.title')} closeLabel={i18n.t('app.recovery.later')}>
  <Note>{i18n.t('app.recovery.text')}</Note>
  <FileList
    items={entries}
    key={(entry: BackupEntry) => entry.id}
    row={backupRow}
    empty={i18n.t('app.recovery.none')}
  />
  {#snippet actions()}
    <Button
      onclick={() => {
        open = false;
      }}
    >
      {i18n.t('app.recovery.later')}
    </Button>
  {/snippet}
</Dialog>

<Dialog
  bind:open={
    () => discardAsked !== undefined,
    (asking) => {
      if (!asking) {
        discardAsked = undefined;
      }
    }
  }
  title={i18n.t('app.recovery.discardTitle', { name: discardAsked?.name ?? '' })}
  closeLabel={i18n.t('app.recovery.discardCancel')}
>
  <Note tone="warning">{i18n.t('app.recovery.discardText')}</Note>
  {#snippet actions()}
    <Button
      onclick={() => {
        discardAsked = undefined;
      }}
    >
      {i18n.t('app.recovery.discardCancel')}
    </Button>
    <Button
      emphasis="primary"
      onclick={() => {
        const confirmed = discardAsked;
        discardAsked = undefined;
        if (confirmed !== undefined) {
          ondiscard(confirmed);
        }
      }}
    >
      {i18n.t('app.recovery.discard')}
    </Button>
  {/snippet}
</Dialog>
