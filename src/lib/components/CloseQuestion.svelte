<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The question before drafts with changes that are not saved are closed:
  // one, by its tab, or all of them, by closing the window. Its buttons stand
  // in one order on every system: "Cancel" before "Save", as the guidelines
  // of GNOME set a cancelling button before the one that does the work, and
  // "Don't save" apart on the left, away from the two that lose nothing, as
  // the earlier guidelines of Apple set it.
  //
  // | Done                                   | The question, and its owner     |
  // | -------------------------------------- | ------------------------------- |
  // | one name is given                      | shown, naming that draft        |
  // | several names are given                | shown, listing them; "Save"     |
  // |                                        | saves them all                  |
  // | "Save", or Enter                       | gone; the owner saves, and goes |
  // |                                        | on only once all are saved      |
  // | "Don't save"                           | gone; the owner goes on, the    |
  // |                                        | changes lost                    |
  // | "Cancel", Escape, the ×                | gone; the owner does nothing    |
  import { i18n } from '#lib/i18n/i18n.svelte.ts';

  import Button from './base/Button.svelte';
  import Dialog from './base/Dialog.svelte';
  import Note from './base/Note.svelte';

  let {
    asked = $bindable(),
    onsave,
    ondiscard,
    oncancel,
  }: {
    /** The names of the drafts asked about; none while nothing is asked. */
    asked?: readonly string[] | undefined;
    /** The user said to save the drafts first. */
    onsave: () => void;
    /** The user said to go on without saving. */
    ondiscard: () => void;
    /** The user cancelled: by its button, Escape or the ×. */
    oncancel: () => void;
  } = $props();

  // One draft is named in the title; several are listed below it.
  const several = $derived(asked !== undefined && asked.length > 1);
  const title = $derived(
    several
      ? i18n.t('app.closeDrafts.title', { count: asked?.length ?? 0 })
      : i18n.t('app.closeDraft.title', { name: asked?.[0] ?? '' }),
  );

  /** Closes the question, then does what was chosen. */
  function answer(then: () => void): void {
    asked = undefined;
    then();
  }
</script>

<Dialog
  bind:open={
    () => asked !== undefined,
    (open) => {
      if (!open && asked !== undefined) {
        asked = undefined;
        oncancel();
      }
    }
  }
  {title}
  closeLabel={i18n.t('app.closeDraft.cancel')}
  onenter={() => {
    answer(onsave);
  }}
>
  {#if several}
    <ul class="close-question__names">
      {#each asked ?? [] as name, at (at)}
        <li>{name}</li>
      {/each}
    </ul>
  {/if}
  <Note tone="warning">{i18n.t('app.closeDraft.text')}</Note>
  {#snippet actionsStart()}
    <Button
      onclick={() => {
        answer(ondiscard);
      }}
    >
      {i18n.t('app.closeDraft.discard')}
    </Button>
  {/snippet}
  {#snippet actions()}
    <Button
      onclick={() => {
        answer(oncancel);
      }}
    >
      {i18n.t('app.closeDraft.cancel')}
    </Button>
    <Button
      emphasis="primary"
      onclick={() => {
        answer(onsave);
      }}
    >
      {i18n.t(several ? 'app.closeDrafts.save' : 'app.closeDraft.save')}
    </Button>
  {/snippet}
</Dialog>

<style>
  .close-question__names {
    margin: 0;
    padding-left: var(--space-lg);
  }
</style>
