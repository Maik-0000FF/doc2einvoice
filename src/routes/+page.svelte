<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  import { scrollArea } from '#lib/components/base/scroll-area.ts';
  import { tick } from 'svelte';

  import {
    type AppAction,
    type AppActionState,
    type AppActionStates,
    type ViewSwitch,
    UNSAVED_MARK,
    viewSwitchChange,
    viewSwitchOn,
  } from '#lib/app/actions.ts';
  import { settings } from '#lib/app/settings.svelte.ts';
  import AboutDialog from '#lib/components/AboutDialog.svelte';
  import AppBar from '#lib/components/AppBar.svelte';
  import CloseQuestion from '#lib/components/CloseQuestion.svelte';
  import RecoveryQuestion from '#lib/components/RecoveryQuestion.svelte';
  import Menu from '#lib/components/base/Menu.svelte';
  import StatusBar from '#lib/components/base/StatusBar.svelte';
  import { type DraftStatus, type ProblemTarget, statusTone } from '#lib/draft/problems.ts';
  import CircleAlert from '@lucide/svelte/icons/circle-alert';
  import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
  import type { MenuEntry } from '#lib/components/base/menu.ts';
  import Note from '#lib/components/base/Note.svelte';
  import InvoiceCheck from '#lib/components/InvoiceCheck.svelte';
  import InvoiceDraft from '#lib/components/InvoiceDraft.svelte';
  import StartPage from '#lib/components/StartPage.svelte';
  import SettingsDialog from '#lib/components/SettingsDialog.svelte';
  import type { Addition } from '#lib/draft/additions.ts';
  import { joinParts } from '#lib/i18n/format.ts';
  import { i18n } from '#lib/i18n/i18n.svelte.ts';
  import { fetchAppInfo } from '#lib/ipc/app-info.ts';
  import type { LibraryNotices } from '#lib/ipc/bindings/LibraryNotices.ts';
  import type { ProfileKind } from '#lib/ipc/bindings/ProfileKind.ts';
  import type { RecentEntry } from '#lib/ipc/bindings/RecentEntry.ts';
  import type { Settings } from '#lib/ipc/bindings/Settings.ts';
  import { closeWindow, closeWindowAnyway, onCloseAsked } from '#lib/ipc/close-window.ts';
  import { LeaveGuard } from '#lib/app/leave.ts';
  import { backupsLeft, discardBackup } from '#lib/ipc/draft-invoice.ts';
  import { nowInSeconds } from '#lib/i18n/format.ts';
  import type { BackupEntry } from '#lib/ipc/bindings/BackupEntry.ts';
  import { setWindowTitle } from '#lib/ipc/window-title.ts';
  import { fetchLibraryNotices } from '#lib/ipc/library-notices.ts';
  import {
    fetchRecentFiles,
    forgetAllRecent,
    forgetRecent,
    revealRecent,
  } from '#lib/ipc/recent-files.ts';

  let documentTitle = $state('');
  let aboutOpen = $state(false);
  let settingsOpen = $state(false);
  // The list of the contained libraries is long and is asked for once, when
  // the dialog that shows it is opened for the first time.
  let libraries = $state<Promise<LibraryNotices | null>>();
  // Set if the window could not be closed; the detail is the core's own text.
  let closeFailure = $state<string>();

  // The parts that do the actions, and where they stand.
  let check = $state<{
    open: () => void;
    openRecent: (id: number) => void;
    close: () => void;
  }>();
  let draft = $state<{
    open: () => void;
    openRecent: (id: number) => void;
    openBackup: (id: string) => void;
    togglePdf: () => void;
    chooseStandard: (profile: ProfileKind) => void;
    showProblem: (target: ProblemTarget) => Promise<void>;
    settle: () => Promise<void>;
    save: (choose: boolean) => Promise<boolean>;
    changed: () => boolean;
    close: () => void;
    add: (places: Addition) => Promise<void>;
  }>();
  // What can be added to the draft shown, as the ribbon lists it. Under the
  // start page the draft stays loaded but is not seen: nothing is listed
  // then, so that nothing is added to a form out of sight.
  let additions = $state<readonly MenuEntry<Addition>[]>([]);
  // The counts of the status bar: values still lacking and values that are
  // wrong, each only where there is one.
  function problemCounts(status: DraftStatus): string {
    const parts = [
      status.missing > 0 ? i18n.t('app.problemsMissing', { count: status.missing }) : '',
      status.errors > 0 ? i18n.t('app.problemsWrong', { count: status.errors }) : '',
    ];
    return joinParts(parts.filter((part) => part !== ''));
  }

  // What the status bar says of the draft shown.
  let draftStatus = $state<DraftStatus>();
  // The invoice standard of the draft shown, which the ribbon chooses.
  let standard = $state<ProfileKind>();
  let checking = $state<boolean>(false);
  let reading = $state<boolean>(false);
  let pdfShown = $state(true);
  let outlineRoom = $state(true);
  let checkShowing = $state(false);
  let draftShowing = $state(false);
  let starting = $state(true);
  let checkName = $state<string>();
  let draftName = $state<string>();
  let draftUnsaved = $state(false);
  let workspace = $state<HTMLElement>();
  // The start page was asked for while something is open.
  let startAsked = $state(false);
  // What went wrong with the last thing asked of the start page; it goes
  // when the page closes, so that it does not stand there the next time.
  let startError = $state<string>();
  const workspaceOpen = $derived(checkShowing || draftShowing);
  // The start page stands while nothing is open, or while it was asked for:
  //
  // | State                                              | Start page    |
  // | -------------------------------------------------- | ------------- |
  // | nothing read, nothing checked                      | yes           |
  // | started with a file, its check still runs          | no, no flash  |
  // | started without one, the core not answered yet     | no (one call) |
  // | a file is read or checked                          | yes, busy     |
  // | reading or checking refused or failed, nothing     | yes, the note |
  // | else open                                          | below it      |
  // | the file dialog cancelled                          | unchanged     |
  // | a draft or a result shown                          | no            |
  // | asked for from the menu, something open            | yes, with a   |
  // |                                                    | row back      |
  // | back, or Escape, or a file read or checked         | no            |
  const startShown = $derived(!starting && (!workspaceOpen || startAsked));
  // What the row back names: the draft if there is one, else the result.
  const openName = $derived(draftShowing ? draftName : checkShowing ? checkName : undefined);
  // Only a draft can be saved, so only a draft has changes that are not.
  const openUnsaved = $derived(draftShowing && draftUnsaved);
  // The title of the window: the open document first, with the dot of its
  // tab while it is not saved, as editors name their window; the program
  // alone while nothing is open.
  const windowTitle = $derived(
    openName === undefined || !workspaceOpen
      ? documentTitle
      : i18n.t('app.windowTitle', {
          document: openUnsaved ? `${openName} ${UNSAVED_MARK}` : openName,
          program: documentTitle,
        }),
  );
  // The frame of the window shows the same title. One that cannot be set
  // leaves the one before: the tab still says what is open.
  $effect(() => {
    if (windowTitle !== '') {
      setWindowTitle(windowTitle).catch(() => undefined);
    }
  });

  $effect(() => {
    if (!startShown) {
      startError = undefined;
    }
  });

  // The start page going away would leave the focus nowhere, whatever made
  // it go (the row back, Escape, a file read or checked from a tile): it
  // goes to the work then, unless something else took it meanwhile.
  $effect(() => {
    if (startShown) {
      return;
    }
    void tick().then(() => {
      const active = document.activeElement;
      if (active === null || active === document.body) {
        workspace?.focus();
      }
    });
  });

  function answered(): void {
    startAsked = false;
  }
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
    if (entry.kind === 'pdf' || entry.kind === 'draft') {
      void unlessLost(() => {
        draft?.openRecent(entry.id);
      });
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
    onreveal: (entry: RecentEntry) => {
      startError = undefined;
      revealRecent(entry.id).catch(() => {
        startError = i18n.t('app.revealFailed');
        // The file may be gone since the list was asked for.
        askRecent(fetchRecentFiles);
      });
    },
    onforgetall: () => {
      askRecent(forgetAllRecent);
    },
  };

  function viewSwitchState(action: ViewSwitch): AppActionState {
    return {
      available: draftShowing,
      running: false,
      pressed: viewSwitchOn(action, settings.shown),
    };
  }

  /** The button of a standard: on where the draft is written to it. */
  function standardState(profile: ProfileKind): AppActionState {
    return {
      available: draftShowing && !startShown && !reading,
      running: false,
      pressed: draftShowing && standard === profile,
    };
  }

  const states: AppActionStates = $derived({
    start: { available: true, running: false },
    open: { available: true, running: reading },
    check: { available: true, running: checking },
    close: { available: workspaceOpen && !reading && !checking, running: false },
    // A draft is saved where it is seen; a check holds nothing to save.
    save: { available: draftShowing && !startShown && !reading, running: false },
    saveAs: { available: draftShowing && !startShown && !reading, running: false },
    // Under the start page the draft is not seen: its PDF is neither shown
    // nor hidden there, by the button or by its key.
    togglePdf: {
      available: draftShowing && !startShown,
      running: false,
      pressed: draftShowing && pdfShown,
    },
    // The switches of the view say what the settings hold, and can be set
    // once there is a view of a PDF to see them in.
    pdfRight: viewSwitchState('pdfRight'),
    markFill: viewSwitchState('markFill'),
    markFrame: viewSwitchState('markFrame'),
    // Where the window has no room for the outline, it is not shown whatever
    // the setting says. The switch still says and sets the setting, as the
    // settings do, and while it is on, its hint says why the outline cannot
    // be seen.
    outline: {
      ...viewSwitchState('outline'),
      note:
        outlineRoom || !viewSwitchOn('outline', settings.shown) ? undefined : 'app.outlineNoRoom',
    },
    // The standard is chosen for the draft shown, and not while a file is read.
    standardEn16931: standardState('en16931'),
    standardXRechnung: standardState('xrechnung'),
    settings: { available: true, running: false },
    about: { available: true, running: false },
    quit: { available: true, running: false },
  });

  const appInfo = fetchAppInfo().then((info) => {
    documentTitle = info.name;
    return info;
  });

  // A switch of the ribbon changes a setting as the dialog does, but at
  // once: shown and kept in one step. One that cannot be kept stays shown,
  // and is kept with the next change, as the width of the PDF is.
  function keepSetting(change: Partial<Settings>): void {
    settings.keepNow(change).catch(() => undefined);
  }

  // The name of the draft whose changes are asked about; none while nothing is.
  let closeAsked = $state<string>();
  // What would let go of the draft held waits for the question about its
  // changes (leave.ts): closing it, opening another file in its place, or
  // closing the window. Only a draft has changes; a check open alone has none.
  async function settleDraft(): Promise<void> {
    if (draftShowing) {
      await draft?.settle();
    }
  }

  function draftChanged(): boolean {
    return draftShowing && draft?.changed() === true;
  }

  const leaving = new LeaveGuard({
    settle: settleDraft,
    changed: draftChanged,
    ask: () => {
      closeAsked = draftName;
    },
    save: async () => (await draft?.save(false)) === true,
  });
  const unlessLost = (then: () => void): Promise<void> => leaving.unlessLost(then);

  // The core keeps the window open while a draft is held and says so: the
  // frame, the system ending the session and quitting all come here.
  $effect(() => {
    const stopped = onCloseAsked(() => {
      void unlessLost(() => {
        closeWindowAnyway().catch((error: unknown) => {
          closeFailure = String(error);
        });
      });
    });
    return () => {
      void stopped.then((stop) => {
        stop();
      });
    };
  });

  // The backups a program left behind that ended without asking, offered
  // once when the window comes up; none where none was left or the core
  // could not be asked.
  let backups = $state<readonly BackupEntry[]>([]);
  let recoveryOpen = $state(false);
  // When the backups were asked for, in seconds since 1970, to say how long
  // ago each was written.
  let backupsAskedAt = $state(0);
  backupsLeft()
    .then((left) => {
      backups = left;
      backupsAskedAt = nowInSeconds();
      recoveryOpen = left.length > 0;
    })
    .catch(() => undefined);

  function recover(entry: BackupEntry): void {
    backups = backups.filter((each) => each.id !== entry.id);
    void unlessLost(() => {
      draft?.openBackup(entry.id);
    });
  }

  function discardLeft(entry: BackupEntry): void {
    backups = backups.filter((each) => each.id !== entry.id);
    discardBackup(entry.id).catch(() => undefined);
  }

  function closeDocument(): void {
    void unlessLost(closeOpen);
  }

  function closeOpen(): void {
    if (draftShowing) {
      draft?.close();
    } else {
      check?.close();
    }
  }

  function act(action: AppAction): void {
    switch (action) {
      case 'start':
        startAsked = true;
        return;
      case 'open':
        void unlessLost(() => {
          draft?.open();
        });
        return;
      case 'check':
        check?.open();
        return;
      case 'save':
        void draft?.save(false);
        return;
      case 'saveAs':
        void draft?.save(true);
        return;
      case 'togglePdf':
        draft?.togglePdf();
        return;
      case 'close':
        closeDocument();
        return;
      case 'standardEn16931':
        draft?.chooseStandard('en16931');
        return;
      case 'standardXRechnung':
        draft?.chooseStandard('xrechnung');
        return;
      case 'pdfRight':
      case 'markFill':
      case 'markFrame':
      case 'outline':
        keepSetting(viewSwitchChange(action, settings.shown));
        return;
      case 'settings':
        settingsOpen = true;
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
  <title>{windowTitle}</title>
</svelte:head>

{#await appInfo then info}
  <!-- The bar stands at the top; only the content below it scrolls. -->
  <div class="window">
    <AppBar
      {states}
      onaction={act}
      {recent}
      onrecent={openRecent}
      additions={startShown ? [] : additions}
      openDocument={workspaceOpen && openName !== undefined
        ? { name: openName, on: !startShown, unsaved: openUnsaved }
        : undefined}
      ondocument={() => {
        startAsked = false;
      }}
      onclosedocument={closeDocument}
      onadd={(places: Addition) => {
        void draft?.add(places);
      }}
    />
    {#if startShown}
      <StartPage
        {states}
        onaction={act}
        recent={recentList}
        error={startError}
        back={workspaceOpen ? openName : undefined}
        onback={() => {
          startAsked = false;
        }}
      />
    {/if}
    <!-- The work stays loaded under the start page, so that its actions
         answer; while nothing is open, only its notes stand below. -->
    <main
      class="shell"
      {@attach scrollArea('y')}
      class:shell--notes={startShown}
      class:shell--hidden={startShown && workspaceOpen}
      tabindex="-1"
      data-focus-target
      bind:this={workspace}
    >
      {#if closeFailure !== undefined}
        <Note tone="danger" size="body" role="alert">
          {i18n.t('app.quitFailed', { detail: closeFailure })}
        </Note>
      {/if}
      <InvoiceCheck
        bind:this={check}
        bind:busy={checking}
        bind:showing={checkShowing}
        bind:starting
        bind:openName={checkName}
        onanswered={answered}
      />
      <InvoiceDraft
        bind:this={draft}
        bind:busy={reading}
        bind:pdfShown
        bind:outlineRoom
        bind:showing={draftShowing}
        bind:openName={draftName}
        bind:unsaved={draftUnsaved}
        bind:standard
        bind:status={draftStatus}
        bind:additions
        covered={startShown}
        onanswered={answered}
      />
    </main>
    <!-- The state of the draft seen: its problems as a menu that leads to
         each, or, where there are none, what becomes of it. -->
    {#if draftShowing && !startShown && draftStatus !== undefined}
      <StatusBar label={i18n.t('app.statusBar')} tone={statusTone(draftStatus)}>
        {#if draftStatus.problems.length > 0}
          <Menu
            label={problemCounts(draftStatus)}
            icon={draftStatus.errors > 0 ? CircleAlert : TriangleAlert}
            size="small"
            hint={i18n.t('app.problemsHint')}
            entries={draftStatus.problems}
            onchoose={(target: ProblemTarget) => {
              void draft?.showProblem(target);
            }}
          />
        {:else}
          <span>{draftStatus.text}</span>
        {/if}
      </StatusBar>
    {/if}
  </div>
  <AboutDialog {info} {libraries} bind:open={aboutOpen} />
  <RecoveryQuestion
    bind:open={recoveryOpen}
    entries={backups}
    now={backupsAskedAt}
    onrecover={recover}
    ondiscard={discardLeft}
  />
  <SettingsDialog bind:open={settingsOpen} />
  <CloseQuestion
    bind:asked={closeAsked}
    onsave={() => {
      void leaving.save();
    }}
    ondiscard={() => {
      leaving.discard();
    }}
    oncancel={() => {
      leaving.cancel();
    }}
  />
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

  .shell {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-sm);
    padding: var(--space-lg);
  }

  .window > .shell {
    flex: 1;
    min-height: 0;
  }

  /* Below the start page the work holds only its notes, if any. */
  .window > .shell--notes {
    flex: none;
    padding-block: 0;
  }

  /* Under the start page, the work that is open is kept, but not shown. It
     stands after the rules above, and is as specific, so that it wins. */
  .window > .shell--hidden {
    display: none;
  }
</style>
