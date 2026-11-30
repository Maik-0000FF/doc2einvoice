<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // Reading an invoice from a PDF: the user chooses a file, the application
  // core reads its pages and finds the values of the invoice on them, and
  // what it found is shown, or the reason the file was refused.
  //
  // The values are shown place by place, and the user changes them there:
  // types a value, takes over one that was read, removes one, or brings back
  // what was read. The core holds the draft; every change goes to it, and a
  // row shows what the core answers. Where a value cannot stand, because the
  // number is no term or the term does not stand in those groups, nothing can
  // be typed or taken over; what stands there can only be removed.
  import { inTurn } from '#lib/draft/in-turn.ts';
  import {
    answered,
    candidatesOf,
    failed,
    fieldText,
    occurrencesOf,
    originOf,
    pagesOf,
    schemeOf,
    type SlotRow,
    slotsOf,
  } from '#lib/draft/slots.ts';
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
  import type { EditOutcome } from '#lib/ipc/bindings/EditOutcome.ts';
  import type { InvoiceDraft } from '#lib/ipc/bindings/InvoiceDraft.ts';
  import { draftInvoice } from '#lib/ipc/draft-invoice.ts';
  import {
    type DraftPlace,
    removeDraftValue,
    restoreDraftValue,
    setDraftValue,
  } from '#lib/ipc/edit-draft.ts';

  import Button from './base/Button.svelte';
  import FactList from './base/FactList.svelte';
  import Note from './base/Note.svelte';
  import Table from './base/Table.svelte';
  import type { RowKey, TableColumn } from './base/table.ts';
  import TextField from './base/TextField.svelte';

  // While a file is read, nothing starts another reading. The file dialog
  // does not block the window on every system, so the interface does it
  // itself. The core lets go of the draft shown as soon as a file is chosen,
  // so nothing in the table can be changed meanwhile either.
  let busy = $state(false);
  let draft = $state<InvoiceDraft>();
  let rows = $state<SlotRow[]>([]);
  let refusal = $state<DraftRefusal>();
  // Set if the core could not be asked at all; the text is its own.
  let failure = $state<string>();
  // Changes go to the core one after the other, so that the last thing the
  // user did is what the core holds at the end.
  const sendInTurn = inTurn();

  const refused = $derived(refusal === undefined ? undefined : draftRefusalMessage(refusal));
  const notes = $derived(draft === undefined ? [] : pageNoteMessages(draft.pages));

  const columns: readonly TableColumn<SlotRow>[] = $derived([
    { heading: i18n.t('draft.column.term'), cell: termCell, wrap: 'never' },
    { heading: i18n.t('draft.column.name'), cell: nameCell },
    { heading: i18n.t('draft.column.place'), cell: placeCell, wrap: 'never' },
    { heading: i18n.t('draft.column.value'), cell: valueCell, wrap: 'anywhere' },
    { heading: i18n.t('draft.column.origin'), cell: originCell },
    { heading: i18n.t('draft.column.page'), cell: pageCell, wrap: 'never' },
    { heading: i18n.t('draft.column.read'), cell: readCell, wrap: 'anywhere' },
    { heading: i18n.t('draft.column.actions'), cell: actionsCell, wrap: 'never' },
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
      showDraft(undefined);
      refusal = undefined;
      failure = String(error);
    } finally {
      busy = false;
    }
  }

  function showDraft(shown: InvoiceDraft | undefined): void {
    draft = shown;
    rows = shown === undefined ? [] : slotsOf(shown);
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
        showDraft(outcome.draft);
        refusal = undefined;
        return;
      case 'refused':
        showDraft(undefined);
        refusal = outcome.refusal;
    }
  }

  // Sends a change of the place of a row and shows the answer in that row.
  // Changes are sent in turn, so their answers arrive in order; the row still
  // drops an answer older than what it shows, as a second guard.
  async function change(
    row: SlotRow,
    send: (place: DraftPlace) => Promise<EditOutcome>,
  ): Promise<void> {
    if (draft === undefined) {
      return;
    }
    const sentFor = draft.id;
    let update: (current: SlotRow, shown: number) => SlotRow;
    try {
      const place = { draft: sentFor, term: row.number, within: occurrencesOf(row) };
      const outcome = await sendInTurn(() => send(place));
      update = (current, shown) => answered(current, sentFor, shown, outcome);
    } catch (error) {
      update = (current) => failed(current, error);
    }
    // The draft may have been replaced while the answer was on its way.
    const shown = shownDraft();
    if (shown !== sentFor) {
      return;
    }
    rows = rows.map((current) => (current.key === row.key ? update(current, shown) : current));
  }

  // The identifier of the draft shown now, read anew after a wait.
  function shownDraft(): number | undefined {
    return draft?.id;
  }

  const rowKey: RowKey<SlotRow> = (row) => row.key;

  // The name of a group in the language shown.
  const groupNameOf = (identifier: string): string => i18n.groupName(identifier);

  // The term of a row as assistive technology names it: identifier, name and
  // place, so that the many fields and buttons of the table tell apart.
  function termOf(row: SlotRow): string {
    const identifier = row.term === null ? String(row.number) : row.term.identifier;
    const name = row.term === null ? '' : i18n.termName(row.term.identifier);
    return [identifier, name, placeOf(row, groupNameOf)].filter((part) => part !== '').join(' ');
  }

  function candidateText(entry: DraftEntry): string {
    const origin = i18n.t(ORIGIN_KEYS[entry.origin]);
    const page = pageOf(entry);
    return page === ''
      ? i18n.t('draft.candidate', { value: entry.text, origin })
      : i18n.t('draft.candidate.onPage', { value: entry.text, origin, page });
  }

  function originText(row: SlotRow): string {
    const origin = originOf(row);
    if (origin === null) {
      return '';
    }
    return i18n.t(origin === 'removed' ? 'draft.origin.removed' : ORIGIN_KEYS[origin]);
  }
