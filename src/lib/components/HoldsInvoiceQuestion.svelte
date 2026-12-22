<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The question before a PDF is opened that an e-invoice is embedded in:
  // whether to check that, or to make a draft of the printed text. Closing it
  // any other way than by an answer cancels the opening.
  //
  // | Done                                   | The question, and its owner        |
  // | -------------------------------------- | ---------------------------------- |
  // | a PDF is asked about                   | shown, naming it                   |
  // | the same, a scan without text          | shown, without the draft           |
  // | Check e-invoice                        | gone; told to check it             |
  // | Create draft                           | gone; told to make a draft         |
  // | Cancel, Escape, the ×                  | gone; told it is cancelled         |
  // | the owner takes the question away      | gone; nothing told                 |
  import { i18n } from '#lib/i18n/i18n.svelte.ts';
  import type { HoldsInvoice, HoldsInvoiceAnswer } from '#lib/ipc/draft-invoice.ts';

  import Button from './base/Button.svelte';
  import Dialog from './base/Dialog.svelte';
  import Note from './base/Note.svelte';

  let {
    asked = $bindable(),
    onanswer,
  }: {
    /** The PDF asked about; none while nothing is asked. */
    asked?: HoldsInvoice | undefined;
    onanswer: (answer: HoldsInvoiceAnswer) => void;
  } = $props();

  const text = $derived(
    i18n.t(asked?.canDraft === false ? 'embedded.scan' : 'embedded.text', {
      name: asked?.name ?? '',
    }),
  );

  function answer(given: HoldsInvoiceAnswer): void {
    if (asked === undefined) {
      return;
    }
    asked = undefined;
    onanswer(given);
  }
</script>

<Dialog
  bind:open={
    () => asked !== undefined,
    (open) => {
      if (!open) {
        answer('cancel');
      }
    }
  }
  title={i18n.t('embedded.title')}
  closeLabel={i18n.t('embedded.cancel')}
>
  <Note tone="text">{text}</Note>
  {#snippet actions()}
    <Button
      onclick={() => {
        answer('cancel');
      }}
    >
      {i18n.t('embedded.cancel')}
    </Button>
    {#if asked?.canDraft !== false}
      <Button
        onclick={() => {
          answer('draft');
        }}
      >
        {i18n.t('embedded.draft')}
      </Button>
    {/if}
    <Button
      emphasis="primary"
      onclick={() => {
        answer('check');
      }}
    >
      {i18n.t('app.check')}
    </Button>
  {/snippet}
</Dialog>
