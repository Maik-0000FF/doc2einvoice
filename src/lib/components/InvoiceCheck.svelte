<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The check of an e-invoice, in a tab of its own: the window has the file
  // checked, and the result the core answered is shown here (`initial`). It
  // can be checked again as another profile; a check that is refused then
  // leaves the result before, with a note why.
  import { untrack } from 'svelte';

  import { refusalMessage } from '#lib/check/summary.ts';
  import { i18n } from '#lib/i18n/i18n.svelte.ts';
  import type { CheckOutcome } from '#lib/ipc/bindings/CheckOutcome.ts';
  import type { InvoiceCheck } from '#lib/ipc/bindings/InvoiceCheck.ts';
  import type { ProfileKind } from '#lib/ipc/bindings/ProfileKind.ts';
  import type { Refusal } from '#lib/ipc/bindings/Refusal.ts';
  import { checkInvoiceAgain, closeCheck } from '#lib/ipc/check-invoice.ts';

  import Note from './base/Note.svelte';
  import CheckResult from './CheckResult.svelte';

  let {
    id,
    initial,
    openName = $bindable(),
  }: {
    /** The identifier the core holds the check by. */
    id: number;
    /** The result as the core answered when the file was checked. */
    initial: InvoiceCheck;
    /** The name of the file whose result is shown. */
    openName?: string | undefined;
  } = $props();
  // The result shown; none once the check is closed.
  let check = $state<InvoiceCheck | undefined>(untrack(() => initial));
  // A check again runs, and nothing starts another one meanwhile.
  let busy = $state(false);
  let refusal = $state<Refusal>();
  // Set if the core could not be asked at all; the text is its own.
  let failure = $state<string>();

  $effect.pre(() => {
    openName = check?.fileName;
  });

  const refused = $derived(refusal === undefined ? undefined : refusalMessage(refusal));

  // What a check again as another profile shows:
  //
  // | Answer     | Shown afterwards                                         |
  // | ---------- | -------------------------------------------------------- |
  // | checked    | the result as that profile                               |
  // | refused    | the reason, beside the result before, which stays        |
  // | failed     | the text of the core, beside the result before           |
  function show(outcome: CheckOutcome): void {
    failure = undefined;
    switch (outcome.kind) {
      case 'checked':
        check = outcome.check;
        refusal = undefined;
        return;
      case 'refused':
        refusal = outcome.refusal;
        return;
      case 'cancelled':
      case 'open':
        return;
    }
  }

  async function again(profile: ProfileKind): Promise<void> {
    if (busy) {
      return;
    }
    busy = true;
    try {
      show(await checkInvoiceAgain(id, profile));
    } catch (error) {
      failure = String(error);
    } finally {
      busy = false;
    }
  }

  /** Closes the check: nothing is shown any more, and the core lets go of it. */
  export function close(): void {
    closeCheck(id).catch(() => undefined);
    check = undefined;
    refusal = undefined;
    failure = undefined;
  }
</script>

<section class="check" aria-busy={busy}>
  {#if failure !== undefined}
    <Note tone="danger" size="body" long role="alert">
      {i18n.t('check.failed', { detail: failure })}
    </Note>
  {:else if refused !== undefined}
    <Note tone="danger" size="body" long role="alert">{i18n.t(refused.name, refused.values)}</Note>
  {/if}

  {#if check !== undefined}
    <CheckResult
      {check}
      {busy}
      onprofile={(profile: ProfileKind) => {
        void again(profile);
      }}
    />
  {/if}
</section>

<style>
  .check {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--invoice-check-gap);
    width: min(var(--content-width), 100%);
  }
</style>
