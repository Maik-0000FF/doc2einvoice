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
  //
  // Each place is a button that leads to it in the document beside the draft: the
  // dialog gives way, and opens again at the same row once led back.
  import { i18n } from '#lib/i18n/i18n.svelte.ts';
  import { namesOfPlaces, withAttribute } from '#lib/check/places.ts';
  import { documentXmlRepeated } from '#lib/ipc/document-xml.ts';
  import { draftUntaken } from '#lib/ipc/draft-invoice.ts';

  import Dialog from './base/Dialog.svelte';
  import Note from './base/Note.svelte';
  import Table from './base/Table.svelte';
  import { byPosition, type TableColumn } from './base/table.ts';
  import type { LeadToPlace } from './place-cell.ts';
  import PlaceCell from './PlaceCell.svelte';

  const {
    draft,
    onplace,
  }: {
    draft: number;
    /** Leads to a place in the document, given what leads back. */
    onplace: LeadToPlace;
  } = $props();

  /** A value left out, as the names of places take it. */
  interface Row {
    readonly location: string;
    readonly text: string;
  }

  let open = $state(false);
  let rows = $state.raw<readonly Row[]>();
  let more = $state(0);
  // The elements on the way that the document has several of: until they are
  // told, and where they are not, the places alone tell.
  let repeated = $state.raw<readonly string[]>([]);
  // The row led back to, which takes the focus as the dialog opens again.
  let toRow: (() => void) | undefined;
  let failed = $state(false);

  /** Opens the dialog. */
  export function show(): void {
    toRow = undefined;
    open = true;
    if (rows !== undefined) {
      return;
    }
    failed = false;
    draftUntaken(draft)
      .then((answer) => {
        rows = answer.listed.map(({ place, text }) => ({ location: place, text }));
        ({ more } = answer);
        documentXmlRepeated(
          draft,
          rows.map(({ location }) => location),
        )
          .then((several) => {
            repeated = several;
          })
          .catch(() => undefined);
      })
      .catch(() => {
        failed = true;
      });
  }

  const names = $derived(namesOfPlaces(rows ?? [], repeated));

  /** Lets the dialog give way to a place, and opens it again at its row. */
  function leadTo(location: string, back: () => void): void {
    open = false;
    onplace(location, () => {
      toRow = back;
      open = true;
    });
  }

  const columns: readonly TableColumn<Row>[] = $derived([
    { heading: i18n.t('check.findings.location'), cell: placeCell, wrap: 'anywhere' },
    { heading: i18n.t('draft.source.value'), cell: textCell, wrap: 'anywhere' },
  ]);
</script>

{#snippet placeCell(row: Row)}
  <PlaceCell
    location={row.location}
    name={withAttribute(names.get(row), row.location)}
    onplace={leadTo}
  />
{/snippet}
{#snippet textCell(row: Row)}{row.text}{/snippet}

<Dialog
  bind:open
  title={i18n.t('draft.source.title')}
  closeLabel={i18n.t('app.close')}
  wide
  onfocusfirst={() => toRow?.()}
>
  <Note tone="text" spaced>{i18n.t('draft.source.kept')}</Note>
  {#if failed}
    <Note tone="danger" role="alert">{i18n.t('draft.source.failed')}</Note>
  {:else if rows === undefined}
    <Note role="status">{i18n.t('draft.source.loading')}</Note>
  {:else}
    <Table {columns} {rows} key={byPosition} />
    {#if more > 0}
      <Note>{i18n.t('draft.source.more', { count: more })}</Note>
    {/if}
  {/if}
</Dialog>
