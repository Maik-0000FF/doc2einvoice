<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts" module>
  import type { MessageKey } from '#lib/i18n/translate.ts';

  import type { OverwriteLoss } from '#lib/draft/save-questions.ts';

  // What the question says, and how it names writing over the file.
  const TEXTS: Readonly<
    Record<OverwriteLoss, { title: MessageKey; text: MessageKey; overwrite: MessageKey }>
  > = {
    changes: {
      title: 'draft.changed.title',
      text: 'draft.changed.text',
      overwrite: 'draft.changed.overwrite',
    },
    history: {
      title: 'draft.losesHistory.title',
      text: 'draft.losesHistory.text',
      overwrite: 'app.save',
    },
  };
</script>

<script lang="ts">
  // The question before a draft is saved over its draft file, where that
  // loses something: what another program, window or computer changed in it
  // since the draft was opened from it or saved to it last, or a history it
  // keeps that could not be taken up. Closing it any other way than by an
  // answer cancels the saving: the draft stays unsaved.
  //
  // | Done                                   | The question, and its owner        |
  // | -------------------------------------- | ---------------------------------- |
  // | a file is asked about                  | shown, naming it                   |
  // | Overwrite, or Save                     | gone; told to write over the file  |
  // | Save as, the answer offered first      | gone; told to save to another file |
  // | Cancel, Escape, the ×                  | gone; told it is cancelled         |
  // | the owner takes the question away      | gone; nothing told                 |
  import type { OverwriteAnswer, OverwriteAsked } from '#lib/draft/save-questions.ts';
  import { i18n } from '#lib/i18n/i18n.svelte.ts';

  import Button from './base/Button.svelte';
  import Dialog from './base/Dialog.svelte';
  import Note from './base/Note.svelte';

  let {
    asked = $bindable(),
    onanswer,
  }: {
    /** The draft file asked about; none while nothing is asked. */
    asked?: OverwriteAsked | undefined;
    onanswer: (answer: OverwriteAnswer) => void;
  } = $props();

  const texts = $derived(TEXTS[asked?.loses ?? 'changes']);
  const name = $derived(asked?.name ?? '');

  function answer(given: OverwriteAnswer): void {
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
  title={i18n.t(texts.title, { name })}
  closeLabel={i18n.t('draft.discard.cancel')}
>
  <Note tone="warning">{i18n.t(texts.text, { name })}</Note>
  {#snippet actions()}
    <Button
      onclick={() => {
        answer('cancel');
      }}
    >
      {i18n.t('draft.discard.cancel')}
    </Button>
    <Button
      onclick={() => {
        answer('overwrite');
      }}
    >
      {i18n.t(texts.overwrite)}
    </Button>
    <Button
      emphasis="primary"
      onclick={() => {
        answer('saveAs');
      }}
    >
      {i18n.t('app.saveAs')}
    </Button>
  {/snippet}
</Dialog>
