<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The question whether the history of a draft is saved with it, as whoever
  // is given the draft file can read earlier values in it. The choice stands
  // before "Don't ask again", which takes it over for the times to come. Where
  // several drafts are saved at once, it says that it holds for all of them.
  //
  // | Done                                   | The question, and its owner        |
  // | -------------------------------------- | ---------------------------------- |
  // | asked                                  | shown, the history ticked and      |
  // |                                        | "Don't ask again" not, whatever    |
  // |                                        | was ticked the last time           |
  // | Save, or Enter                         | gone; told what is ticked          |
  // | Cancel, Escape, the ×                  | gone; told it is cancelled         |
  import type { HistoryAnswer } from '#lib/draft/save-questions.ts';
  import { i18n } from '#lib/i18n/i18n.svelte.ts';

  import Button from './base/Button.svelte';
  import Checkbox from './base/Checkbox.svelte';
  import Dialog from './base/Dialog.svelte';
  import Note from './base/Note.svelte';

  let {
    open = $bindable(false),
    several = false,
    onanswer,
  }: {
    open?: boolean;
    /** The answer holds for several drafts. */
    several?: boolean;
    onanswer: (answer: HistoryAnswer | undefined) => void;
  } = $props();

  let withHistory = $state(true);
  let always = $state(false);

  function answer(given: HistoryAnswer | undefined): void {
    if (!open) {
      return;
    }
    open = false;
    withHistory = true;
    always = false;
    onanswer(given);
  }

  function save(): void {
    answer({ withHistory, always });
  }
</script>

<Dialog
  bind:open={
    () => open,
    (next) => {
      if (!next) {
        answer(undefined);
      }
    }
  }
  title={i18n.t(several ? 'draft.saveHistory.titleSeveral' : 'draft.saveHistory.title')}
  closeLabel={i18n.t('draft.discard.cancel')}
  onenter={save}
>
  <Note tone="warning">
    {i18n.t(several ? 'draft.saveHistory.textSeveral' : 'draft.saveHistory.text')}
  </Note>
  <div class="history-question__choices">
    <Checkbox label={i18n.t('draft.saveHistory.include')} bind:checked={withHistory} />
    <Checkbox label={i18n.t('draft.saveHistory.always')} bind:checked={always} />
  </div>
  {#snippet actions()}
    <Button
      onclick={() => {
        answer(undefined);
      }}
    >
      {i18n.t('draft.discard.cancel')}
    </Button>
    <Button emphasis="primary" onclick={save}>{i18n.t('app.save')}</Button>
  {/snippet}
</Dialog>

<style>
  .history-question__choices {
    display: flex;
    flex-direction: column;
    gap: var(--history-question-choices-gap);
    margin-top: var(--history-question-choices-margin);
  }
</style>
