<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  import type { AppAction, AppActionStates } from '#lib/app/actions.ts';
  import AboutDialog from '#lib/components/AboutDialog.svelte';
  import AppBar from '#lib/components/AppBar.svelte';
  import Note from '#lib/components/base/Note.svelte';
  import InvoiceCheck from '#lib/components/InvoiceCheck.svelte';
  import InvoiceDraft from '#lib/components/InvoiceDraft.svelte';
  import StartScreen from '#lib/components/StartScreen.svelte';
  import { i18n } from '#lib/i18n/i18n.svelte.ts';
  import { fetchAppInfo } from '#lib/ipc/app-info.ts';
  import type { LibraryNotices } from '#lib/ipc/bindings/LibraryNotices.ts';
  import type { RecentEntry } from '#lib/ipc/bindings/RecentEntry.ts';
  import { closeWindow } from '#lib/ipc/close-window.ts';
  import { fetchLibraryNotices } from '#lib/ipc/library-notices.ts';
  import { fetchRecentFiles, forgetAllRecent, forgetRecent } from '#lib/ipc/recent-files.ts';

  let documentTitle = $state('');
  let aboutOpen = $state(false);
  // The list of the contained libraries is long and is asked for once, when
  // the dialog that shows it is opened for the first time.
  let libraries = $state<Promise<LibraryNotices | null>>();
  // Set if the window could not be closed; the detail is the core's own text.
  let closeFailure = $state<string>();

  // The parts that do the actions, and where they stand.
  let check = $state<{ open: () => void; openRecent: (id: number) => void }>();
  let draft = $state<{
    open: () => void;
    openRecent: (id: number) => void;
    togglePdf: () => void;
  }>();
  let checking = $state<boolean>(false);
  let reading = $state<boolean>(false);
  let pdfShown = $state(true);
  let checkShowing = $state(false);
  let draftShowing = $state(false);
  let starting = $state(true);
  // The files opened last, as the core keeps them.
  let recent = $state<readonly RecentEntry[]>([]);

  // Every request for the list is numbered, and only the answer of the
  // latest is shown: an older one that arrives later would bring back an
  // entry just forgotten. A request that fails leaves the list as it is.
  let recentAsked = 0;
  function askRecent(request: () => Promise<RecentEntry[]>): void {
    recentAsked += 1;
    const asked = recentAsked;
    request()
      .then((entries) => {
        if (asked === recentAsked) {
          recent = entries;
        }
      })
      .catch(() => undefined);
  }

  // Asked when the window comes up, and again whenever a reading or a check
  // has ended: a file opened then stands on top, one gone is marked.
  $effect(() => {
    if (!reading && !checking) {
      askRecent(fetchRecentFiles);
    }
  });

  function openRecent(entry: RecentEntry): void {
    if (entry.kind === 'pdf') {
      draft?.openRecent(entry.id);
    } else {
      check?.openRecent(entry.id);
    }
  }

  const recentList = {
    get entries(): readonly RecentEntry[] {
      return recent;
    },
    onopen: openRecent,
    onforget: (entry: RecentEntry) => {
      askRecent(() => forgetRecent(entry.id));
    },
    onforgetall: () => {
      askRecent(forgetAllRecent);
    },
  };

  const states: AppActionStates = $derived({
    open: { available: true, running: reading },
    check: { available: true, running: checking },
    togglePdf: { available: draftShowing, running: false, pressed: draftShowing && pdfShown },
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
  <!-- The bar stands at the top; only the content below it scrolls. -->
  <div class="window">
    <AppBar {states} onaction={act} {recent} onrecent={openRecent} />
    <main class="shell">
      {#if closeFailure !== undefined}
        <Note tone="danger" size="body" role="alert">
          {i18n.t('app.quitFailed', { detail: closeFailure })}
        </Note>
      {/if}
      <!-- The start screen stands while nothing is open:

           | State                                              | Start screen  |
           | -------------------------------------------------- | ------------- |
           | nothing read, nothing checked                      | yes           |
           | started with a file, its check still runs          | no, no flash  |
           | started without one, the core not answered yet     | no (one call) |
           | a file is read or checked                          | yes, busy     |
           | reading or checking refused or failed, nothing     | yes, the note |
           | else open                                          | below it      |
           | the file dialog cancelled                          | unchanged     |
           | a draft is shown                                   | no            |
           | a result of a check is shown                       | no            | -->
      {#if !starting && !checkShowing && !draftShowing}
        <StartScreen {states} onaction={act} recent={recentList} />
      {/if}
      <InvoiceCheck
        bind:this={check}
        bind:busy={checking}
        bind:showing={checkShowing}
        bind:starting
      />
      <InvoiceDraft
        bind:this={draft}
        bind:busy={reading}
        bind:pdfShown
        bind:showing={draftShowing}
      />
    </main>
  </div>
  <AboutDialog {info} {libraries} bind:open={aboutOpen} />
{:catch error}
  <main class="shell">
    <Note tone="danger" size="body" role="alert">{String(error)}</Note>
  </main>
{/await}

<style>
  .window {
    display: flex;
    flex-direction: column;
    height: 100vh;
  }

  .window > .shell {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }

  .shell {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-sm);
    padding: var(--space-lg);
  }
</style>