</script>

{#snippet termCell(row: SlotRow)}
  {row.term === null ? String(row.number) : row.term.identifier}
{/snippet}
{#snippet nameCell(row: SlotRow)}{row.term === null
    ? ''
    : i18n.termName(row.term.identifier)}{/snippet}
{#snippet placeCell(row: SlotRow)}{placeOf(row, groupNameOf)}{/snippet}
{#snippet valueCell(row: SlotRow)}
  <TextField
    value={fieldText(row)}
    label={i18n.t('draft.field.label', { term: termOf(row) })}
    disabled={busy || !row.settable}
    oncommit={(text: string) => change(row, (place) => setDraftValue(place, text, schemeOf(row)))}
  />
  {#if row.problem !== null}
    <Note tone="danger" role="alert">{i18n.t(row.problem.name, row.problem.values)}</Note>
  {/if}
{/snippet}
{#snippet originCell(row: SlotRow)}{originText(row)}{/snippet}
{#snippet pageCell(row: SlotRow)}{pagesOf(row)}{/snippet}
{#snippet readCell(row: SlotRow)}
  <!-- The values read keep their order; the same value may be read twice. -->
  {#each candidatesOf(row) as candidate, index (index)}
    <div class="draft__candidate">
      <span>{candidateText(candidate)}</span>
      <Button
        disabled={busy || !row.settable}
        label={i18n.t('draft.action.takeOver.label', {
          value: candidate.text,
          term: termOf(row),
        })}
        onclick={() => {
          void change(row, (place) => setDraftValue(place, candidate.text, candidate.scheme));
        }}
      >
        {i18n.t('draft.action.takeOver')}
      </Button>
    </div>
  {/each}
{/snippet}
{#snippet actionsCell(row: SlotRow)}
  <div class="draft__actions">
    {#if row.read !== null}
      <Button
        disabled={busy}
        label={i18n.t('draft.action.restore.label', { term: termOf(row) })}
        onclick={() => {
          void change(row, restoreDraftValue);
        }}
      >
        {i18n.t('draft.action.restore')}
      </Button>
    {/if}
    {#if row.entries.length > 0}
      <Button
        disabled={busy}
        label={i18n.t('draft.action.remove.label', { term: termOf(row) })}
        onclick={() => {
          void change(row, removeDraftValue);
        }}
      >
        {i18n.t('draft.action.remove')}
      </Button>
    {/if}
  </div>
{/snippet}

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
    {#if rows.length === 0}
      <Note>{i18n.t('draft.nothingFound')}</Note>
    {:else}
      <Table {columns} {rows} key={rowKey} />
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

  .draft__candidate,
  .draft__actions {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--space-xs);
  }
</style>
