<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The values of an e-invoice that are not in its draft, one by one: where
  // each stands and what it says. They are asked for when the dialog is opened;
  // the e-invoice never changes, so once is enough.
  //
  // | The list            | Shown                                          |
  // | ------------------- | ---------------------------------------------- |
  // | not answered yet    | that it is loaded                              |
  // | answered            | a table, and how many more there are           |
  // | cannot be asked for | that it cannot be shown; asked again when the  |
  // |                     | dialog is opened the next time                 |
  import { i18n } from '#lib/i18n/i18n.svelte.ts';
  import type { UntakenList } from '#lib/ipc/bindings/UntakenList.ts';
  import type { UntakenView } from '#lib/ipc/bindings/UntakenView.ts';
  import { draftUntaken } from '#lib/ipc/draft-invoice.ts';

  import Dialog from './base/Dialog.svelte';
  import Note from './base/Note.svelte';
  import Table from './base/Table.svelte';
  import { byPosition, type TableColumn } from './base/table.ts';

  const { draft }: { draft: number } = $props();

  let open = $state(false);
  let list = $state.raw<UntakenList>();
  let failed = $state(false);

  /** Opens the dialog. */
  export function show(): void {
    open = true;
    if (list !== undefined) {
      return;
    }
    failed = false;
    draftUntaken(draft)
      .then((answer) => {
        list = answer;
      })
      .catch(() => {
        failed = true;
      });
  }

  const columns: readonly TableColumn<UntakenView>[] = $derived([
    { heading: i18n.t('check.findings.location'), cell: placeCell, wrap: 'anywhere' },
    { heading: i18n.t('draft.source.value'), cell: textCell, wrap: 'anywhere' },
  ]);
</script>

{#snippet placeCell(untaken: UntakenView)}{untaken.place}{/snippet}
{#snippet textCell(untaken: UntakenView)}{untaken.text}{/snippet}

<Dialog bind:open title={i18n.t('draft.source.title')} closeLabel={i18n.t('app.close')} wide>
  <Note tone="text" spaced>{i18n.t('draft.source.kept')}</Note>
  {#if failed}
    <Note tone="danger" role="alert">{i18n.t('draft.source.failed')}</Note>
  {:else if list === undefined}
    <Note role="status">{i18n.t('draft.source.loading')}</Note>
  {:else}
    <Table {columns} rows={list.listed} key={byPosition} />
    {#if list.more > 0}
      <Note>{i18n.t('draft.source.more', { count: list.more })}</Note>
    {/if}
  {/if}
</Dialog>
