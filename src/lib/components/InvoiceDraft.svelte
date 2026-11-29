<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // Reading an invoice from a PDF: the user chooses a file, the application
  // core reads its pages and finds the values of the invoice on them, and
  // what it found is shown, or the reason the file was refused. The values
  // are shown as they were found; nothing is changed here.
  import {
    draftRefusalMessage,
    ORIGIN_KEYS,
    pageNoteMessages,
    pageOf,
    placeOf,
  } from '#lib/draft/summary.ts';
  import { i18n } from '#lib/i18n/i18n.svelte.ts';
  import type { DraftEntry } from '#lib/ipc/bindings/DraftEntry.ts';
  import type { DraftOutcome } from '#lib/ipc/bindings/DraftOutcome.ts';
  import type { DraftRefusal } from '#lib/ipc/bindings/DraftRefusal.ts';
  import type { InvoiceDraft } from '#lib/ipc/bindings/InvoiceDraft.ts';
  import { draftInvoice } from '#lib/ipc/draft-invoice.ts';

  import Button from './base/Button.svelte';
  import FactList from './base/FactList.svelte';
  import Note from './base/Note.svelte';
  import Table from './base/Table.svelte';
  import { byPosition, type TableColumn } from './base/table.ts';

  // While a file is read, nothing starts another reading. The file dialog
  // does not block the window on every system, so the interface does it
  // itself.
  let busy = $state(false);
  let draft = $state<InvoiceDraft>();
  let refusal = $state<DraftRefusal>();
  // Set if the core could not be asked at all; the text is its own.
  let failure = $state<string>();

  const refused = $derived(refusal === undefined ? undefined : draftRefusalMessage(refusal));
  const notes = $derived(draft === undefined ? [] : pageNoteMessages(draft.pages));

  const columns: readonly TableColumn<DraftEntry>[] = $derived([
    { heading: i18n.t('draft.column.term'), cell: termCell, wrap: 'never' },
    {
      heading: i18n.t(i18n.hasOwnTermNames ? 'draft.column.name' : 'draft.column.nameInEnglish'),
      cell: nameCell,
    },
    { heading: i18n.t('draft.column.place'), cell: placeCell, wrap: 'never' },
    { heading: i18n.t('draft.column.value'), cell: valueCell, wrap: 'anywhere' },
    { heading: i18n.t('draft.column.origin'), cell: originCell },
    { heading: i18n.t('draft.column.page'), cell: pageCell, wrap: 'never' },
  ]);

  async function read(): Promise<void> {
    if (busy) {
      return;
    }
    busy = true;
    try {
      show(await draftInvoice());
    } catch (error) {
      // The core may have let go of the draft before the call failed: what
      // was shown before is no longer shown, as after a refusal.
      draft = undefined;
      refusal = undefined;
      failure = String(error);
    } finally {
      busy = false;
    }
  }

  // A cancelled dialog changes nothing. A refused file is explained, and the
  // draft read before is no longer shown: the core let go of it when it
  // began to read the file. A superseded answer belongs to a request a later
  // one overtook; that one decides what is shown, and this one is passed
  // over without a trace.
  function show(outcome: DraftOutcome): void {
    if (outcome.kind === 'superseded') {
      return;
    }
    failure = undefined;
    switch (outcome.kind) {
      case 'cancelled':
        return;
      case 'drafted':
        draft = outcome.draft;
        refusal = undefined;
        return;
      case 'refused':
        draft = undefined;
        refusal = outcome.refusal;
    }
  }
</script>

{#snippet termCell(entry: DraftEntry)}
  {entry.term === null ? String(entry.number) : entry.term.identifier}
{/snippet}
{#snippet nameCell(entry: DraftEntry)}{entry.term === null
    ? ''
    : i18n.termName(entry.term.identifier)}{/snippet}
{#snippet placeCell(entry: DraftEntry)}{placeOf(entry)}{/snippet}
{#snippet valueCell(entry: DraftEntry)}{entry.text}{/snippet}
{#snippet originCell(entry: DraftEntry)}{i18n.t(ORIGIN_KEYS[entry.origin])}{/snippet}
{#snippet pageCell(entry: DraftEntry)}{pageOf(entry)}{/snippet}

<section class="draft" aria-busy={busy}>
  <Button
    {busy}
    onclick={() => {
      void read();
    }}
  >
    {i18n.t(busy ? 'draft.running' : 'draft.open')}
  </Button>

  {#if failure !== undefined}
    <Note tone="danger" size="body" long role="alert">
      {i18n.t('draft.failed', { detail: failure })}
    </Note>
  {:else if refused !== undefined}
    <Note tone="danger" size="body" long role="alert">{i18n.t(refused.name, refused.values)}</Note>
  {/if}

  {#if draft !== undefined}
    <FactList facts={[{ term: i18n.t('file.name'), value: draft.fileName }]} />
    <!-- The reader names what it left out; the list keeps its order. -->
    {#each notes as note, index (index)}
      <Note tone="warning">{i18n.t(note.name, note.values)}</Note>
    {/each}
    {#if draft.entries.length === 0}
      <Note>{i18n.t('draft.nothingFound')}</Note>
    {:else}
      <!-- A term may be found several times at one place. -->
      <Table {columns} rows={draft.entries} key={byPosition} />
    {/if}
  {/if}
</section>

<style>
  .draft {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-md);
    width: min(var(--content-width), 100%);
  }
</style>
