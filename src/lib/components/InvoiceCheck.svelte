<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // Checking an e-invoice: the user chooses a file, the application core
  // validates it, and the result or the reason for a refusal is shown. A file
  // the program was started with is checked without being chosen. The window
  // starts a check with `open` and reads `busy` to show that one runs.
  import { refusalMessage } from '#lib/check/summary.ts';
  import { i18n } from '#lib/i18n/i18n.svelte.ts';
  import type { CheckOutcome } from '#lib/ipc/bindings/CheckOutcome.ts';
  import type { InvoiceCheck } from '#lib/ipc/bindings/InvoiceCheck.ts';
  import type { ProfileKind } from '#lib/ipc/bindings/ProfileKind.ts';
  import type { Refusal } from '#lib/ipc/bindings/Refusal.ts';
  import {
    checkInvoice,
    checkInvoiceAgain,
    checkStartFile,
    closeCheck,
  } from '#lib/ipc/check-invoice.ts';
  import { checkRecent } from '#lib/ipc/recent-files.ts';

  import Note from './base/Note.svelte';
  import CheckResult from './CheckResult.svelte';

  let {
    busy = $bindable(false),
    showing = $bindable(false),
    starting = $bindable(true),
    openName = $bindable(),
    onanswered,
  }: {
    /**
     * A check runs, and nothing starts another one meanwhile. The file dialog
     * does not block the window on every system, so the interface does it
     * itself.
     */
    busy?: boolean;
    /**
     * A result of a check is shown. A refusal or a failure alone is no
     * result: its note stands, and nothing else.
     */
    showing?: boolean;
    /**
     * The file the program was started with is still being asked for or
     * checked, so that nothing else is shown before its result.
     */
    starting?: boolean;
    /** The name of the file whose result is shown. */
    openName?: string | undefined;
    /** A check ended with a result or a refusal, not cancelled. */
    onanswered?: () => void;
  } = $props();
  // The identifier the core holds the check shown by.
  let checkId = $state<number>();
  let check = $state<InvoiceCheck>();
  let refusal = $state<Refusal>();
  // Set if the core could not be asked at all; the text is its own.
  let failure = $state<string>();

  $effect.pre(() => {
    showing = check !== undefined;
    openName = check?.fileName;
  });

  const refused = $derived(refusal === undefined ? undefined : refusalMessage(refusal));

  // A request that resolves to nothing had nothing to check and changes
  // nothing.
  async function run(request: () => Promise<CheckOutcome | null>): Promise<void> {
    if (busy) {
      return;
    }
    busy = true;
    try {
      const outcome = await request();
      if (outcome !== null) {
        show(outcome);
      }
    } catch (error) {
      failure = String(error);
    } finally {
      busy = false;
    }
  }

  // What the window shows after a file was asked for:
  //
  // | Answer     | Shown afterwards                                         |
  // | ---------- | -------------------------------------------------------- |
  // | cancelled  | unchanged                                                |
  // | open       | unchanged: the file is that of the result shown; the     |
  // |            | request is answered, so that the start page goes         |
  // | checked    | the result; a check shown before of another file let go  |
  // | refused    | the reason, beside the result shown before, which stays  |
  function show(outcome: CheckOutcome): void {
    failure = undefined;
    switch (outcome.kind) {
      case 'cancelled':
        return;
      case 'open':
        // The file is that of the result shown: it is answered all the same,
        // so that the start page it was chosen on goes.
        break;
      case 'checked':
        if (checkId !== undefined && checkId !== outcome.id) {
          closeCheck(checkId).catch(() => undefined);
        }
        checkId = outcome.id;
        check = outcome.check;
        refusal = undefined;
        break;
      case 'refused':
        refusal = outcome.refusal;
    }
    onanswered?.();
  }

  /** Lets the user choose an invoice and checks it. */
  export function open(): void {
    void run(checkInvoice);
  }

  /**
   * Closes the check: nothing is shown any more, as before the first file,
   * and the core lets go of it.
   */
  export function close(): void {
    if (checkId !== undefined) {
      closeCheck(checkId).catch(() => undefined);
    }
    checkId = undefined;
    check = undefined;
    refusal = undefined;
    failure = undefined;
  }

  /** Checks the invoice of an entry of the files opened last. */
  export function openRecent(id: number): void {
    void run(() => checkRecent(id));
  }

  function again(profile: ProfileKind): void {
    const id = checkId;
    if (id !== undefined) {
      void run(() => checkInvoiceAgain(id, profile));
    }
  }

  // Asked once, when the window comes up.
  void run(checkStartFile).finally(() => {
    starting = false;
  });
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
    <CheckResult {check} {busy} onprofile={again} />
  {/if}
</section>

<style>
  .check {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-md);
    width: min(var(--content-width), 100%);
  }
</style>
