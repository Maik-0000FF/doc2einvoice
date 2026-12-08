<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The question before a draft file is opened that another window holds
  // open, here or on another computer. Closing it any other way than by an
  // answer cancels the opening: nothing is read.
  //
  // | Done                                   | The question, and its owner        |
  // | -------------------------------------- | ---------------------------------- |
  // | a draft file is asked about            | shown, naming it and its holder    |
  // | the same, its lock could not be read   | shown, saying it seems open        |
  // | Open read-only, the answer offered     | gone; told to open it read-only    |
  // | first                                  |                                    |
  // | Open anyway                            | gone; told to open it as any other |
  // | Cancel, Escape, the ×                  | gone; told it is cancelled         |
  // | the owner takes the question away      | gone; nothing told                 |
  import { formatAgo, nowInSeconds } from '#lib/i18n/format.ts';
  import { i18n } from '#lib/i18n/i18n.svelte.ts';
  import type { OpenElsewhereAnswer } from '#lib/ipc/bindings/OpenElsewhereAnswer.ts';
  import type { OpenElsewhere } from '#lib/ipc/draft-invoice.ts';

  import Button from './base/Button.svelte';
  import Dialog from './base/Dialog.svelte';
  import Note from './base/Note.svelte';

  let {
    asked = $bindable(),
    onanswer,
  }: {
    /** The draft file asked about; none while nothing is asked. */
    asked?: OpenElsewhere | undefined;
    onanswer: (answer: OpenElsewhereAnswer) => void;
  } = $props();

  // Who holds the file, where its lock could be read: the computer, with the
  // user where the lock names one. A computer without a name is said so in
  // the language shown.
  const holder = $derived(asked?.holder ?? undefined);
  const host = $derived(
    holder?.host === '' ? i18n.t('draft.elsewhere.unnamedHost') : (holder?.host ?? ''),
  );
  const who = $derived(
    holder === undefined || holder.user === ''
      ? host
      : i18n.t('draft.elsewhere.who', { host, user: holder.user }),
  );

  // What the question says: who holds the file, or that its lock could not
  // be read.
  const text = $derived(
    holder === undefined
      ? i18n.t('draft.elsewhere.unknown', { name: asked?.name ?? '' })
      : i18n.t('draft.elsewhere.text', {
          name: asked?.name ?? '',
          when: formatAgo(holder.opened, nowInSeconds(), i18n.locale),
          who,
          app: holder.app,
        }),
  );

  function answer(given: OpenElsewhereAnswer): void {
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
  title={i18n.t('draft.elsewhere.title', { name: asked?.name ?? '' })}
  closeLabel={i18n.t('draft.discard.cancel')}
>
  <Note tone="warning">{text}</Note>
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
        answer('anyway');
      }}
    >
      {i18n.t('draft.elsewhere.anyway')}
    </Button>
    <Button
      emphasis="primary"
      onclick={() => {
        answer('readOnly');
      }}
    >
      {i18n.t('draft.elsewhere.readOnly')}
    </Button>
  {/snippet}
</Dialog>
