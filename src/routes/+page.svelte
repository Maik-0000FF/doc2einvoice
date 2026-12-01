<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  import type { AppAction, AppActionStates } from '#lib/app/actions.ts';
  import { formatLegalNotice } from '#lib/app-info/legal-notice.ts';
  import AboutDialog from '#lib/components/AboutDialog.svelte';
  import AppBar from '#lib/components/AppBar.svelte';
  import Note from '#lib/components/base/Note.svelte';
  import PageTitle from '#lib/components/base/PageTitle.svelte';
  import InvoiceCheck from '#lib/components/InvoiceCheck.svelte';
  import InvoiceDraft from '#lib/components/InvoiceDraft.svelte';
  import { i18n } from '#lib/i18n/i18n.svelte.ts';
  import { fetchAppInfo } from '#lib/ipc/app-info.ts';
  import type { LibraryNotices } from '#lib/ipc/bindings/LibraryNotices.ts';
  import { closeWindow } from '#lib/ipc/close-window.ts';
  import { fetchLibraryNotices } from '#lib/ipc/library-notices.ts';

  let documentTitle = $state('');
  let aboutOpen = $state(false);
  // The list of the contained libraries is long and is asked for once, when
  // the dialog that shows it is opened for the first time.
  let libraries = $state<Promise<LibraryNotices | null>>();
  // Set if the window could not be closed; the detail is the core's own text.
  let closeFailure = $state<string>();

  // The parts that do the actions, and where they stand.
  let check = $state<{ open: () => void }>();
  let draft = $state<{ open: () => void; togglePdf: () => void }>();
  let checking = $state(false);
  let reading = $state(false);
  let pdfAvailable = $state(false);
  let pdfShown = $state(true);

  const states: AppActionStates = $derived({
    open: { available: true, running: reading },
    check: { available: true, running: checking },
    togglePdf: { available: pdfAvailable, running: false, pressed: pdfAvailable && pdfShown },
    about: { available: true, running: false },
    quit: { available: true, running: false },
  });

  const appInfo = fetchAppInfo().then((info) => {
    documentTitle = info.name;
    return info;
  });

  function act(action: AppAction): void {
    switch (action) {
      case 'open':
        draft?.open();
        return;
      case 'check':
        check?.open();
        return;
      case 'togglePdf':
        draft?.togglePdf();
        return;
      case 'about':
        aboutOpen = true;
        libraries ??= fetchLibraryNotices();
        return;
      case 'quit':
        closeWindow().catch((error: unknown) => {
          closeFailure = String(error);
        });
    }
  }
</script>

<svelte:head>
  <title>{documentTitle}</title>
</svelte:head>

{#await appInfo then info}
  <AppBar {states} onaction={act} />
  <main class="shell">
    <PageTitle text={info.name} />
    <Note>{info.version}</Note>
    {#if closeFailure !== undefined}
      <Note tone="danger" size="body" role="alert">
        {i18n.t('app.quitFailed', { detail: closeFailure })}
      </Note>
    {/if}
    <InvoiceCheck bind:this={check} bind:busy={checking} />
    <InvoiceDraft bind:this={draft} bind:busy={reading} bind:pdfAvailable bind:pdfShown />
    <footer class="shell__legal">
      <Note>{formatLegalNotice(info)}</Note>
    </footer>
  </main>
  <AboutDialog {info} {libraries} bind:open={aboutOpen} />
{:catch error}
  <main class="shell">
    <Note tone="danger" size="body" role="alert">{String(error)}</Note>
  </main>
{/await}

<style>
  .shell {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-sm);
    min-height: 100vh;
    padding: var(--space-lg);
  }

  .shell__legal {
    margin-top: var(--space-lg);
    text-align: center;
  }
</style>
