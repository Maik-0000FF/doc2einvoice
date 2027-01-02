<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The draft of an invoice read from a PDF, in a tab of its own: the window
  // reads the file, the application core finds the values of the invoice on
  // its pages, and the draft it answered is shown here (`initial`).
  //
  // The values are shown place by place, and the user changes them there:
  // types a value, takes over one that was read, removes one, or brings back
  // what was read. The core holds the draft; every change goes to it, and it
  // answers with the whole draft and what keeps it from becoming an invoice
  // for the profile chosen. Where a value cannot stand, because the number is
  // no term or the term does not stand in those groups, nothing can be typed
  // or taken over; what stands there can only be removed.
  //
  // The window shows or hides the PDF with `togglePdf`, and reads `showing`
  // and `pdfShown` to show where these stand.
  import { SvelteMap } from 'svelte/reactivity';
  import { scrollArea } from './base/scroll-area.ts';
  import { type ComponentProps, flushSync, type Snippet, tick, untrack } from 'svelte';

  import { APP_ACTIONS, FORM_ACTIONS, RIBBON_MENUS } from '#lib/app/actions.ts';
  import {
    DEFAULT_SETTINGS,
    PLACE_LABEL,
    SHARE_WHOLE,
    settings,
  } from '#lib/app/settings.svelte.ts';
  import { PROFILE_KEYS } from '#lib/check/summary.ts';
  import { demandedThere, dutiesOf, dutyLines, dutyTexts } from '#lib/draft/duties.ts';
  import { type FieldForm, fieldForm, isFieldRefusal } from '#lib/draft/fields.ts';
  import {
    ALL_PAGES,
    countWith,
    type FilterContext,
    type FormFilter,
    filtersInForce,
    hiddenProblems,
    keeps,
    NO_FILTER,
    type PageChoice,
    VISIBLE_PAGE,
  } from '#lib/draft/filters.ts';
  import {
    type Addition,
    type Additions,
    additionEntries,
    targetOf,
    occurrencesAlong,
    addableIn,
    areaEntries,
  } from '#lib/draft/additions.ts';
  import { additionHits, type HitNames } from '#lib/draft/addition-search.ts';
  import { everySection, findIn, type RowChoice, rowEntries } from '#lib/draft/rows.ts';
  import { iconOf, stepIcon } from '#lib/draft/section-icons.ts';
  import { briefOf, MISSING_NAMED } from '#lib/draft/brief.ts';
  import {
    keepsRead,
    type DeleteQuestion as Question,
    removalNotes,
  } from '#lib/draft/questions.ts';
  import { type ExportAsked, worthALook } from '#lib/draft/export.ts';
  import type {
    OverwriteAnswer,
    OverwriteAsked,
    OverwriteLoss,
  } from '#lib/draft/save-questions.ts';
  import {
    type HistoryChoice,
    type HistoryLists,
    type HistoryWay,
    folderHintKey,
    freeFolderName,
    markerAtKey,
    type StepEntry as ListedStep,
    shortChange,
    STEP_KEYS,
    stepsChanged,
    stepSubject,
  } from '#lib/draft/steps.ts';
  import { filesAt, missingMessage } from '#lib/draft/files.ts';
  import {
    type FormSection,
    GATHERED_GROUPS,
    formSections,
    gathered,
    originSections,
    sectionsHolding,
    pathKey,
    sectionsAlong,
    placesOf,
  } from '#lib/draft/sections.ts';
  import { inTurn } from '#lib/ipc/in-turn.ts';
  import {
    answered,
    candidatesOf,
    commonText,
    failed,
    fieldText,
    keyOf,
    marksOf,
    takeOverOf,
    occurrencesOf,
    originCounts,
    originNamed,
    valueOriginOf,
    groupKey,
    pagesOf,
    placeKey,
    refusedAtField,
    removable,
    withoutProblem,
    withoutRefusals,
    belongsTo,
    CODE_COUNTRIES,
    codesInCountryOrder,
    COMMON_SCHEMES,
    countryOfTerm,
    PROFILE_SCHEMES,
    USUAL_COUNTRY_SCHEMES,
    SCHEME_CODES,
    schemeOf,
    schemeOfTerm,
    type Shown,
    shownOf,
    takes,
    isStatedAlone,
    statedValue,
    wasRead,
    WHOLE_DRAFT,
  } from '#lib/draft/slots.ts';
  import {
    countByTone,
    countMessages,
    type DraftHint,
    type DraftPageDifference,
    type DraftHints,
    type DraftProblem,
    type DraftStatus,
    hintsOf,
    pageDifferencesOf,
    PROBLEM_SOURCE_KEYS,
    PROBLEM_SOURCES,
    type ProblemSource,
    problemsOf,
    type ProblemTarget,
    schemeTone,
    type SourceProblems,
    sourceOf,
    valueTone,
  } from '#lib/draft/problems.ts';
  import {
    adjustmentMessage,
    conversionMessage,
    hintCountMessage,
    pageDifferenceCountMessage,
    pageDifferenceMessage,
    hintText,
    type HintWords,
    representativeMessage,
    taxLawMessage,
    isMissingValue,
    keptMessage,
    FOUND_KEYS,
    lawOfChoice,
    lawToMend,
    taxLawCountry,
    taxLawEntries,
    type TaxLawMenu,
    taxLawName,
    taxLawNames,
    ORIGIN_KEYS,
    ORIGIN_COUNT_KEYS,
    pageNoteMessages,
    occurrenceNumber,
    pageOf,
    placeOf,
    codeListKey,
    DATA_TYPE_KEYS,
    exampleOf,
    codesInOrder,
    isSystemNamedList,
    suggestionsOf,
    namedCodeListOf,
    SYSTEM_NAMED_CODES,
    systemNamedListOf,
    PROBLEM_KEYS,
    problemTone,
    ALL_CODES,
    CLOSED_CODE_LISTS,
    codeListOf,
    embeddedNoteMessages,
    HISTORY_NOTE_TEXT,
    linesOf,
    SAVE_FAILURE_TEXT,
    type SaveAllResult,
    stepFailureMessage,
  } from '#lib/draft/summary.ts';
  import type { Message } from '#lib/file/summary.ts';
  import { joinParts, withoutExtension } from '#lib/i18n/format.ts';
  import { i18n, say } from '#lib/i18n/i18n.svelte.ts';
  import { AMOUNT_PLACES, showNumber } from '#lib/i18n/notation.ts';
  import type { PaneFolded } from '#lib/ipc/bindings/PaneFolded.ts';
  import type { Settings } from '#lib/ipc/bindings/Settings.ts';
  import type { DraftEntry } from '#lib/ipc/bindings/DraftEntry.ts';
  import type { SaveOutcome } from '#lib/ipc/bindings/SaveOutcome.ts';
  import type { DraftSlot } from '#lib/ipc/bindings/DraftSlot.ts';
  import type { LegalDemandView } from '#lib/ipc/bindings/LegalDemandView.ts';
  import type { EntryScheme } from '#lib/ipc/bindings/EntryScheme.ts';
  import type { EditOutcome } from '#lib/ipc/bindings/EditOutcome.ts';
  import type { EditRefusal } from '#lib/ipc/bindings/EditRefusal.ts';
  import type { GroupPlace } from '#lib/ipc/bindings/GroupPlace.ts';
  import type { GroupProblem } from '#lib/ipc/bindings/GroupProblem.ts';
  import type { GroupStep } from '#lib/ipc/bindings/GroupStep.ts';
  import type { PlaceAt } from '#lib/ipc/bindings/PlaceAt.ts';
  import type { MovedView } from '#lib/ipc/bindings/MovedView.ts';
  import type { HistoryView } from '#lib/ipc/bindings/HistoryView.ts';
  import type { StepView } from '#lib/ipc/bindings/StepView.ts';
  import type { InvoiceDraft as InvoiceDraftData } from '#lib/ipc/bindings/InvoiceDraft.ts';
  import type { OriginKind } from '#lib/ipc/bindings/OriginKind.ts';
  import type { TaxLawChoiceView } from '#lib/ipc/bindings/TaxLawChoiceView.ts';
  import type { TaxLawView } from '#lib/ipc/bindings/TaxLawView.ts';
  import type { FoundInView } from '#lib/ipc/bindings/FoundInView.ts';
  import type { ProblemKindView } from '#lib/ipc/bindings/ProblemKindView.ts';
  import type { PageLocation } from '#lib/ipc/bindings/PageLocation.ts';
  import type { ProfileKind } from '#lib/ipc/bindings/ProfileKind.ts';
  import { COUNTRY_LIST, isGroupIdentifier, isNamedCodeList } from '#lib/i18n/translate.ts';
  import {
    closeDraft,
    draftStatedPlace,
    type SaveAsked,
    saveDraft,
  } from '#lib/ipc/draft-invoice.ts';
  import type { SaveFailure } from '#lib/ipc/bindings/SaveFailure.ts';
  import { pageImageUrl } from '#lib/ipc/page-image.ts';
  import { pageText } from '#lib/ipc/page-text.ts';
  import {
    addDraftPlaces,
    discardDraftGroup,
    type DraftPlace,
    removeDraftValue,
    restoreDraftValue,
    setDraftProfile,
    setDraftTaxLaw,
    historyBack,
    historyOn,
    historyClear,
    historyDelete,
    historyDependents,
    historyGroup,
    historyRename,
    historyRenameFolder,
    historyUngroup,
    historyReorder,
    historyRevise,
    historySeek,
    historySuppress,
    historyApply,
    historyTakeAlone,
    setDraftValue,
  } from '#lib/ipc/edit-draft.ts';

  import Check from '@lucide/svelte/icons/check';
  import Calculator from '@lucide/svelte/icons/calculator';
  import CircleAlert from '@lucide/svelte/icons/circle-alert';
  import CodeXml from '@lucide/svelte/icons/code-xml';
  import Ellipsis from '@lucide/svelte/icons/ellipsis';
  import FileDiff from '@lucide/svelte/icons/file-diff';
  import FileSearch from '@lucide/svelte/icons/file-search';
  import Funnel from '@lucide/svelte/icons/funnel';
  import ListChevronsDownUp from '@lucide/svelte/icons/list-chevrons-down-up';
  import ListChevronsUpDown from '@lucide/svelte/icons/list-chevrons-up-down';
  import Search from '@lucide/svelte/icons/search';
  import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
  import FunnelX from '@lucide/svelte/icons/funnel-x';
  import RotateCcw from '@lucide/svelte/icons/rotate-ccw';
  import Trash from '@lucide/svelte/icons/trash';

  import Button from './base/Button.svelte';
  import { announce } from './base/announce.ts';
  import { toast, type ToastMessage } from './base/toast.svelte.ts';
  import OverwriteQuestion from './OverwriteQuestion.svelte';
  import DeleteQuestion from './DeleteQuestion.svelte';
  import { actionOfKey, keysOf, MAC_OS } from './base/actions.ts';
  import { fieldActions } from './base/field-help.ts';
  import { focusWindowPart, whenFocusLeft } from './base/focus.ts';
  import Note from './base/Note.svelte';
  import { DocumentLead, documentLeast, type WayBack } from './document-lead.svelte.ts';
  import type { SplitAxis } from './base/split.ts';
  import type { CheckView } from '#lib/ipc/bindings/CheckView.ts';
  import DocumentPane from './DocumentPane.svelte';
  import UntakenDialog from './UntakenDialog.svelte';
  import { hasUntaken, sourceNote } from '#lib/draft/source-note.ts';
  import PdfView from './base/PdfView.svelte';
  import type { ViewStand } from './base/pdf-view.ts';
  import Select from './base/Select.svelte';
  import Field from './base/Field.svelte';
  import {
    fieldMarks,
    fieldPosition,
    focusFieldAt,
    focusBackInField,
    focusMarkedField,
    showMarkedField,
    nextFieldOf,
    REQUIRED_MARK,
  } from './base/fields.ts';
  import Menu from './base/Menu.svelte';
  import { isDialogOpen } from './base/overlay.ts';
  import type { Fact } from './base/facts.ts';
  import { KEY } from './base/keys.ts';
  import { itemsOf, type MenuEntry, type MenuItem } from './base/menu.ts';
  import FieldArea from './base/FieldArea.svelte';
  import RowSection from './base/RowSection.svelte';
  import { focusRowAt, rowKeys, rowPosition, ROWS_START_OPEN } from './base/rows.ts';
  import SearchField from './base/SearchField.svelte';
  import { focusSection, sectionOpen, setSectionOpen } from './base/sections.svelte.ts';
  import Dock from './base/Dock.svelte';
  import HistoryBar from './base/HistoryBar.svelte';
  import {
    canGroup,
    type HistoryNamed,
    type HistoryStepShown,
    type HistoryTexts,
  } from './base/history-bar.ts';
  import {
    DOCK_EDGES,
    FOLD_ICON,
    type DockAxis,
    type DockedPane,
    type DockEdge,
    type DockPane,
    type DockFold,
  } from './base/dock.ts';
  import PaneHead from './base/PaneHead.svelte';
  import TextField from './base/TextField.svelte';

  let {
    initial,
    pdfShown = $bindable(true),
    pdfRoom = $bindable(true),
    showing = $bindable(false),
    openName = $bindable(),
    unsaved = $bindable(false),
    standard = $bindable(),
    status = $bindable(),
    additions = $bindable(),
    taxLaw = $bindable(),
    covered = false,
    onaskhistory,
  }: {
    /**
     * The draft as the core answered when its file was read: the window
     * reads the file and makes a draft of its own for each, shown in a tab.
     */
    initial: InvoiceDraftData;
    /** The pages are shown beside the form until the user hides them. */
    pdfShown?: boolean;
    /**
     * The window has room for the PDF beside the form; where it has none, the
     * PDF gives way, shown or not.
     */
    pdfRoom?: boolean;
    /**
     * A draft is shown, so there is a PDF to show beside it. A refusal or a
     * failure alone is no draft: its note stands, and nothing else.
     */
    showing?: boolean;
    /**
     * The name of the file whose draft is shown: the draft file it was saved
     * to or opened from, else the PDF it was read from.
     */
    openName?: string | undefined;
    /** The draft shown has changes that are not saved. */
    unsaved?: boolean;
    /**
     * The invoice standard the draft is written to, as the user chose it
     * last, while the core has not answered yet as well; none without a
     * draft. The owner offers the choice (`chooseStandard`).
     */
    standard?: ProfileKind | undefined;
    /**
     * What the status bar says of the draft: the state of the invoice, and
     * its problems as the entries of a menu; none without a draft. A problem
     * chosen there leads to what it concerns (`showProblem`).
     */
    status?: DraftStatus | undefined;
    /**
     * What can be added to the whole invoice now, as the entries of a menu
     * put together when asked for; none where there is no draft. The owner
     * shows the menu and calls `add` with the entry chosen.
     */
    additions?: Additions | undefined;
    /**
     * The tax law of the draft: the name of the law chosen, and the choices
     * as the entries of a menu; none without a draft. The owner shows the
     * menu and calls `chooseTaxLaw` with the entry chosen.
     */
    taxLaw?: TaxLawMenu | undefined;
    /**
     * Something stands over the draft, such as the start page: the draft is
     * not seen, and the keys of its form rest.
     */
    covered?: boolean;
    /**
     * Asks whether the history is saved with the draft; answers undefined
     * where the user cancels. The window asks, so that saving several drafts
     * at once asks once.
     */
    onaskhistory: () => Promise<boolean | undefined>;
  } = $props();
  // The draft as shown; none once it is closed. It starts from what the
  // window read, and follows the answers of the core from then on.
  let shown = $state<Shown | undefined>(untrack(() => shownOf(initial)));
  // Why the draft was not saved the last time; none once it is.
  let saveFailure = $state<SaveFailure>();
  // Where the PDF stands beside the form, its shares of the width and of the
  // height, and which of the two is folded, as the settings hold them; the
  // shares in thousandths there. All of it stays while the PDF is hidden, for
  // when it is shown again.
  const pdfShares = $derived({
    across: settings.shown.pdfWidthShare / SHARE_WHOLE,
    down: settings.shown.pdfHeightShare / SHARE_WHOLE,
  });
  const PDF_HOMES = {
    across: DEFAULT_SETTINGS.pdfWidthShare / SHARE_WHOLE,
    down: DEFAULT_SETTINGS.pdfHeightShare / SHARE_WHOLE,
  } as const;
  /** The setting that keeps the share of the PDF, by the way the panes stand. */
  const SHARE_SETTING = { across: 'pdfWidthShare', down: 'pdfHeightShare' } as const;
  /** The form is the main pane of the dock, the PDF the one beside it. */
  const FOLD_OF_SETTING: Readonly<Record<PaneFolded, DockFold>> = {
    none: 'none',
    form: 'main',
    pdf: 'aside',
  };
  const SETTING_OF_FOLD: Readonly<Record<DockFold, PaneFolded>> = {
    none: 'none',
    main: 'form',
    aside: 'pdf',
  };
  /** The least width and height of the form and of the PDF: the tokens they stand in. */
  const PANE_LEAST = {
    main: { across: 'var(--form-pane-min-width)', down: 'var(--form-pane-min-height)' },
    aside: { across: 'var(--pdf-pane-min-width)', down: 'var(--pdf-pane-min-height)' },
  } as const;

  // What cannot be kept stays shown, and is kept with the next change.
  function keepArrangement(change: Partial<Settings>): void {
    settings.keepNow(change).catch(() => undefined);
  }

  // How the PDF of the draft stood: hidden or given way, it comes back with
  // its zoom and at its place. Its view reads it only as it is put up.
  let pdfStood = $state.raw<{ readonly draft: number; readonly stand: ViewStand }>();
  // Changes go to the core one after the other, so that the last thing the
  // user did is what the core holds at the end.
  const sendInTurn = inTurn();

  const draft = $derived(shown?.draft);
  // Whether the PDF stands open beside the form, as the dock reports it: it
  // stands as a strip where it is folded, and where there is no room for both,
  // as in a small window or where the interface is shown very large; it opens
  // again once there is. A strip shows no page, so none counts as the one shown.
  //
  // | The PDF                                  | Seen   |
  // | ---------------------------------------- | ------ |
  // | hidden                                   | no     |
  // | shown, open                              | yes    |
  // | shown, folded or as a strip for want of  | no     |
  // | room                                     |        |
  let pdfOpen = $state(true);
  const pdfSeen = $derived(pdfShown && pdfOpen);
  // What the reader left out of the pages; it left nothing out of an e-invoice,
  // whose pages are only shown.
  const notes = $derived(
    draft?.madeFromInvoice === null ? pageNoteMessages(draft.pages.map((page) => page.notes)) : [],
  );
  const draftId = $derived(draft?.id ?? 0);
  // The places of the draft the user points at and edits, by their keys: the
  // view of the PDF marks where their values stand.
  let pointedKey = $state<string>();
  let focusedKey = $state<string>();
  // The frame stays while the user looks into the PDF beside the field: the
  // focus going from a field into the view keeps it, and leaving the view
  // again takes it away unless a field took the focus.
  let pdfPane = $state<HTMLElement | null>();
  let placeFocused = false;

  // The key of the field last reported as holding the focus: moving within
  // it reports nothing.
  let fieldFocused = $state<string>();
  // The section worked in last, by the groups it stands in: that of the
  // field or of the heading that held the focus last, none before any did.
  // It stays when the focus leaves the form, so that the menu that adds to
  // it, which stands outside the form, still knows it.
  let worksIn = $state<readonly GroupStep[]>();
  let formPane = $state<HTMLElement>();
  // The place of the form and the PDF, which opens either where it is folded.
  let dock = $state<{ open: (pane: DockPane) => void }>();

  function focusField(slot: DraftSlot): void {
    const key = keyOf(slot);
    if (slot.settable) {
      worksIn = slot.path;
    }
    if (key !== fieldFocused) {
      fieldFocused = key;
      focusPlace(slot, null);
    }
  }

  function leaveFields(movedTo: Element | null): void {
    fieldFocused = undefined;
    focusPlace(undefined, movedTo);
  }

  function focusPlace(slot: DraftSlot | undefined, movedTo: Element | null): void {
    placeFocused = slot !== undefined;
    if (slot === undefined && movedTo !== null && pdfPane?.contains(movedTo) === true) {
      return;
    }
    focusedKey = slot === undefined ? undefined : keyOf(slot);
  }

  function leavePdf(event: FocusEvent): void {
    const next = event.relatedTarget;
    if (next instanceof Node && pdfPane?.contains(next) === true) {
      return;
    }
    // A field the focus goes to reports itself meanwhile; a switch to another
    // window keeps the frame for the return.
    whenFocusLeft(
      () => pdfPane ?? undefined,
      () => {
        if (!placeFocused) {
          focusedKey = undefined;
        }
      },
    );
  }
  const marksAt = (key: string | undefined): PageLocation[] => {
    const row = key === undefined ? undefined : draft?.slots.find((slot) => keyOf(slot) === key);
    return row === undefined ? [] : marksOf(row);
  };

  // The row of the form the pointer is on, by its key, and the folded row
  // that has the focus: they mark in the PDF every value read within them,
  // their rows within included, as a field marks its own.
  let pointedRow = $state<string>();
  let focusedRow = $state<string>();
  // The folded row with the focus as the view of the PDF names what it
  // frames, so that it brings the first of them into sight as a field does;
  // apart from the keys of the places.
  const focusedRowKey = $derived(focusedRow === undefined ? undefined : `row ${focusedRow}`);

  // | The row                          | Marks                                 |
  // | -------------------------------- | ------------------------------------- |
  // | holds values read, at any depth  | each of them, in the order of the form |
  // | holds only values typed or       | none: they are not on the page        |
  // | worked out                       |                                       |
  // | is not in the draft (any more)   | none                                  |
  // | open, with the focus             | none: its fields mark their own       |
  function rowMarks(key: string | undefined, folded = false): PageLocation[] {
    const row =
      key === undefined
        ? undefined
        : everySection(formSections(draft?.slots ?? [])).find((each) => sectionKey(each) === key);
    if (row === undefined || (folded && rowOpen(row))) {
      return [];
    }
    return placesOf(row).flatMap(marksOf);
  }
  const wholeProblem = $derived(shown?.problems.get(WHOLE_DRAFT));

  // The problems of the draft as the menus of the status bar, one for each
  // source that asks for any, named with how many values it still lacks and
  // how many are wrong: a field named with where it stands, a group as its
  // note named it.
  const draftProblems = $derived(problemsOf(draft));
  const problemLists: readonly SourceProblems[] = $derived(
    PROBLEM_SOURCES.flatMap((source): SourceProblems[] => {
      const own = draftProblems.filter((each) => sourceOf(each.problem) === source);
      if (own.length === 0) {
        return [];
      }
      const { lacking, wrong } = countByTone(own);
      return [
        {
          source,
          label: sourceCount(source, lacking, wrong),
          entries: problemEntries(own),
          wrong: wrong > 0,
        },
      ];
    }),
  );

  // A field as an entry of the menus of the status bar names it: its term,
  // and where it stands, such as its line.
  function fieldNameOf(slot: DraftSlot): string {
    return [nameOf(slot), placeOf(slot, placeNameOf)].filter((part) => part !== '').join(', ');
  }

  // The menu of an origin in the status bar: a submenu for each section
  // with values of that origin, named as its heading and counting them, its
  // entries leading to their fields as those of the problems do.
  function originEntries(of: InvoiceDraftData, origin: OriginKind): MenuEntry<ProblemTarget>[] {
    return originSections(of.slots, origin).map(({ section, slots }) => ({
      kind: 'submenu',
      label: sectionTitle(section),
      count: String(slots.length),
      items: slots.map((slot) => ({
        kind: 'item',
        id: { kind: 'field', key: keyOf(slot) },
        label: fieldNameOf(slot),
        disabled: false,
      })),
    }));
  }

  // How the parts of a recalculation are said: amounts and other numbers in
  // the notation of the user, a VAT category by its name and its code.
  const hintWords: HintWords = $derived({
    amount: (value: string) => showNumber(value, i18n.notation, AMOUNT_PLACES),
    number: (value: string) => showNumber(value, i18n.notation),
    say: messageText,
    category: (code: string) => {
      const name = i18n.codeName('vatCategory', code);
      return name === undefined ? code : `${name} (${code})`;
    },
  });

  // The hints of the draft as the menu of the status bar, after its
  // problems: named with their count, each entry short, the field with
  // what it was recalculated as and what it holds. None while the user
  // hides the differences.
  const draftHints = $derived(settings.shown.differencesShown ? hintsOf(draft) : []);
  const hintList: DraftHints | undefined = $derived(
    draftHints.length === 0
      ? undefined
      : {
          label: messageText(hintCountMessage(draftHints.length)),
          entries: draftHints.map(hintItem),
        },
  );

  // A hint as an entry of the menu of the status bar.
  function hintItem(each: DraftHint): MenuItem<ProblemTarget> {
    return {
      kind: 'item',
      id: each.target,
      label: i18n.t('draft.difference.short', {
        field: fieldNameOf(each.slot),
        found: hintWords.amount(each.hint.calculated),
        written: hintWords.amount(each.hint.written),
      }),
      icon: Calculator,
      disabled: false,
    };
  }

  // The values the pages show otherwise than the e-invoice, as a menu of its
  // own after the hints: none while the user hides the differences.
  const pageDifferences = $derived(settings.shown.differencesShown ? pageDifferencesOf(draft) : []);
  const pageDifferenceList: DraftHints | undefined = $derived(
    pageDifferences.length === 0
      ? undefined
      : {
          label: messageText(pageDifferenceCountMessage(pageDifferences.length)),
          entries: pageDifferences.map(pageDifferenceItem),
        },
  );

  function pageDifferenceItem({
    target,
    slot,
    difference,
  }: DraftPageDifference): MenuItem<ProblemTarget> {
    const { show } = formOf(slot);
    return {
      kind: 'item',
      id: target,
      label: i18n.t('draft.difference.short', {
        field: fieldNameOf(slot),
        found: show(difference.printed),
        written: show(difference.stated),
      }),
      icon: FileDiff,
      disabled: false,
    };
  }

  // The problems of a source as the entries of its menu in the status bar, as
  // the menus of the origins part them: a submenu for each section with
  // problems, named as its heading and counting them, whose entries name the
  // field alone with the kind of its problem on the right; a problem of a
  // group after them, named by its group. What the menu lists its hint says
  // (`app.problemsHint`), not every entry.
  //
  // | Problems                                 | Entries                       |
  // | ---------------------------------------- | ----------------------------- |
  // | of fields in two sections                | two submenus, in the order of |
  // |                                          | the form                      |
  // | two of one field                         | two entries of its section    |
  // | of a group                               | an entry after the submenus   |
  function problemEntries(own: readonly DraftProblem[]): MenuEntry<ProblemTarget>[] {
    // The problems of a place, in the order the place has them.
    const atField = (slot: DraftSlot): DraftProblem[] =>
      own.filter((each) => 'slot' in each && keyOf(each.slot) === keyOf(slot));
    const sections = sectionsHolding(draft?.slots ?? [], (slot) => atField(slot).length > 0);
    const submenus = sections.map(({ section, slots }): MenuEntry<ProblemTarget> => {
      const items = slots.flatMap((slot) => atField(slot).map(problemItem));
      return {
        kind: 'submenu',
        label: sectionTitle(section),
        count: String(items.length),
        items,
      };
    });
    const groups = own.filter((each) => !('slot' in each)).map(problemItem);
    return [...submenus, ...groups];
  }

  // A problem as an entry of the menu of the status bar: the field or the
  // group it concerns, and the kind of problem shortly on the right.
  function problemItem(each: DraftProblem): MenuItem<ProblemTarget> {
    const missing = problemTone(each.problem) === 'warning';
    return {
      kind: 'item',
      id: each.target,
      label: 'slot' in each ? fieldNameOf(each.slot) : groupNameAt(each.group),
      note: i18n.t(missing ? 'draft.problemKind.missing' : 'draft.problemKind.invalid'),
      icon: missing ? TriangleAlert : CircleAlert,
      disabled: false,
    };
  }

  // A choice of the whole draft the core has not answered yet, such as the
  // profile or the tax law. It is shown at once: a choice that waited for its
  // answer would jump back to the old one meanwhile. The control stays
  // usable, so the focus stays in it.
  //
  // | What happens                              | The choice shown                 |
  // | ----------------------------------------- | -------------------------------- |
  // | a value is chosen                         | the chosen one, at once          |
  // | the core answers with the draft           | that of the draft                |
  // | the core refuses, or cannot be reached    | that of the draft: the old one   |
  // | a second is chosen before the first is answered | the second, until its own answer |
  // | another draft is read meanwhile           | that of the new draft (`forget`) |
  //
  // Only the control of the choice shows it at once. What follows from the
  // choice, such as the problems in the status bar, is the answer of the
  // core and follows with it: decided, as its wait is short and the status
  // bar would else count what no one has checked.
  class Unanswered<Value> {
    value = $state<Value>();
    // Counts the choices, so that the answer to an earlier one does not end
    // the showing of a later one.
    #choices = 0;

    async choose(value: Value, send: () => Promise<unknown>): Promise<void> {
      this.#choices += 1;
      const choice = this.#choices;
      this.value = value;
      await send();
      if (choice === this.#choices) {
        this.value = undefined;
      }
    }

    forget(): void {
      this.value = undefined;
    }
  }
  const profileChosen = new Unanswered<ProfileKind>();
  const taxLawChosen = new Unanswered<TaxLawChoiceView>();

  // The form by the groups of the standard, built from the paths of the
  // places; the sections of groups follow those of the invoice itself.
  // What belongs to one draft only, which a new draft starts without: the
  // filters of the form, the page the view of the PDF rests on (for the
  // filter that follows it), the places pointed at and edited, whose keys
  // would mark the places of the same name in the next draft, and a profile
  // chosen for the draft before, and the schemes chosen at places that held
  // no value yet.
  let filter = $state<FormFilter>(NO_FILTER);
  // The scheme chosen for a place that holds no value yet, by its key, until
  // it is sent with the first value typed there. Where a value stands,
  // choosing a scheme sends it at once and keeps nothing here, so that the
  // scheme the core holds is the one shown and sent from then on.
  const schemesChosen = new SvelteMap<string, EntryScheme>();
  let visiblePage = $state<number>();
  let stateOf = untrack(() => draftId);
  $effect.pre(() => {
    if (draftId === stateOf) {
      return;
    }
    stateOf = draftId;
    filter = NO_FILTER;
    visiblePage = undefined;
    pointedKey = undefined;
    pointedRow = undefined;
    focusedRow = undefined;
    stepPointed = undefined;
    focusedKey = undefined;
    fieldFocused = undefined;
    placeFocused = false;
    profileChosen.forget();
    taxLawChosen.forget();
    worksIn = undefined;
    asked = undefined;
    redrawn.clear();
    told = undefined;
    schemesChosen.clear();
  });
  const filterContext: FilterContext = $derived({
    visiblePage: pdfSeen ? visiblePage : undefined,
    hasProblem: (slot: DraftSlot) =>
      slot.problems.length > 0 || shown?.problems.has(keyOf(slot)) === true,
  });
  // A field led to, by a problem of the status bar or by undoing, drawn
  // whatever the filters say until it has the focus: from then on it stays
  // as the field being edited does.
  let fieldChosen = $state<string>();
  // The places shown: those the filters keep, and the one being edited,
  // which stays until the focus leaves it, so that typing never loses it.
  const shownSlots = $derived(
    draft === undefined
      ? []
      : draft.slots.filter(
          (slot) =>
            keyOf(slot) === fieldFocused ||
            keyOf(slot) === fieldChosen ||
            keeps(slot, filter, filterContext),
        ),
  );
  // The filters as they act: the page shown in the PDF counts for nothing
  // while the PDF is hidden, so it neither shows as ticked nor counts.
  const acting: FormFilter = $derived(
    filter.page.kind === 'visible' && !pdfSeen ? { ...filter, page: ALL_PAGES } : filter,
  );
  // Whether a field of the draft demands a value: only then the legend of
  // its asterisk stands at the lower edge of the form, whatever a filter or
  // a search shows.
  const anyRequired = $derived(
    draft?.slots.some((slot) => slot.requirement === 'required') === true,
  );
  const sections = $derived(
    draft === undefined
      ? undefined
      : gathered(formSections(shownSlots, filtersInForce(acting) > 0)),
  );
  // The field being edited is shown whatever the filters say: it is not
  // hidden, so its problem is not counted as hidden either.
  const problemsHidden = $derived(
    draft === undefined
      ? 0
      : hiddenProblems(
          draft.slots.filter((slot) => keyOf(slot) !== fieldFocused),
          acting,
          filterContext,
        ),
  );

  // What the draft says of the e-invoice it was made from, and the list of what
  // it does not hold of that.
  const invoiceSource = $derived(draft?.madeFromInvoice ?? undefined);
  const madeOf = $derived(
    invoiceSource === undefined
      ? undefined
      : sourceNote(invoiceSource, {
          together: (names) => i18n.together(names),
          more: (count) => i18n.t('draft.source.moreNames', { count }),
        }),
  );
  let untakenDialog = $state<{ show: () => void }>();
  let detailsButton = $state<{ focus: () => void } | null>();

  // The e-invoice beside the draft made from it, in place of the PDF alone: what
  // leads to a place in it and back, and how its views stood.
  const lead = new DocumentLead({
    id: () => draftId,
    open: async () => {
      pdfShown = true;
      await tick();
      dock?.open('aside');
    },
  });

  /**
   * Leads back from there, once: used, the way is gone, so that Escape does not
   * bring the list or the field up again and again.
   */
  async function leadBack(): Promise<void> {
    const { back } = lead;
    lead.forget();
    // In a narrow window the form gave way to the document.
    dock?.open('main');
    await tick();
    back?.go();
  }

  // The way back to the list made last, as long as there is a list: with the note
  // of the e-invoice gone, as once its last missing file is exported, the button
  // would lead nowhere.
  let listWay = $state.raw<WayBack>();
  $effect(() => {
    if (madeOf === undefined && listWay !== undefined && lead.back === listWay) {
      lead.forget();
    }
  });

  /** The way back to the list of what the draft does not hold, at a row. */
  function toList(toRow: () => void): WayBack {
    listWay = {
      label: 'draft.document.back',
      hint: 'draft.document.backHint',
      go: () => {
        // The button that led back is gone, and with it the focus where it had
        // it: the list gives the focus back to what had it as it opened, so it
        // goes to the button that opens the list.
        const focus = document.activeElement;
        if (focus === null || focus === document.body || focus.closest('[inert]') !== null) {
          detailsButton?.focus();
        }
        toRow();
      },
    };
    return listWay;
  }

  /** The way back to a field that is left for the e-invoice. */
  function toField(slot: DraftSlot): WayBack {
    const key = keyOf(slot);
    const position = fieldPosition(formPane, key);
    return {
      label: 'draft.document.backToField',
      hint: 'draft.document.backToFieldHint',
      go: () => void returnToField(key, position),
    };
  }

  /** Leads from a field to where the e-invoice states a value read there. */
  function showInXml(slot: DraftSlot, value: number): void {
    const place = { draft: draftId, term: slot.number, within: occurrencesOf(slot) };
    void lead.show(draftStatedPlace(place, value), toField(slot));
  }

  // Gives the focus back to a field that was left for the e-invoice, which stood
  // at a position of the form.
  //
  // | The field meanwhile                     | Done                             |
  // | --------------------------------------- | -------------------------------- |
  // | is drawn                                | the focus in it, or on its       |
  // |                                         | button where it takes no value;  |
  // |                                         | a search stays                   |
  // | is hidden by a filter                   | shown all the same, as one a     |
  // |                                         | problem leads to                 |
  // | stands in a folded row, or a search     | the rows opened, the search      |
  // | hides it                                | given up                         |
  // | is gone, as one of a line deleted       | the focus in the field now at    |
  // |                                         | its place, as after deleting     |
  async function returnToField(key: string, position: number): Promise<void> {
    fieldChosen = key;
    await tick();
    const drawn = focusBackInField(formPane, key);
    const found = drawn || ((await reveal(key)) && focusBackInField(formPane, key));
    fieldChosen = undefined;
    if (!found && !focusFieldAt(formPane, position)) {
      focusWindowPart(formPane);
    }
  }

  let documentPagesStood = $state.raw<ViewStand>();
  let documentBothStood = $state<SplitAxis>();
  /** The least room of the form and of that pane. */
  const leastBeside = $derived({
    main: PANE_LEAST.main,
    aside: documentLeast(draft?.pdf !== 'none'),
  });

  /** What a choice of the filter list is: a page, a filter to switch, or all off. */
  type FilterChoice = PageChoice | 'problems' | 'required' | 'changed' | 'reset';

  function countOf(choice: Partial<FormFilter>): string {
    return String(countWith(draft?.slots ?? [], filter, choice, filterContext));
  }

  // The list of the filter button: the pages as one choice, where values stand
  // on any, the filters to tick, and one entry that sets them all off.
  const pageEntries: readonly MenuEntry<FilterChoice>[] = $derived([
    {
      kind: 'group',
      label: i18n.t('draft.filter.page'),
      items: [
        {
          kind: 'item',
          id: ALL_PAGES,
          label: i18n.t('draft.filter.allPages'),
          disabled: false,
          check: 'radio',
          checked: acting.page.kind === 'all',
          count: countOf({ page: ALL_PAGES }),
        },
        {
          kind: 'item',
          id: VISIBLE_PAGE,
          label: i18n.t('draft.filter.visiblePage'),
          disabled: !pdfSeen,
          check: 'radio',
          checked: acting.page.kind === 'visible',
          count: pdfSeen ? countOf({ page: VISIBLE_PAGE }) : undefined,
        },
        ...(draft?.pages ?? []).map((_page, index) => ({
          kind: 'item' as const,
          id: { kind: 'page' as const, page: index },
          label: i18n.t('draft.filter.onePage', { page: occurrenceNumber(index) }),
          disabled: false,
          check: 'radio' as const,
          checked: acting.page.kind === 'page' && acting.page.page === index,
          count: countOf({ page: { kind: 'page', page: index } }),
        })),
      ],
    },
    { kind: 'separator' },
  ]);
  const filterEntries: readonly MenuEntry<FilterChoice>[] = $derived([
    // The values of an e-invoice stand on no page, whatever PDF is beside them.
    ...(draft?.madeFromInvoice === null ? pageEntries : []),
    {
      kind: 'item',
      id: 'problems',
      label: i18n.t('draft.filter.problems'),
      disabled: false,
      check: 'box',
      checked: filter.problems,
      count: countOf({ problems: !filter.problems }),
    },
    {
      kind: 'item',
      id: 'required',
      label: i18n.t('draft.filter.required'),
      disabled: false,
      check: 'box',
      checked: filter.required,
      count: countOf({ required: !filter.required }),
    },
    {
      kind: 'item',
      id: 'changed',
      label: i18n.t('draft.filter.changed'),
      disabled: false,
      check: 'box',
      checked: filter.changed,
      count: countOf({ changed: !filter.changed }),
    },
    { kind: 'separator' },
    {
      kind: 'item',
      id: 'reset',
      label: i18n.t('draft.filter.reset'),
      icon: FunnelX,
      disabled: filtersInForce(acting) === 0,
    },
  ]);

  // The list of the filters, to open it by its key.
  let filterMenu = $state<{ openMenu: () => void }>();

  // The name of the filter button, and its hint with the keys that open it.
  const filterHint = $derived({
    text: i18n.t('draft.filter.button'),
    keys: keysOf(FORM_ACTIONS.filter, say, MAC_OS),
  });

  // What a key of the window does in the form.
  //
  // | Key           | The form                                | Done               |
  // | ------------- | --------------------------------------- | ------------------ |
  // | Ctrl+Shift+L  | shows fields, also folded               | the form opened,   |
  // |               |                                         | the filters opened |
  // | Ctrl+F        | what is beside it shown, the pointer or | the search of that |
  // |               | the focus on it                         | opened             |
  // | Ctrl+F        | shows fields, also folded               | the form opened,   |
  // |               |                                         | the search opened, |
  // |               |                                         | the focus in it    |
  // | Ctrl+F        | as below                                | nothing            |
  // | Ctrl+Shift+L  | no draft, or one nothing was found in   | nothing            |
  // | Ctrl+Shift+L  | covered, as by the start page           | nothing            |
  // | Ctrl+Shift+L  | a dialog is open                        | nothing            |
  // | Escape        | in the e-invoice beside it, which was   | led back to where  |
  // |               | led to                                  | that was from      |
  // | any other     | any                                     | nothing            |
  function onkeydown(event: KeyboardEvent): void {
    // A key a part took already, as the view of the PDF its own Ctrl and F.
    if (covered || event.defaultPrevented || isDialogOpen()) {
      return;
    }
    const action = actionOfKey(FORM_ACTIONS, event);
    if (action === 'filter' && filterMenu !== undefined) {
      event.preventDefault();
      void openFilters();
    } else if (action === 'search' && besideAsked()) {
      event.preventDefault();
      void (invoiceSource === undefined ? pdfView?.openSearch() : lead.search(true));
    } else if (action === 'search' && (draft?.slots.length ?? 0) > 0) {
      event.preventDefault();
      void openSearch();
    } else if (
      event.key === KEY.Escape &&
      lead.back !== undefined &&
      lead.pane?.holds(event.target) === true
    ) {
      event.preventDefault();
      void leadBack();
    }
  }

  // Whether Ctrl and F is meant for what stands beside the form: the PDF, or
  // the e-invoice the draft was made from.
  //
  // | It shown, the focus                  | Ctrl and F searches          |
  // | ------------------------------------ | ---------------------------- |
  // | in it                                | it                           |
  // | in the form                          | the form, wherever the pointer is |
  // | elsewhere, the pointer on it         | it                           |
  // | elsewhere, the pointer elsewhere     | the form                     |
  // | it hidden                            | the form                     |
  function besideAsked(): boolean {
    const view = invoiceSource === undefined ? pdfView : lead.pane;
    if (view === undefined || view === null || pdfPane === undefined || pdfPane === null) {
      return false;
    }
    const focus = document.activeElement;
    if (pdfPane.contains(focus)) {
      return true;
    }
    return formPane?.contains(focus) !== true && pdfPane.matches(':hover');
  }

  // Opens the list of the filters, the form opened first where it is folded,
  // so that the list stands where it is seen.
  async function openFilters(): Promise<void> {
    showForm();
    await tick();
    filterMenu?.openMenu();
  }

  function chooseFilter(choice: FilterChoice): void {
    if (typeof choice !== 'string') {
      filter = { ...filter, page: choice };
      return;
    }
    switch (choice) {
      case 'problems':
        filter = { ...filter, problems: !filter.problems };
        return;
      case 'required':
        filter = { ...filter, required: !filter.required };
        return;
      case 'changed':
        filter = { ...filter, changed: !filter.changed };
        return;
      case 'reset':
        filter = NO_FILTER;
    }
  }
  /** The level of the headings of the sections of the invoice: below the title of the page. */
  const SECTION_LEVEL = 3;
  // The term a line is named by in its row: the name of its item.
  const LINE_NAMED_BY = 'BT-153';
  /** What finds a dialog that is closed, among the elements around one in it. */
  const CLOSED_DIALOG = 'dialog:not([open])';
  /** What stands between two values of one field, where they are listed. */
  const VALUES_TOGETHER = ', ';

  function originShownAt(slot: DraftSlot): boolean {
    return slot.entries.some((entry) => originNamed(entry.origin, settings.shown.originsShown));
  }

  // Where the value of a place came from, and on which pages it stands,
  // said small beside its name; nothing where it holds no value. That one is
  // missing its note below says (`missingShown`), and that a field was
  // emptied, added or removed is no origin of a value: an emptied field is
  // kept as added, which said "added" here though nothing was. Nor where
  // the origins are hidden, unless a value there is always named
  // (`originNamed`).
  function metaOf(slot: DraftSlot): string | undefined {
    if (!originShownAt(slot)) {
      return undefined;
    }
    const origin = originText(slot);
    const pages = pagesOf(slot);
    if (pages === '') {
      return origin === '' ? undefined : origin;
    }
    return i18n.t('draft.field.meta', { origin, pages });
  }

  // What a section is remembered by, opened or closed: its path within this
  // draft, so that a section closed in one draft opens again in the next.
  function sectionKey(section: FormSection): string {
    return keyAt(section.key);
  }

  function keyAt(key: string): string {
    return `${String(draftId)}/${key}`;
  }

  // The heading of a section: the name of its group, with the number of its
  // occurrence where it repeats, counted as everywhere else.
  //
  // | Section                              | Heading                         |
  // | ------------------------------------ | ------------------------------- |
  // | the invoice                          | its name                        |
  // | a group, once                        | the name of the group           |
  // | an occurrence                        | the name with its number        |
  // | the row of the lines (`gathered`)    | the name of the lines           |
  // | a line with a name of its item       | its number and that name        |
  // | a line without                       | its number, saying it has none  |
  function sectionTitle(section: FormSection): string {
    const step = section.step;
    if (section.gathers === true) {
      return i18n.t('draft.section.lines');
    }
    if (step?.index == null || !GATHERED_GROUPS.includes(step.groupIdentifier)) {
      return titleOf(step);
    }
    const item = itemOf(section);
    const number = occurrenceNumber(step.index);
    return item === undefined
      ? i18n.t('draft.section.lineUnnamed', { number })
      : i18n.t('draft.section.line', { number, item });
  }

  // The name of the item of a line, as its row is named by it; none where
  // it has none. It is looked for among all places of the draft, not those
  // a filter leaves the row: the line keeps its name under any filter.
  function itemOf(section: FormSection): string | undefined {
    const [line] = section.path;
    const item = draft?.slots.find(
      (slot) =>
        slot.term?.identifier === LINE_NAMED_BY &&
        slot.entries[0]?.text.trim() &&
        slot.path[0]?.group === line?.group &&
        slot.path[0]?.index === line?.index &&
        slot.path[0]?.id === line?.id,
    );
    return item === undefined ? undefined : shownText(item);
  }

  // The name a row is found by from its first letter, where its title begins
  // with a number: the item of a line, else the name of its group.
  function typedAsOf(section: FormSection): string | undefined {
    if (section.step === undefined || section.gathers === true) {
      return undefined;
    }
    return (
      (GATHERED_GROUPS.includes(section.step.groupIdentifier) ? itemOf(section) : undefined) ??
      i18n.groupName(section.step.groupIdentifier)
    );
  }

  function titleOf(step: GroupStep | undefined): string {
    if (step === undefined) {
      return i18n.t('draft.section.invoice');
    }
    const name = i18n.groupName(step.groupIdentifier);
    return step.index === null ? name : countedName(name, step.index);
  }

  // The name of a group with the number of one of its occurrences, put
  // together as the language shown does: where a number behind the name would
  // read as one of its last word, it stands before it.
  function countedName(group: string, index: number): string {
    return i18n.t('draft.section.counted', { group, number: occurrenceNumber(index) });
  }

  // A name with the identifier of the standard behind it.
  function identifiedName(name: string, identifier: string): string {
    return i18n.t('draft.field.identified', { name, identifier });
  }

  // What is added to: the section worked in last while the draft still has
  // it, else the invoice itself (`targetOf`).
  const addsTo = $derived(targetOf(worksIn, draft?.slots ?? []));

  // The section that is added to is marked, by its key, once the user chose
  // one: a draft just read shows no frame, though the invoice is added to.
  const addsToKey = $derived(worksIn === undefined ? undefined : pathKey(addsTo));

  // What the form is searched for. The search opens the rows that hold a hit
  // and closes the others while it lasts, and marks the hits; which fields
  // there are is the filters' to say alone. What the user opened and closed
  // stays as it was, and is seen again once the query is gone.
  //
  // | The query                          | Rows open                          |
  // | ---------------------------------- | ---------------------------------- |
  // | none                               | those the user left open           |
  // | found in the name of a field       | the rows it stands in              |
  // | found in its identifier            | the same                           |
  // | found in the name of a section     | it and the rows it stands in       |
  // | found nowhere                      | none                               |
  //
  // While a filter is in force and nothing is searched for, every row is
  // open: what the filter leaves is what is looked for.
  // What the user opens and closes while the rows are narrowed, by a search
  // or a filter, holds until what narrows them changes, and is not kept.
  let query = $state('');
  const searched = $derived(query.trim() !== '');
  const narrowed = $derived(searched || filtersInForce(acting) > 0);
  const narrowing = $derived(JSON.stringify([draftId, query.trim(), acting]));
  const turnedMeanwhile = new SvelteMap<string, boolean>();
  let narrowedBy = untrack(() => narrowing);
  $effect.pre(() => {
    if (narrowing === narrowedBy) {
      return;
    }
    narrowedBy = narrowing;
    untrack(() => {
      turnedMeanwhile.clear();
    });
  });

  function rowOpen(section: FormSection): boolean {
    const key = sectionKey(section);
    if (!narrowed) {
      return sectionOpen(key, ROWS_START_OPEN);
    }
    return turnedMeanwhile.get(key) ?? (searched ? hitsIn(section) > 0 : true);
  }

  function setRowOpen(key: string, open: boolean): void {
    if (narrowed) {
      turnedMeanwhile.set(key, open);
    } else {
      setSectionOpen(key, open);
    }
  }

  // Opens or closes a row as the user does, by the pointer or by a key: the
  // rows within it go with it, so that a group opened shows all it holds.
  // Each of them still opens and closes by itself.
  // The row of the lines (`gathered`) turns alone: opened, it shows the
  // lines closed, not every field of every line.
  function turnRow(key: string, open: boolean): void {
    const row = everySection(sections ?? []).find((each) => sectionKey(each) === key);
    const turned = row?.gathers === true ? [row] : everySection(row === undefined ? [] : [row]);
    for (const section of turned) {
      setRowOpen(sectionKey(section), open);
    }
  }

  // Opens the form where it is folded: whatever leads into it, to a field,
  // a section or what an undo changed, shows it first.
  function showForm(): void {
    dock?.open('main');
  }

  // Opens the rows at the end of a path and around it, to lead there: a
  // folded form opens, a search gives way, as what is led to may be no hit
  // of it, and the rows stay open after a filter. They are drawn with the
  // next change.
  function openAlong(path: readonly GroupStep[]): void {
    showForm();
    query = '';
    for (const key of sectionsAlong(path).map(keyAt)) {
      setSectionOpen(key, true);
      if (narrowed) {
        turnedMeanwhile.set(key, true);
      }
    }
  }
  // Whether the field of the search is there: its button and its key bring
  // it, its button takes it away with the query.
  let searching = $state(false);
  let searchField = $state<{ focus: () => void } | null>();
  const showInXmlHint = $derived({
    text: i18n.t('draft.hint.showInXml'),
    keys: keysOf(fieldActions(MAC_OS).place, say, MAC_OS),
  });
  const searchHint = $derived({
    text: i18n.t('draft.search.label'),
    keys: keysOf(FORM_ACTIONS.search, say, MAC_OS),
  });

  async function openSearch(): Promise<void> {
    showForm();
    searching = true;
    await tick();
    searchField?.focus();
  }

  async function toggleSearch(): Promise<void> {
    if (searching) {
      searching = false;
      query = '';
      return;
    }
    await openSearch();
  }

  // How much is open, beside the title of the form: the fields with a
  // problem, and what concerns a group, as one that is missing whole.
  // Pressed, it shows those fields alone, as the filter for problems does.
  const openCount = $derived.by(() => {
    const fields = (draft?.slots ?? []).filter(filterContext.hasProblem).length;
    const count = fields + (draft?.groupProblems.length ?? 0);
    return {
      text: i18n.t(count === 0 ? 'draft.form.complete' : 'draft.form.open', { count }),
      hint: i18n.t('draft.filter.problemsHint'),
      open: count > 0,
      usable: fields > 0,
      pressed: filter.problems,
      onclick: () => {
        chooseFilter('problems');
      },
    };
  });

  function isHit(slot: DraftSlot): boolean {
    return (
      findIn(nameOf(slot), query) !== undefined || findIn(identifierOf(slot), query) !== undefined
    );
  }

  /** How many fields and sections of a section, itself among them, the query names. */
  function hitsIn(section: FormSection): number {
    const own = findIn(sectionTitle(section), query) === undefined ? 0 : 1;
    return (
      own +
      section.slots.filter(isHit).length +
      section.sections.reduce((sum, inner) => sum + hitsIn(inner), 0)
    );
  }

  const hits = $derived(
    searched ? (sections ?? []).reduce((sum, section) => sum + hitsIn(section), 0) : undefined,
  );

  // Whether a row is open that is seen: one within a closed row is not.
  const anyRowOpen = $derived((sections ?? []).some(rowOpen));

  /** Opens or closes every section of the form. */
  function setEverySectionOpen(open: boolean): void {
    for (const section of everySection(sections ?? [])) {
      setRowOpen(sectionKey(section), open);
    }
  }

  // The PDF giving way with the focus in it leaves the focus to the part of
  // the window around it; its frame is forgotten, as where the PDF is hidden
  // (`togglePdf`).
  $effect.pre(() => {
    const gone = !pdfSeen;
    untrack(() => {
      if (gone && pdfPane?.contains(document.activeElement) === true) {
        focusedKey = undefined;
        focusWindowPart(formPane);
      }
    });
  });

  // What the menu of a row offers (`rowEntries`), and what its entries do:
  // what is added to a section goes there, and it is worked in from then on;
  // deleting asks first. The row names the section, so what adding offers
  // stands under the name of what its entries do.
  function entriesOf(section: FormSection): MenuEntry<RowChoice>[] {
    return rowEntries(section, {
      additions: (at: FormSection) =>
        at.gathers === true
          ? linesAdditions(at, i18n.t(RIBBON_MENUS.add.button.label))
          : additionsAt(at.path, i18n.t(RIBBON_MENUS.add.button.label)),
      discardable: canDiscard,
      discard: i18n.t('draft.row.discard'),
    });
  }

  function chooseInRow(section: FormSection, choice: RowChoice): void {
    switch (choice.kind) {
      case 'add':
        // The row of the lines is no place to add to, as on entering it.
        if (section.gathers !== true) {
          worksIn = section.path;
        }
        void add(choice.places);
        return;
      case 'discard':
        askToDiscard(section, titleOf(section.step));
    }
  }

  // What each section of the draft offers to add, its places sorted by
  // section once for every change of the draft (`addableIn`), as every
  // heading asks for its own.
  const addable = $derived(
    draft === undefined ? undefined : addableIn(draft.slots, draft.profile, draft.kept),
  );

  // What adding offers in the group at the end of a path, the invoice itself
  // for none: the menu of the row of its section. It stands under the heading
  // given, as the group is named already, by its row.
  function additionsAt(path: readonly GroupStep[], heading: string): MenuEntry<Addition>[] {
    if (addable === undefined) {
      return [];
    }
    return additionEntries(addable.offerAt(path), heading, additionNames);
  }

  // What the row of the lines offers: a further line, as the invoice offers
  // it, and nothing else of the invoice.
  function linesAdditions(row: FormSection, heading: string): MenuEntry<Addition>[] {
    if (addable === undefined || row.step === undefined) {
      return [];
    }
    const identifier = row.step.groupIdentifier;
    const offer = addable.offerAt([]);
    return additionEntries(
      {
        terms: [],
        groups: offer.groups.filter((group) => group.identifier === identifier),
        further: offer.further.filter((group) => group.identifier === identifier),
      },
      heading,
      additionNames,
    );
  }

  // How the menus that add name what they offer, in the language shown.
  const additionNames: HitNames = {
    term: (identifier) => i18n.termName(identifier),
    group: (identifier) => i18n.groupName(identifier),
    required: (name) => i18n.t('draft.add.required', { name }),
    further: (group) => i18n.t('draft.add.further', { group }),
    missing: (group, index) => i18n.t('draft.add.missing', { section: countedName(group, index) }),
    kept: (name) => i18n.t('draft.add.kept', { name }),
    requiredKept: (name) => i18n.t('draft.add.requiredKept', { name }),
    section: (path) => titleOf(path.at(-1)),
    whole: (group) => i18n.t('draft.add.whole', { group }),
    present: (name) => i18n.t('draft.add.present', { name }),
    others: (name, count) => i18n.t('draft.add.others', { name, count }),
    get more() {
      return i18n.t('draft.add.more');
    },
    get removed() {
      return i18n.t('draft.add.removed');
    },
    get workedIn() {
      return i18n.t('draft.add.workedIn');
    },
  };

  // The entries of "Add" in the ribbon, of the whole invoice: put together
  // only as the menu opens, as a draft of many lines has thousands.
  const everyAddition: Additions = {
    entries: () =>
      draft === undefined || addable === undefined
        ? []
        : areaEntries(addable, draft.kept, draft.profile, addsTo, additionNames),
    find: (query) =>
      addable === undefined
        ? { entries: [], more: false }
        : additionHits(addable, addsTo, query, additionNames),
  };

  $effect.pre(() => {
    additions = draft === undefined ? undefined : everyAddition;
  });

  // The groups the core says can be discarded whole, by their keys.
  const discardable = $derived(new Set(draft?.discardable.map(groupKey)));

  // The group of a section as a change names it; none for the invoice itself.
  function groupPlaceOf(section: FormSection): GroupPlace | undefined {
    return section.step === undefined
      ? undefined
      : { group: section.step.group, within: occurrencesAlong(section.path) };
  }

  // Whether a section is a group the core says can be discarded whole.
  function canDiscard(section: FormSection): boolean {
    // The row of the lines is no occurrence: each line goes by its own row.
    if (section.gathers === true) {
      return false;
    }
    const group = groupPlaceOf(section);
    return group !== undefined && discardable.has(groupKey(group));
  }

  // What is asked before something is deleted from the draft, a field or an
  // occurrence: the draft it stands in, what is said about it, the values
  // that go, and the change that deletes it.
  let asked = $state<Question>();

  // The menu of the row of a section: what can be added there, as "Add"
  // offers it, and deleting it. Only a row with something to do has the
  // button, so that it is seen at once which those are.
  //
  // | Section                                      | Its menu offers            |
  // | -------------------------------------------- | -------------------------- |
  // | something can be added, it cannot go         | what can be added          |
  // | an occurrence that can go (`canDiscard`)     | deleting it, after a line  |
  // |                                              | below what can be added    |
  // | nothing can be added, it cannot go, as the   | no menu                    |
  // | only line                                    |                            |
  function menuOf(section: FormSection): ComponentProps<typeof RowSection<RowChoice>>['menu'] {
    return itemsOf(entriesOf(section)).length === 0
      ? undefined
      : {
          label: i18n.t('draft.row.actions', { name: sectionTitle(section) }),
          entries: () => entriesOf(section),
          onchoose: (choice: RowChoice) => {
            chooseInRow(section, choice);
          },
        };
  }

  // Delete on the row of a section asks to delete it, where it can go.
  function discardByKey(key: string): void {
    const section = everySection(sections ?? []).find((each) => sectionKey(each) === key);
    if (section !== undefined && canDiscard(section)) {
      askToDiscard(section, titleOf(section.step));
    }
  }

  // A value as its closed row says it: as its field shows it.
  function shownText(slot: DraftSlot): string {
    return formOf(slot).show(slot.entries[0]?.text ?? '');
  }

  // The identifier of the term of a place as the standard writes it.
  function identifierOf(slot: DraftSlot): string {
    return slot.term === null ? String(slot.number) : slot.term.identifier;
  }

  // The name of the term of a place, as a question and its values say it.
  function nameOf(slot: DraftSlot): string {
    return slot.term === null ? String(slot.number) : i18n.termName(slot.term.identifier);
  }

  // Whether a rule of the profile of the draft demands the value of a place.
  function demanded(slot: DraftSlot): boolean {
    return (
      draft !== undefined &&
      slot.term !== null &&
      demandedThere(slot.term.identifier, draft.profile)
    );
  }

  // The values of a place as a question shows them, under the name of its term.
  function factOf(slot: DraftSlot, name: string): Fact {
    return {
      term: name,
      value: slot.entries.map((entry) => formOf(slot).show(entry.text)).join(VALUES_TOGETHER),
    };
  }

  // Asks whether a group is to be deleted, and shows what goes with it. It
  // is asked every time, also of an empty one.
  //
  // | The group                                | Said                             |
  // | ---------------------------------------- | -------------------------------- |
  // | only empty fields                        | that it holds nothing            |
  // | fields with values, also in groups in it | each value, the name of a        |
  // |                                          | demanded one marked              |
  // | values that were read, also one          | that these are kept, and where   |
  // | replaced or emptied since                | they are found; of an occurrence |
  // |                                          | also that they come back as the  |
  // |                                          | last one                         |
  // | all that an occurrence around it holds   | that this one goes with it       |
  // | files that belong to it                  | that these go with it            |
  function askToDiscard(section: FormSection, title: string): void {
    const group = groupPlaceOf(section);
    if (draft === undefined || group === undefined) {
      return;
    }
    const sentFor = draft.id;
    const steps = section.path.length;
    const inside = draft.slots.filter((slot) => pathKey(slot.path.slice(0, steps)) === section.key);
    const facts = inside
      .filter((slot) => slot.entries.length > 0)
      .map((slot) => {
        const name = nameOf(slot);
        return factOf(slot, demanded(slot) ? i18n.t('draft.add.required', { name }) : name);
      });
    asked = {
      draft: sentFor,
      title: i18n.t('draft.discard.title', { section: title }),
      notes: [
        ...emptiedNotes(section.path.slice(0, -1), inside),
        ...fileNotes(section.path, inside),
        ...[
          ...(inside.some((slot) => slot.settable && keepsRead(slot))
            ? [
                section.path.some((step) => step.index !== null)
                  ? ('draft.discard.keptLast' as const)
                  : ('draft.discard.kept' as const),
              ]
            : []),
          facts.length === 0 ? ('draft.discard.empty' as const) : ('draft.discard.text' as const),
        ].map((key) => ({ text: i18n.t(key), warns: false })),
      ],
      facts,
      key: WHOLE_DRAFT,
      row: sectionKey(section),
      send: () => discardDraftGroup(sentFor, group),
    };
  }

  // Says which occurrence goes as well once the places given are deleted, as it
  // holds nothing else: the outermost on the way.
  //
  // | Deleted                                  | Said                             |
  // | ---------------------------------------- | -------------------------------- |
  // | the allowance of a line with other       | nothing                          |
  // | fields                                   |                                  |
  // | all a line holds, a field or a group     | that the line goes               |
  // | all an allowance holds, its line has     | that the allowance goes          |
  // | other fields                             |                                  |
  function emptiedNotes(path: readonly GroupStep[], gone: readonly DraftSlot[]): Question['notes'] {
    const left = (draft?.slots ?? []).filter(
      (slot) => (slot.entries.length > 0 || slot.added) && !gone.includes(slot),
    );
    const emptied = path.findIndex((step, at) => {
      const key = pathKey(path.slice(0, at + 1));
      return (
        step.index !== null && !left.some((slot) => pathKey(slot.path.slice(0, at + 1)) === key)
      );
    });
    const section = path[emptied];
    return section === undefined
      ? []
      : [{ text: i18n.t('draft.discard.around', { section: titleOf(section) }), warns: true }];
  }

  // Says which files of the e-invoice are no more exported once the places given
  // are deleted: those of a supporting document that is left with nothing.
  function fileNotes(path: readonly GroupStep[], gone: readonly DraftSlot[]): Question['notes'] {
    const key = pathKey(path);
    const left = (draft?.slots ?? []).some(
      (slot) =>
        (slot.entries.length > 0 || slot.added) &&
        !gone.includes(slot) &&
        pathKey(slot.path) === key,
    );
    const names = left ? [] : filesAt(invoiceSource, path).map(({ name }) => name);
    return names.length === 0
      ? []
      : [
          {
            text: i18n.t(names.length === 1 ? 'draft.discard.file' : 'draft.discard.files', {
              names: i18n.together(names),
            }),
            warns: true,
          },
        ];
  }

  // Asks whether a field is to be deleted, and says what that means
  // (`removalNotes`), with its values. The button deletes the field, every
  // time and nothing less: the text of a value is emptied in the field
  // itself.
  function askToRemove(slot: DraftSlot): void {
    if (draft === undefined) {
      return;
    }
    const sentFor = draft.id;
    const profile = i18n.t(PROFILE_KEYS[draft.profile]);
    const name = nameOf(slot);
    asked = {
      draft: sentFor,
      title: i18n.t('draft.remove.title', { term: name }),
      notes: [
        ...emptiedNotes(slot.path, [slot]),
        ...fileNotes(slot.path, [slot]),
        ...removalNotes(slot, demanded(slot)).map((note) => ({
          text: i18n.t(note.key, { profile }),
          warns: note.warns,
        })),
      ],
      facts: slot.entries.length === 0 ? [] : [factOf(slot, name)],
      key: keyOf(slot),
      send: () =>
        removeDraftValue({ draft: sentFor, term: slot.number, within: occurrencesOf(slot) }),
    };
  }

  // Deletes what was asked about, in the draft it was asked for, and hands
  // the focus on: the button that asked may be gone with what it deleted.
  //
  // | After the answer, the focus is              | It goes to                     |
  // | ------------------------------------------- | ------------------------------ |
  // | on an element that is still there           | nowhere else                   |
  // | on an element that is gone, or left in the  | as from nowhere                |
  // | question that is closed                     |                                |
  // | nowhere, a field was deleted                | the field now at its place, or |
  // |                                             | the one before the end         |
  // | nowhere, an occurrence was deleted          | the row now at its place, or   |
  // |                                             | the last one                   |
  // | nowhere, no field or row is left            | the part of the window that    |
  // |                                             | takes it then                  |
  async function deleteAsked(confirmed: Question): Promise<void> {
    if (shown?.draft.id !== confirmed.draft) {
      return;
    }
    const place = fieldPosition(formPane, confirmed.key);
    const row = confirmed.row === undefined ? -1 : rowPosition(formPane, confirmed.row);
    if (confirmed.ofHistory === true) {
      await changeHistory(confirmed.send);
    } else {
      await change(confirmed.key, confirmed.send);
    }
    await tick();
    const active = document.activeElement;
    const nowhere =
      active === null ||
      active === document.body ||
      !active.isConnected ||
      active.closest(CLOSED_DIALOG) !== null;
    if (!nowhere) {
      return;
    }
    if (!focusRowAt(formPane, row) && !focusFieldAt(formPane, place)) {
      focusWindowPart(formPane);
    }
  }

  // Shows the field of a place and gives it the focus: the sections on its
  // way are opened, and the field is scrolled into view as the focus does.
  // Returns whether the draft shows such a field.
  //
  // | The place                                 | Done                              |
  // | ----------------------------------------- | --------------------------------- |
  // | a term of the invoice itself              | the section of the invoice opened |
  // | stands in groups                          | each group on the way opened, not |
  // |                                           | the invoice beside them           |
  // | in a row a search keeps closed            | the search emptied, then as above |
  // | no field of the draft                     | nothing: false                    |
  async function reveal(key: string): Promise<boolean> {
    const path = draft?.slots.find((slot) => keyOf(slot) === key)?.path;
    if (path === undefined) {
      return false;
    }
    openAlong(path);
    await tick();
    return focusMarkedField(formPane, key);
  }

  /**
   * Adds the places of an entry of `additions` to the draft as one change,
   * and shows the field of the first with the focus in it (`reveal`), unless
   * the draft was closed meanwhile. A field that is there already is only
   * shown: nothing changes, and nothing is to be undone.
   */
  export async function add(places: Addition): Promise<void> {
    const addedTo = shown?.draft.id;
    const [first] = places;
    if (first === undefined) {
      return;
    }
    const key = placeKey(first.term, first.within);
    if (draft?.slots.some((slot) => keyOf(slot) === key) === true) {
      await showField(key);
      return;
    }
    let added: PlaceAt | null | undefined;
    await change(key, async (draftId) => {
      const outcome = await addDraftPlaces(
        draftId,
        places.map((place) => ({ number: place.term, within: [...place.within] })),
      );
      // Where it stands only the core knows: a new occurrence has an
      // identifier from then on, and one deleted meanwhile moved it up.
      // The new step stands just before the marker.
      const history = outcome.kind === 'changed' ? outcome.draft.history : undefined;
      const newest = history?.steps[history.marker - 1];
      added = newest?.kind === 'added' ? newest.place : undefined;
      return outcome;
    });
    if (shown?.draft.id === addedTo) {
      await reveal(added?.number === first.term ? placeKey(added.number, added.within) : key);
    }
  }

  /** Takes the last action on the history back, and leads to the change it took back. */
  export function undo(): Promise<void> {
    return goInHistory('undo');
  }

  /** Does the last action taken back again, and leads to the change it did. */
  export function redo(): Promise<void> {
    return goInHistory('redo');
  }

  // What going back or on in the history sends, what it then says, and the
  // way that takes it back.
  const HISTORY = {
    undo: { send: historyBack, said: 'draft.undone', back: 'redo' },
    redo: { send: historyOn, said: 'draft.redone', back: 'undo' },
  } as const;

  // What was just taken back or done again, as the window tells it for a
  // moment, with the revision of the draft it was told for; none once
  // another draft took the place of this one.
  let told: { readonly message: ToastMessage; readonly revision: number } | undefined;

  // The notice goes as soon as the draft changed otherwise: its button would
  // then take back another action.
  $effect(() => {
    const now = draft;
    if (told !== undefined && now?.revision !== told.revision) {
      toast.dismiss(told.message);
      told = undefined;
    }
  });

  // Goes one step back or on in the history of the draft, says what was
  // undone or done again, and brings it into view: a change out of sight
  // would go unnoticed. Which change it was the core says: earlier changes
  // may still be on their way when it is asked, so that what the draft shown
  // names next may be another one by then, or none.
  //
  // Where another tab or the start page covers the draft by the time of the
  // answer, it is only said: neither the notice nor the focus belongs there.
  //
  // | The change concerns                         | Shown                          |
  // | ------------------------------------------- | ------------------------------ |
  // | a field the form has now                    | the field, the focus in it,    |
  // |                                             | also where a filter hides it   |
  // | a field that went with it                   | the one now at its place       |
  // | an occurrence that is there again           | its section, the focus on its  |
  // |                                             | heading                        |
  // | an occurrence that went again               | the section around it          |
  // | the standard or the tax law                 | the ribbon shows the choice    |
  async function goInHistory(way: HistoryWay, notifies = true): Promise<void> {
    const { send, said, back } = HISTORY[way];
    let moved: MovedView | undefined;
    let fieldsBefore: readonly string[] = [];
    const took = await changeHistory(async (draftId) => {
      const outcome = await send(draftId);
      moved = outcome.kind === 'changed' ? outcome.moved : undefined;
      fieldsBefore = fieldMarks(formPane);
      return outcome;
    });
    if (!took || moved === undefined) {
      return;
    }
    const { step, places } = moved;
    showForm();
    forgetTyping([
      ...places.map((place) => placeKey(place.number, place.within)),
      ...stepKeys(step),
    ]);
    const position = fieldsBefore.findIndex((key) => stepKeys(step).includes(key));
    const field = stepFieldKey(step);
    const text = i18n.t(said, { step: stepName(step) });
    if (covered) {
      announce(text);
      return;
    }
    if (notifies) {
      tellWithWayBack(text, back);
    } else {
      announce(text);
    }
    if (field !== undefined) {
      const there = await showField(field);
      if (!there && !focusFieldAt(formPane, position)) {
        focusWindowPart(formPane);
      }
      return;
    }
    const section = sectionAlong(step.path);
    if (section !== undefined && !(await showSection(section))) {
      filter = NO_FILTER;
      await tick();
      await showSection(section);
    }
  }

  // How often the typing in the field of a place was dropped, by its key: the
  // field is drawn anew then, from the value of the core.
  const redrawn = new SvelteMap<string, number>();

  // Drops what is typed at places and not taken, with what was said of it, and
  // a scheme chosen there and not sent: it was meant for a value that is
  // another one now, and left standing would hide it.
  function forgetTyping(keys: readonly string[]): void {
    for (const key of keys) {
      schemesChosen.delete(key);
      redrawn.set(key, (redrawn.get(key) ?? 0) + 1);
      if (shown !== undefined) {
        shown = withoutProblem(shown, key);
      }
    }
  }

  // The section a change leads to: that of its innermost group the form has
  // now; none for a change of the whole draft.
  function sectionAlong(path: readonly GroupStep[]): FormSection | undefined {
    const all = everySection(formSections(draft?.slots ?? []));
    for (let length = path.length; length > 0; length -= 1) {
      const key = pathKey(path.slice(0, length));
      const found = all.find((section) => section.key === key);
      if (found !== undefined) {
        return found;
      }
    }
    return path.length === 0 ? undefined : all[0];
  }

  // The key of the place a step changed; none for a change of a group whole
  // and of the whole draft.
  function stepKey(step: StepView): string | undefined {
    return step.place === null ? undefined : placeKey(step.place.number, step.place.within);
  }

  // The key of the field to show for a step: that of its place, or of the one
  // the invoice demands in its stead while the step is not made.
  function stepFieldKey(step: StepView): string | undefined {
    const place = step.inStead ?? step.place;
    return place === null ? undefined : placeKey(place.number, place.within);
  }

  // Both keys a step may be known by: that of its place, and of the field in
  // its stead. What is typed at either stands for a value that is another one
  // once the step is made, or not made any more.
  function stepKeys(step: StepView): string[] {
    return [stepKey(step), stepFieldKey(step)].filter((key) => key !== undefined);
  }

  // The step under the pointer or the focus in the bar of the history: its
  // values are marked in the PDF, as those of a field are.
  let stepPointed = $state<number>();
  // The bar of the history, stopped before a change from outside.
  let historyBar = $state<{
    stop: () => void;
    rename: (named: HistoryNamed) => Promise<void>;
  }>();
  // The view of the PDF, whose search Ctrl and F opens where it is meant.
  // None while the PDF is hidden: the view went with it.
  let pdfView = $state<{ openSearch: () => Promise<void> } | null>();

  // | The step                       | Its hint says                            |
  // | ------------------------------ | ---------------------------------------- |
  // | named by the user              | what it did, as it would be named by     |
  // | sets, empties, restores a field | the value before and after              |
  // | behind the marker              | that it is not applied                   |
  // | left out                       | that it is not applied                   |
  // | failed                         | that it is not applied, and why          |
  function stepHint(step: StepView, made: boolean): HistoryStepShown['hint'] {
    const form = fieldForm(step.term?.dataType, i18n.notation, i18n.notationChosen);
    const shown = shortChange(
      step.valueBefore === null ? undefined : form.show(step.valueBefore),
      step.value === null ? undefined : form.show(step.value),
    );
    const lines = [
      step.name === null ? undefined : nameByChange(step),
      step.term === null || (step.value === null && step.valueBefore === null)
        ? undefined
        : i18n.t('draft.history.value', {
            before: shown.before ?? i18n.t('draft.history.valueNone'),
            after: shown.after ?? i18n.t('draft.history.valueNone'),
          }),
      made ? undefined : i18n.t('draft.history.rolledBack'),
      made && step.suppressed ? i18n.t('draft.history.suppressed') : undefined,
      step.failed === null
        ? undefined
        : i18n.t('draft.history.failed', { reason: failureText(step.failed) }),
      i18n.t('draft.history.stepHint'),
    ].filter((line) => line !== undefined);
    return { name: stepName(step), icon: stepIcon(step), text: lines.join('\n') };
  }

  // Why a step could not be made, in the language shown.
  function failureText(refusal: EditRefusal): string {
    const { name, values } = stepFailureMessage(refusal);
    return i18n.t(name, values);
  }

  // Tells what was done of a step, with a button that goes back or on from it;
  // over what covers the draft it is told aloud alone.
  //
  // | The step                          | Told                                  |
  // | --------------------------------- | ------------------------------------- |
  // | asked to be made, and it failed   | that it could not be applied, and why |
  // | any other                         | `text`; nothing where there is none   |
  function tellStep(id: number, way: HistoryWay, text?: string): void {
    const step = draft?.history.steps.find((each) => each.id === id);
    const failure = way === 'redo' ? (step?.failed ?? null) : null;
    const said =
      step === undefined || failure === null
        ? text
        : i18n.t('draft.history.notApplied', {
            name: stepName(step),
            reason: failureText(failure),
          });
    if (said === undefined) {
      return;
    }
    if (covered) {
      announce(said);
      return;
    }
    tellWithWayBack(said, HISTORY[way].back);
  }

  // Tells what was done, with a button that takes it back, or does it again.
  function tellWithWayBack(text: string, back: HistoryWay): void {
    const message: ToastMessage = {
      text,
      action: {
        label: i18n.t(back === 'undo' ? 'app.undo' : 'app.redo'),
        icon: APP_ACTIONS[back].button?.icon,
        run: () => {
          // No further notice then: whoever used it has decided, and one
          // offering the opposite each time would never end.
          void goInHistory(back, false);
        },
      },
    };
    told = { message, revision: draft?.revision ?? 0 };
    toast.tell(message);
  }

  // The texts of the bar of the history, in the language shown.
  const historyTexts = $derived({
    title: i18n.t('draft.history.title'),
    first: i18n.t('draft.history.first'),
    back: i18n.t('draft.history.back'),
    play: i18n.t('draft.history.play'),
    playFromStart: i18n.t('draft.history.playFromStart'),
    stop: i18n.t('draft.history.stop'),
    forward: i18n.t('draft.history.forward'),
    last: i18n.t('draft.history.last'),
    markerHint: i18n.t('draft.history.markerHint'),
    stepsMenu: i18n.t('draft.history.stepsMenu'),
    controlsMenu: i18n.t('draft.history.controlsMenu'),
    folderMenu: i18n.t('draft.history.folderMenu'),
    fold: i18n.t('draft.history.fold'),
    unfold: i18n.t('draft.history.unfold'),
    rename: i18n.t('draft.history.rename'),
    ungroup: i18n.t('draft.history.ungroup'),
    selectSteps: i18n.t('draft.history.selectSteps'),
    markerHere: i18n.t('draft.history.markerHere'),
    nameField: i18n.t('draft.history.nameField'),
    folderHint: (count: number, open: boolean) => i18n.t(folderHintKey(count, open), { count }),
    movedTo: ({ at, count, into, applied }: Parameters<HistoryTexts['movedTo']>[0]) =>
      joinParts([
        i18n.t('draft.history.movedAt', { at, count }),
        ...(into === undefined
          ? []
          : [
              into === null
                ? i18n.t('draft.history.movedOut')
                : i18n.t('draft.history.movedInto', { name: into }),
            ]),
        ...(applied === undefined
          ? []
          : [i18n.t(applied ? 'draft.history.movedApplied' : 'draft.history.movedNotApplied')]),
      ]),
    markerAt: (at: number, count: number) => i18n.t(markerAtKey(count), { at, count }),
  });

  // The changes the lists of undoing and doing again offer, the newest
  // first: those made, and those taken back one by one.
  function historyListsOf(history: HistoryView): HistoryLists {
    const entry = (step: StepView): ListedStep => {
      const form = fieldForm(step.term?.dataType, i18n.notation, i18n.notationChosen);
      return {
        id: step.id,
        name: stepName(step),
        value: step.value === null ? undefined : form.show(step.value),
      };
    };
    const made = history.steps.slice(0, history.marker);
    return {
      undo: made
        .filter((step) => !step.suppressed)
        .reverse()
        .map(entry),
      redo: made
        .filter((step) => step.suppressed)
        .reverse()
        .map(entry),
    };
  }

  /**
   * Takes one change back alone, with those that rest on it, or applies one
   * taken back so again, without any other: one action, which its notice, and
   * Ctrl+Z, take back.
   * The last action is taken back or done again as the key does it.
   */
  export async function chooseInHistory(way: HistoryWay, choice: HistoryChoice): Promise<void> {
    if (choice === 'last') {
      await goInHistory(way);
      return;
    }
    const step = draft?.history.steps.find((each) => each.id === choice);
    if (step === undefined) {
      return;
    }
    // What goes along the core finds, in turn with the changes before, on the
    // draft as they left it.
    const took = await changeHistory((draftId) =>
      historyTakeAlone(draftId, choice, way === 'undo'),
    );
    if (!took) {
      return;
    }
    tellStep(choice, way, i18n.t(HISTORY[way].said, { step: stepName(step) }));
  }

  // What the menu of the steps chosen offers, in the order of the model.
  //
  // | Entry                         | Offered                                   |
  // | ----------------------------- | ----------------------------------------- |
  // | Edit change                   | one step, of a field                      |
  // | Rename                        | one step                                  |
  // | Group changes                 | always; at rest, and why, where they do   |
  // |                               | not follow one another                    |
  // | Suppress, or take it back     | always; for several by their number; back |
  // |                               | where all of them are suppressed          |
  // | Roll history marker here      | one step                                  |
  // | Show in form                  | one step                                  |
  // | Delete                        | always; for several by their number       |
  // | Delete the changes after the  | one step at or behind the marker, where   |
  // | marker                        | more than it would go                     |
  type StepEntry =
    | 'edit'
    | 'rename'
    | 'group'
    | 'suppress'
    | 'unsuppress'
    | 'markerHere'
    | 'show'
    | 'delete'
    | 'deleteAfter';
  function stepMenu(chosen: readonly number[]): MenuEntry<StepEntry>[] {
    const history = draft?.history;
    if (history === undefined) {
      return [];
    }
    const steps = history.steps.filter((step) => chosen.includes(step.id));
    const count = steps.length;
    const [one] = count === 1 ? steps : [];
    const at = one === undefined ? -1 : history.steps.indexOf(one);
    const after = at >= history.marker ? history.steps.slice(at) : [];
    const back = steps.every((step) => step.suppressed);
    const item = (
      id: StepEntry,
      label: string,
      disabled = false,
      more: { readonly keys?: string; readonly note?: string } = {},
    ): MenuEntry<StepEntry> => ({ kind: 'item', id, label, disabled, ...more });
    const groups = canGroup(
      history.steps.map((step) => step.id),
      chosen,
    );
    const suppress = back ? 'unsuppress' : 'suppress';
    return [
      ...(one === undefined
        ? []
        : [
            item('edit', i18n.t('draft.history.edit'), stepKey(one) === undefined),
            item('rename', i18n.t('draft.history.rename'), false, { keys: KEY.F2 }),
          ]),
      item(
        'group',
        i18n.t('draft.history.group'),
        !groups,
        groups ? {} : { note: i18n.t('draft.history.groupApart') },
      ),
      item(
        suppress,
        one === undefined
          ? i18n.t(back ? 'draft.history.unsuppressMany' : 'draft.history.suppressMany', { count })
          : i18n.t(back ? 'draft.history.unsuppress' : 'draft.history.suppress'),
      ),
      ...(one === undefined
        ? []
        : [
            item('markerHere', i18n.t('draft.history.markerHere')),
            item('show', i18n.t('draft.history.showInForm')),
          ]),
      { kind: 'separator' },
      item(
        'delete',
        one === undefined
          ? i18n.t('draft.history.deleteMany', { count })
          : i18n.t('draft.history.delete'),
      ),
      ...(after.length > 1
        ? [item('deleteAfter', i18n.t('draft.history.deleteAfter', { count: after.length }))]
        : []),
    ];
  }

  function chooseStepEntry(entry: StepEntry, chosen: readonly number[]): void {
    const history = draft?.history;
    const [first] = chosen;
    if (history === undefined || first === undefined) {
      return;
    }
    const at = history.steps.findIndex((step) => step.id === first);
    switch (entry) {
      case 'edit':
        void editStep(first);
        return;
      case 'rename':
        void historyBar?.rename({ kind: 'step', id: first });
        return;
      case 'group':
        void groupSteps(chosen);
        return;
      case 'suppress':
      case 'unsuppress':
        void changeHistory((draftId) => historySuppress(draftId, chosen, entry === 'suppress'));
        return;
      case 'markerHere':
        void seekHistory(at + 1, false);
        return;
      case 'show':
        void showStep(first);
        return;
      case 'delete':
        void deleteSteps(chosen);
        return;
      case 'deleteAfter':
        void deleteSteps(history.steps.slice(at).map((step) => step.id));
        return;
    }
  }

  // Puts steps into a new folder of the first name that is free, and opens the
  // field that names it.
  async function groupSteps(ids: readonly number[]): Promise<void> {
    const known = draft?.history.folders ?? [];
    const name = freeFolderName(known, (number) => i18n.t('draft.history.folderName', { number }));
    await changeHistory((draftId) => historyGroup(draftId, ids, name));
    const made = draft?.history.folders.find(
      (folder) => !known.some((each) => each.id === folder.id),
    );
    if (made !== undefined) {
      await historyBar?.rename({ kind: 'folder', id: made.id });
    }
  }

  // Names a step or a folder; answers whether the core took it.
  function renameInHistory({ kind, id }: HistoryNamed, name: string): Promise<boolean> {
    return changeHistory((draftId) =>
      kind === 'step' ? historyRename(draftId, id, name) : historyRenameFolder(draftId, id, name),
    );
  }

  // | Steps to delete                      | Done                              |
  // | ------------------------------------ | --------------------------------- |
  // | none rests on them                   | deleted at once: one action       |
  // | others rest on them                  | asked first, naming those; on Yes |
  // |                                      | all go as one action              |
  async function deleteSteps(ids: readonly number[]): Promise<void> {
    const sentFor = draft?.id;
    if (sentFor === undefined || ids.length === 0) {
      return;
    }
    // In turn with the changes before, on the draft as they left it.
    const along = await sendInTurn(() => historyDependents(sentFor, ids));
    if (along.length === 0) {
      await changeHistory((draftId) => historyDelete(draftId, ids));
      return;
    }
    const named = (draft?.history.steps ?? []).filter((step) => along.includes(step.id));
    asked = {
      draft: sentFor,
      title: i18n.t('draft.history.deleteTitle'),
      notes: [
        { text: i18n.t('draft.history.deleteAlso'), warns: true },
        ...named.map((step) => ({ text: stepName(step), warns: false })),
      ],
      facts: [],
      key: WHOLE_DRAFT,
      ofHistory: true,
      send: () => historyDelete(sentFor, [...ids, ...along]),
    };
  }

  // What the menu of the transport offers, as the model has it there.
  type ControlEntry = 'playButton' | 'clear';
  function controlMenu(): MenuEntry<ControlEntry>[] {
    return [
      {
        kind: 'item',
        id: 'playButton',
        label: i18n.t(
          settings.shown.historyPlayShown ? 'draft.history.hidePlay' : 'draft.history.showPlay',
        ),
        disabled: false,
      },
      { kind: 'separator' },
      {
        kind: 'item',
        id: 'clear',
        label: i18n.t('draft.history.clear'),
        disabled: (draft?.history.steps.length ?? 0) === 0,
      },
    ];
  }

  function chooseControl(entry: ControlEntry): void {
    if (entry === 'playButton') {
      keepArrangement({ historyPlayShown: !settings.shown.historyPlayShown });
    } else {
      // The steps go, and with them the earlier values they hold.
      void changeHistory(historyClear);
    }
  }

  // The step being edited, while the focus is in its field: the marker
  // stands behind it meanwhile, as the model does it.
  let revising = $state<{ readonly id: number; readonly key: string; reached: boolean }>();

  // | A step edited                        | Then                              |
  // | ------------------------------------ | --------------------------------- |
  // | of a field                           | the marker behind it, its field   |
  // |                                      | with the focus; what is typed     |
  // |                                      | there takes the place of its value |
  // | the focus leaves the field           | the marker back where it stood    |
  // | it is not applied then, as it stands | told so, with a button that       |
  // | behind the marker, is suppressed, or | applies it: past the marker,      |
  // | both                                 | unsuppressed, or both             |
  // | the same, another draft shown or     | told aloud alone: a button would  |
  // | the draft covered                    | stand over what it is not about   |
  // | of no field                          | nothing                           |
  async function editStep(id: number): Promise<void> {
    const keyNow = (): string | undefined => {
      const step = draft?.history.steps.find((each) => each.id === id);
      return step === undefined ? undefined : stepKey(step);
    };
    if (keyNow() === undefined) {
      return;
    }
    await endRevising();
    await change(WHOLE_DRAFT, (draftId) => historyRevise(draftId, id));
    // Its field as the draft shows it now: a step before it that was made
    // again may have led it to another line.
    const key = keyNow();
    if (key === undefined) {
      return;
    }
    revising = { id, key, reached: false };
    if (!(await showField(key))) {
      await endRevising();
    }
  }

  async function endRevising(): Promise<void> {
    const ended = revising;
    if (ended === undefined) {
      return;
    }
    revising = undefined;
    await change(WHOLE_DRAFT, (draftId) => historyRevise(draftId, null), { fromHistory: true });
    const history = draft?.history;
    const at = history?.steps.findIndex((step) => step.id === ended.id) ?? -1;
    const step = history?.steps[at];
    if (history === undefined || step === undefined) {
      return;
    }
    const behind = at >= history.marker;
    if (!behind && !step.suppressed) {
      return;
    }
    const [text, label] = !step.suppressed
      ? (['draft.history.editedRolledBack', 'draft.history.markerPast'] as const)
      : behind
        ? (['draft.history.editedSuppressedRolledBack', 'draft.history.apply'] as const)
        : (['draft.history.editedSuppressed', 'draft.history.unsuppress'] as const);
    const message = i18n.t(text, { name: stepName(step) });
    if (covered) {
      announce(message);
      return;
    }
    toast.tell({
      text: message,
      action: {
        label: i18n.t(label),
        run: () => {
          void applyStep(ended.id);
        },
      },
    });
  }

  // Applies a step as it stands when that is asked for: the marker may have
  // moved since, and steps before it may have come or gone. Told where it
  // cannot be made, as where it rests on a suppressed one.
  async function applyStep(id: number): Promise<void> {
    if (await changeHistory((draftId) => historyApply(draftId, id), { fromHistory: true })) {
      tellStep(id, 'redo');
    }
  }

  // The field of the step being edited lost the focus, once it had it: the
  // editing ends.
  $effect(() => {
    const key = fieldFocused;
    untrack(() => {
      if (revising === undefined) {
        return;
      }
      if (key === revising.key) {
        revising.reached = true;
      } else if (revising.reached) {
        void endRevising();
      }
    });
  });

  // The steps as the bar shows them; one is lit while the field it changed
  // is under the pointer or has the focus.
  const historySteps = $derived.by((): HistoryStepShown[] => {
    const history = draft?.history;
    if (history === undefined) {
      return [];
    }
    return history.steps.map((step, at) => {
      const key = stepFieldKey(step);
      return {
        id: step.id,
        icon: stepIcon(step),
        hint: stepHint(step, at < history.marker),
        struck: step.suppressed,
        failed: step.failed !== null,
        lit: key !== undefined && (key === pointedKey || key === focusedKey),
        folder: step.folder,
      };
    });
  });

  // The key the PDF marks the values of: the field under the pointer, else
  // the step under the pointer or the focus in the bar of the history.
  // | Under the pointer or the focus           | Marked as pointed at              |
  // | ----------------------------------------- | --------------------------------- |
  // | a field                                   | its values read                   |
  // | else the row itself, folded or open       | every value read within it        |
  // | else a step in the bar of the history     | the values read of its field      |
  const pointedMarks = $derived.by((): PageLocation[] => {
    if (pointedKey !== undefined) {
      return marksAt(pointedKey);
    }
    if (pointedRow !== undefined) {
      return rowMarks(pointedRow);
    }
    const step = draft?.history.steps.find((each) => each.id === stepPointed);
    return step === undefined ? [] : marksAt(stepFieldKey(step));
  });

  // The values of the field being edited are framed; those of a folded row
  // with the focus as well.
  const focusedMarks = $derived(
    focusedKey === undefined ? rowMarks(focusedRow, true) : marksAt(focusedKey),
  );

  // Sets the marker of the history. What is typed at the places of the steps
  // it passes is dropped: their values are others now.
  async function seekHistory(slot: number, moving: boolean): Promise<void> {
    await changeHistory((draftId) => historySeek(draftId, slot, moving), { fromHistory: true });
  }

  // Shows the field a step changed, opened and in view, and leaves the focus
  // in the bar; a change of a group whole shows its section.
  async function showStep(id: number): Promise<void> {
    const step = draft?.history.steps.find((each) => each.id === id);
    if (step === undefined) {
      return;
    }
    const key = stepFieldKey(step);
    const path = draft?.slots.find((slot) => keyOf(slot) === key)?.path;
    if (key !== undefined && path !== undefined) {
      fieldChosen = key;
      openAlong(path);
      await tick();
      if (showMarkedField(formPane, key)) {
        return;
      }
    }
    const section = sectionAlong(step.path);
    if (section !== undefined) {
      await showSection(section);
    }
  }

  // A change of the draft by name: the one the user gave it, else by what it
  // did, in the language shown.
  function stepName(step: StepView): string {
    return step.name ?? nameByChange(step);
  }

  function nameByChange(step: StepView): string {
    return i18n.t(STEP_KEYS[step.kind], {
      name: stepSubject(step, {
        term: (identifier) => i18n.termName(identifier),
        section: (each) => titleOf(each),
      }),
    });
  }

  // What the group of a section means and what it demands under the profile
  // of the draft, opened from a mark beside its heading and named with the
  // number of its occurrence, as the heading is; none where it is neither
  // described nor demands anything.
  function groupHelpOf(section: FormSection): ComponentProps<typeof RowSection>['help'] {
    if (section.step === undefined) {
      return undefined;
    }
    const identifier = section.step.groupIdentifier;
    const paragraphs = [i18n.description(identifier), ...dutyLinesOf(identifier)].filter(
      (part) => part !== undefined,
    );
    return paragraphs.length === 0
      ? undefined
      : {
          label: i18n.t('field.help.label', { name: sectionTitle(section) }),
          hint: i18n.t('group.help.hint'),
          identifier,
          paragraphs,
        };
  }

  $effect.pre(() => {
    status =
      draft === undefined
        ? undefined
        : {
            text: messageText(conversionMessage(draft)),
            problems: problemLists,
            hints: hintList,
            pageDifferences: pageDifferenceList,
            origins: originCounts(draft)
              .filter(({ origin }) => originNamed(origin, settings.shown.originsShown))
              .map(({ origin, count }) => ({
                origin,
                text: i18n.t('draft.originCount', {
                  count,
                  origin: i18n.t(ORIGIN_COUNT_KEYS[origin]),
                }),
                entries: originEntries(draft, origin),
              })),
            missing: countByTone(draftProblems).lacking,
            errors: countByTone(draftProblems).wrong,
            lawNotice: lawNotice(draft),
            lawToMend: lawToMend(draft.taxLaw),
            conversion: draft.conversion,
            history: { undo: draft.history.canBack, redo: draft.history.canOn },
            historyLists: historyListsOf(draft.history),
          };
  });

  // A source of problems named with how many values it still lacks and how
  // many are wrong, each only where there is one.
  function sourceCount(source: ProblemSource, lacking: number, wrong: number): string {
    const counts = joinParts(countMessages(lacking, wrong).map(messageText));
    return i18n.t('app.problemsOfSource', { source: i18n.t(PROBLEM_SOURCE_KEYS[source]), counts });
  }

  // What the status bar says of the tax law of the draft: why none is
  // checked, where none is, and the country of the seller beside a law found
  // by the tax representative. A country is named as the suggestions of its
  // field name it.
  function lawNotice(of: InvoiceDraftData): string | undefined {
    const said = [
      taxLawMessage(of.taxLaw, countryName, i18n.t(RIBBON_MENUS.taxLaw.button.label), foundName),
      representativeMessage(of.taxLaw, countryName, foundName),
      keptMessage(of.taxLaw, countryName),
    ].flatMap((message) => (message === undefined ? [] : [messageText(message)]));
    return said.length === 0 ? undefined : joinParts(said);
  }

  /**
   * Leads to where a problem of the status bar stands.
   *
   * | Problem                                   | Shown                          |
   * | ----------------------------------------- | ------------------------------ |
   * | of a field                                | the field, with the focus in   |
   * |                                           | it, also where a filter hides  |
   * |                                           | it                             |
   * | of a group the draft has a section of     | that section, its heading with |
   * |                                           | the focus                      |
   * | of a group without a section, as one that | the innermost section of an    |
   * | is lacking                                | occurrence it names, else the  |
   * |                                           | invoice (`sectionOfProblem`)   |
   * | of a group whose section a filter hides   | the same, the filters set back |
   */
  export async function showProblem(target: ProblemTarget): Promise<void> {
    if (target.kind === 'field') {
      await showField(target.key);
      return;
    }
    const problem = draft?.groupProblems[target.index];
    const section = problem === undefined ? undefined : sectionOfProblem(problem);
    if (section === undefined) {
      return;
    }
    if (!(await showSection(section))) {
      filter = NO_FILTER;
      await tick();
      await showSection(section);
    }
  }

  // Shows a field with the focus in it, also where a filter hides it.
  // Returns whether the draft shows such a field.
  async function showField(key: string): Promise<boolean> {
    fieldChosen = key;
    await tick();
    const found = await reveal(key);
    fieldChosen = undefined;
    return found;
  }

  // The section a problem of a group stands at.
  //
  // | The draft has                             | Section                      |
  // | ----------------------------------------- | ---------------------------- |
  // | a section of the group at its occurrences | that one                     |
  // | none, but one of an occurrence it names,  | the innermost of those: a    |
  // | as where a gap names the one missing      | gap in a line leads to the   |
  // |                                           | line                         |
  // | none of those                             | the invoice itself           |
  function sectionOfProblem(problem: GroupProblem): FormSection | undefined {
    const all = everySection(formSections(draft?.slots ?? []));
    const named = problem.within.map(({ occurrence: { group, index } }) => ({ group, index }));
    const occurrences = (section: FormSection) =>
      section.path.flatMap((step) =>
        step.index === null ? [] : [{ group: step.group, index: step.index }],
      );
    const same = (section: FormSection, wanted: readonly { group: number; index: number }[]) =>
      JSON.stringify(occurrences(section)) === JSON.stringify(wanted);
    const own = all.find(
      (section) =>
        section.step?.groupIdentifier === problem.groupIdentifier && same(section, named),
    );
    if (own !== undefined) {
      return own;
    }
    for (let length = named.length; length > 0; length -= 1) {
      const prefix = named.slice(0, length);
      const last = prefix[length - 1];
      const found = all.find(
        (section) =>
          section.step?.group === last?.group &&
          section.step?.index === last?.index &&
          same(section, prefix),
      );
      if (found !== undefined) {
        return found;
      }
    }
    return all[0];
  }

  // Opens a section and the sections around it, works in it, and gives its
  // heading the focus. Returns whether it is drawn: a filter may hide it.
  async function showSection(section: FormSection): Promise<boolean> {
    worksIn = section.path;
    openAlong(section.path);
    await tick();
    return focusSection(formPane, keyAt(section.key));
  }

  $effect.pre(() => {
    showing = draft !== undefined;
    openName = draft?.savedName ?? draft?.fileName;
    unsaved = draft?.unsaved ?? false;
    standard = draft === undefined ? undefined : (profileChosen.value ?? draft.profile);
    taxLaw =
      draft === undefined
        ? undefined
        : taxLawMenu({ ...draft.taxLaw, choice: taxLawChosen.value ?? draft.taxLaw.choice });
  });

  /**
   * Sends what is typed in a field and not sent yet, by leaving the field,
   * and waits until every change sent has its answer: what the user typed
   * then counts as a change of the draft, before it is closed.
   */
  export async function settle(): Promise<void> {
    const active = document.activeElement;
    if (active instanceof HTMLElement && formPane?.contains(active) === true) {
      active.blur();
    }
    await sendInTurn(() => Promise.resolve());
    await tick();
  }

  /**
   * Whether the draft has changes that are not saved: since it was saved or
   * opened, or, if it never was, since it was read. Closing it loses them.
   */
  export function changed(): boolean {
    return draft?.unsaved ?? false;
  }

  /**
   * Whether saving all would save the draft: it has changes and a draft file
   * to save to (`saveQuietly`). What is typed counts once it was sent
   * (`settle`).
   */
  export function savable(): boolean {
    return draft?.unsaved === true && !draft.readOnly && draft.savedName !== null;
  }

  /**
   * Saves the draft shown, with what is typed and not sent yet: to its draft
   * file, or to one the user chooses where it has none or `choose` asks
   * for another. Saving waits for the changes sent before it.
   *
   * | Answer            | Shown                                           |
   * | ----------------- | ----------------------------------------------- |
   * | saved             | the draft as saved, nothing unsaved, unless a   |
   * |                   | later change was answered meanwhile             |
   * | asks for the      | the question (`onaskhistory`), then saved as     |
   * | history           | answered; cancelled, nothing changes            |
   * | loses the history | the question (OverwriteQuestion.svelte), as for |
   * | of its file       | the next                                        |
   * | changed elsewhere | the question (OverwriteQuestion.svelte):        |
   * |                   | Overwrite saves over the file, Save as asks for |
   * |                   | another, Cancel leaves the draft unsaved        |
   * | cancelled         | nothing changes                                 |
   * | closed            | nothing changes: its tab is being closed        |
   * | failed            | a note why; the draft stays as it was, unsaved  |
   *
   * A draft opened read-only is saved to a file the user chooses, offered
   * under the name of its draft file marked as a copy; once saved there, it
   * is read-only no more.
   *
   * Returns whether the draft was saved.
   */
  export async function save(choose: boolean): Promise<boolean> {
    if (shown === undefined) {
      return false;
    }
    await settle();
    const current = shownNow();
    if (current === undefined) {
      return false;
    }
    return saveTo(current.draft.id, { choose, overwrite: false, withHistory: null });
  }

  /**
   * Saves the draft shown to its draft file, for saving all, with what is
   * typed and not sent yet. It asks nothing but whether the histories are
   * saved, once for all drafts (`onaskhistory`).
   *
   * | The draft                                   | Comes to                  |
   * | ------------------------------------------- | ------------------------- |
   * | none, or one without changes                | unchanged                 |
   * | read-only                                   | skipped: read-only, under |
   * |                                             | the name of its tab       |
   * | never saved, no draft file                  | skipped: no draft file,   |
   * |                                             | under the name of its PDF |
   * | its draft file changed elsewhere since      | skipped: changed on disk, |
   * |                                             | under its name            |
   * | its draft file keeps a history that was not | skipped: loses it, under  |
   * | taken up                                    | its name                  |
   * | cancelled where the history was asked about | cancelled                 |
   * | saved                                       | saved, under its name     |
   * | not saved, or the core not reached          | failed, under its name;   |
   * |                                             | the note says why         |
   * | its tab closed meanwhile                    | unchanged                 |
   */
  export async function saveQuietly(): Promise<SaveAllResult> {
    if (shown === undefined) {
      return { kind: 'unchanged' };
    }
    await settle();
    const current = shownNow()?.draft;
    if (current?.unsaved !== true) {
      return { kind: 'unchanged' };
    }
    if (current.readOnly) {
      return { kind: 'skipped', name: current.savedName ?? current.fileName, reason: 'readOnly' };
    }
    if (current.savedName === null) {
      return { kind: 'skipped', name: current.fileName, reason: 'noFile' };
    }
    const { outcome } = await sentAsking(current.id, {
      choose: false,
      overwrite: false,
      withHistory: null,
    });
    switch (outcome.kind) {
      case 'saved':
        return { kind: 'saved', name: outcome.draft.savedName ?? current.savedName };
      case 'changedElsewhere':
        return { kind: 'skipped', name: current.savedName, reason: 'changedElsewhere' };
      case 'losesHistory':
        return { kind: 'skipped', name: current.savedName, reason: 'losesHistory' };
      case 'failed':
        return { kind: 'failed', name: current.savedName };
      case 'cancelled':
      case 'asksHistory':
        return { kind: 'cancelled' };
      case 'closed':
        return { kind: 'unchanged' };
    }
  }

  /**
   * What the export of the draft shown is asked for with; none where it
   * becomes no invoice, or was closed meanwhile. The draft shown is then the
   * one exported: what is typed was sent, the history plays no more, and no
   * step of it is being edited.
   */
  export async function exportAsked(): Promise<ExportAsked | undefined> {
    historyBar?.stop();
    await settle();
    await endRevising();
    await settle();
    const now = shownNow()?.draft;
    return now?.conversion === 'complete'
      ? {
          draft: now.id,
          revision: now.revision,
          lookAt: worthALook(now),
          ofInvoice: now.madeFromInvoice !== null,
        }
      : undefined;
  }

  // Sends the draft named to be saved and shows what came of it, the one way
  // both saving and saving all take: the draft as saved, unless a later
  // change was answered meanwhile, or a note why it was not. A core that
  // cannot be reached is answered as a failure of the program.
  async function sent(sentFor: number, how: SaveAsked): Promise<SaveOutcome> {
    let outcome: SaveOutcome;
    try {
      outcome = await sendInTurn(() => saveDraft(sentFor, how, copyName()));
    } catch {
      outcome = { kind: 'failed', reason: 'internal' };
    }
    if (outcome.kind === 'saved') {
      saveFailure = undefined;
      const now = shownNow();
      if (now?.draft.id === sentFor && now.draft.revision <= outcome.draft.revision) {
        shown = { ...now, draft: outcome.draft };
      }
    } else if (outcome.kind === 'failed') {
      saveFailure = outcome.reason;
    }
    return outcome;
  }

  // The same, asking first whether the history is saved where that is not
  // settled; cancelled where the user cancels. Answers with it what was sent
  // last, so that what is asked next keeps the answer.
  async function sentAsking(
    sentFor: number,
    how: SaveAsked,
  ): Promise<{ readonly outcome: SaveOutcome; readonly how: SaveAsked }> {
    const outcome = await sent(sentFor, how);
    if (outcome.kind !== 'asksHistory') {
      return { outcome, how };
    }
    const withHistory = await onaskhistory();
    if (withHistory === undefined) {
      return { outcome: { kind: 'cancelled' }, how };
    }
    const answered = { ...how, withHistory };
    return { outcome: await sent(sentFor, answered), how: answered };
  }

  // Saves the draft named and shows what came of it; asks before it writes
  // over its draft file where that loses something.
  async function saveTo(sentFor: number, asked: SaveAsked): Promise<boolean> {
    const { outcome, how } = await sentAsking(sentFor, asked);
    if (outcome.kind !== 'changedElsewhere' && outcome.kind !== 'losesHistory') {
      return outcome.kind === 'saved';
    }
    switch (await askToOverwrite(outcome.kind === 'losesHistory' ? 'history' : 'changes')) {
      case 'overwrite':
        return saveTo(sentFor, { ...how, choose: false, overwrite: true });
      case 'saveAs':
        return saveTo(sentFor, { ...how, choose: true, overwrite: false });
      case 'cancel':
        return false;
    }
  }

  // The name a copy of a draft opened read-only is offered under: that of
  // its draft file, or of its PDF where it was taken up without one, marked
  // as a copy. None for any other draft.
  function copyName(): string | null {
    const now = shownNow()?.draft;
    if (now?.readOnly !== true) {
      return null;
    }
    return i18n.t('draft.copyName', { name: withoutExtension(now.savedName ?? now.fileName) });
  }

  // The draft file asked about while its question is open, and what is told
  // the answer.
  let overwriteAsked = $state<OverwriteAsked>();
  let answerOverwrite: ((answer: OverwriteAnswer) => void) | undefined;

  // Asks whether to save over the draft file of the draft shown though that
  // loses something, and waits for the answer.
  function askToOverwrite(loses: OverwriteLoss): Promise<OverwriteAnswer> {
    return new Promise((resolve) => {
      answerOverwrite = resolve;
      overwriteAsked = { name: shownNow()?.draft.savedName ?? '', loses };
    });
  }

  /**
   * Closes the draft: nothing is shown any more, and the core lets go of
   * it, its backup with it. Its tab goes with it.
   *
   * Answers once the core let go of it: the web view leaves open which of
   * two requests comes first, so a file opened again right after waits for
   * this, and is read anew. A core that cannot be reached is not waited for
   * longer.
   */
  export function close(): Promise<void> {
    const closing =
      shown === undefined ? Promise.resolve() : closeDraft(shown.draft.id).catch(() => undefined);
    saveFailure = undefined;
    shown = undefined;
    return closing;
  }

  /** Writes the draft to another invoice standard; not while there is none. */
  export function chooseStandard(profile: ProfileKind): void {
    if (draft !== undefined) {
      void changeProfile(profile);
    }
  }

  /** Checks the draft against another tax law; not while there is none. */
  export function chooseTaxLaw(choice: TaxLawChoiceView): void {
    if (draft !== undefined) {
      void taxLawChosen.choose(choice, () =>
        change(WHOLE_DRAFT, (draftId) => setDraftTaxLaw(draftId, choice)),
      );
    }
  }

  /** Shows what stands beside the form, or hides it. */
  export function togglePdf(): void {
    if (draft === undefined) {
      return;
    }
    pdfShown = !pdfShown;
    // Shown again, it stands open, also where it was folded as it went: once
    // the dock has it beside the form, which minds the room (Dock.svelte).
    if (pdfShown) {
      void tick().then(() => {
        dock?.open('aside');
      });
    }
    // A view hidden with the focus in it reports no leaving: its frame is
    // forgotten, so that showing it again does not scroll to it.
    if (!pdfShown && !placeFocused) {
      focusedKey = undefined;
    }
    if (!pdfShown) {
      lead.forget();
    }
  }

  // Sends an action on the history of the draft shown: all of them go through
  // here. Beginning and ending to edit a step does not: it is no action, but a
  // state of the view (`editStep`, `endRevising`). A step being edited is
  // left, as the core leaves it for every such action.
  //
  // | The action                               | What is typed and not taken    |
  // | ---------------------------------------- | ------------------------------ |
  // | clears the history, or takes that back   | stays: every value is as it    |
  // | or does it again                         | was                            |
  // | any other                                | dropped at the places of the   |
  // |                                          | steps it changed, by the keys  |
  // |                                          | they had before and have after |
  async function changeHistory(
    send: (draft: number) => Promise<EditOutcome>,
    { fromHistory = false }: { fromHistory?: boolean } = {},
  ): Promise<boolean> {
    let before: HistoryView | undefined;
    let cleared: boolean | undefined;
    const took = await change(
      WHOLE_DRAFT,
      async (draftId) => {
        // As the changes before it left the draft.
        before = draft?.history;
        const outcome = await send(draftId);
        cleared = outcome.kind === 'changed' ? outcome.cleared : undefined;
        return outcome;
      },
      { fromHistory },
    );
    const after = draft?.history;
    if (!took || before === undefined || after === undefined) {
      return took;
    }
    revising = undefined;
    if (cleared !== true) {
      forgetTyping(stepsChanged(before, after).flatMap(stepKeys));
    }
    return true;
  }

  // Sends a change of the draft shown and shows what the core answers.
  // Changes are sent in turn, so their answers arrive in order; the draft of
  // a lower revision is still not shown over a higher one, as a second guard.
  // `key` names the place the change is made at, or the whole draft.
  // A change from outside the bar of the history stops its playing first, so
  // that no step it plays comes after the change; the bar's own do not.
  // Returns whether the core took the change for the draft still shown.
  async function change(
    key: string,
    send: (draft: number) => Promise<EditOutcome>,
    { fromHistory = false }: { fromHistory?: boolean } = {},
  ): Promise<boolean> {
    if (shown === undefined) {
      return false;
    }
    if (!fromHistory) {
      historyBar?.stop();
    }
    const sentFor = shown.draft.id;
    let update: (current: Shown) => Shown;
    let took: (current: Shown) => boolean = () => false;
    try {
      const outcome = await sendInTurn(() => send(sentFor));
      update = (current) => answered(current, key, sentFor, outcome);
      took = (current) => takes(current, sentFor, outcome);
    } catch (error) {
      update = (current) => failed(current, key, sentFor, error);
    }
    const current = shownNow();
    if (current === undefined) {
      return false;
    }
    shown = update(current);
    return took(current);
  }

  /** The scheme sent with a value typed at a place: the one chosen, else the one it holds. */
  function schemeFor(slot: DraftSlot): EntryScheme | null {
    return schemesChosen.get(keyOf(slot)) ?? schemeOf(slot);
  }

  /**
   * The schemes a place offers, each named: those its profile has it name
   * above all, then those of the country of the party or place, then the
   * common ones, then the others by name.
   */
  function schemeOptions(slot: DraftSlot): { value: string; label: string; short: string }[] {
    const scheme = slot.term === null ? undefined : schemeOfTerm(slot.term.identifier);
    if (scheme === undefined) {
      return [];
    }
    const nameOf = (code: string) => i18n.codeName(scheme.list, code) ?? code;
    const country =
      scheme.country === null || draft === undefined
        ? undefined
        : countryOfTerm(draft, scheme.country);
    const first =
      draft === undefined
        ? []
        : (PROFILE_SCHEMES[draft.profile][slot.term?.identifier ?? ''] ?? []);
    const codes = [
      ...first,
      ...codesInCountryOrder(
        scheme.list,
        SCHEME_CODES[scheme.list],
        COMMON_SCHEMES[scheme.list],
        country,
        country === undefined || !Object.hasOwn(USUAL_COUNTRY_SCHEMES, country)
          ? []
          : (USUAL_COUNTRY_SCHEMES[country]?.[scheme.list] ?? []),
        (a, b) => i18n.compareNames(nameOf(a), nameOf(b)),
      ).filter((code) => !first.includes(code)),
    ];
    return [
      { value: '', label: i18n.t('draft.scheme.none'), short: i18n.t('draft.scheme.noneShort') },
      ...codes.map((code) => ({
        value: code,
        short: code,
        label: i18n.t('draft.scheme.named', { code, name: nameOf(code) }),
      })),
    ];
  }

  // | The place                    | Choosing a scheme                        |
  // | ---------------------------- | ---------------------------------------- |
  // | holds one value, or several  | sends it at once with that value; kept   |
  // | that say the same            | nowhere else                             |
  // | holds none, or several that  | kept for the first value typed           |
  // | differ                       |                                          |
  // | "Choose scheme" chosen       | as above, without a scheme               |
  function chooseScheme(slot: DraftSlot, code: string): void {
    const scheme: EntryScheme | null = code === '' ? null : { identifier: code, version: null };
    const key = keyOf(slot);
    const text = commonText(slot);
    if (text !== undefined) {
      schemesChosen.delete(key);
      void changeAt(slot, (place) => setDraftValue(place, text, scheme));
    } else if (scheme === null) {
      schemesChosen.delete(key);
    } else {
      schemesChosen.set(key, scheme);
    }
  }

  /** Sends a value typed at a place with its scheme; a scheme kept for it goes once sent. */
  async function commitValue(slot: DraftSlot, text: string): Promise<boolean> {
    const key = keyOf(slot);
    const scheme = schemeFor(slot);
    const took = await changeAt(slot, (place) => setDraftValue(place, text, scheme));
    if (took && schemesChosen.get(key) === scheme) {
      schemesChosen.delete(key);
    }
    return took;
  }

  function changeAt(
    slot: DraftSlot,
    send: (place: DraftPlace) => Promise<EditOutcome>,
  ): Promise<boolean> {
    return change(keyOf(slot), (draftId) =>
      send({ draft: draftId, term: slot.number, within: occurrencesOf(slot) }),
    );
  }

  // Writes the draft for a profile, shown at once (`Unanswered`).
  async function changeProfile(profile: ProfileKind): Promise<void> {
    await profileChosen.choose(profile, () =>
      change(WHOLE_DRAFT, (draftId) => setDraftProfile(draftId, profile)),
    );
  }

  // What is shown now, read anew after a wait.
  function shownNow(): Shown | undefined {
    return shown;
  }

  // An occurrence of a group with its identifier. A function, not a constant:
  // the status of the draft it was opened with is described before this
  // line runs.
  function placeNameOf(identifier: string, index: number): string {
    return identifiedName(countedName(i18n.groupName(identifier), index), identifier);
  }

  function messageText(message: Message): string {
    return i18n.t(message.name, message.values);
  }

  // A text that is a message, or already a name, such as that of a country.
  function textOf(text: Message | string): string {
    return typeof text === 'string' ? text : messageText(text);
  }

  // Where values that differ were found, as the texts of the tax law name it.
  function foundName(found: FoundInView): string {
    return i18n.t(FOUND_KEYS[found]);
  }

  // A country named in the language shown, as the suggestions of its field
  // name it.
  function countryName(code: string): string {
    return i18n.systemCodeName(COUNTRY_LIST, code);
  }

  // The menu of the tax law: the law checked on its button, which looks on
  // while one is, and each choice as an entry, a line before the countries
  // and before no check.
  function taxLawMenu(law: TaxLawView): TaxLawMenu {
    return {
      label: textOf(taxLawName(law, countryName)),
      on: lawOfChoice(law).kind === 'checked',
      labels: taxLawNames(law, countryName).map(textOf),
      entries: taxLawEntries(law, countryName, foundName).flatMap(
        (each): MenuEntry<TaxLawChoiceView>[] => {
          const item: MenuEntry<TaxLawChoiceView> = {
            kind: 'item',
            id: each.choice,
            label: textOf(each.label),
            disabled: !each.available,
            check: 'radio',
            checked: each.chosen,
            note: each.note === undefined ? undefined : messageText(each.note),
          };
          return each.parted ? [{ kind: 'separator' }, item] : [item];
        },
      ),
    };
  }

  // The term of a row as assistive technology names it: identifier, name and
  // place, so that the many fields and buttons of the table tell apart.
  function termOf(slot: DraftSlot): string {
    const identifier = slot.term === null ? String(slot.number) : slot.term.identifier;
    const name = slot.term === null ? '' : i18n.termName(slot.term.identifier);
    const field = [identifier, name].filter((part) => part !== '').join(' ');
    return [field, placeOf(slot, placeNameOf)].filter((part) => part !== '').join(', ');
  }

  // What a place means, short, as its hint says it: the description of its
  // term and an example of a value, each where there is one. The rest, such
  // as the codes of its list, is in its help.
  function hintOf(slot: DraftSlot): string | undefined {
    if (slot.term === null) {
      return undefined;
    }
    const parts = [i18n.description(slot.term.identifier), placeholderOf(slot)].filter(
      (part) => part !== undefined,
    );
    return parts.length === 0 ? undefined : parts.join('\n');
  }

  // The keys that open the help of a field, as its mark names them.
  const helpHint = $derived({
    text: i18n.t('field.help.hint'),
    keys: keysOf(fieldActions(MAC_OS).help, say, MAC_OS),
  });

  // The codes a place takes, each with its name in the language of the
  // interface, where its term takes codes of a list the interface names;
  // for a country or a currency, the common ones, named by the system.
  function codesOf(
    identifier: string,
  ): { code: string; name: string; note?: string | undefined }[] {
    const system = systemNamedListOf(identifier);
    if (system !== undefined) {
      return SYSTEM_NAMED_CODES[system].map((code) => ({
        code,
        name: i18n.systemCodeName(system, code),
      }));
    }
    const list = namedCodeListOf(identifier);
    if (list === undefined || draft === undefined) {
      return [];
    }
    // The codes of the country whose tax law the draft falls under come
    // first, where codes of the list belong to countries.
    const country = Object.hasOwn(CODE_COUNTRIES, list) ? taxLawCountry(draft.taxLaw) : undefined;
    const ofCountry =
      country === undefined
        ? []
        : (ALL_CODES[list] ?? []).filter((code) => belongsTo(list, code, country));
    return [
      ...ofCountry.map((code) => ({ code, recommended: false })),
      ...codesInOrder(list, draft.profile).filter(({ code }) => !ofCountry.includes(code)),
    ].map(({ code, recommended }) => ({
      code,
      name: i18n.codeName(list, code) ?? code,
      note: recommended ? i18n.t('draft.code.recommended') : undefined,
    }));
  }

  // The codes a coded place suggests while the user types: those its help
  // lists, then every other code the standard allows, named where the
  // system names them.
  // They are built once for each term, profile and language and kept: a
  // draft of many lines shows a unit field in each, with some 2000 codes.
  // A plain map on purpose: it is filled while the form is drawn and must not
  // make that drawing start again, as a reactive map would.
  // eslint-disable-next-line svelte/prefer-svelte-reactivity
  const suggestionsMade = new Map<string, ComponentProps<typeof TextField>['suggestions']>();

  function suggestionsFor(slot: DraftSlot): ComponentProps<typeof TextField>['suggestions'] {
    if (slot.term === null || draft === undefined) {
      return undefined;
    }
    const { identifier } = slot.term;
    const key = `${identifier} ${draft.profile} ${i18n.locale} ${taxLawCountry(draft.taxLaw) ?? ''}`;
    if (!suggestionsMade.has(key)) {
      suggestionsMade.set(key, makeSuggestions(identifier));
    }
    return suggestionsMade.get(key);
  }

  function makeSuggestions(identifier: string): ComponentProps<typeof TextField>['suggestions'] {
    const entries = suggestionsOf(
      identifier,
      codesOf(identifier),
      (list, code) =>
        isSystemNamedList(list)
          ? i18n.systemCodeName(list, code)
          : isNamedCodeList(list)
            ? i18n.codeName(list, code)
            : undefined,
      i18n.compareNames,
    );
    return entries.length === 0
      ? undefined
      : {
          entries,
          label: i18n.t('draft.suggestions.label', { name: i18n.termName(identifier) }),
          more: i18n.t('draft.suggestions.more'),
        };
  }

  // The name of a business term or group with its identifier, as the help
  // names what will do instead of a value.
  function subjectName(identifier: string): string {
    const name = isGroupIdentifier(identifier)
      ? i18n.groupName(identifier)
      : i18n.termName(identifier);
    return `${name} (${identifier})`;
  }

  // The problems a field says in its own words, below it: every one but a
  // missing value, which it says shortly (`missingShown`); the provisions of
  // tax law behind it name its help.
  function fieldProblems(slot: DraftSlot): ProblemKindView[] {
    return slot.problems.filter((problem) => !isMissingValue(problem));
  }

  // Whether a field says that its value is missing, shortly, below it and by
  // its frame: at once, as the draft comes filled from the PDF and its gaps
  // are what is looked for. The provisions behind it name its help.
  //
  // | The field                             | Says so |
  // | ------------------------------------- | ------- |
  // | missing a value the rules or law ask  | yes     |
  // | holding a value                       | no      |
  // | missing one nothing asks for          | no      |
  function missingShown(slot: DraftSlot): boolean {
    return slot.problems.some(isMissingValue);
  }

  // What the provisions of tax law ask for at a field, as its help says it:
  // that the value is required by which provisions (`draft.duty.byLaw`), said
  // once, and what will do instead, where anything does.
  //
  // | Provisions                         | Said                                 |
  // | ---------------------------------- | ------------------------------------ |
  // | one                                | required by it                       |
  // | two                                | required by the one and the other,   |
  // |                                    | once                                 |
  // | one with other values that will do | and what will do instead             |
  // | two naming the same other value    | that value once                      |
  function lawText(demands: readonly LegalDemandView[]): string {
    const demanded = i18n.t('draft.duty.byLaw', {
      source: i18n.together(demands.map((demand) => demand.source)),
    });
    const or = [...new Set(demands.flatMap((demand) => demand.or))];
    if (or.length === 0) {
      return demanded;
    }
    const others = i18n.either(or.map(subjectName));
    return `${demanded} ${i18n.t('draft.duty.or', { others })}`;
  }

  // Whether and when the value of a place is required under the profile of
  // the draft, a line for each demand of the rules.
  function dutyLinesOf(identifier: string): string[] {
    if (draft === undefined) {
      return [];
    }
    return dutyLines(dutiesOf(identifier, draft.profile)).flatMap((duty) =>
      dutyTexts(duty, draft.profile, {
        profile: (profile) => i18n.t(PROFILE_KEYS[profile]),
        group: (group) => i18n.groupName(group),
        condition: (text) => i18n.t(text.key, text.values),
        categories: (codes) => {
          const [only] = codes;
          const named =
            codes.length === 1 && only !== undefined
              ? i18n.codeName('vatCategory', only)
              : undefined;
          return named === undefined ? i18n.either(codes) : `${only ?? ''} (${named})`;
        },
        subjects: (identifiers) => i18n.either(identifiers.map(subjectName)),
      }).map((text) => i18n.t(text.key, text.values)),
    );
  }

  // What belongs into a place, in full, as its help says it: what its term
  // means, what kind of value it takes, an example in the notation of the
  // user, and the codes of its list, each where there is one.
  function helpOf(slot: DraftSlot): ComponentProps<typeof Field>['help'] {
    if (slot.term === null) {
      return undefined;
    }
    const { identifier, dataType } = slot.term;
    const example = exampleOf(identifier);
    const list = codeListKey(identifier);
    const paragraphs = [
      i18n.description(identifier),
      i18n.t(DATA_TYPE_KEYS[dataType]),
      example === undefined
        ? undefined
        : i18n.t('draft.help.example', { example: formOf(slot).show(example) }),
      list === undefined ? undefined : i18n.t(list),
      ...dutyLinesOf(identifier),
      ...(slot.requiredByLaw.length === 0 ? [] : [lawText(slot.requiredByLaw)]),
    ].filter((part) => part !== undefined);
    return {
      label: i18n.t('field.help.label', { name: i18n.termName(identifier) }),
      hint: helpHint,
      paragraphs,
      codes: codesOf(identifier),
    };
  }

  // An example of a value of the place, as the model gives it, if it gives
  // one.
  function placeholderOf(slot: DraftSlot): string | undefined {
    const example = slot.term === null ? undefined : exampleOf(slot.term.identifier);
    return example === undefined
      ? undefined
      : i18n.t('draft.placeholder', { example: formOf(slot).show(example) });
  }

  // How the field of a place shows its value and reads what is typed: days
  // and numbers in the notation of the user.
  function formOf(slot: DraftSlot): FieldForm {
    const list = slot.term === null ? undefined : codeListOf(slot.term.identifier);
    return fieldForm(
      slot.term?.dataType,
      i18n.notation,
      i18n.notationChosen,
      list === undefined ? undefined : ALL_CODES[list],
      list !== undefined && CLOSED_CODE_LISTS.has(list),
    );
  }

  // The notation numbers and days are shown and read in. Once it changes,
  // the fields are drawn anew from the values of the core: a text typed but
  // refused is dropped with its refusal, never read again in the other
  // notation, where it could mean another value.
  const notationKey = $derived(`${i18n.notation} ${String(i18n.notationChosen)}`);
  let notationBefore = untrack(() => notationKey);
  $effect.pre(() => {
    if (notationKey === notationBefore) {
      return;
    }
    notationBefore = notationKey;
    untrack(() => {
      if (shown !== undefined) {
        shown = withoutRefusals(shown, isFieldRefusal);
      }
    });
  });

  // The keys of the fields shown, in the order of the form, those in closed
  // rows as well: the next field is found among them.
  function fieldsInOrder(): string[] {
    return (sections ?? []).flatMap(placesOf).map(keyOf);
  }

  // Opens the rows a field stands in, where it can take the focus, and draws
  // it at once. A search stays: the user goes on typing and leads nowhere.
  function drawField(key: string): void {
    const slot = shownSlots.find((each) => keyOf(each) === key);
    if (slot?.settable !== true) {
      return;
    }
    for (const around of sectionsAlong(slot.path).map(keyAt)) {
      setRowOpen(around, true);
    }
    flushSync();
  }

  // Takes back what the field said of a text the user gave up: Escape, or
  // the old value typed again.
  function forgetRefusal(slot: DraftSlot): void {
    if (shown !== undefined) {
      shown = withoutProblem(shown, keyOf(slot));
    }
  }

  // Shows at the field why what was typed into it cannot be read.
  function refuse(slot: DraftSlot, reason: Message): void {
    if (shown !== undefined) {
      shown = refusedAtField(shown, keyOf(slot), reason);
    }
  }

  // A group a problem concerns, named with the occurrence it concerns, or
  // with the group alone where it concerns the group as a whole. For a gap,
  // the occurrences the conversion names end with the first one of the group
  // that is missing, so the group is named with its number.
  function groupNameAt(problem: GroupProblem): string {
    const place = placeOf(problem, placeNameOf);
    return place === ''
      ? identifiedName(i18n.groupName(problem.groupIdentifier), problem.groupIdentifier)
      : place;
  }

  // A value read at a place, shown as its field shows a value, but for line
  // breaks at its end: its origin follows on the same line.
  function candidateText(slot: DraftSlot, entry: DraftEntry): string {
    const origin = i18n.t(ORIGIN_KEYS[entry.origin]);
    const page = pageOf(entry);
    const value = formOf(slot).show(entry.text).trimEnd();
    return page === ''
      ? i18n.t('draft.candidate', { value, origin })
      : i18n.t('draft.candidate.onPage', { value, origin, page });
  }

  // What the button of a field that deletes does, said at it: it deletes the
  // field and asks first. Where a rule of the profile demands the value, the
  // hint says so first: it is what should stay, as where the field goes
  // with the last value of its group.
  function removeHint(slot: DraftSlot): string {
    const does = i18n.t('draft.hint.remove');
    return draft !== undefined && demanded(slot)
      ? i18n.t('draft.hint.removeRequired', {
          profile: i18n.t(PROFILE_KEYS[draft.profile]),
          does,
        })
      : does;
  }

  // What the key of a field does that shows its value in the e-invoice; nothing
  // where that states none.
  //
  // | The focus                              | The key shows                     |
  // | -------------------------------------- | --------------------------------- |
  // | in the field                           | the first value stated            |
  // | in the row of a value that is stated   | that one                          |
  // | in the row of one that is not          | nothing                           |
  function placeKeyOf(slot: DraftSlot): ((from: EventTarget | null) => void) | undefined {
    const first = statedValue(slot);
    if (first === undefined) {
      return undefined;
    }
    return (from) => {
      const row = from instanceof Element ? from.closest<HTMLElement>('[data-read]') : null;
      const value = row === null || isStatedAlone(slot) ? first : Number(row.dataset['read']);
      if (row === null || isStatedAlone(slot) || candidatesOf(slot)[value]?.stated === true) {
        showInXml(slot, value);
      }
    };
  }

  // A value read at a place as the names of its buttons say it: as it is shown,
  // and which of several that are shown alike.
  function readName(slot: DraftSlot, index: number): string {
    const shownAs = candidatesOf(slot).map((each) => formOf(slot).show(each.text).trimEnd());
    const value = shownAs[index] ?? '';
    const count = shownAs.filter((each) => each === value).length;
    const at = shownAs.slice(0, index + 1).filter((each) => each === value).length;
    return count > 1 ? `${value} (${i18n.t('app.position', { at, count })})` : value;
  }

  // The origin of the values of a place in words; nothing where they differ.
  function originText(slot: DraftSlot): string {
    const origin = valueOriginOf(slot);
    return origin === undefined ? '' : i18n.t(ORIGIN_KEYS[origin]);
  }
