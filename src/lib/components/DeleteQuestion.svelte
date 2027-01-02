<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The question before something is deleted from a draft, a field or an
  // occurrence: what is said about it, the values that go, and the two
  // answers. Closing it any other way than by the button that deletes
  // leaves the draft as it is.
  //
  // | Done                                   | The question, and its owner     |
  // | -------------------------------------- | ------------------------------- |
  // | a question is given                    | shown                           |
  // | the button that deletes                | gone; the owner is told to delete it |
  // | the button that cancels, Escape, the × | gone; nothing else              |
  // | the owner takes the question away      | gone                            |
  import type { DeleteQuestion } from '#lib/draft/questions.ts';
  import { i18n } from '#lib/i18n/i18n.svelte.ts';

  import Button from './base/Button.svelte';
  import Dialog from './base/Dialog.svelte';
  import FactList from './base/FactList.svelte';
  import Note from './base/Note.svelte';

  let {
    asked = $bindable(),
    ondelete,
  }: {
    /** What is asked; none while nothing is. */
    asked?: DeleteQuestion | undefined;
    /** The user said to delete what was asked about. */
    ondelete: (confirmed: DeleteQuestion) => void;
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
  title={asked?.title ?? ''}
  closeLabel={i18n.t('draft.discard.cancel')}
>
  <!-- The notes keep the order they are said in. -->
  {#each asked?.notes ?? [] as note, index (index)}
    <Note tone={note.warns ? 'warning' : 'text'} long>{note.text}</Note>
  {/each}
  {#if (asked?.facts.length ?? 0) > 0}
    <FactList facts={asked?.facts ?? []} />
  {/if}
  {#snippet actions()}
    <Button
      onclick={() => {
        asked = undefined;
      }}
    >
      {i18n.t('draft.discard.cancel')}
    </Button>
    <Button
      emphasis="primary"
      onclick={() => {
        const confirmed = asked;
        asked = undefined;
        if (confirmed !== undefined) {
          ondelete(confirmed);
        }
      }}
    >
      {i18n.t('draft.discard.confirm')}
    </Button>
  {/snippet}
</Dialog>
