<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The question before a draft the user changed is closed: a draft cannot
  // be kept yet, so what was entered goes with it. Closing the question any
  // other way than by the button that closes leaves the draft open.
  //
  // | Done                                   | The question, and its owner     |
  // | -------------------------------------- | ------------------------------- |
  // | a name is given                        | shown                           |
  // | the button that closes the draft       | gone; the owner closes it       |
  // | the button that cancels, Escape, the × | gone; the draft stays open      |
  import { i18n } from '#lib/i18n/i18n.svelte.ts';

  import Button from './base/Button.svelte';
  import Dialog from './base/Dialog.svelte';
  import Note from './base/Note.svelte';

  let {
    asked = $bindable(),
    onclose,
  }: {
    /** The name of the draft asked about; none while nothing is asked. */
    asked?: string | undefined;
    /** The user said to close the draft. */
    onclose: () => void;
  } = $props();
</script>

<Dialog
  bind:open={
    () => asked !== undefined,
    (open) => {
      if (!open) {
        asked = undefined;
      }
    }
  }
  title={i18n.t('app.closeDraft.title', { name: asked ?? '' })}
  closeLabel={i18n.t('app.closeDraft.cancel')}
>
  <Note tone="warning">{i18n.t('app.closeDraft.text')}</Note>
  {#snippet actions()}
    <Button
      onclick={() => {
        asked = undefined;
      }}
    >
      {i18n.t('app.closeDraft.cancel')}
    </Button>
    <Button
      emphasis="primary"
      onclick={() => {
        asked = undefined;
        onclose();
      }}
    >
      {i18n.t('app.closeDraft.confirm')}
    </Button>
  {/snippet}
</Dialog>