</script>

{#snippet valueControl(slot: DraftSlot, id: string)}
  {@const schemes = schemeOptions(slot)}
  {#if schemes.length > 0}
    <div class="draft__schemed">
      <div class="draft__scheme">
        <Select
          id="{id}-scheme"
          label={i18n.t('draft.scheme.label', { term: termOf(slot) })}
          value={schemeFor(slot)?.identifier ?? ''}
          options={schemes}
          disabled={!slot.settable}
          problem={schemeTone(slot, schemeFor(slot))}
          hint={i18n.t('draft.scheme.hint')}
          onchange={(code: string) => {
            chooseScheme(slot, code);
          }}
        />
      </div>
      {@render textControl(slot, id)}
    </div>
  {:else}
    {@render textControl(slot, id)}
  {/if}
{/snippet}
{#snippet textControl(slot: DraftSlot, id: string)}
  {#key `${notationKey} ${String(redrawn.get(keyOf(slot)) ?? 0)}`}
    <TextField
      {say}
      {id}
      value={fieldText(slot)}
      placeholder={placeholderOf(slot)}
      show={formOf(slot).show}
      read={formOf(slot).read}
      onrefuse={(reason: Message) => {
        refuse(slot, reason);
      }}
      onrevert={() => {
        forgetRefusal(slot);
      }}
      hint={hintOf(slot)}
      lines={linesOf(slot.term)}
      suggestions={suggestionsFor(slot)}
      disabled={!slot.settable}
      required={slot.requirement === 'required'}
      problem={valueTone(slot)}
      refused={shown?.problems.has(keyOf(slot)) === true}
      oncommit={(text: string) => commitValue(slot, text)}
      taken={i18n.t('draft.field.taken')}
      nextField={settings.shown.enterKey === 'moveOn'
        ? () => nextFieldOf(formPane, fieldsInOrder(), keyOf(slot), drawField)
        : undefined}
    />
  {/key}
{/snippet}
{#snippet valueNotes(slot: DraftSlot)}
  {@const changeProblem = shown?.problems.get(keyOf(slot))}
  {#if !slot.settable}
    <Note>{i18n.t('draft.field.notSettable')}</Note>
  {/if}
  <!-- Each kind of problem stands once at a place. -->
  <!-- The provisions of the tax law that ask for the value stand in one note
       that says once that it is missing: that is not said again, whether
       the law or the profile asks for it as well. It is read aloud alone:
       the frame and the asterisk of the field show it. -->
  {#if missingShown(slot)}
    <Note tone={problemTone('missing')} heard>{i18n.t('draft.problemKind.missing')}</Note>
  {/if}
  {#each fieldProblems(slot) as problem (problem)}
    <Note tone={problemTone(problem)}>{i18n.t(PROBLEM_KEYS[problem])}</Note>
  {/each}
  {#if slot.adjustment !== null}
    <Note tone="warning">
      {messageText(
        adjustmentMessage({
          ...slot.adjustment,
          written: formOf(slot).show(slot.adjustment.written),
        }),
      )}
    </Note>
  {/if}
  <!-- An amount that differs from what its parts make, after the problems:
       it never stands in the way, and the user may hide it. -->
  {#if settings.shown.differencesShown}
    {#each slot.hints as hint, index (index)}
      <Note tone="notice">{hintText(hint, hintWords)}</Note>
    {/each}
    {@render pageDifferenceNote(slot)}
  {/if}
  {#if changeProblem !== undefined}
    <Note tone="danger" role="alert">{messageText(changeProblem)}</Note>
  {/if}
{/snippet}
<!-- What the pages show otherwise than the e-invoice, with the button that leads
     to it there, where the pages can be shown and the place is known. -->
{#snippet pageDifferenceNote(slot: DraftSlot)}
  {@const difference = slot.pageDifference}
  {#if difference !== null}
    {@const place = difference.location}
    <div class="draft__noted">
      <Note tone="notice" inline>
        {messageText(
          pageDifferenceMessage(difference, draft?.pages.length ?? 0, formOf(slot).show),
        )}
      </Note>
      {#if place !== null && draft?.pdf === 'drawable'}
        <Button
          size="small"
          emphasis="quiet"
          icon={FileSearch}
          hint={i18n.t('draft.hint.showOnPage')}
          label={i18n.t('draft.pageDifference.showPlace', { place: termOf(slot) })}
          onclick={() => {
            void lead.showOnPage(place, toField(slot));
          }}
        />
      {/if}
    </div>
  {/if}
{/snippet}
{#snippet readValues(slot: DraftSlot)}
  <!-- The values read keep their order; the same value may be read twice.
       Each is a line of the height a field keeps free below it. -->
  {#each candidatesOf(slot) as candidate, index (index)}
    <div class="draft__candidate" data-read={index}>
      <Note tone="text" inline>{candidateText(slot, candidate)}</Note>
      {#if candidate.stated && !isStatedAlone(slot)}
        <Button
          size="small"
          emphasis="quiet"
          icon={CodeXml}
          hint={i18n.t('draft.hint.showInXml')}
          label={i18n.t('check.xml.showPlace', {
            place: [termOf(slot), readName(slot, index)].join(', '),
          })}
          onclick={() => {
            showInXml(slot, index);
          }}
        />
      {/if}
      {#if takeOverOf(slot, candidate) !== 'none'}
        <Button
          size="small"
          icon={Check}
          disabled={!slot.settable || takeOverOf(slot, candidate) === 'taken'}
          hint={i18n.t('draft.hint.takeOver')}
          label={i18n.t('draft.action.takeOver.label', {
            value: readName(slot, index),
            term: termOf(slot),
          })}
          onclick={() => {
            void changeAt(slot, (place) => setDraftValue(place, candidate.text, candidate.scheme));
          }}
        />
      {/if}
    </div>
  {/each}
{/snippet}
{#snippet fieldOf(slot: DraftSlot)}
  <Field
    name={slot.term === null ? String(slot.number) : i18n.termName(slot.term.identifier)}
    identifier={slot.term === null ? String(slot.number) : slot.term.identifier}
    found={findIn(nameOf(slot), query)}
    mark={keyOf(slot)}
    meta={metaOf(slot)}
    origin={originShownAt(slot) ? valueOriginOf(slot) : undefined}
    required={slot.requirement === 'required'}
    lacking={missingShown(slot)}
    help={helpOf(slot)}
    onplace={placeKeyOf(slot)}
    onpoint={() => {
      pointedKey = keyOf(slot);
    }}
    onfocus={() => {
      focusField(slot);
    }}
  >
    {#snippet control(id: string)}{@render valueControl(slot, id)}{/snippet}
    {#snippet actions()}{@render placeActions(slot)}{/snippet}
    {@render valueNotes(slot)}
    {@render readValues(slot)}
  </Field>
{/snippet}
{#snippet rowOf(section: FormSection, depth: number)}
  {@const brief = briefOf(section, filterContext.hasProblem)}
  {@const count = brief.missing.length}
  {@const wrong = brief.wrong.length}
  <RowSection
    key={sectionKey(section)}
    level={SECTION_LEVEL + depth}
    {depth}
    title={sectionTitle(section)}
    icon={iconOf(section)}
    typedAs={typedAsOf(section)}
    values={brief.values.map(({ slots, joinedBy }) => slots.map(shownText).join(joinedBy))}
    missing={brief.missing.slice(0, MISSING_NAMED).map(nameOf)}
    lacking={count}
    lackingSaid={i18n.t(count === 1 ? 'draft.row.missingOne' : 'draft.row.missing', { count })}
    missingSaid={(name: string) => i18n.t('draft.row.missingNamed', { name })}
    {wrong}
    wrongSaid={i18n.t(wrong === 1 ? 'app.problemsWrongOne' : 'app.problemsWrong', { count: wrong })}
    help={groupHelpOf(section)}
    current={section.key === addsToKey}
    open={rowOpen(section)}
    ontoggle={(open: boolean) => {
      turnRow(sectionKey(section), open);
    }}
    found={findIn(sectionTitle(section), query)}
    menu={menuOf(section)}
    onenter={() => {
      // The row of the lines is no place to add to: the line entered is.
      if (section.gathers !== true) {
        worksIn = section.path;
      }
    }}
    onpoint={(on: boolean) => {
      const key = sectionKey(section);
      if (on) {
        pointedRow = key;
      } else if (pointedRow === key) {
        pointedRow = undefined;
      }
    }}
    onfocusrow={(on: boolean) => {
      const key = sectionKey(section);
      if (on) {
        focusedRow = key;
      } else if (focusedRow === key) {
        focusedRow = undefined;
      }
    }}
  >
    <!-- The files of a supporting document, which no field holds. -->
    {#each section.gathers === true ? [] : filesAt(invoiceSource, section.path) as file, index (index)}
      <Note tone={file.missing === null ? 'text' : 'warning'} long>
        {#if file.missing === null}
          {i18n.t('draft.file.exported', { name: file.name })}
        {:else}
          {i18n.t('draft.file.notExported', { name: file.name })}
          {messageText(missingMessage(file.missing))}
        {/if}
      </Note>
    {/each}
    <!-- The places and the rows within keep the order the core gave the
         places: a row stands where its first place came. -->
    {#each section.parts as part (part.kind === 'slot' ? keyOf(part.slot) : sectionKey(part.section))}
      {#if part.kind === 'slot'}
        {@render fieldOf(part.slot)}
      {:else}
        {@render rowOf(part.section, depth + 1)}
      {/if}
    {/each}
  </RowSection>
{/snippet}
{#snippet placeActions(slot: DraftSlot)}
  <!-- A button shows only where it does something, and takes no place where
       it does not. A field that stays once its values go (`removal`), as
       the rules or the address demand it, is never deleted: it is emptied in
       the field itself. They stand in the order of the work: to look at what was
       read, to bring it back, and to delete last. On macOS, where F4 without fn is
       a key of the system, the Tab key stops at the first as well. -->
  <div class="draft__actions">
    {#if isStatedAlone(slot)}
      <Button
        emphasis="quiet"
        icon={CodeXml}
        tabStop={MAC_OS}
        hint={showInXmlHint}
        label={i18n.t('check.xml.showPlace', { place: termOf(slot) })}
        onclick={() => placeKeyOf(slot)?.(null)}
      />
    {/if}
    {#if wasRead(slot)}
      <Button
        icon={RotateCcw}
        hint={i18n.t('draft.hint.restore')}
        label={i18n.t('draft.action.restore.label', { term: termOf(slot) })}
        onclick={() => {
          void changeAt(slot, restoreDraftValue);
        }}
      />
    {/if}
    {#if slot.removal === 'deletes' && removable(slot)}
      <Button
        icon={Trash}
        hint={removeHint(slot)}
        label={i18n.t('draft.action.remove.label', { term: termOf(slot) })}
        onclick={() => {
          askToRemove(slot);
        }}
      />
    {/if}
  </div>
{/snippet}

<OverwriteQuestion
  bind:asked={overwriteAsked}
  onanswer={(answer: OverwriteAnswer) => {
    const told = answerOverwrite;
    answerOverwrite = undefined;
    told?.(answer);
  }}
/>
<DeleteQuestion
  bind:asked
  ondelete={(confirmed: Question) => {
    void deleteAsked(confirmed);
  }}
/>

<svelte:window {onkeydown} />

<section class="draft" class:draft--open={draft !== undefined}>
  {#if saveFailure !== undefined}
    <Note tone="danger" size="body" long role="alert">
      {i18n.t(SAVE_FAILURE_TEXT[saveFailure])}
    </Note>
  {/if}
  <!-- Stands as long as the draft is read-only: saving it once to a file of
       its own ends that. -->
  {#if draft?.readOnly === true}
    <Note tone="warning" size="body" long role="status">{i18n.t('draft.readOnly')}</Note>
  {/if}
  <!-- Stands as long as the draft just read is open: its draft file keeps the
       PDF, and says nothing of it any more. -->
  {#if draft !== undefined && draft.embeddedNote !== null}
    <Note tone="notice" size="body" long role="status">
      {embeddedNoteMessages(draft.embeddedNote).map(messageText).join(' ')}
    </Note>
  {/if}
  <!-- Stands as long as the draft is open: what of its e-invoice the export
       will lack is not over once it was read. -->
  {#if madeOf !== undefined}
    <div class="draft__source">
      <Note tone={madeOf.tone} size="body" long role="status">
        {madeOf.messages.map(messageText).join(' ')}
      </Note>
      {#if invoiceSource !== undefined && hasUntaken(invoiceSource)}
        <Button bind:this={detailsButton} onclick={() => untakenDialog?.show()}>
          {i18n.t('draft.source.details')}
        </Button>
      {/if}
    </div>
    <UntakenDialog
      bind:this={untakenDialog}
      draft={draftId}
      onplace={(location: string, back: () => void) => {
        void lead.show(location, toList(back));
      }}
    />
  {/if}
  <!-- Stands until the draft is saved with its history whole. -->
  {#if draft !== undefined && draft.historyNote !== null}
    <Note tone="warning" size="body" long role="status">
      {i18n.t(HISTORY_NOTE_TEXT[draft.historyNote])}
    </Note>
  {/if}

  {#if draft !== undefined}
    <!-- The menu that moves a pane to another edge, and what folds it, at
         the end of its title row, as the model sets them. -->
    {#snippet dockTools(dock: DockedPane)}
      <Menu
        label={i18n.t('draft.dock.place')}
        hint={i18n.t('draft.dock.place')}
        icon={Ellipsis}
        compact
        entries={DOCK_EDGES.map((edge) => ({
          kind: 'item' as const,
          id: edge,
          label: i18n.t(PLACE_LABEL[edge]),
          // The edge it stands at is no move; choosing another moves it and
          // closes the menu, as the model moves a panel to the other side.
          disabled: edge === dock.edge,
        }))}
        onchoose={(edge: DockEdge) => {
          dock.moveTo(edge);
        }}
      />
      <Button
        icon={FOLD_ICON}
        label={i18n.t('draft.dock.fold')}
        hint={i18n.t('draft.dock.fold')}
        onclick={dock.fold}
      />
    {/snippet}
    {#snippet pdfHead(dock: DockedPane, viewTools?: Snippet)}
      <PaneHead
        title={i18n.t('draft.pdf.title')}
        grab={dock.movable ? dock.grab : undefined}
        dragging={dock.dragging}
        middle={viewTools}
      >
        {#snippet tools()}
          {#if dock.movable}{@render dockTools(dock)}{/if}
        {/snippet}
      </PaneHead>
    {/snippet}
    {#snippet pdfColumn(dock: DockedPane)}
      <div class="draft__pdf pane" bind:this={pdfPane} onfocusout={leavePdf}>
        <!-- A new draft gets a view of its own: nothing of the pages of the
             draft before is kept. -->
        {#if draft.pdf === 'undrawable'}
          {@render pdfHead(dock)}
          <div class="draft__undrawable">
            <Note tone="warning">{i18n.t('draft.pdf.undrawable')}</Note>
          </div>
        {:else}
          {#key draftId}
            <PdfView
              bind:this={pdfView}
              pages={draft.pages}
              source={(page: number, pixels: number) => pageImageUrl(draftId, page, pixels)}
              text={(page: number) => pageText(draftId, page)}
              {say}
              pointed={settings.shown.markFillShown ? pointedMarks : []}
              focused={settings.shown.markFrameShown ? focusedMarks : []}
              focusedKey={focusedKey ?? (focusedMarks.length > 0 ? focusedRowKey : undefined)}
              onpage={(page: number) => {
                visiblePage = page;
              }}
              stood={pdfStood?.draft === draftId ? pdfStood.stand : undefined}
              onstand={(stand: ViewStand) => {
                pdfStood = { draft: draftId, stand };
              }}
            >
              {#snippet head(viewTools: Snippet)}
                {@render pdfHead(dock, viewTools)}
              {/snippet}
            </PdfView>
          {/key}
        {/if}
      </div>
    {/snippet}
    <!-- The e-invoice as it was read, whatever was changed in the draft: its title
         says so. Where its pages cannot be shown, its XML comes first. -->
    {#snippet documentColumn(dock: DockedPane)}
      <div class="draft__document" bind:this={pdfPane} onfocusout={leavePdf}>
        <DocumentPane
          bind:this={lead.pane}
          id={draftId}
          title={i18n.t('draft.document.title')}
          embedded={draft.pdf !== 'none'}
          xml={lead.xml}
          missed={lead.missed}
          marked={lead.marked}
          initialView={draft.pdf === 'undrawable' ? 'xml' : settings.shown.draftView}
          onview={(draftView: CheckView) => {
            keepArrangement({ draftView });
          }}
          onxml={lead.ask}
          askPages={() => Promise.resolve(draft.pdf === 'drawable' ? draft.pages : null)}
          back={lead.back}
          onback={() => void leadBack()}
          pane={dock}
          {dockTools}
          bind:stood={documentPagesStood}
          bind:bothStood={documentBothStood}
        />
      </div>
    {/snippet}
    {#snippet formColumn(dock: DockedPane)}
      <!-- The title row stays while the fields scroll: how many fields are
           open, which shows them alone when pressed, the search, the other
           filters, what opens and closes all rows, and what moves and folds
           the pane. -->
      <div class="draft__form-column pane">
        <PaneHead
          title={i18n.t('draft.form.title')}
          count={draft.slots.length > 0 ? openCount : undefined}
          grab={dock.movable ? dock.grab : undefined}
          dragging={dock.dragging}
        >
          {#snippet tools()}
            {#if draft.slots.length > 0}
              <Button
                icon={Search}
                label={i18n.t('draft.search.label')}
                hint={searchHint}
                pressed={searching}
                onclick={() => {
                  void toggleSearch();
                }}
              />
              <Button
                icon={anyRowOpen ? ListChevronsDownUp : ListChevronsUpDown}
                label={i18n.t(anyRowOpen ? 'draft.sections.closeAll' : 'draft.sections.openAll')}
                hint={i18n.t(anyRowOpen ? 'draft.sections.closeAll' : 'draft.sections.openAll')}
                onclick={() => {
                  setEverySectionOpen(!anyRowOpen);
                }}
              />
              <Menu
                bind:this={filterMenu}
                label={i18n.t('draft.filter.button')}
                hint={filterHint}
                icon={Funnel}
                compact
                badge={filtersInForce(acting)}
                entries={filterEntries}
                onchoose={chooseFilter}
              />
            {/if}
            {#if dock.movable}{@render dockTools(dock)}{/if}
          {/snippet}
          {#snippet below()}
            {#if draft.slots.length > 0}
              {#if searching}
                <div class="draft__search">
                  <SearchField
                    bind:this={searchField}
                    {say}
                    bind:value={query}
                    label={i18n.t('draft.search.label')}
                    placeholder={i18n.t('draft.search.short')}
                    aside={hits === undefined
                      ? undefined
                      : hits === 0
                        ? i18n.t('draft.search.foundNone')
                        : i18n.t('draft.search.found', { count: hits })}
                    onkeydown={(event: KeyboardEvent) => {
                      if (event.key === KEY.ArrowDown) {
                        event.preventDefault();
                        focusRowAt(formPane, 0);
                      }
                    }}
                  />
                </div>
              {/if}
              <!-- Says how many fields the filters leave, once they change. -->
              <div class="draft__shown" class:draft__shown--none={filtersInForce(acting) === 0}>
                <Note role="status" inline>
                  {filtersInForce(acting) === 0
                    ? ''
                    : i18n.t('draft.filter.shown', {
                        shown: shownSlots.length,
                        all: draft.slots.length,
                      })}
                </Note>
              </div>
            {/if}
          {/snippet}
        </PaneHead>
        <div
          class="draft__form"
          bind:this={formPane}
          {@attach scrollArea('y')}
          {@attach rowKeys({ setOpen: turnRow, ondelete: discardByKey })}
        >
          {#if wholeProblem !== undefined}
            <Note tone="danger" role="alert">{messageText(wholeProblem)}</Note>
          {/if}
          <!-- The reader names what it left out; the list keeps its order. -->
          {#each notes as note, index (index)}
            <Note tone="warning">{i18n.t(note.name, note.values)}</Note>
          {/each}
          {#if draft.slots.length === 0}
            <Note>
              {i18n.t(
                draft.madeFromInvoice === null ? 'draft.nothingFound' : 'draft.nothingInInvoice',
              )}
            </Note>
          {:else}
            {#if problemsHidden > 0}
              <div class="draft__hidden">
                <Note tone="warning">
                  {i18n.t('draft.filter.hiddenProblems', { count: problemsHidden })}
                </Note>
                {#if filter.page.kind !== 'all'}
                  <Button
                    onclick={() => {
                      filter = { ...filter, page: ALL_PAGES };
                    }}
                  >
                    {i18n.t('draft.filter.showAllPages')}
                  </Button>
                {/if}
              </div>
            {/if}
            {#if shownSlots.length === 0}
              <div class="draft__hidden">
                <Note>{i18n.t('draft.filter.none')}</Note>
                <Button
                  icon={FunnelX}
                  onclick={() => {
                    filter = NO_FILTER;
                  }}
                >
                  {i18n.t('draft.filter.reset')}
                </Button>
              </div>
            {/if}
            <FieldArea
              onpointleft={() => {
                pointedKey = undefined;
                pointedRow = undefined;
              }}
              onfocusleft={leaveFields}
            >
              {#each sections ?? [] as section (sectionKey(section))}
                {@render rowOf(section, 0)}
              {/each}
            </FieldArea>
          {/if}
        </div>
        <!-- What the asterisk after the name of a field says, once, in a quiet
             line at the lower right of the form that stays while the fields
             scroll. -->
        {#if anyRequired}
          <div class="draft__legend">
            <Note inline>{i18n.t('draft.requiredLegend', { mark: REQUIRED_MARK })}</Note>
          </div>
        {/if}
      </div>
    {/snippet}
    <!-- The form and, where it is shown, the PDF beside it at the edge the
         settings keep; either is dragged by its title row to another, and
         folds to a strip. -->
    <div class="draft__frame">
      <Dock
        bind:this={dock}
        main={formColumn}
        aside={!pdfShown ? undefined : invoiceSource === undefined ? pdfColumn : documentColumn}
        place={settings.shown.pdfPlace}
        shares={pdfShares}
        homes={PDF_HOMES}
        initial={untrack(() => FOLD_OF_SETTING[settings.shown.paneFolded])}
        least={invoiceSource === undefined ? PANE_LEAST : leastBeside}
        names={{
          main: i18n.t('draft.form.title'),
          aside: i18n.t(invoiceSource === undefined ? 'draft.pdf.title' : 'draft.document.title'),
        }}
        unfold={i18n.t('draft.dock.unfold')}
        split={i18n.t(invoiceSource === undefined ? 'draft.pdf.split' : 'draft.document.split')}
        bind:room={pdfRoom}
        bind:asideOpen={pdfOpen}
        onplace={(pdfPlace: DockEdge) => {
          keepArrangement({ pdfPlace });
        }}
        onshare={(axis: DockAxis, share: number) => {
          keepArrangement({ [SHARE_SETTING[axis]]: Math.round(share * SHARE_WHOLE) });
        }}
        onkeep={(kept: DockFold) => {
          keepArrangement({ paneFolded: SETTING_OF_FOLD[kept] });
        }}
      />
      {#if settings.shown.historyBarShown}
        <HistoryBar
          bind:this={historyBar}
          steps={historySteps}
          folders={draft.history.folders}
          marker={draft.history.marker}
          texts={historyTexts}
          {say}
          onseek={seekHistory}
          onshow={(id: number) => void showStep(id)}
          onpoint={(id: number | undefined) => {
            stepPointed = id;
          }}
          playShown={settings.shown.historyPlayShown}
          menu={stepMenu}
          onchoose={(entry: string, chosen: readonly number[]) => {
            chooseStepEntry(entry as StepEntry, chosen);
          }}
          ondelete={(chosen: readonly number[]) => void deleteSteps(chosen)}
          onedit={(id: number) => void editStep(id)}
          onreorder={(id: number, slot: number, before: boolean, into: number | null) =>
            changeHistory((draftId) => historyReorder(draftId, id, slot, before, into))}
          onrename={renameInHistory}
          onungroup={(id: number) => {
            void changeHistory((draftId) => historyUngroup(draftId, id));
          }}
          controls={controlMenu}
          oncontrol={(entry: string) => {
            chooseControl(entry as ControlEntry);
          }}
        />
      {/if}
    </div>
  {/if}
</section>

<style>
  .draft {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--draft-gap);
    width: 100%;
  }

  /* A draft fills the height the window leaves it: the PDF stands still in
     its column, and only the form scrolls in its own. Where something stands
     above it, the draft keeps a least height, and the content around scrolls
     as a whole. */
  .draft--open {
    flex: 1 1 auto;
    min-height: var(--draft-min-height);
  }

  /* With nothing above it, it is kept no higher than its form needs to show a
     field: above that the form alone scrolls. */
  .draft--open:has(> .draft__frame:first-child) {
    min-height: var(--draft-alone-min-height);
  }

  /* The bar of the history below takes its room on top of those heights, so
     that the form keeps what it needs. */
  .draft--open:has(:global(.history-bar)) {
    min-height: calc(var(--draft-min-height) + var(--draft-history-room));
  }

  .draft--open:has(> .draft__frame:first-child):has(:global(.history-bar)) {
    min-height: calc(var(--draft-alone-min-height) + var(--draft-history-room));
  }

  /* The panes, and below them the bar of the history across the whole width,
     as far from them as they are from each other. */
  .draft__frame {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr) auto;
    row-gap: var(--draft-history-gap);
    flex: 1;
    width: 100%;
    min-height: 0;
  }

  /* A value that names a scheme: the choice of the scheme before the text,
     as the scheme says what kind of value follows. */
  .draft__schemed {
    display: flex;
    align-items: center;
    gap: var(--draft-schemed-gap);
    min-width: 0;
  }

  .draft__scheme {
    flex: none;
    width: var(--scheme-choice-width);
  }

  .draft__schemed > :global(:last-child) {
    flex: 1;
    min-width: 0;
  }

  .draft__pdf {
    min-height: 0;
  }

  /* The column of the form: the row of the filters, then the fields, which
     scroll below it. */
  .draft__form-column {
    display: flex;
    flex-direction: column;
    gap: var(--draft-form-column-gap);
    min-width: 0;
    min-height: 0;
  }

  /* The space below the last section holds the frame of the section worked
     in, which stands beyond its edge: the area would cut it off there. A
     field brought into view keeps the same space to the edges. */
  .draft__form {
    container: form / inline-size;
    display: flex;
    flex: 1;
    flex-direction: column;
    align-items: center;
    gap: var(--draft-form-gap);
    padding-block-end: var(--form-inset);
    scroll-padding-block: var(--form-inset);
    min-width: 0;
    min-height: 0;
  }

  /* Without the row of the filters above it, the form keeps off the upper
     edge of its column as well. */
  .draft__form:first-child {
    padding-block-start: var(--form-inset);
  }

  .draft__undrawable {
    padding: var(--form-inset);
  }

  .draft__search,
  .draft__shown {
    flex: none;
    padding: var(--draft-below-head-padding);
  }

  .draft__shown--none {
    padding: 0;
  }

  .draft__legend {
    display: flex;
    flex: none;
    justify-content: flex-end;
    padding: var(--draft-legend-padding);
  }

  /* The e-invoice beside the form fills its pane as the PDF does. */
  .draft__document {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr);
    min-width: 0;
    min-height: 0;
  }

  /* The note of the e-invoice, the button to its list behind it. */
  .draft__source {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--draft-source-gap);
  }

  .draft__hidden {
    display: flex;
    align-self: stretch;
    align-items: center;
    gap: var(--draft-hidden-gap);
  }

  .draft__candidate,
  .draft__noted,
  .draft__actions {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--icon-button-gap);
  }

  /* The note takes the room there is, its button stays beside it. */
  .draft__noted {
    flex-wrap: nowrap;
    align-items: center;
  }

  /* A value read keeps its line breaks. */
  .draft__candidate {
    align-items: center;
    white-space: pre-line;
    min-height: var(--field-note-height);
  }
</style>
