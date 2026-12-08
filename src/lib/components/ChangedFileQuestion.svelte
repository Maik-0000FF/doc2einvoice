<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts" module>
  /** What the user answers. */
  export type ChangedFileAnswer = 'overwrite' | 'saveAs' | 'cancel';
</script>

<script lang="ts">
  // The question before a draft is saved over its draft file, where another
  // program, window or computer changed that file since the draft was opened
  // from it or saved to it last. Closing it any other way than by an answer
  // cancels the saving: the draft stays unsaved.
  //
  // | Done                                   | The question, and its owner        |
  // | -------------------------------------- | ---------------------------------- |
  // | a file is asked about                  | shown, naming it                   |
  // | Overwrite                              | gone; told to write over the file  |
  // | Save as, the answer offered first      | gone; told to save to another file |
  // | Cancel, Escape, the ×                  | gone; told it is cancelled         |
  // | the owner takes the question away      | gone; nothing told                 |
  import { i18n } from '#lib/i18n/i18n.svelte.ts';

  import Button from './base/Button.svelte';
  import Dialog from './base/Dialog.svelte';
  import Note from './base/Note.svelte';

  let {
    asked = $bindable(),
    onanswer,
  }: {
    /** The name of the draft file asked about; none while nothing is asked. */
    asked?: string | undefined;
    onanswer: (answer: ChangedFileAnswer) => void;
  } = $props();

  function answer(given: ChangedFileAnswer): void {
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
  title={i18n.t('draft.changed.title', { name: asked ?? '' })}
  closeLabel={i18n.t('draft.discard.cancel')}
>
  <Note tone="warning">{i18n.t('draft.changed.text', { name: asked ?? '' })}</Note>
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
      {i18n.t('draft.changed.overwrite')}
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
