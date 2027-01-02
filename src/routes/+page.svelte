<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  import FileText from '@lucide/svelte/icons/file-text';
  import { scrollArea } from '#lib/components/base/scroll-area.ts';
  import { onDestroy, tick } from 'svelte';
  import { MediaQuery } from 'svelte/reactivity';

  import {
    type AppAction,
    type AppActionState,
    type AppActionStates,
    NO_RIBBON_MENUS,
    type RibbonChoice,
    type RibbonMenuContent,
    type RibbonMenus,
    type ViewSwitch,
    APP_ACTIONS,
    UNSAVED_MARK,
    OTHER_APPEARANCE,
    viewSwitchChange,
    viewSwitchOn,
  } from '#lib/app/actions.ts';
  import {
    NO_TABS,
    type Tabs,
    activeDocument,
    closed,
    cycled,
    namedAlike,
    moved,
    opened,
    shown,
    tabChoices,
    type TabChoice,
  } from '#lib/app/documents.ts';
  import { nextZoom, ZOOM_WHOLE, ZOOM_STEPS, zoomChoices } from '#lib/app/interface-zoom.ts';
  import { settings } from '#lib/app/settings.svelte.ts';
  import { SYSTEM_DARK, themeOf } from '#lib/styles/theme.ts';
  import { keysOf, MAC_OS } from '#lib/components/base/actions.ts';
  import { refusalMessage } from '#lib/check/summary.ts';
  import AboutDialog from '#lib/components/AboutDialog.svelte';
  import AppBar from '#lib/components/AppBar.svelte';
  import CloseQuestion from '#lib/components/CloseQuestion.svelte';
  import ExportInvoice from '#lib/components/ExportInvoice.svelte';
  import HistoryQuestion from '#lib/components/HistoryQuestion.svelte';
  import type { ExportAsked } from '#lib/draft/export.ts';
  import { revealExport } from '#lib/ipc/export-invoice.ts';
  import type { HistoryAnswer } from '#lib/draft/save-questions.ts';
  import RecoveryQuestion from '#lib/components/RecoveryQuestion.svelte';
  import HoldsInvoiceQuestion from '#lib/components/HoldsInvoiceQuestion.svelte';
  import OpenElsewhereQuestion from '#lib/components/OpenElsewhereQuestion.svelte';
  import type { OpenElsewhereAnswer } from '#lib/ipc/bindings/OpenElsewhereAnswer.ts';
  import Menu from '#lib/components/base/Menu.svelte';
  import { ORIGIN_MARKS } from '#lib/components/base/origin.ts';
  import StatusBar from '#lib/components/base/StatusBar.svelte';
  import { toast } from '#lib/components/base/toast.svelte.ts';
  import ToastHost from '#lib/components/base/ToastHost.svelte';
  import { type DraftStatus, type ProblemTarget, statusTone } from '#lib/draft/problems.ts';
  import {
    draftRefusalMessage,
    SAVED_ALL_NOTICE_MS,
    SAVED_ALL_SEPARATOR,
    savedAllMessage,
    type SaveAllResult,
    type SavedAll,
    type TaxLawMenu,
  } from '#lib/draft/summary.ts';
  import Calculator from '@lucide/svelte/icons/calculator';
  import CircleAlert from '@lucide/svelte/icons/circle-alert';
  import FileDiff from '@lucide/svelte/icons/file-diff';
  import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
  import { type MenuEntry, mapEntries } from '#lib/components/base/menu.ts';
  import Note from '#lib/components/base/Note.svelte';
  import TabPanel from '#lib/components/base/TabPanel.svelte';
  import InvoiceCheck from '#lib/components/InvoiceCheck.svelte';
  import InvoiceDraft from '#lib/components/InvoiceDraft.svelte';
  import StartPage from '#lib/components/StartPage.svelte';
  import SettingsDialog from '#lib/components/SettingsDialog.svelte';
  import type { Addition, Additions } from '#lib/draft/additions.ts';
  import type { HistoryChoice, HistoryWay } from '#lib/draft/steps.ts';
  import { announce } from '#lib/components/base/announce.ts';
  import { i18n, say } from '#lib/i18n/i18n.svelte.ts';
  import { together, type MessageKey } from '#lib/i18n/translate.ts';
  import type { Message } from '#lib/file/summary.ts';
  import { fetchAppInfo } from '#lib/ipc/app-info.ts';
  import type { CheckOutcome } from '#lib/ipc/bindings/CheckOutcome.ts';
  import type { DraftOutcome } from '#lib/ipc/bindings/DraftOutcome.ts';
  import type { OpenVersion } from '#lib/ipc/bindings/OpenVersion.ts';
  import type { InvoiceCheck as CheckData } from '#lib/ipc/bindings/InvoiceCheck.ts';
  import type { InvoiceDraft as DraftData } from '#lib/ipc/bindings/InvoiceDraft.ts';
  import type { LibraryNotices } from '#lib/ipc/bindings/LibraryNotices.ts';
  import type { ProfileKind } from '#lib/ipc/bindings/ProfileKind.ts';
  import type { RecentEntry } from '#lib/ipc/bindings/RecentEntry.ts';
  import type { TaxLawChoiceView } from '#lib/ipc/bindings/TaxLawChoiceView.ts';
  import type { Settings } from '#lib/ipc/bindings/Settings.ts';
  import { checkAsked, checkInvoice } from '#lib/ipc/check-invoice.ts';
  import { openStartFile } from '#lib/ipc/start-file.ts';
  import { closeWindow, closeWindowAnyway, onCloseAsked } from '#lib/ipc/close-window.ts';
  import { AskOnce } from '#lib/app/ask-once.ts';
  import { LeaveGuard } from '#lib/app/leave.ts';
  import {
    answerOpenElsewhere,
    draftAsked,
    draftChecked,
    type HoldsInvoice,
    type HoldsInvoiceAnswer,
    backupsLeft,
    discardBackup,
    draftInvoice,
    type OpenElsewhere,
    recoverBackup,
    releaseDocuments,
  } from '#lib/ipc/draft-invoice.ts';
  import { inTurn } from '#lib/ipc/in-turn.ts';
  import { nowInSeconds } from '#lib/i18n/format.ts';
  import type { BackupEntry } from '#lib/ipc/bindings/BackupEntry.ts';
  import { setWindowTitle } from '#lib/ipc/window-title.ts';
  import { fetchLibraryNotices } from '#lib/ipc/library-notices.ts';
  import {
    checkRecent,
    draftRecent,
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
  // What the status bar says of the last time all drafts were saved, for a
  // short while (`notify`); none before.
  let notice = $state<SavedAll>();
  // Whether all drafts are being saved just now.
  let savingAll = $state(false);

  // What a draft open in a tab does, as the window asks it.
  interface DraftActions {
    togglePdf: () => void;
    undo: () => Promise<void>;
    redo: () => Promise<void>;
    chooseInHistory: (way: HistoryWay, choice: HistoryChoice) => Promise<void>;
    chooseStandard: (profile: ProfileKind) => void;
    chooseTaxLaw: (choice: TaxLawChoiceView) => void;
    showProblem: (target: ProblemTarget) => Promise<void>;
    settle: () => Promise<void>;
    save: (choose: boolean) => Promise<boolean>;
    saveQuietly: () => Promise<SaveAllResult>;
    changed: () => boolean;
    savable: () => boolean;
    exportAsked: () => Promise<ExportAsked | undefined>;
    close: () => Promise<void>;
    add: (places: Addition) => Promise<void>;
  }

  // A draft open in a tab, with where its view stands: kept for each tab,
  // so that a tab shown again looks as it was left.
  interface DraftTab {
    readonly kind: 'draft';
    readonly id: number;
    readonly initial: DraftData;
    pdfShown: boolean;
    pdfRoom: boolean;
    showing: boolean;
    openName: string | undefined;
    unsaved: boolean;
    standard: ProfileKind | undefined;
    status: DraftStatus | undefined;
    additions: Additions | undefined;
    taxLaw: TaxLawMenu | undefined;
  }

  // A check open in a tab.
  interface CheckTab {
    readonly kind: 'check';
    /** Whether the document stands beside the result, and whether both find room. */
    documentShown: boolean;
    documentRoom: boolean;
    readonly id: number;
    readonly initial: CheckData;
    openName: string | undefined;
  }

  type DocumentTab = DraftTab | CheckTab;

  // The files open, one tab each, and the one shown.
  let tabs = $state<Tabs<DocumentTab>>(NO_TABS);
  const active = $derived(activeDocument(tabs));
  const activeDraft = $derived(active?.kind === 'draft' ? active : undefined);
  // The parts that do the actions of each draft, by its identifier. They are
  // asked, not watched: a plain record, not state. Svelte sets the part of a
  // tab closed to null.
  const draftParts: Record<number, DraftActions | null | undefined> = {};
  /** The part of the draft shown, if a draft is. */
  const shownDraft = (): DraftActions | undefined =>
    activeDraft === undefined ? undefined : (draftParts[activeDraft.id] ?? undefined);

  // A file is read, or checked: counted, as several may be asked for in
  // turn, such as backups recovered one after the other.
  let reads = $state(0);
  let checks = $state(0);
  const reading = $derived(reads > 0);
  const checking = $derived(checks > 0);
  // The file the program was started with is still being checked, so that
  // nothing else is shown before its result.
  let starting = $state(true);
  let workspace = $state<HTMLElement>();
  // The start page was asked for while something is open.
  let startAsked = $state(false);
  // What went wrong with the last thing asked of the start page; it goes
  // when the page closes, so that it does not stand there the next time.
  let startError = $state<string>();
  // Why the last file asked for was not opened; it goes with the next file
  // opened.
  let openError = $state<string>();
  // What is to say of the tab just shown in place of opening its file anew; it
  // goes with the next tab shown.
  let openNotice = $state<string>();
  const workspaceOpen = $derived(tabs.list.length > 0);
  const draftShowing = $derived(activeDraft !== undefined);
  // The start page stands while nothing is open, or while it was asked for:
  //
  // | State                                              | Start page    |
  // | -------------------------------------------------- | ------------- |
  // | nothing open                                       | yes           |
  // | started with a file, its check still runs         | no, no flash  |
  // | a file is read or checked                          | yes, busy     |
  // | reading or checking refused or failed              | yes, the note |
  // | the file dialog cancelled                          | unchanged     |
  // | a file opened, or the tab of one open shown        | no            |
  // | asked for by "+", something open                   | yes, with a   |
  // |                                                    | row back      |
  // | back, or Escape                                    | no            |
  const startShown = $derived(!starting && (!workspaceOpen || startAsked));
  // A document is shown: its panes lie on the desk.
  const panesSeen = $derived(tabs.list.some((tab) => tab.id === tabs.active));
  const activeCheck = $derived(active?.kind === 'check' ? active : undefined);
  /** What a tab holds, as its name says it where another has the same name. */
  function kindOf(tab: DocumentTab): 'check' | 'draft' | 'draftOfInvoice' {
    if (tab.kind === 'check') {
      return 'check';
    }
    return tab.initial.madeFromInvoice === null ? 'draft' : 'draftOfInvoice';
  }
  const KIND_NAMES = {
    check: 'app.tab.check',
    draft: 'app.tab.draft',
    draftOfInvoice: 'app.tab.draftOfInvoice',
  } as const satisfies Record<ReturnType<typeof kindOf>, MessageKey>;
  // The names of the tabs, by the identifiers of their documents.
  const tabNames = $derived.by(() => {
    const named = tabs.list.map((tab) => ({ name: tab.openName ?? '', kind: kindOf(tab) }));
    const alike = namedAlike(named);
    return new Map(
      tabs.list.map((tab, at) => {
        const { name = '', kind = 'draft' } = named[at] ?? {};
        return [tab.id, alike[at] === true ? i18n.t(KIND_NAMES[kind], { name }) : name];
      }),
    );
  });
  // What the row back and the title name: the document shown.
  const openName = $derived(active?.openName === undefined ? undefined : tabNames.get(active.id));
  // Only a draft can be saved, so only a draft has changes that are not.
  const openUnsaved = $derived(activeDraft?.unsaved === true);
  // The title of the window: the document shown first, with the dot of its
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
  // it go (the row back, Escape, a file opened from a tile), and so would a tab
  // that gives way to another with the focus in it, or a question that goes
  // with what it was asked from: it goes to the work then, unless something
  // else took it meanwhile.
  $effect(() => {
    const { active: shownTab } = tabs;
    if (startShown || holdingAsked !== undefined || shownTab === undefined) {
      return;
    }
    void tick().then(() => {
      const active = document.activeElement;
      // What is covered or no longer drawn, as a button of the question just
      // closed, still has the focus until the browser takes it away.
      const lost =
        active === null ||
        active === document.body ||
        active.closest('[inert]') !== null ||
        active.getClientRects().length === 0;
      if (lost) {
        workspace?.focus();
      }
    });
  });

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

  /** The text of a message, as the window shows it. */
  const said = (message: Message): string => i18n.t(message.name, message.values);

  /** Shows the tab of the document named, and leaves the start page. */
  function showTab(id: number): void {
    tabs = shown(tabs, id);
    startAsked = false;
    openError = undefined;
    openNotice = undefined;
  }

  /** Shows the tab after the one shown, or the one before it. */
  function showNext(forward: boolean): void {
    const { active } = cycled(tabs, forward);
    if (active !== undefined) {
      showTab(active);
    }
  }

  /** Opens a tab for a document just read or checked, after the one shown. */
  function addTab(tab: DocumentTab): void {
    tabs = opened(tabs, tab);
    openError = undefined;
    openNotice = undefined;
    startAsked = false;
  }

  // Files are read one after the other: a second request waits for the
  // answer of the first, so that their tabs stand in the order asked.
  const readInTurn = inTurn();

  // What the window does with the answer to a file asked for:
  //
  // | Answer      | Done                                                   |
  // | ----------- | ------------------------------------------------------ |
  // | cancelled   | nothing                                                |
  // | opened      | a tab for it, after the one shown, and shown           |
  // | open        | the tab of the file shown: it is not read again        |
  // | refused     | the reason, on the start page or above the tabs        |
  // | gone        | that the file is no longer there, the same way         |
  // | failed      | the text of the core, the same way                     |
  // | open        | the question whether to open it read-only, anyway or   |
  // | elsewhere   | not; the answer is read like any file asked for        |
  // | holds an    | the question whether to check it or to make a draft of |
  // | invoice     | it or of the printed text                              |
  //
  // Where something else asked for it, such as that question, why a file is
  // refused or failed is told there (`refused`).
  async function read(
    request: () => Promise<DraftOutcome>,
    refused: (reason: string) => void = refusedToOpen,
  ): Promise<void> {
    reads += 1;
    try {
      takeDraft(await readInTurn(request), refused);
    } catch (error) {
      refused(i18n.t('draft.failed', { detail: String(error) }));
    } finally {
      reads -= 1;
    }
  }

  /** What is said where a draft open is of another version than asked for. */
  const VERSION_NOTES = {
    draftEarlier: 'draft.version.draftEarlier',
    checkEarlier: 'draft.version.checkEarlier',
    differs: 'draft.version.differs',
  } as const satisfies Record<Exclude<OpenVersion, 'same'>, MessageKey>;

  function refusedToOpen(reason: string): void {
    openError = reason;
  }

  function takeDraft(outcome: DraftOutcome, refused = refusedToOpen): void {
    switch (outcome.kind) {
      case 'cancelled':
        return;
      case 'drafted':
        addTab({
          kind: 'draft',
          id: outcome.draft.id,
          initial: outcome.draft,
          pdfShown: true,
          pdfRoom: true,
          showing: true,
          openName: undefined,
          unsaved: false,
          standard: undefined,
          status: undefined,
          additions: undefined,
          taxLaw: undefined,
        });
        return;
      case 'open':
        showTab(outcome.id);
        openNotice =
          outcome.version === 'same' ? undefined : i18n.t(VERSION_NOTES[outcome.version]);
        return;
      case 'refused':
        refused(said(draftRefusalMessage(outcome.refusal)));
        return;
      case 'gone':
        refused(i18n.t('draft.gone'));
        return;
      case 'holdsInvoice':
        openError = undefined;
        // One question is asked at a time, as below.
        answerHolding?.('cancel');
        holdingAsked = outcome;
        holdingRefused = undefined;
        answerHolding = (answer: HoldsInvoiceAnswer) => {
          void goWay(outcome, answer);
        };
        return;
      case 'openElsewhere':
        openError = undefined;
        // A question still open for another file is cancelled: one is
        // asked at a time.
        answerElsewhere?.('cancel');
        elsewhereAsked = outcome;
        answerElsewhere = (answer: OpenElsewhereAnswer) => {
          void read(() => answerOpenElsewhere(outcome.asked, answer));
        };
    }
  }

  // The PDF that holds an e-invoice, while its question is open, and what is
  // told the answer, in the same way.
  let holdingAsked = $state<HoldsInvoice>();
  let answerHolding: ((answer: HoldsInvoiceAnswer) => void) | undefined;
  // The way chosen that runs, and why the last one was refused: the question
  // stays then, for another way.
  let holdingRuns = $state<Exclude<HoldsInvoiceAnswer, 'cancel'>>();
  let holdingRefused = $state<string>();

  /** Goes the way chosen with a PDF that holds an e-invoice. */
  async function goWay(asked: HoldsInvoice, answer: HoldsInvoiceAnswer): Promise<void> {
    if (answer === 'cancel') {
      answerHolding = undefined;
      await read(() => draftAsked(asked.asked, answer));
      return;
    }
    if (holdingRuns !== undefined) {
      return;
    }
    holdingRuns = answer;
    holdingRefused = undefined;
    let refusal: string | undefined;
    const refused = (reason: string): void => {
      refusal = reason;
    };
    await (answer === 'check'
      ? check(() => checkAsked(asked.asked), refused)
      : read(() => draftAsked(asked.asked, answer), refused));
    holdingRuns = undefined;
    // Another file was asked about meanwhile: this question is gone, and what
    // it would have said is told as for any file.
    if (holdingAsked?.asked !== asked.asked) {
      if (refusal !== undefined) {
        refusedToOpen(refusal);
      }
      return;
    }
    if (refusal === undefined) {
      holdingAsked = undefined;
      answerHolding = undefined;
    } else {
      holdingRefused = refusal;
    }
  }

  // The draft file another window holds, while its question is open, and
  // what is told the answer. Every answer, Cancel too, goes to the core,
  // which lets go of the file it kept to be asked about.
  let elsewhereAsked = $state<OpenElsewhere>();
  let answerElsewhere: ((answer: OpenElsewhereAnswer) => void) | undefined;

  async function check(
    request: () => Promise<CheckOutcome>,
    refused: (reason: string) => void = refusedToOpen,
  ): Promise<void> {
    checks += 1;
    try {
      takeCheck(await readInTurn(request), refused);
    } catch (error) {
      refused(i18n.t('check.failed', { detail: String(error) }));
    } finally {
      checks -= 1;
    }
  }

  function takeCheck(outcome: CheckOutcome, refused = refusedToOpen): void {
    switch (outcome.kind) {
      case 'cancelled':
        return;
      case 'checked':
        addTab({
          kind: 'check',
          id: outcome.id,
          initial: outcome.check,
          documentShown: true,
          documentRoom: true,
          openName: undefined,
        });
        return;
      case 'open':
        openError = undefined;
        showTab(outcome.id);
        return;
      case 'refused':
        refused(said(refusalMessage(outcome.refusal)));
    }
  }

  /**
   * Makes a draft of the e-invoice of the check named, in a tab of its own; the
   * check stays open. Why it was refused goes back to where it was asked for.
   */
  async function draftOfCheck(id: number): Promise<string | undefined> {
    let refusal: string | undefined;
    await read(
      () => draftChecked(id),
      (reason) => {
        refusal = reason;
      },
    );
    return refusal;
  }

  // A window that starts holds no document: the core lets go of what it still
  // holds from a window loaded before, first of all, so that no file counts
  // as open without a tab. A core that cannot be told keeps what it holds.
  void readInTurn(releaseDocuments).catch(() => undefined);
  // Asked once, when the window comes up. Without a file there is nothing to
  // take.
  async function openAtStart(): Promise<void> {
    checks += 1;
    try {
      const opened = await readInTurn(openStartFile);
      if (opened?.kind === 'draft') {
        takeDraft(opened.outcome);
      } else if (opened !== null) {
        takeCheck(opened.outcome);
      }
    } catch (error) {
      // What the file is was not told: the text fits every kind.
      openError = i18n.t('app.openFailed', { detail: String(error) });
    } finally {
      checks -= 1;
      starting = false;
    }
  }
  void openAtStart();

  function openRecent(entry: RecentEntry): void {
    if (entry.kind === 'pdf' || entry.kind === 'draft') {
      void read(() => draftRecent(entry.id));
    } else {
      void check(() => checkRecent(entry.id));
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

  // What an action needs a draft shown for says so while there is none, or
  // the start page covers it.
  const NO_DRAFT = 'app.unavailable.noDraft';
  const NO_DOCUMENT = 'app.unavailable.noDocument';

  /** Whether the draft shown has values marked in a PDF: read off its pages. */
  const hasMarks = $derived(activeDraft?.initial.madeFromInvoice === null);
  /** Whether it was made from an e-invoice, which stands beside it. */
  const ofInvoice = $derived(activeDraft !== undefined && !hasMarks);

  function viewSwitchState(action: ViewSwitch): AppActionState {
    const marks = action === 'markFill' || action === 'markFrame';
    return {
      available: draftShowing && (!marks || hasMarks),
      reason: draftShowing ? 'app.unavailable.noMarks' : NO_DRAFT,
      running: false,
      pressed: viewSwitchOn(action, settings.shown),
    };
  }

  // Whether the system is dark, for the button that leads to the other
  // appearance while the system decides.
  const systemDark = new MediaQuery(SYSTEM_DARK);
  const otherAppearance = $derived(
    OTHER_APPEARANCE[themeOf(settings.shown.appearance, systemDark.current)],
  );

  /** Why nothing can be undone or done again in a draft that is seen. */
  const NOTHING_LEFT = {
    undo: 'app.unavailable.nothingToUndo',
    redo: 'app.unavailable.nothingToRedo',
  } as const;

  /** The button that undoes or does again: usable while there is a change to. */
  function historyState(way: HistoryWay): AppActionState {
    const can = activeDraft?.status?.history[way] ?? false;
    const seen = draftShowing && !startShown;
    return {
      available: seen && can,
      running: false,
      reason: seen ? NOTHING_LEFT[way] : NO_DRAFT,
    };
  }

  /** The button of a standard: on where the draft shown is written to it. */
  function standardState(profile: ProfileKind): AppActionState {
    return {
      available: draftShowing && !startShown,
      reason: NO_DRAFT,
      running: false,
      pressed: draftShowing && activeDraft?.standard === profile,
    };
  }

  /** The button of what stands beside the work, while a check is shown. */
  const DOCUMENT_BUTTON = {
    icon: FileText,
    label: 'check.document.title',
    hint: 'check.document.hint',
  } as const;
  /** The same while a draft made from an e-invoice is. */
  const ORIGINAL_BUTTON = { ...DOCUMENT_BUTTON, hint: 'draft.document.hint' } as const;

  const states: AppActionStates = $derived({
    start: { available: true, running: false },
    open: { available: true, running: reading },
    check: { available: true, running: checking },
    close: { available: workspaceOpen, running: false },
    // The tabs go round once there are two to go between, and not while the
    // start page covers them.
    nextTab: { available: tabs.list.length > 1 && !startShown, running: false },
    previousTab: { available: tabs.list.length > 1 && !startShown, running: false },
    // A draft is saved where it is seen; a check holds nothing to save.
    save: { available: draftShowing && !startShown, running: false, reason: NO_DRAFT },
    saveAs: { available: draftShowing && !startShown, running: false, reason: NO_DRAFT },
    undo: historyState('undo'),
    redo: historyState('redo'),
    // Every draft open is saved, whichever tab is shown, the start page too.
    saveAll: {
      available: tabs.list.some((tab) => tab.kind === 'draft'),
      reason: 'app.unavailable.noneOpen',
      running: savingAll,
    },
    // Exported once it becomes an invoice: until then the form says why not.
    export: {
      available: draftShowing && !startShown && activeDraft?.status?.conversion === 'complete',
      reason: draftShowing && !startShown ? 'app.unavailable.noInvoice' : NO_DRAFT,
      running: false,
    },
    // What stands beside the work: the PDF beside a draft, and by the same
    // button and key the document beside the result of a check. Under the
    // start page neither is seen, so nothing is shown or hidden there.
    togglePdf:
      activeCheck === undefined
        ? {
            available: draftShowing && !startShown,
            reason: NO_DOCUMENT,
            running: false,
            button: ofInvoice ? ORIGINAL_BUTTON : undefined,
            pressed: activeDraft?.pdfShown === true,
            // Shown by its switch, but given way for want of room.
            note:
              activeDraft?.pdfShown === true && !activeDraft.pdfRoom
                ? ofInvoice
                  ? 'draft.document.noRoom'
                  : 'app.pdfNoRoom'
                : undefined,
          }
        : {
            available: !startShown,
            reason: NO_DOCUMENT,
            running: false,
            button: DOCUMENT_BUTTON,
            pressed: activeCheck.documentShown,
            note:
              activeCheck.documentShown && !activeCheck.documentRoom
                ? 'check.document.noRoom'
                : undefined,
          },
    // The switches of the view say what the settings hold, and can be set
    // once there is a view of a PDF to see them in.
    historyBar: viewSwitchState('historyBar'),
    markFill: viewSwitchState('markFill'),
    markFrame: viewSwitchState('markFrame'),
    origins: viewSwitchState('origins'),
    differences: viewSwitchState('differences'),
    // How the whole program is shown can be changed without a draft.
    zoomOut: { available: nextZoom(settings.shown.zoom, false) !== undefined, running: false },
    zoomReset: { available: true, running: false },
    zoomIn: { available: nextZoom(settings.shown.zoom, true) !== undefined, running: false },
    fixedWidth: {
      available: true,
      running: false,
      pressed: viewSwitchOn('fixedWidth', settings.shown),
    },
    otherAppearance: { available: true, running: false, button: otherAppearance.button },
    // The standard is chosen for the draft shown.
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

  /**
   * Keeps the size of the interface by its key, also while the settings are
   * open: what is tried out there stays tried out, and Cancel keeps the size.
   */
  function keepZoom(zoom: number): void {
    settings.keepBeside({ zoom }).catch(() => undefined);
  }

  // The drafts whose changes are asked about, by their identifiers and
  // names; none while nothing is.
  let closeAsked = $state<readonly { key: number; name: string }[]>();
  // What waits for the answer to that question (leave.ts).
  const leaving = new LeaveGuard((keys) => {
    closeAsked =
      keys.length === 0
        ? undefined
        : keys.map((key) => ({
            key,
            name: tabNames.get(key) ?? '',
          }));
  });

  /**
   * Does `then`, which lets go of the drafts named, unless one of them has
   * changes that are not saved: the user is asked first, once for all of
   * them. A draft is shown while it is saved, as a dialog may ask where.
   */
  async function unlessLost(ids: readonly number[], then: () => void): Promise<void> {
    const stakes = ids.flatMap((id) => {
      const part = draftParts[id] ?? undefined;
      return part === undefined
        ? []
        : [
            {
              key: id,
              settle: () => part.settle(),
              changed: () => part.changed(),
              save: async () => {
                showTab(id);
                return part.save(false);
              },
            },
          ];
    });
    await leaving.unlessLost(stakes, then);
  }

  /**
   * Closes the tabs of the documents named; drafts with changes are asked
   * about first, once for all of them. Cancelled, none is closed.
   */
  function closeTabs(ids: readonly number[]): void {
    const closing = tabs.list.filter((tab) => ids.includes(tab.id));
    const drafts = closing.filter((tab) => tab.kind === 'draft').map((tab) => tab.id);
    void unlessLost(drafts, () => {
      dismissNotice();
      for (const tab of closing) {
        if (tab.kind === 'draft') {
          // A file read after waits for the core to let go of this draft.
          const letGo = draftParts[tab.id]?.close();
          if (letGo !== undefined) {
            void readInTurn(() => letGo);
          }
        } else {
          checkParts[tab.id]?.close();
        }
        tabs = closed(tabs, tab.id);
      }
      openError = undefined;
      openNotice = undefined;
    });
  }

  /** Closes the tab of the document named; a draft with changes asks first. */
  function closeTab(id: number): void {
    closeTabs([id]);
  }

  // What each entry of the menu of a tab is called, and the action whose
  // keys it names.
  const TAB_CHOICES: Readonly<Record<TabChoice, { label: MessageKey; action?: AppAction }>> = {
    save: { label: 'app.save', action: 'save' },
    saveAs: { label: 'app.saveAs', action: 'saveAs' },
    close: { label: 'app.close', action: 'close' },
    closeOthers: { label: 'app.closeOtherTabs' },
    closeAll: { label: 'app.closeAllTabs' },
  };

  /** The entries of the menu of the tab of a document. */
  function tabMenuOf(id: number): MenuEntry<TabChoice>[] {
    return tabChoices(tabs, id).map((choice) => {
      const { label, action } = TAB_CHOICES[choice];
      return {
        kind: 'item',
        id: choice,
        label: i18n.t(label),
        keys: action === undefined ? undefined : keysOf(APP_ACTIONS[action], say, MAC_OS),
        disabled: false,
      };
    });
  }

  /** Does what was chosen in the menu of the tab of a document. */
  function chooseInTab(id: number, choice: TabChoice): void {
    switch (choice) {
      case 'save':
      case 'saveAs':
        showTab(id);
        void draftParts[id]?.save(choice === 'saveAs');
        return;
      case 'close':
        closeTab(id);
        return;
      case 'closeOthers':
        closeTabs(tabs.list.filter((tab) => tab.id !== id).map((tab) => tab.id));
        return;
      case 'closeAll':
        closeTabs(tabs.list.map((tab) => tab.id));
    }
  }

  // The parts of the checks, by their identifiers.
  const checkParts: Record<
    number,
    { close: () => void; toggleDocument: () => void } | null | undefined
  > = {};

  /** The identifiers of all drafts open. */
  const draftIds = (): number[] =>
    tabs.list.filter((tab) => tab.kind === 'draft').map((tab) => tab.id);

  // The core keeps the window open while a draft is held and says so: the
  // frame, the system ending the session and quitting all come here. All
  // drafts with changes are asked about at once.
  $effect(() => {
    const stopped = onCloseAsked(() => {
      void unlessLost(draftIds(), () => {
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

  // Each backup taken up opens a tab of its own.
  function recover(entry: BackupEntry): void {
    backups = backups.filter((each) => each.id !== entry.id);
    void read(() => recoverBackup(entry.id));
  }

  function discardLeft(entry: BackupEntry): void {
    backups = backups.filter((each) => each.id !== entry.id);
    discardBackup(entry.id).catch(() => undefined);
  }

  // The state of the draft seen in the status bar; none on the start page
  // or for a check.
  const barStatus = $derived(
    activeDraft !== undefined && !startShown ? activeDraft.status : undefined,
  );

  // The question whether the history is saved with a draft, asked once for
  // all drafts saved together, and what is told the answer.
  let historyQuestionOpen = $state(false);
  let historyOfSeveral = $state(false);
  let answerHistory: ((answer: HistoryAnswer | undefined) => void) | undefined;
  const historyAsking = new AskOnce(async (several: boolean): Promise<boolean | undefined> => {
    historyOfSeveral = several;
    const answer = await new Promise<HistoryAnswer | undefined>((resolve) => {
      answerHistory = resolve;
      historyQuestionOpen = true;
    });
    if (answer?.always === true) {
      keepSetting({ historyInFile: answer.withHistory ? 'always' : 'never' });
    }
    return answer?.withHistory;
  });

  /**
   * Saves every draft open with changes to its draft file, one after the
   * other, in the order of the tabs. It asks once at most, whether their
   * histories are saved with them; cancelled there, no further one is saved.
   * The status bar says what came of it (`savedAllMessage`).
   */
  async function saveAll(): Promise<void> {
    if (savingAll) {
      return;
    }
    savingAll = true;
    const results: SaveAllResult[] = [];
    const drafts = tabs.list.flatMap((tab) => {
      const part = tab.kind === 'draft' ? (draftParts[tab.id] ?? undefined) : undefined;
      return tab.kind !== 'draft' || part === undefined ? [] : [{ tab, part }];
    });
    try {
      // Counted once all that is typed was sent, as it may change a draft. One
      // that cannot be sent is told by the saving.
      for (const { part } of drafts) {
        await part.settle().catch(() => undefined);
      }
      const count = drafts.filter(({ part }) => part.savable()).length;
      await historyAsking.together(count, async () => {
        for (const { tab, part } of drafts) {
          try {
            const result = await part.saveQuietly();
            results.push(result);
            if (result.kind === 'cancelled') {
              break;
            }
          } catch {
            // The name the tab shows is that of its draft file where it has
            // one, as every other name of the notice.
            results.push({ kind: 'failed', name: tab.openName ?? tab.initial.fileName });
          }
        }
      });
    } finally {
      savingAll = false;
    }
    const told = savedAllMessage(
      results,
      (names) => together(i18n.locale, names),
      (key, values) => i18n.t(key, values),
    );
    if (told !== undefined) {
      notify(told);
    }
  }

  // The dialogs of the export.
  let exporting = $state<{ start: (asked: ExportAsked) => void }>();

  /** Asks how the draft shown is to be exported, or says why it cannot be. */
  async function startExport(): Promise<void> {
    const asked = await shownDraft()?.exportAsked();
    if (asked === undefined) {
      notify({ parts: [{ name: 'app.unavailable.noInvoice' }], tone: 'warning' });
      return;
    }
    exporting?.start(asked);
  }

  /** Says that a file was exported, with the way to its folder where a card is shown. */
  function tellExported(name: string): void {
    const done = { name: 'export.done', values: { name } } as const;
    if (!settings.shown.notificationsShown) {
      notify({ parts: [done], tone: 'neutral' });
      return;
    }
    toast.tell({
      text: i18n.t(done.name, done.values),
      action: {
        label: i18n.t('app.reveal'),
        run: () => {
          revealExport().catch(() => {
            notify({ parts: [{ name: 'app.revealFailed' }], tone: 'danger' });
          });
        },
      },
    });
  }

  /**
   * Shows a notice in the status bar for `SAVED_ALL_NOTICE_MS`, as the
   * status bars of desktop programs do, in place of one shown before, and
   * says it to assistive technology (`announce`). The next action, another
   * tab shown and a tab closed take it away at once: it is gone then, not
   * only hidden, and does not come back. A change typed into a draft
   * meanwhile does not: the notice may stand beside it for its few seconds.
   */
  function notify(told: SavedAll): void {
    dismissNotice();
    notice = told;
    announce(noticeText(told));
    noticeTimer = setTimeout(dismissNotice, SAVED_ALL_NOTICE_MS);
  }

  /** The text of a notice, as the status bar shows it and a reader says it. */
  function noticeText(told: SavedAll): string {
    return told.parts.map(said).join(SAVED_ALL_SEPARATOR);
  }

  /** Takes the notice away, and its time with it. */
  function dismissNotice(): void {
    clearTimeout(noticeTimer);
    noticeTimer = undefined;
    notice = undefined;
  }

  let noticeTimer: ReturnType<typeof setTimeout> | undefined;
  // A window let go leaves no notice to come.
  onDestroy(dismissNotice);

  // Another tab shown takes the notice away.
  let noticedTab: number | undefined;
  $effect(() => {
    const shownTab = active?.id;
    if (shownTab !== noticedTab) {
      noticedTab = shownTab;
      dismissNotice();
    }
  });

  // What is told for a moment goes with what it lies over: its button would
  // change a draft out of sight, behind another tab or the start page.
  let toldOver: number | undefined;
  $effect(() => {
    const over = startShown ? undefined : active?.id;
    if (over !== toldOver) {
      toldOver = over;
      toast.dismiss();
    }
  });

  const toAdd = (places: Addition): RibbonChoice => ({ menu: 'add', places });

  // What the menus of the ribbon list: those of the draft shown, nothing
  // while none is, or while the start page stands over it.
  const zoomText = (percent: number): string => i18n.t('app.zoomPercent', { percent });

  // The sizes of the interface, the one now ticked: there without a draft as
  // well.
  const zoomMenu: RibbonMenuContent = $derived({
    label: zoomText(settings.shown.zoom),
    labels: ZOOM_STEPS.map(zoomText),
    entries: zoomChoices(settings.shown.zoom).map((zoom) => ({
      kind: 'item',
      id: { menu: 'zoom', zoom },
      label: zoomText(zoom),
      check: 'radio',
      checked: zoom === settings.shown.zoom,
      disabled: false,
    })),
  });

  const ribbonMenus: RibbonMenus = $derived.by(() => {
    const shown = startShown ? undefined : activeDraft;
    if (shown === undefined) {
      return { ...NO_RIBBON_MENUS, zoom: zoomMenu };
    }
    const { additions } = shown;
    return {
      add:
        additions === undefined
          ? NO_RIBBON_MENUS.add
          : {
              entries: () => mapEntries(additions.entries(), toAdd),
              find: (query) => {
                const { entries, more } = additions.find(query);
                return { entries: mapEntries(entries, toAdd), more };
              },
            },
      taxLaw: {
        label: shown.taxLaw?.label,
        on: shown.taxLaw?.on,
        labels: shown.taxLaw?.labels,
        entries: mapEntries(shown.taxLaw?.entries ?? [], (choice): RibbonChoice => ({
          menu: 'taxLaw',
          choice,
        })),
      },
      zoom: zoomMenu,
    };
  });

  // Does what was chosen in a menu of the ribbon, to the draft shown or to
  // the interface.
  function chooseInRibbon(choice: RibbonChoice): void {
    switch (choice.menu) {
      case 'add':
        void shownDraft()?.add(choice.places);
        return;
      case 'taxLaw':
        shownDraft()?.chooseTaxLaw(choice.choice);
        return;
      case 'zoom':
        keepSetting({ zoom: choice.zoom });
        return;
    }
  }

  // The tone of the status bar: what is worst of the notice and the draft.
  function barTone(status: DraftStatus | undefined): 'neutral' | 'success' | 'warning' | 'danger' {
    const noticed = notice?.tone ?? 'neutral';
    const drafted = status === undefined ? 'neutral' : statusTone(status);
    return noticed === 'danger' || (noticed === 'warning' && drafted !== 'danger')
      ? noticed
      : drafted;
  }

  function act(action: AppAction): void {
    dismissNotice();
    switch (action) {
      case 'start':
        startAsked = true;
        return;
      case 'open':
        void read(draftInvoice);
        return;
      case 'check':
        void check(checkInvoice);
        return;
      case 'save':
        void shownDraft()?.save(false);
        return;
      case 'saveAs':
        void shownDraft()?.save(true);
        return;
      case 'saveAll':
        void saveAll();
        return;
      case 'export':
        void startExport();
        return;
      case 'togglePdf':
        if (activeCheck === undefined) {
          shownDraft()?.togglePdf();
        } else {
          checkParts[activeCheck.id]?.toggleDocument();
        }
        return;
      case 'nextTab':
        showNext(true);
        return;
      case 'previousTab':
        showNext(false);
        return;
      case 'close':
        if (active !== undefined) {
          closeTab(active.id);
        }
        return;
      case 'undo':
        void shownDraft()?.undo();
        return;
      case 'redo':
        void shownDraft()?.redo();
        return;
      case 'standardEn16931':
        shownDraft()?.chooseStandard('en16931');
        return;
      case 'standardXRechnung':
        shownDraft()?.chooseStandard('xrechnung');
        return;
      case 'historyBar':
      case 'markFill':
      case 'markFrame':
      case 'origins':
      case 'differences':
      case 'fixedWidth':
        keepSetting(viewSwitchChange(action, settings.shown));
        return;
      case 'zoomOut':
      case 'zoomIn': {
        const zoom = nextZoom(settings.shown.zoom, action === 'zoomIn');
        if (zoom !== undefined) {
          keepZoom(zoom);
        }
        return;
      }
      case 'zoomReset':
        keepZoom(ZOOM_WHOLE);
        return;
      case 'otherAppearance':
        keepSetting({ appearance: otherAppearance.leadsTo });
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
      menus={ribbonMenus}
      onmenu={chooseInRibbon}
      history={activeDraft?.status?.historyLists}
      onhistory={(way: HistoryWay, choice: HistoryChoice) => {
        void shownDraft()?.chooseInHistory(way, choice);
      }}
      documents={tabs.list.map((tab) => ({
        key: tab.id,
        name: tabNames.get(tab.id) ?? '',
        on: tab.id === tabs.active && !startShown,
        unsaved: tab.kind === 'draft' && tab.unsaved,
      }))}
      ondocument={showTab}
      onclosedocument={closeTab}
      {tabMenuOf}
      ontabmenu={chooseInTab}
      onmovedocument={(key: number, place: number) => {
        tabs = moved(tabs, key, place);
      }}
    />
    <div class="window__work">
      {#if startShown}
        <StartPage
          {states}
          onaction={act}
          recent={recentList}
          error={startError ?? openError}
          back={workspaceOpen ? openName : undefined}
          onback={() => {
            startAsked = false;
          }}
        />
      {/if}
      <!-- The tabs stay loaded under the start page and behind each other, so
           that each looks as it was left when it is shown again; while nothing
           is open, only the notes stand below. -->
      <main
        class="shell"
        {@attach scrollArea('y', { room: 'needed' })}
        class:shell--panes={panesSeen}
        class:desk={panesSeen}
        class:shell--notes={startShown}
        class:shell--hidden={startShown && workspaceOpen}
        tabindex="-1"
        data-focus-target
        bind:this={workspace}
      >
        {#if closeFailure !== undefined || ((openError ?? openNotice) !== undefined && !startShown)}
          <div class="shell__notes">
            {#if closeFailure !== undefined}
              <Note tone="danger" size="body" role="alert">
                {i18n.t('app.quitFailed', { detail: closeFailure })}
              </Note>
            {/if}
            {#if openError !== undefined && !startShown}
              <Note tone="danger" size="body" long role="alert">{openError}</Note>
            {/if}
            {#if openNotice !== undefined && !startShown}
              <Note tone="warning" size="body" role="status">{openNotice}</Note>
            {/if}
          </div>
        {/if}
        <div class="tabs">
          {#each tabs.list as tab (tab.id)}
            <TabPanel label={tabNames.get(tab.id) ?? ''} shown={tab.id === tabs.active}>
              {#if tab.kind === 'draft'}
                <InvoiceDraft
                  bind:this={draftParts[tab.id]}
                  onaskhistory={() => historyAsking.answer()}
                  initial={tab.initial}
                  bind:pdfShown={tab.pdfShown}
                  bind:pdfRoom={tab.pdfRoom}
                  bind:showing={tab.showing}
                  bind:openName={tab.openName}
                  bind:unsaved={tab.unsaved}
                  bind:standard={tab.standard}
                  bind:status={tab.status}
                  bind:additions={tab.additions}
                  bind:taxLaw={tab.taxLaw}
                  covered={startShown || tab.id !== tabs.active}
                />
              {:else}
                <InvoiceCheck
                  bind:this={checkParts[tab.id]}
                  id={tab.id}
                  initial={tab.initial}
                  ondraft={() => draftOfCheck(tab.id)}
                  bind:openName={tab.openName}
                  bind:documentShown={tab.documentShown}
                  bind:documentRoom={tab.documentRoom}
                  covered={startShown || tab.id !== tabs.active}
                />
              {/if}
            </TabPanel>
          {/each}
        </div>
      </main>
      <!-- What is told for a moment lies over the work, between the ribbon and
           the status bar; it covers that part without taking any room. -->
      <ToastHost
        {say}
        visible={settings.shown.notificationsShown}
        place={settings.shown.notificationPlace}
        seconds={settings.shown.notificationSeconds}
      />
    </div>
    <!-- The state of the draft seen: its problems as a menu for each source,
         the standard and tax law, that leads to each, or, where there are
         none, what becomes of it; then what is to say of the tax law. -->
    <!-- What saving all came to stands before what the draft shown says,
         whether a draft is shown or not. -->
    <!-- How many values came from where, at the left end of the bar where
         there are any: they decide nothing, they tell, and each is a menu
         of the sections with such values that leads to their fields. -->
    {#snippet originCounts()}
      {#each barStatus?.origins ?? [] as each (each.origin)}
        <Menu
          label={each.text}
          icon={ORIGIN_MARKS[each.origin].drawing}
          color={ORIGIN_MARKS[each.origin].color}
          size="small"
          hint={i18n.t('app.originsHint')}
          entries={each.entries}
          onchoose={(target: ProblemTarget) => {
            void shownDraft()?.showProblem(target);
          }}
        />
      {/each}
    {/snippet}
    {#if barStatus !== undefined || notice !== undefined}
      {@const status = barStatus}
      <StatusBar
        label={i18n.t('app.statusBar')}
        tone={barTone(status)}
        start={(status?.origins.length ?? 0) > 0 ? originCounts : undefined}
      >
        {#if notice !== undefined}
          <span>{noticeText(notice)}</span>
        {/if}
        {#if status !== undefined}
          {#if status.problems.length > 0}
            {#each status.problems as list (list.source)}
              <Menu
                label={list.label}
                icon={list.wrong ? CircleAlert : TriangleAlert}
                size="small"
                hint={i18n.t('app.problemsHint')}
                entries={list.entries}
                onchoose={(target: ProblemTarget) => {
                  void shownDraft()?.showProblem(target);
                }}
              />
            {/each}
          {:else}
            <span>{status.text}</span>
          {/if}
          <!-- The amounts that differ from what their parts make, after the
               problems: they never stand in the way. -->
          {#if status.hints !== undefined}
            <Menu
              label={status.hints.label}
              icon={Calculator}
              size="small"
              hint={i18n.t('app.hintsHint')}
              entries={status.hints.entries}
              onchoose={(target: ProblemTarget) => {
                void shownDraft()?.showProblem(target);
              }}
            />
          {/if}
          <!-- The values the pages show otherwise come last: an invoice is to
               agree with itself first. -->
          {#if status.pageDifferences !== undefined}
            <Menu
              label={status.pageDifferences.label}
              icon={FileDiff}
              size="small"
              hint={i18n.t('app.pageDifferencesHint')}
              entries={status.pageDifferences.entries}
              onchoose={(target: ProblemTarget) => {
                void shownDraft()?.showProblem(target);
              }}
            />
          {/if}
          {#if status.lawNotice !== undefined}
            <span>{status.lawNotice}</span>
          {/if}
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
  <HoldsInvoiceQuestion
    bind:asked={holdingAsked}
    running={holdingRuns}
    refused={holdingRefused}
    onanswer={(answer: HoldsInvoiceAnswer) => {
      answerHolding?.(answer);
    }}
  />
  <OpenElsewhereQuestion
    bind:asked={elsewhereAsked}
    onanswer={(answer: OpenElsewhereAnswer) => {
      const told = answerElsewhere;
      answerElsewhere = undefined;
      told?.(answer);
    }}
  />
  <SettingsDialog bind:open={settingsOpen} />
  <ExportInvoice bind:this={exporting} onexported={tellExported} />
  <HistoryQuestion
    bind:open={historyQuestionOpen}
    several={historyOfSeveral}
    onanswer={(answer: HistoryAnswer | undefined) => {
      const told = answerHistory;
      answerHistory = undefined;
      told?.(answer);
    }}
  />
  <CloseQuestion
    bind:asked={closeAsked}
    onsave={(keys: readonly number[]) => {
      void historyAsking.together(keys.length, () => leaving.save(keys));
    }}
    onsaverow={(key: number) => {
      void leaving.saveOne(key);
    }}
    ondiscardrow={(key: number) => {
      leaving.discardOne(key);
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
    gap: var(--shell-gap);
    padding: var(--shell-padding);
  }

  .shell__notes {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--shell-gap);
    width: 100%;
  }

  /* The panes of a document keep their edge themselves (TabPanel.svelte); what
     is said above them keeps one of its own. */
  .shell--panes {
    gap: 0;
    padding: 0;
  }

  .shell--panes > .shell__notes {
    box-sizing: border-box;
    padding: var(--shell-draft-notes-padding);
  }

  /* Between the ribbon and the status bar: the start page, the work, and what
     is told over them. */
  .window__work {
    position: relative;
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }

  .window__work > .shell {
    flex: 1;
    min-height: 0;
  }

  /* The tabs lie on each other in one cell, and take the room of the work,
     as the work did before tabs. */
  .tabs {
    display: grid;
    flex: 1 1 auto;
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr);
    width: 100%;
    min-height: 0;
  }

  /* Below the start page the work holds only its notes, if any. */
  .window__work > .shell--notes {
    flex: none;
    padding-block: 0;
  }

  /* Under the start page, the work that is open is kept, but not shown. It
     stands after the rules above, and is as specific, so that it wins. */
  .window__work > .shell--hidden {
    display: none;
  }
</style>
