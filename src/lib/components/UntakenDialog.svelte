<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The values of an e-invoice that are not in its draft, one by one: where
  // each stands and what it says, and of an attached file why it is not exported.
  // They are asked for each time the dialog is opened, also led back to: the
  // files follow what is done to the draft.
  //
  // | The list            | Shown                                          |
  // | ------------------- | ---------------------------------------------- |
  // | not answered yet    | that it is loaded                              |
  // | answered            | a table, and how many more there are           |
  // | answered, nothing   | that nothing is missing any more               |
  // | is missing          |                                                |
  // | cannot be asked for | that it cannot be shown; asked again when the  |
  // |                     | dialog is opened the next time                 |
  //
  // Each place is a button that leads to it in the document beside the draft: the
  // dialog gives way, and opens again at the same row once led back.
  import { tick } from 'svelte';

  import { i18n } from '#lib/i18n/i18n.svelte.ts';
  import { keysOfPlaces, namesOfPlaces, withAttribute } from '#lib/check/places.ts';
  import { missingMessage } from '#lib/draft/files.ts';
  import type { MissingFile } from '#lib/ipc/bindings/MissingFile.ts';
  import { documentXmlRepeated } from '#lib/ipc/document-xml.ts';
  import { draftUntaken } from '#lib/ipc/draft-invoice.ts';

  import Dialog from './base/Dialog.svelte';
  import Note from './base/Note.svelte';
  import Table from './base/Table.svelte';
  import type { TableColumn } from './base/table.ts';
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
    /** What tells the row from the others: its place, and which of that it is. */
    readonly key: string;
    readonly location: string;
    readonly text: string;
    /** Of an attached file, why it is not exported. */
    readonly missing: MissingFile | null;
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
  // The number of the last time the list was asked for.
  let asked = 0;
  let content = $state<HTMLElement>();

  /** Opens the dialog. */
  export function show(): void {
    toRow = undefined;
    open = true;
    void load();
  }

  // Asks for the list, and shows the one before until it is answered: each row
  // keeps its button, and that the focus, as long as its place is listed.
  async function load(): Promise<void> {
    failed = false;
    asked += 1;
    const own = asked;
    try {
      const answer = await draftUntaken(draft);
      // Asked anew meanwhile: the later answer counts.
      if (own !== asked) {
        return;
      }
      const keys = keysOfPlaces(answer.listed.map(({ place }) => place));
      rows = answer.listed.map(({ place, text, missing }, at) => ({
        key: keys[at] ?? place,
        location: place,
        text,
        missing,
      }));
      ({ more } = answer);
    } catch {
      // That of an older request says nothing of the later one.
      if (own === asked) {
        failed = true;
      }
      return;
    }
    await tick();
    // The row led back to is listed no more, and the focus went with it.
    if (open && document.activeElement === document.body) {
      const button = content?.querySelector<HTMLElement>('button');
      (button ?? content?.closest('dialog'))?.focus();
    }
    const several = await documentXmlRepeated(
      draft,
      rows.map(({ location }) => location),
    ).catch(() => undefined);
    if (own === asked && several !== undefined) {
      repeated = several;
    }
  }

  const names = $derived(namesOfPlaces(rows ?? [], repeated));

  /** Lets the dialog give way to a place, and opens it again at its row. */
  function leadTo(location: string, back: () => void): void {
    open = false;
    onplace(location, () => {
      toRow = back;
      open = true;
      void load();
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
{#snippet textCell(row: Row)}
  {row.text}
  {#if row.missing !== null}
    {@const { name, values } = missingMessage(row.missing)}
    <Note>{i18n.t(name, values)}</Note>
  {/if}
{/snippet}

<Dialog
  bind:open
  title={i18n.t('draft.source.title')}
  closeLabel={i18n.t('app.close')}
  wide
  onfocusfirst={() => toRow?.()}
>
  <div bind:this={content}>
    {#if failed}
      <Note tone="danger" role="alert">{i18n.t('draft.source.failed')}</Note>
    {:else if rows === undefined}
      <Note role="status">{i18n.t('draft.source.loading')}</Note>
    {:else if rows.length === 0}
      <Note tone="text" role="status">{i18n.t('draft.source.nothing')}</Note>
    {:else}
      <Note tone="text" spaced>{i18n.t('draft.source.kept')}</Note>
      <Table {columns} {rows} key={(row: Row) => row.key} />
      {#if more > 0}
        <Note>{i18n.t('draft.source.more', { count: more })}</Note>
      {/if}
    {/if}
  </div>
</Dialog>
