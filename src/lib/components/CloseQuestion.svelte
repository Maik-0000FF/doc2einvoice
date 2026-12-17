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
  // the earlier guidelines of Apple set it. Several drafts are listed one row
  // each, as the model lists them: a tick that says whether it is saved, all
  // ticked at first, and two buttons that save or discard that one at once.
  //
  // | Done                                   | The question, and its owner     |
  // | -------------------------------------- | ------------------------------- |
  // | one draft is given                     | shown, naming that draft        |
  // | several drafts are given               | shown, a row for each, ticked   |
  // | "Save", or Enter                       | gone; the owner saves the       |
  // |                                        | ticked ones and loses the rest; |
  // |                                        | asked again about one not       |
  // |                                        | saved, the ticks as they were   |
  // | no draft ticked                        | "Save" rests                    |
  // | "Save" or "Discard" of a row           | the owner saves or discards     |
  // |                                        | that one; it asks again about   |
  // |                                        | those left                      |
  // | "Don't save"                           | gone; the owner goes on, the    |
  // |                                        | changes lost                    |
  // | "Cancel", Escape, the ×                | gone; the owner does nothing    |
  import { SvelteSet } from 'svelte/reactivity';

  import { i18n } from '#lib/i18n/i18n.svelte.ts';

  import Button from './base/Button.svelte';
  import Checkbox from './base/Checkbox.svelte';
  import Dialog from './base/Dialog.svelte';
  import Note from './base/Note.svelte';

  /** A draft asked about. */
  interface Asked {
    readonly key: number;
    readonly name: string;
  }

  let {
    asked = $bindable(),
    onsave,
    onsaverow,
    ondiscardrow,
    ondiscard,
    oncancel,
  }: {
    /** The drafts asked about; none while nothing is asked. */
    asked?: readonly Asked[] | undefined;
    /** The user said to save the drafts named, and to lose the others. */
    onsave: (keys: readonly number[]) => void;
    /** The user said to save the draft named now. */
    onsaverow: (key: number) => void;
    /** The user said to lose the changes of the draft named. */
    ondiscardrow: (key: number) => void;
    /** The user said to go on without saving. */
    ondiscard: () => void;
    /** The user cancelled: by its button, Escape or the ×. */
    oncancel: () => void;
  } = $props();

  // The drafts not ticked; a draft asked about is ticked unless unticked.
  const unticked = new SvelteSet<number>();

  // One draft is named in the title; several are listed below it.
  const several = $derived(asked !== undefined && asked.length > 1);
  const title = $derived(
    several
      ? i18n.t('app.closeDrafts.title', { count: asked?.length ?? 0 })
      : i18n.t('app.closeDraft.title', { name: asked?.[0]?.name ?? '' }),
  );

  /** The drafts ticked to be saved. */
  function ticked(): number[] {
    return (asked ?? []).map((each) => each.key).filter((key) => !unticked.has(key));
  }

  /** Closes the question, then does what was chosen. */
  function answer(then: () => void): void {
    asked = undefined;
    then();
  }

  /**
   * Closes the question for good: the ticks taken off are forgotten. A save
   * keeps them, as a draft not saved is asked about again with the others.
   */
  function end(then: () => void): void {
    unticked.clear();
    answer(then);
  }

  // Saving with no draft ticked would lose them all, as "Don't save" does:
  // the button rests then.
  const nothingTicked = $derived(several && ticked().length === 0);

  function save(): void {
    if (nothingTicked) {
      return;
    }
    const keys = ticked();
    answer(() => {
      onsave(keys);
    });
  }
</script>

<Dialog
  bind:open={
    () => asked !== undefined,
    (open) => {
      if (!open && asked !== undefined) {
        end(oncancel);
      }
    }
  }
  {title}
  closeLabel={i18n.t('app.closeDraft.cancel')}
  onenter={save}
>
  {#if several}
    <div class="close-question__rows">
      {#each asked ?? [] as draft (draft.key)}
        <div class="close-question__row">
          <Checkbox
            label={draft.name}
            bind:checked={
              () => !unticked.has(draft.key),
              (on: boolean) => {
                if (on) {
                  unticked.delete(draft.key);
                } else {
                  unticked.add(draft.key);
                }
              }
            }
          />
          <span class="close-question__row-actions">
            <Button
              size="small"
              hint={i18n.t('app.closeDrafts.saveRowHint', { name: draft.name })}
              onclick={() => {
                onsaverow(draft.key);
              }}
            >
              {i18n.t('app.closeDraft.save')}
            </Button>
            <Button
              size="small"
              hint={i18n.t('app.closeDrafts.discardRowHint', { name: draft.name })}
              onclick={() => {
                unticked.delete(draft.key);
                ondiscardrow(draft.key);
              }}
            >
              {i18n.t('app.closeDrafts.discardRow')}
            </Button>
          </span>
        </div>
      {/each}
    </div>
  {/if}
  <Note tone="warning">{i18n.t('app.closeDraft.text')}</Note>
  {#snippet actionsStart()}
    <Button
      onclick={() => {
        end(ondiscard);
      }}
    >
      {i18n.t('app.closeDraft.discard')}
    </Button>
  {/snippet}
  {#snippet actions()}
    <Button
      onclick={() => {
        end(oncancel);
      }}
    >
      {i18n.t('app.closeDraft.cancel')}
    </Button>
    <Button emphasis="primary" disabled={nothingTicked} onclick={save}>
      {i18n.t('app.closeDraft.save')}
    </Button>
  {/snippet}
</Dialog>

<style>
  .close-question__rows {
    display: flex;
    flex-direction: column;
    gap: var(--close-question-rows-gap);
  }

  .close-question__row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--close-question-row-gap);
  }

  .close-question__row-actions {
    display: flex;
    flex: none;
    gap: var(--close-question-row-actions-gap);
  }
</style>
