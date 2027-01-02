<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The question before a PDF is opened that an e-invoice is embedded in:
  // whether to check that, or to make a draft of it or of the printed text.
  // The three stand in the order of the work: looking comes before editing,
  // and what the e-invoice says is exact where the text is read off the page.
  //
  // | Done                                   | The question, and its owner        |
  // | -------------------------------------- | ---------------------------------- |
  // | a PDF is asked about                   | shown, naming it; the focus on the |
  // |                                        | first way                          |
  // | the same, a way cannot be gone, as the | shown; that way says why           |
  // | printed text of a scan                 |                                    |
  // | a way chosen                           | stays, held while it runs; told    |
  // | the way was refused (`refused`)        | says why; another can be chosen    |
  // | Cancel, Escape                         | gone; told it is cancelled         |
  // | the owner takes the question away, as  | gone; nothing told                 |
  // | it does once the way is gone           |                                    |
  import { draftRefusalMessage } from '#lib/draft/summary.ts';
  import { i18n } from '#lib/i18n/i18n.svelte.ts';
  import type { DraftRefusal } from '#lib/ipc/bindings/DraftRefusal.ts';
  import type { HoldsInvoice, HoldsInvoiceAnswer } from '#lib/ipc/draft-invoice.ts';

  import Button from './base/Button.svelte';
  import Choices from './base/Choices.svelte';
  import Dialog from './base/Dialog.svelte';
  import Note from './base/Note.svelte';

  type Way = Exclude<HoldsInvoiceAnswer, 'cancel'>;

  let {
    asked = $bindable(),
    running,
    refused,
    onanswer,
  }: {
    /** The PDF asked about; none while nothing is asked. */
    asked?: HoldsInvoice | undefined;
    /** The way that runs just now. */
    running?: Way | undefined;
    /** Why the way chosen last was refused. */
    refused?: string | undefined;
    onanswer: (answer: HoldsInvoiceAnswer) => void;
  } = $props();

  let list = $state<{ focus: () => void }>();

  /** Why a draft cannot be made; that of a scan is said short, beside it. */
  function reason(refusal: DraftRefusal | null | undefined): string | undefined {
    if (refusal === null || refusal === undefined) {
      return undefined;
    }
    if (refusal.reason === 'noText') {
      return i18n.t('embedded.noText');
    }
    const { name, values } = draftRefusalMessage(refusal);
    return i18n.t(name, values);
  }

  const choices = $derived([
    {
      value: 'check',
      title: i18n.t('app.check'),
      text: i18n.t('embedded.checkText'),
      main: true,
    },
    {
      value: 'invoice',
      title: i18n.t('embedded.invoice'),
      text: i18n.t('embedded.invoiceText'),
      unavailable: reason(asked?.invoiceRefused),
    },
    {
      value: 'pages',
      title: i18n.t('embedded.pages'),
      text: i18n.t('embedded.pagesText'),
      unavailable: reason(asked?.pagesRefused),
    },
  ] as const);

  function cancel(): void {
    if (asked !== undefined && running === undefined) {
      asked = undefined;
      onanswer('cancel');
    }
  }
</script>

<Dialog
  bind:open={
    () => asked !== undefined,
    (open) => {
      if (!open) {
        cancel();
      }
    }
  }
  title={i18n.t('embedded.title')}
  closeLabel={i18n.t('embedded.cancel')}
  held={running !== undefined}
  onfocusfirst={() => list?.focus()}
>
  <Note tone="text" spaced long>{i18n.t('embedded.text', { name: asked?.name ?? '' })}</Note>
  <Choices
    bind:this={list}
    label={i18n.t('embedded.title')}
    {choices}
    busy={running}
    onchoose={(way: Way) => {
      onanswer(way);
    }}
  />
  {#if refused !== undefined}
    <Note tone="danger" long role="alert">{refused}</Note>
  {/if}
  {#snippet actions()}
    <Button disabled={running !== undefined} onclick={cancel}>
      {i18n.t('embedded.cancel')}
    </Button>
  {/snippet}
</Dialog>
