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
  import { type ComponentProps, tick, untrack } from 'svelte';

  import { APP_ACTIONS, FORM_ACTIONS, RIBBON_MENUS } from '#lib/app/actions.ts';
  import { DEFAULT_SETTINGS, SHARE_WHOLE, settings } from '#lib/app/settings.svelte.ts';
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
  import {
    everySection,
    fieldRowKey,
    findIn,
    type OutlineChoice,
    outlineEntries,
    type OutlineTarget,
    outlineRows,
    PROBLEM_MARK,
    searchedRows,
  } from '#lib/draft/outline.ts';
  import {
    keepsRead,
    type DeleteQuestion as Question,
    removalNotes,
  } from '#lib/draft/questions.ts';
  import {
    type HistoryWay,
    STEP_KEYS,
    type StepEntry,
    stepSubject,
    withOthers,
  } from '#lib/draft/steps.ts';
  import {
    type FormSection,
    formSections,
    originSections,
    sectionsHolding,
    pathKey,
    sectionsAlong,
    standsWithin,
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
    COMMON_SCHEMES,
    SCHEME_CODES,
    schemeOf,
    schemeOfTerm,
    type Shown,
    shownOf,
    takes,
    wasRead,
    WHOLE_DRAFT,
  } from '#lib/draft/slots.ts';
  import {
    countByTone,
    countMessages,
    type DraftHint,
    type DraftHints,
    type DraftProblem,
    type DraftStatus,
    hintsOf,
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
    hintText,
    type HintWords,
    representativeMessage,
    taxLawMessage,
    isMissingValue,
    keptMessage,
    FOUND_KEYS,
    lawOfChoice,
    lawToMend,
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
    SAVE_FAILURE_TEXT,
    type SaveAllResult,
  } from '#lib/draft/summary.ts';
  import type { Message } from '#lib/file/summary.ts';
  import { joinParts, withoutExtension } from '#lib/i18n/format.ts';
  import { i18n, say } from '#lib/i18n/i18n.svelte.ts';
  import { AMOUNT_PLACES, showNumber } from '#lib/i18n/notation.ts';
  import type { DraftEntry } from '#lib/ipc/bindings/DraftEntry.ts';
  import type { SaveOutcome } from '#lib/ipc/bindings/SaveOutcome.ts';
  import type { DraftSlot } from '#lib/ipc/bindings/DraftSlot.ts';
  import type { LegalDemandView } from '#lib/ipc/bindings/LegalDemandView.ts';
  import type { EntryScheme } from '#lib/ipc/bindings/EntryScheme.ts';
  import type { EditOutcome } from '#lib/ipc/bindings/EditOutcome.ts';
  import type { GroupPlace } from '#lib/ipc/bindings/GroupPlace.ts';
  import type { GroupProblem } from '#lib/ipc/bindings/GroupProblem.ts';
  import type { GroupStep } from '#lib/ipc/bindings/GroupStep.ts';
  import type { PlaceAt } from '#lib/ipc/bindings/PlaceAt.ts';
  import type { MovedView } from '#lib/ipc/bindings/MovedView.ts';
  import type { StepView } from '#lib/ipc/bindings/StepView.ts';
  import type { InvoiceDraft as InvoiceDraftData } from '#lib/ipc/bindings/InvoiceDraft.ts';
  import type { OriginKind } from '#lib/ipc/bindings/OriginKind.ts';
  import type { TaxLawChoiceView } from '#lib/ipc/bindings/TaxLawChoiceView.ts';
  import type { TaxLawView } from '#lib/ipc/bindings/TaxLawView.ts';
  import type { FoundInView } from '#lib/ipc/bindings/FoundInView.ts';
  import type { ProblemKindView } from '#lib/ipc/bindings/ProblemKindView.ts';
  import type { PageLocation } from '#lib/ipc/bindings/PageLocation.ts';
  import type { ProfileKind } from '#lib/ipc/bindings/ProfileKind.ts';
  import { COUNTRY_LIST, isGroupIdentifier } from '#lib/i18n/translate.ts';
  import type { MessageKey } from '#lib/i18n/translate.ts';
  import { closeDraft, saveDraft } from '#lib/ipc/draft-invoice.ts';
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
    redoDraftChange,
    setDraftValue,
    undoDraftChange,
  } from '#lib/ipc/edit-draft.ts';

  import Check from '@lucide/svelte/icons/check';
  import Calculator from '@lucide/svelte/icons/calculator';
  import CircleAlert from '@lucide/svelte/icons/circle-alert';
  import Funnel from '@lucide/svelte/icons/funnel';
  import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
  import FunnelX from '@lucide/svelte/icons/funnel-x';
  import RotateCcw from '@lucide/svelte/icons/rotate-ccw';
  import Trash from '@lucide/svelte/icons/trash';

  import Button from './base/Button.svelte';
  import { announce } from './base/announce.ts';
  import { toast, type ToastMessage } from './base/toast.svelte.ts';
  import ChangedFileQuestion, { type ChangedFileAnswer } from './ChangedFileQuestion.svelte';
  import DeleteQuestion from './DeleteQuestion.svelte';
  import { actionOfKey, keysOf, MAC_OS } from './base/actions.ts';
  import { fieldActions } from './base/field-help.ts';
  import { focusWindowPart, whenFocusLeft } from './base/focus.ts';
  import Note from './base/Note.svelte';
  import PdfView from './base/PdfView.svelte';
  import type { ViewStand } from './base/pdf-view.ts';
  import Splitter from './base/Splitter.svelte';
  import Select from './base/Select.svelte';
  import Field from './base/Field.svelte';
  import {
    fieldMarks,
    fieldPosition,
    focusFieldAt,
    focusMarkedField,
    nextFieldOf,
    REQUIRED_MARK,
  } from './base/fields.ts';
  import Menu from './base/Menu.svelte';
  import type { Fact } from './base/facts.ts';
  import type { MenuEntry, MenuItem } from './base/menu.ts';
  import FieldArea from './base/FieldArea.svelte';
  import Section from './base/Section.svelte';
  import {
    focusSection,
    openSections,
    sectionOpen,
    setSectionOpen,
  } from './base/sections.svelte.ts';
  import {
    paneFits,
    pixelsOf,
    shareKeeping,
    sideWidths,
    type SplitSide,
    type SplitSpan,
  } from './base/split.ts';
  import Tree from './base/Tree.svelte';
  import OutlineHead from './OutlineHead.svelte';
  import SectionTools from './SectionTools.svelte';
  import type { TreeRow } from './base/tree.ts';
  import TextField from './base/TextField.svelte';

  let {
    initial,
    pdfShown = $bindable(true),
    pdfRoom = $bindable(true),
    outlineRoom = $bindable(true),
    showing = $bindable(false),
    openName = $bindable(),
    unsaved = $bindable(false),
    standard = $bindable(),
    status = $bindable(),
    additions = $bindable(),
    taxLaw = $bindable(),
    covered = false,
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
     * The window has room for the outline beside the form and the PDF; where
     * it has none, the outline gives way whatever the setting says.
     */
    outlineRoom?: boolean;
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
  } = $props();
  // The draft as shown; none once it is closed. It starts from what the
  // window read, and follows the answers of the core from then on.
  let shown = $state<Shown | undefined>(untrack(() => shownOf(initial)));
  // Why the draft was not saved the last time; none once it is.
  let saveFailure = $state<SaveFailure>();
  // Where the PDF stands beside the form, and its share of the width, as the
  // settings hold them; the share in thousandths there. While the line is
  // moved, the share follows it here, and is kept once the line is set. It
  // stays while the PDF is hidden, for when it is shown again.
  const pdfRight = $derived(settings.shown.pdfSide === 'right');
  let pdfShare = $derived(settings.shown.pdfShare / SHARE_WHOLE);
  // The splitter measures the share of the side on its left: the PDF, or,
  // where the PDF stands right, the form.
  const firstShare = $derived(pdfRight ? 1 - pdfShare : pdfShare);
  const firstHome = $derived(
    pdfRight
      ? 1 - DEFAULT_SETTINGS.pdfShare / SHARE_WHOLE
      : DEFAULT_SETTINGS.pdfShare / SHARE_WHOLE,
  );

  function pdfShareOf(first: number): number {
    return pdfRight ? 1 - first : first;
  }

  function keepPdfShare(first: number): void {
    // A width that cannot be kept stays shown, and is kept with the next change.
    settings
      .keepNow({ pdfShare: Math.round(pdfShareOf(first) * SHARE_WHOLE) })
      .catch(() => undefined);
  }

  // The outline of the draft stands at an edge of the window, beside the PDF
  // and the form; its side and its share of the width are settings, as those
  // of the PDF are, and its share follows the line while that is moved.
  const outlineRight = $derived(settings.shown.outlineSide === 'right');
  let outlineShare = $derived(settings.shown.outlineShare / SHARE_WHOLE);
  // The splitter measures the share of the side on its left: the outline,
  // or, where the outline stands right, the rest.
  const outlineFirstShare = $derived(outlineRight ? 1 - outlineShare : outlineShare);
  const outlineHome = $derived(
    outlineRight
      ? 1 - DEFAULT_SETTINGS.outlineShare / SHARE_WHOLE
      : DEFAULT_SETTINGS.outlineShare / SHARE_WHOLE,
  );

  function outlineShareOf(first: number): number {
    return outlineRight ? 1 - first : first;
  }

  // While the outline is moved, the form keeps its width and the PDF beside
  // it takes or gives what the outline does, down to its least width; from
  // then on the form gives way, as it does while the PDF is hidden. The
  // width the form keeps is measured when the move begins and forgotten once
  // the line is set, which keeps the share of the PDF it came to.
  //
  // | The outline        | PDF shown, above its least | PDF at its least  | PDF hidden        |
  // | ------------------ | -------------------------- | ----------------- | ----------------- |
  // | made wider         | the PDF narrower           | the form narrower | the form narrower |
  // | made narrower      | the PDF wider              | the PDF wider     | the form wider    |
  // | the window resized | both keep their shares     | the same          | the same          |
  let formKept: number | undefined;

  // Where the PDF and the form stand, in pixels, with the line of the
  // outline at a share of its first side; none before the frame is measured
  // or where a least width is not known.
  function panesSpan(outlineFirst: number): SplitSpan | undefined {
    const lengths = frameLengths;
    if (lengths === undefined || outlineLeast === undefined) {
      return undefined;
    }
    const sides = sideWidths(outlineFirst, {
      left: 0,
      width: lengths.width - lengths.gutter,
      gutter: lengths.gutter,
      minFirst: outlineLeast.first,
      minSecond: outlineLeast.second,
    });
    const span: SplitSpan = {
      left: 0,
      width: (outlineRight ? sides.first : sides.second) - lengths.gutter,
      gutter: lengths.gutter,
      minFirst: pdfRight ? lengths.form : lengths.pdf,
      minSecond: pdfRight ? lengths.pdf : lengths.form,
    };
    return Object.values(span).every(Number.isFinite) ? span : undefined;
  }

  function moveOutline(first: number): void {
    const before = pdfSeen ? panesSpan(outlineFirstShare) : undefined;
    const after = pdfSeen ? panesSpan(first) : undefined;
    if (before !== undefined && after !== undefined) {
      const form: SplitSide = pdfRight ? 'first' : 'second';
      formKept ??= sideWidths(firstShare, before)[form];
      pdfShare = pdfShareOf(shareKeeping(form, formKept, after));
    }
    outlineShare = outlineShareOf(first);
  }

  function keepOutlineShare(first: number): void {
    // The share of the PDF the move came to is kept with that of the outline.
    const moved = formKept === undefined ? {} : { pdfShare: Math.round(pdfShare * SHARE_WHOLE) };
    formKept = undefined;
    settings
      .keepNow({ outlineShare: Math.round(outlineShareOf(first) * SHARE_WHOLE), ...moved })
      .catch(() => undefined);
  }

  // The outline gives way where the window is too narrow for it: the form,
  // and the PDF beside it, keep their least widths. It comes back once there
  // is room. The least widths are those of the tokens the grid is laid out
  // with, read where the panes stand.
  //
  // | Setting | Width of the panes                          | Outline |
  // | ------- | ------------------------------------------- | ------- |
  // | off     | any                                         | hidden  |
  // | on      | holds the outline, the gutters and the rest | shown   |
  // | on      | narrower                                    | hidden  |
  // | on      | not measured yet, or the tokens unknown     | shown   |
  //
  // The least widths of the outline and of the rest are handed to its
  // splitter in pixels as well: it cannot read a sum in CSS, and it learns
  // so that they changed, as when the PDF is shown or hidden.
  // None before the frame is drawn, and null once it is gone with the draft.
  let frame = $state<HTMLElement | null>();
  let outlineLeast = $state<{ readonly first: number; readonly second: number }>();
  // The width of the frame and the lengths of its tokens, in pixels, as last
  // measured: what the PDF gives way by while the outline is moved.
  let frameLengths:
    | {
        readonly width: number;
        readonly gutter: number;
        readonly pdf: number;
        readonly form: number;
      }
    | undefined;
  const outlineShown = $derived(settings.shown.outlineShown && outlineRoom);
  // The PDF gives way after the outline, where there is no room for it and
  // the form alone, as in a small window or where the interface is shown very
  // large. It comes back once there is.
  const pdfSeen = $derived(pdfShown && pdfRoom);
  // How the PDF of the draft stood: hidden or given way, it comes back with
  // its zoom and at its place. Its view reads it only as it is put up.
  let pdfStood = $state.raw<{ readonly draft: number; readonly stand: ViewStand }>();

  function measureFrame(): void {
    if (frame === undefined || frame === null) {
      return;
    }
    const style = getComputedStyle(frame);
    const rootFont = Number.parseFloat(getComputedStyle(document.documentElement).fontSize);
    const least = (token: string): number => pixelsOf(style.getPropertyValue(token), rootFont);
    const gutter = least(SPLIT_GUTTER);
    pdfRoom = paneFits(frame.clientWidth, least(PDF_LEAST), gutter, least(FORM_LEAST));
    const rest = least(FORM_LEAST) + (pdfSeen ? least(PDF_LEAST) + gutter : 0);
    outlineRoom = paneFits(frame.clientWidth, least(OUTLINE_LEAST), gutter, rest);
    const pane = least(OUTLINE_LEAST);
    frameLengths = {
      width: frame.clientWidth,
      gutter,
      pdf: least(PDF_LEAST),
      form: least(FORM_LEAST),
    };
    outlineLeast =
      Number.isNaN(pane) || Number.isNaN(rest)
        ? undefined
        : outlineRight
          ? { first: rest, second: pane }
          : { first: pane, second: rest };
  }

  $effect(() => {
    if (frame === undefined || frame === null) {
      return undefined;
    }
    // Measured here as well, so that it is measured anew when the PDF is
    // shown or hidden: the rest needs more or less room then.
    measureFrame();
    const watch = new ResizeObserver(measureFrame);
    watch.observe(frame);
    return () => {
      watch.disconnect();
    };
  });
  // Changes go to the core one after the other, so that the last thing the
  // user did is what the core holds at the end.
  const sendInTurn = inTurn();

  const draft = $derived(shown?.draft);
  const notes = $derived(
    draft === undefined ? [] : pageNoteMessages(draft.pages.map((page) => page.notes)),
  );
  const draftId = $derived(draft?.id ?? 0);
  // The places of the draft the user points at and edits, by their keys: the
  // view of the PDF marks where their values stand.
  let pointedKey = $state<string>();
  let focusedKey = $state<string>();
  // The frame stays while the user looks into the PDF beside the field: the
  // focus going from a field into the view keeps it, and leaving the view
  // again takes it away unless a field took the focus.
  let pdfPane = $state<HTMLElement>();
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
      () => pdfPane,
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
      label: i18n.t('draft.recalculated.short', {
        field: fieldNameOf(each.slot),
        calculated: hintWords.amount(each.hint.calculated),
        written: hintWords.amount(each.hint.written),
      }),
      icon: Calculator,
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
  // Whether a field shown demands a value: only then the legend of its
  // asterisk stands in the row above the form.
  const anyRequired = $derived(shownSlots.some((slot) => slot.requirement === 'required'));
  const sections = $derived(
    draft === undefined ? undefined : formSections(shownSlots, filtersInForce(acting) > 0),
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

  /** What a choice of the filter list is: a page, a filter to switch, or all off. */
  type FilterChoice = PageChoice | 'problems' | 'required' | 'changed' | 'reset';

  function countOf(choice: Partial<FormFilter>): string {
    return String(countWith(draft?.slots ?? [], filter, choice, filterContext));
  }

  // The list of the filter button: the pages as one choice, the filters to
  // tick, and one entry that sets them all off.
  const filterEntries: readonly MenuEntry<FilterChoice>[] = $derived([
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
  // | Ctrl+Shift+L  | shows fields                            | the filters opened |
  // | Ctrl+Shift+L  | no draft, or one nothing was found in   | nothing            |
  // | Ctrl+Shift+L  | covered, as by the start page           | nothing            |
  // | Ctrl+Shift+L  | a dialog is open                        | nothing            |
  // | any other     | any                                     | nothing            |
  function onkeydown(event: KeyboardEvent): void {
    if (covered || document.querySelector(OPEN_DIALOG) !== null) {
      return;
    }
    if (actionOfKey(FORM_ACTIONS, event) === 'filter' && filterMenu !== undefined) {
      event.preventDefault();
      filterMenu.openMenu();
    }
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
  /** The tokens of the least widths of the panes and of the gutter between them. */
  const OUTLINE_LEAST = '--outline-pane-min-width';
  const PDF_LEAST = '--pdf-pane-min-width';
  const FORM_LEAST = '--form-pane-min-width';
  const SPLIT_GUTTER = '--split-gutter';
  /** What finds a dialog that is closed, among the elements around one in it. */
  const CLOSED_DIALOG = 'dialog:not([open])';
  /** What finds a dialog that is open: it has the keys to itself. */
  const OPEN_DIALOG = 'dialog[open]';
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
  function sectionTitle(section: FormSection): string {
    return titleOf(section.step);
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
    return i18n.t('draft.outline.field', { name, identifier });
  }

  // What is added to: the section worked in last while the draft still has
  // it, else the invoice itself (`targetOf`).
  const addsTo = $derived(targetOf(worksIn, draft?.slots ?? []));

  // The section that is added to is marked, by its key, once the user chose
  // one: a draft just read shows no frame, though the invoice is added to.
  const addsToKey = $derived(worksIn === undefined ? undefined : pathKey(addsTo));

  // A section is open in the outline as it is in the form: opening or
  // closing it in one does so in the other. A field with the focus stands in
  // open sections, so its row is shown (`outlineAt`); the outline does not
  // follow the form while that is only scrolled.
  function rowOpen(section: FormSection): boolean {
    return sectionOpen(sectionKey(section));
  }

  const outlineAt = $derived(fieldFocused === undefined ? undefined : fieldRowKey(fieldFocused));

  // What the outline is searched for (OutlineHead.svelte). The search acts in
  // the outline only: the form keeps showing what its filters leave.
  let outlineQuery = $state('');
  const outlineSearched = $derived(outlineQuery.trim() !== '');

  // Whether a row matches the search: a section by its title, a field by the
  // name of its term or by its identifier, as its hint shows both.
  function outlineMatches(target: OutlineTarget): boolean {
    if (target.kind === 'section') {
      return findIn(sectionTitle(target.section), outlineQuery) !== undefined;
    }
    return (
      findIn(nameOf(target.slot), outlineQuery) !== undefined ||
      findIn(identifierOf(target.slot), outlineQuery) !== undefined
    );
  }

  // Whether a section shown is open.
  const anySectionOpen = $derived(
    everySection(sections ?? []).some((section) => sectionOpen(sectionKey(section))),
  );

  /** Opens or closes every section, in the outline and the form alike. */
  function setEverySectionOpen(open: boolean): void {
    for (const section of everySection(sections ?? [])) {
      setSectionOpen(sectionKey(section), open);
    }
  }

  // The tree of the outline while it is shown, to give it the focus.
  // None while it is not drawn: a tree taken down leaves null behind.
  let outlineView = $state<{
    focus: (key?: string) => boolean;
    keyWithFocus: () => string | undefined;
  } | null>();
  // The column of the outline while it is drawn, to tell whether it holds
  // the focus.
  let outlineNav = $state<HTMLElement | null>();
  // The splitter of the outline while it is drawn, which stands beside it.
  let outlineSplit = $state<{ hasFocus: () => boolean; focus: () => void } | null>();

  // The outline keeps or gives away the focus before it is taken from the
  // page, whatever takes it: the window too narrow, its switch or the
  // settings, or its moving to the other side, where it is drawn anew with
  // its splitter. Once it is gone, the focus would be on nothing.
  //
  // | The outline, the focus in it        | The focus                       |
  // | ----------------------------------- | ------------------------------- |
  // | goes, the focus on a row, in its    | to the part of the window that  |
  // | menu or on its splitter             | takes it when a control goes    |
  // | moves to the other side, the focus  | on the same row drawn anew      |
  // | on a row                            |                                 |
  // | moves, the focus in its menu        | on the row the keys are on      |
  // | moves, the focus on its splitter    | on the splitter drawn anew      |
  // | goes or moves, the focus elsewhere  | stays                           |
  // | moves, the focus gone elsewhere     | stays                           |
  // | meanwhile                           |                                 |
  let outlineRefocus: { readonly row: string | undefined; readonly splitter: boolean } | undefined;

  $effect.pre(() => {
    const now = { shown: outlineShown, right: outlineRight };
    untrack(() => {
      const onSplitter = outlineSplit?.hasFocus() === true;
      if (!onSplitter && outlineNav?.contains(document.activeElement) !== true) {
        return;
      }
      if (now.shown) {
        outlineRefocus = { row: outlineView?.keyWithFocus(), splitter: onSplitter };
      } else {
        focusWindowPart(formPane);
      }
    });
  });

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

  $effect(() => {
    const moved = { shown: outlineShown, right: outlineRight };
    untrack(() => {
      const refocus = outlineRefocus;
      outlineRefocus = undefined;
      if (refocus === undefined || !moved.shown) {
        return;
      }
      // The tree and the splitter drawn anew are bound to their places once
      // the turn is done.
      void tick().then(() => {
        const active = document.activeElement;
        if (active !== null && active !== document.body) {
          return;
        }
        if (refocus.splitter) {
          outlineSplit?.focus();
        } else if (outlineView?.focus(refocus.row) !== true) {
          focusWindowPart(formPane);
        }
      });
    });
  });

  // The rows of the outline as the tree draws them.
  //
  // | Row                                      | Shown                              |
  // | ---------------------------------------- | ---------------------------------- |
  // | a section                                | its heading as in the form         |
  // | a section with problems in it            | their count at its end, as its     |
  // |                                          | heading counts them                |
  // | the section worked in                    | the bar at its side                |
  // | a section that one stands in             | the fainter bar                    |
  // | a field                                  | the name of its term; the name     |
  // |                                          | with the identifier as its hint    |
  // | a field of a place without a term        | its number, also as its hint       |
  // | a field with a problem                   | a mark at its end                  |
  const outlineTree: TreeRow<OutlineTarget>[] = $derived(
    (outlineSearched
      ? searchedRows(sections ?? [], outlineMatches)
      : outlineRows(sections ?? [], rowOpen)
    ).map((row): TreeRow<OutlineTarget> => {
      const { target } = row;
      const shape = {
        id: target,
        key: row.key,
        depth: row.depth,
        expandable: row.expandable,
        open: row.open,
      };
      if (target.kind === 'field') {
        const name = nameOf(target.slot);
        return {
          ...shape,
          label: name,
          // A place without a term is named by its number alone.
          hint: target.slot.term === null ? name : identifiedName(name, identifierOf(target.slot)),
          found: outlineSearched ? findIn(name, outlineQuery) : undefined,
          aside: filterContext.hasProblem(target.slot) ? PROBLEM_MARK : undefined,
          asideSaid: i18n.t('draft.outline.problem'),
          warns: true,
        };
      }
      const { section } = target;
      const title = sectionTitle(section);
      return {
        ...shape,
        label: title,
        // Where its number stands before its name, a letter still finds it.
        typedAs: section.step === undefined ? title : i18n.groupName(section.step.groupIdentifier),
        hint: title,
        found: outlineSearched ? findIn(title, outlineQuery) : undefined,
        aside: section.problems > 0 ? String(section.problems) : undefined,
        asideSaid: i18n.t('draft.section.problems', { count: section.problems }),
        warns: true,
        mark:
          addsToKey === undefined
            ? undefined
            : section.key === addsToKey
              ? 'here'
              : standsWithin(addsToKey, section.key)
                ? 'branch'
                : undefined,
      };
    }),
  );

  // What choosing a row of the outline does.
  //
  // | Row         | Done                                                        |
  // | ----------- | ----------------------------------------------------------- |
  // | a field     | shown in the form with the focus in it (`reveal`)           |
  // | a section   | worked in from then on, so that adding goes to it and it is |
  // |             | framed; opened in the form with the sections it stands in,  |
  // |             | its heading focused and so scrolled into view               |
  async function chooseInOutline(target: OutlineTarget): Promise<void> {
    if (target.kind === 'field') {
      await reveal(keyOf(target.slot));
      return;
    }
    const { section } = target;
    worksIn = section.path;
    openSections(sectionsAlong(section.path).map(keyAt));
    await tick();
    focusSection(formPane, keyAt(section.key));
  }

  // The menu of a row of the outline (`outlineEntries`), and what its
  // entries do: what is added to a section goes there, and it is worked in
  // from then on, as where "Add" was chosen in it; deleting asks first, as
  // the buttons in the form do. The row names the section, so what adding
  // offers stands under the name of what its entries do. The keys of the
  // rows count occurrences by their place, and an occurrence exchanged for
  // another at the same place looks like a changed value; so every change
  // of the draft may make a key name another row, and an open menu closes
  // with it, also where the answer to a change made before it opened comes
  // late: closing it then is meant. It stays open while the outline is
  // drawn anew for anything else, as while the PDF scrolls or a check
  // finishes.
  const outlineRevision = $derived(
    draft === undefined ? undefined : JSON.stringify([draft.id, draft.revision]),
  );
  const outlineMenu = $derived({
    revision: outlineRevision,
    label: (row: TreeRow<OutlineTarget>) => i18n.t('draft.outline.actions', { name: row.label }),
    entries: (target: OutlineTarget) =>
      outlineEntries(target, {
        additions: (section: FormSection) =>
          additionsAt(section.path, i18n.t(RIBBON_MENUS.add.button.label)),
        discardable: canDiscard,
        names: {
          discard: i18n.t('draft.outline.discard'),
          remove: i18n.t('draft.outline.remove'),
          restore: i18n.t('draft.outline.restore'),
          noActions: i18n.t('draft.outline.noActions'),
          nothing: i18n.t('app.addEmptyHint'),
        },
      }),
    onchoose: (target: OutlineTarget, choice: OutlineChoice) => {
      void chooseInOutlineMenu(target, choice);
    },
  });

  async function chooseInOutlineMenu(target: OutlineTarget, choice: OutlineChoice): Promise<void> {
    switch (choice.kind) {
      case 'add':
        worksIn = target.section.path;
        await add(choice.places);
        return;
      case 'discard':
        askToDiscard(target.section, sectionTitle(target.section), true);
        return;
      case 'remove':
        if (target.kind === 'field') {
          askToRemove(target.slot, true);
        }
        return;
      case 'restore':
        if (target.kind === 'field') {
          await changeAt(target.slot, restoreDraftValue);
        }
    }
  }

  // What each section of the draft offers to add, its places sorted by
  // section once for every change of the draft (`addableIn`), as every
  // heading asks for its own.
  const addable = $derived(
    draft === undefined ? undefined : addableIn(draft.slots, draft.profile, draft.kept),
  );

  // What adding offers in the group at the end of a path, the invoice itself
  // for none: the menu at the heading of its section, the menu of a row of
  // the outline for its section. It stands under the heading given, as the
  // group is named already, by its heading or its row.
  function additionsAt(path: readonly GroupStep[], heading: string): MenuEntry<Addition>[] {
    if (addable === undefined) {
      return [];
    }
    return additionEntries(addable.offerAt(path), heading, additionNames);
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
    const group = groupPlaceOf(section);
    return group !== undefined && discardable.has(groupKey(group));
  }

  // What is asked before something is deleted from the draft, a field or an
  // occurrence: the draft it stands in, what is said about it, the values
  // that go, the change that deletes it, and whether it was asked from the
  // outline.
  let asked = $state<Question>();

  // The menu at the heading of a section that adds to it: it offers what
  // "Add" offers there, under the name of what its entries do, and is
  // drawn only where something can be added, so that it is seen at once
  // where something can. What is chosen is added as "Add" adds it, and the
  // section is worked in from then on.
  //
  // | Section                                  | Menu at its heading       |
  // | ---------------------------------------- | ------------------------- |
  // | offers a field or a group                | offers them               |
  // | offers nothing                           | none                      |
  function addOf(section: FormSection): ComponentProps<typeof Section<Addition>>['add'] {
    const entries = additionsAt(section.path, i18n.t(RIBBON_MENUS.add.button.label));
    if (entries.length === 0) {
      return undefined;
    }
    const title = sectionTitle(section);
    return {
      label: i18n.t('draft.addTo.label', { section: title }),
      hint: i18n.t('draft.addTo.hint', { section: title }),
      entries,
      onchoose: (places: Addition) => {
        worksIn = section.path;
        void add(places);
      },
    };
  }
  // The button at the heading of a section that deletes it: only an
  // occurrence the core says can go has one, so that it is seen at once
  // which can, and what the button deletes is the section it stands at.
  //
  // | Section                                        | Button at its heading |
  // | ---------------------------------------------- | --------------------- |
  // | the invoice                                    | none                  |
  // | a group the invoice needs, as the only line    | none                  |
  // | any other, whichever occurrence of its group   | deletes it, asking first |
  function discardOf(section: FormSection): ComponentProps<typeof Section>['discard'] {
    if (!canDiscard(section)) {
      return undefined;
    }
    const title = sectionTitle(section);
    return {
      label: i18n.t('draft.discard.label', { section: title }),
      hint: i18n.t('draft.discard.hint', { section: title }),
      onclick: () => {
        askToDiscard(section, title);
      },
    };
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
  // | values read from the PDF, also one       | that these are kept, and where   |
  // | replaced or emptied since                | they are found; of an occurrence |
  // |                                          | also that they come back as the  |
  // |                                          | last one                         |
  // | all that an occurrence around it holds   | that this one goes with it       |
  function askToDiscard(section: FormSection, title: string, inOutline = false): void {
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
      send: () => discardDraftGroup(sentFor, group),
      inOutline,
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

  // Asks whether a field is to be deleted, and says what that means
  // (`removalNotes`), with its values. The button deletes the field, every
  // time and nothing less: the text of a value is emptied in the field
  // itself.
  function askToRemove(slot: DraftSlot, inOutline = false): void {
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
        ...removalNotes(slot, demanded(slot)).map((note) => ({
          text: i18n.t(note.key, { profile }),
          warns: note.warns,
        })),
      ],
      facts: slot.entries.length === 0 ? [] : [factOf(slot, name)],
      key: keyOf(slot),
      send: () =>
        removeDraftValue({ draft: sentFor, term: slot.number, within: occurrencesOf(slot) }),
      inOutline,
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
  // | nowhere, no field is left or an occurrence  | the part of the window that    |
  // | was deleted                                 | takes it then                  |
  // | nowhere, asked from the outline while it is | the row of the outline now at  |
  // | shown with a row left                       | the place of the one that went |
  // | nowhere, asked from the outline, which went | as asked from the form         |
  // | or has no row left                          |                                |
  async function deleteAsked(confirmed: Question): Promise<void> {
    if (shown?.draft.id !== confirmed.draft) {
      return;
    }
    const place = fieldPosition(formPane, confirmed.key);
    await change(confirmed.key, confirmed.send);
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
    if (confirmed.inOutline && outlineView?.focus() === true) {
      return;
    }
    if (!focusFieldAt(formPane, place)) {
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
  // | no field of the draft                     | nothing: false                    |
  async function reveal(key: string): Promise<boolean> {
    const path = draft?.slots.find((slot) => keyOf(slot) === key)?.path;
    if (path === undefined) {
      return false;
    }
    openSections(sectionsAlong(path).map(keyAt));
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
      const newest = outcome.kind === 'changed' ? outcome.draft.undo[0] : undefined;
      added = newest?.kind === 'added' ? newest.place : undefined;
      return outcome;
    });
    if (shown?.draft.id === addedTo) {
      await reveal(added?.number === first.term ? placeKey(added.number, added.within) : key);
    }
  }

  /**
   * Undoes a change of the draft and leads to what it concerned: the one
   * named, with those resting on it, or the last one.
   */
  export function undo(step?: number): Promise<void> {
    return goInHistory('undo', step === undefined ? [] : [step]);
  }

  /** Does a change undone again and leads to what it concerns: the one named, or the last. */
  export function redo(step?: number): Promise<void> {
    return goInHistory('redo', step === undefined ? [] : [step]);
  }

  // What going back or on in the history sends, what it then says, and the
  // way that takes it back.
  const HISTORY = {
    undo: { send: undoDraftChange, said: 'draft.undone', back: 'redo' },
    redo: { send: redoDraftChange, said: 'draft.redone', back: 'undo' },
  } as const;

  // What was just undone or done again, as the window tells it for a moment;
  // none once another draft took the place of this one.
  let told:
    | { readonly message: ToastMessage; readonly step: number; readonly back: HistoryWay }
    | undefined;

  // The notice goes as soon as the draft no longer has the change where its
  // button would take it back, as after a new change.
  $effect(() => {
    const now = draft;
    if (told !== undefined && now?.[told.back].some((each) => each.id === told?.step) !== true) {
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
  // Those chosen go together, as one answer of the core: the notice takes
  // back all that went by naming it, as others may have been made since.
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
  async function goInHistory(
    way: HistoryWay,
    chosen: readonly number[],
    notifies = true,
  ): Promise<void> {
    const { send, said, back } = HISTORY[way];
    let moved: MovedView | undefined;
    let fieldsBefore: readonly string[] = [];
    const took = await change(WHOLE_DRAFT, async (draftId) => {
      const outcome = await send(draftId, chosen);
      moved = outcome.kind === 'changed' ? outcome.moved : undefined;
      fieldsBefore = fieldMarks(formPane);
      return outcome;
    });
    if (!took || moved === undefined) {
      return;
    }
    const { step, places } = moved;
    forgetTyping(places.map((place) => placeKey(place.number, place.within)));
    const position =
      step.place === null
        ? -1
        : fieldsBefore.indexOf(placeKey(step.place.number, step.place.within));
    const text = i18n.t(said, { step: withOthers(stepName(step), step.with.length, say) });
    if (covered) {
      announce(text);
      return;
    }
    if (notifies) {
      const message: ToastMessage = {
        text,
        action: {
          label: i18n.t(back === 'undo' ? 'app.undo' : 'app.redo'),
          icon: APP_ACTIONS[back].button?.icon,
          run: () => {
            // No further notice then: whoever used it has decided, and one
            // offering the opposite each time would never end.
            void goInHistory(back, [step.id, ...step.with], false);
          },
        },
      };
      told = { message, step: step.id, back };
      toast.tell(message);
    } else {
      announce(text);
    }
    if (step.place !== null) {
      const there = await showField(placeKey(step.place.number, step.place.within));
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

  // A change as the list of the ribbon names it, its value as its field
  // shows one.
  function stepEntry(step: StepView): StepEntry {
    const form = fieldForm(step.term?.dataType, i18n.notation, i18n.notationChosen);
    return {
      id: step.id,
      name: stepName(step),
      value: step.value === null ? undefined : form.show(step.value),
      takes: step.with,
    };
  }

  // A change of the draft by name, in the language shown.
  function stepName(step: StepView): string {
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
  function groupHelpOf(section: FormSection): ComponentProps<typeof Section>['help'] {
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

  // What a section holds, said beside its heading: its values and problems.
  function sectionAside(section: FormSection): string {
    const parts = [i18n.t('draft.section.values', { count: section.values })];
    if (section.problems > 0) {
      parts.push(i18n.t('draft.section.problems', { count: section.problems }));
    }
    return joinParts(parts);
  }

  $effect.pre(() => {
    status =
      draft === undefined
        ? undefined
        : {
            text: messageText(conversionMessage(draft)),
            problems: problemLists,
            hints: hintList,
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
            history: { undo: draft.undo.map(stepEntry), redo: draft.redo.map(stepEntry) },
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
    openSections(sectionsAlong(section.path).map(keyAt));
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
   * Saves the draft shown, with what is typed and not sent yet: to its draft
   * file, or to one the user chooses where it has none or `choose` asks
   * for another. Saving waits for the changes sent before it.
   *
   * | Answer            | Shown                                           |
   * | ----------------- | ----------------------------------------------- |
   * | saved             | the draft as saved, nothing unsaved, unless a   |
   * |                   | later change was answered meanwhile             |
   * | changed elsewhere | the question (ChangedFileQuestion.svelte):      |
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
    return saveTo(current.draft.id, choose, false);
  }

  /**
   * Saves the draft shown to its draft file without asking anything, for
   * saving all, with what is typed and not sent yet.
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
    const outcome = await sent(current.id, false, false);
    switch (outcome.kind) {
      case 'saved':
        return { kind: 'saved', name: outcome.draft.savedName ?? current.savedName };
      case 'changedElsewhere':
        return { kind: 'skipped', name: current.savedName, reason: 'changedElsewhere' };
      case 'failed':
        return { kind: 'failed', name: current.savedName };
      case 'cancelled':
      case 'closed':
        return { kind: 'unchanged' };
    }
  }

  // Sends the draft named to be saved and shows what came of it, the one way
  // both saving and saving all take: the draft as saved, unless a later
  // change was answered meanwhile, or a note why it was not. A core that
  // cannot be reached is answered as a failure of the program.
  async function sent(sentFor: number, choose: boolean, overwrite: boolean): Promise<SaveOutcome> {
    let outcome: SaveOutcome;
    try {
      outcome = await sendInTurn(() => saveDraft(sentFor, choose, overwrite, copyName()));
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

  // Saves the draft named and shows what came of it; asks before it writes
  // over a draft file changed elsewhere.
  async function saveTo(sentFor: number, choose: boolean, overwrite: boolean): Promise<boolean> {
    const outcome = await sent(sentFor, choose, overwrite);
    switch (outcome.kind) {
      case 'saved':
        return true;
      case 'changedElsewhere':
        switch (await askAboutChangedFile(shownNow()?.draft.savedName ?? '')) {
          case 'overwrite':
            return saveTo(sentFor, false, true);
          case 'saveAs':
            return saveTo(sentFor, true, false);
          case 'cancel':
            return false;
        }
        return false;
      case 'failed':
      case 'cancelled':
      case 'closed':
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
  let changedFile = $state<string>();
  let answerChanged: ((answer: ChangedFileAnswer) => void) | undefined;

  // Asks what to do about a draft file changed elsewhere, and waits for the
  // answer.
  function askAboutChangedFile(name: string): Promise<ChangedFileAnswer> {
    return new Promise((resolve) => {
      answerChanged = resolve;
      changedFile = name;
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

  /** Shows the PDF beside the form, or hides it. */
  export function togglePdf(): void {
    if (draft === undefined) {
      return;
    }
    pdfShown = !pdfShown;
    // A view hidden with the focus in it reports no leaving: its frame is
    // forgotten, so that showing it again does not scroll to it.
    if (!pdfShown && !placeFocused) {
      focusedKey = undefined;
    }
  }

  // Sends a change of the draft shown and shows what the core answers.
  // Changes are sent in turn, so their answers arrive in order; the draft of
  // a lower revision is still not shown over a higher one, as a second guard.
  // `key` names the place the change is made at, or the whole draft.
  // Returns whether the core took the change for the draft still shown.
  async function change(
    key: string,
    send: (draft: number) => Promise<EditOutcome>,
  ): Promise<boolean> {
    if (shown === undefined) {
      return false;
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

  /** The schemes a place offers, the common ones first and named, then the others by their code. */
  function schemeOptions(slot: DraftSlot): { value: string; label: string }[] {
    const scheme = slot.term === null ? undefined : schemeOfTerm(slot.term.identifier);
    if (scheme === undefined) {
      return [];
    }
    const common = COMMON_SCHEMES[scheme.list];
    const named = common.map((code) => ({
      value: code,
      short: code,
      label: i18n.t('draft.scheme.named', {
        code,
        name: i18n.t(`draft.scheme.${scheme.list}.${code}` as MessageKey),
      }),
    }));
    const others = SCHEME_CODES[scheme.list]
      .filter((code) => !common.includes(code))
      .map((code) => ({ value: code, label: code }));
    return [
      { value: '', label: i18n.t('draft.scheme.none'), short: i18n.t('draft.scheme.noneShort') },
      ...named,
      ...others,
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
    return list === undefined || draft === undefined
      ? []
      : codesInOrder(list, draft.profile).map(({ code, recommended }) => ({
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
    const key = `${identifier} ${draft.profile} ${i18n.locale}`;
    if (!suggestionsMade.has(key)) {
      suggestionsMade.set(key, makeSuggestions(identifier));
    }
    return suggestionsMade.get(key);
  }

  function makeSuggestions(identifier: string): ComponentProps<typeof TextField>['suggestions'] {
    const entries = suggestionsOf(identifier, codesOf(identifier), (list, code) =>
      isSystemNamedList(list) ? i18n.systemCodeName(list, code) : undefined,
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

  // A value read at a place, shown as its field shows a value.
  function candidateText(slot: DraftSlot, entry: DraftEntry): string {
    const origin = i18n.t(ORIGIN_KEYS[entry.origin]);
    const page = pageOf(entry);
    const value = formOf(slot).show(entry.text);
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
      suggestions={suggestionsFor(slot)}
      disabled={!slot.settable}
      required={slot.requirement === 'required'}
      problem={valueTone(slot)}
      oncommit={(text: string) => commitValue(slot, text)}
      taken={i18n.t('draft.field.taken')}
      nextField={settings.shown.enterKey === 'moveOn'
        ? () => nextFieldOf(formPane, keyOf(slot))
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
  {/if}
  {#if changeProblem !== undefined}
    <Note tone="danger" role="alert">{messageText(changeProblem)}</Note>
  {/if}
{/snippet}
{#snippet readValues(slot: DraftSlot)}
  <!-- The values read keep their order; the same value may be read twice.
       Each is a line of the height a field keeps free below it. -->
  {#each candidatesOf(slot) as candidate, index (index)}
    <div class="draft__candidate">
      <Note tone="text" inline>{candidateText(slot, candidate)}</Note>
      {#if takeOverOf(slot, candidate) !== 'none'}
        <Button
          size="small"
          icon={Check}
          disabled={!slot.settable || takeOverOf(slot, candidate) === 'taken'}
          hint={i18n.t('draft.hint.takeOver')}
          label={i18n.t('draft.action.takeOver.label', {
            value: candidate.text,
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
    mark={keyOf(slot)}
    meta={metaOf(slot)}
    origin={originShownAt(slot) ? valueOriginOf(slot) : undefined}
    required={slot.requirement === 'required'}
    lacking={missingShown(slot)}
    help={helpOf(slot)}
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
{#snippet sectionOf(section: FormSection)}
  <!-- The places keep the order the core gave them. -->
  {#each section.slots as slot (keyOf(slot))}
    {@render fieldOf(slot)}
  {/each}
  {#each section.sections as inner (sectionKey(inner))}
    <Section
      key={sectionKey(inner)}
      level={SECTION_LEVEL + inner.depth - 1}
      title={sectionTitle(inner)}
      aside={sectionAside(inner)}
      help={groupHelpOf(inner)}
      keepsHelpPlace
      current={inner.key === addsToKey}
      add={addOf(inner)}
      keepsAddPlace
      discard={discardOf(inner)}
      keepsDiscardPlace
      onenter={() => {
        worksIn = inner.path;
      }}
    >
      {@render sectionOf(inner)}
    </Section>
  {/each}
{/snippet}
{#snippet placeActions(slot: DraftSlot)}
  <!-- A button shows only where it does something, and takes no place where
       it does not. A field that stays once its values go (`removal`), as
       the rules or the address demand it, is never deleted: it is emptied in
       the field itself. -->
  <div class="draft__actions">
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

<ChangedFileQuestion
  bind:asked={changedFile}
  onanswer={(answer: ChangedFileAnswer) => {
    const told = answerChanged;
    answerChanged = undefined;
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

  {#if draft !== undefined}
    {#snippet pdfColumn()}
      <div class="draft__pdf pane" bind:this={pdfPane} onfocusout={leavePdf}>
        <!-- A new draft gets a view of its own: nothing of the pages of the
             draft before is kept. -->
        {#if !draft.pagesDrawable}
          <div class="draft__undrawable">
            <Note tone="warning">{i18n.t('draft.pdf.undrawable')}</Note>
          </div>
        {:else}
          {#key draftId}
            <PdfView
              pages={draft.pages}
              source={(page: number, pixels: number) => pageImageUrl(draftId, page, pixels)}
              text={(page: number) => pageText(draftId, page)}
              {say}
              pointed={settings.shown.markFillShown ? marksAt(pointedKey) : []}
              focused={settings.shown.markFrameShown ? marksAt(focusedKey) : []}
              {focusedKey}
              onpage={(page: number) => {
                visiblePage = page;
              }}
              stood={pdfStood?.draft === draftId ? pdfStood.stand : undefined}
              onstand={(stand: ViewStand) => {
                pdfStood = { draft: draftId, stand };
              }}
            />
          {/key}
        {/if}
      </div>
    {/snippet}
    {#snippet sectionTools()}
      <SectionTools
        anyShown={(sections ?? []).length > 0}
        anyOpen={anySectionOpen}
        onfold={setEverySectionOpen}
        problems={filter.problems}
        onproblems={() => {
          chooseFilter('problems');
        }}
      />
    {/snippet}
    {#snippet formColumn()}
      <!-- The row above the fields stays while they scroll: what opens and
           closes their sections, then what narrows them, the filter for
           problems by itself as the one used most, then what the filters
           leave. The first two stand above the outline as well, and here
           for while it is hidden. -->
      <div class="draft__form-column pane">
        {#if draft.slots.length > 0}
          <div class="draft__filters pane-head">
            <div class="draft__tools">
              {@render sectionTools()}
              <Menu
                bind:this={filterMenu}
                label={i18n.t('draft.filter.button')}
                hint={filterHint}
                icon={Funnel}
                compact
                opens="start"
                badge={filtersInForce(acting)}
                entries={filterEntries}
                onchoose={chooseFilter}
              />
            </div>
            <!-- Says how many fields the filters leave, once they change. -->
            <div class="draft__shown one-line">
              <Note role="status" inline>
                {filtersInForce(acting) === 0
                  ? ''
                  : i18n.t('draft.filter.shown', {
                      shown: shownSlots.length,
                      all: draft.slots.length,
                    })}
              </Note>
            </div>
            <!-- What the asterisk after the name of a field says, once, at the
                 end of the row above the form: it stays in view while the
                 fields scroll, and takes no line of its own. -->
            {#if anyRequired}
              <span class="draft__legend">
                <Note inline>{i18n.t('draft.requiredLegend', { mark: REQUIRED_MARK })}</Note>
              </span>
            {/if}
          </div>
        {/if}
        <div class="draft__form" bind:this={formPane} {@attach scrollArea('y')}>
          {#if wholeProblem !== undefined}
            <Note tone="danger" role="alert">{messageText(wholeProblem)}</Note>
          {/if}
          <!-- The reader names what it left out; the list keeps its order. -->
          {#each notes as note, index (index)}
            <Note tone="warning">{i18n.t(note.name, note.values)}</Note>
          {/each}
          {#if draft.slots.length === 0}
            <Note>{i18n.t('draft.nothingFound')}</Note>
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
              }}
              onfocusleft={leaveFields}
            >
              {#each sections ?? [] as section (sectionKey(section))}
                <Section
                  key={sectionKey(section)}
                  level={SECTION_LEVEL}
                  title={sectionTitle(section)}
                  aside={sectionAside(section)}
                  help={groupHelpOf(section)}
                  keepsHelpPlace
                  current={section.key === addsToKey}
                  add={addOf(section)}
                  keepsAddPlace
                  discard={discardOf(section)}
                  keepsDiscardPlace
                  onenter={() => {
                    worksIn = section.path;
                  }}
                >
                  {@render sectionOf(section)}
                </Section>
              {/each}
            </FieldArea>
          {/if}
        </div>
      </div>
    {/snippet}
    {#snippet outlineColumn()}
      <nav class="draft__outline pane" aria-label={i18n.t('draft.outline')} bind:this={outlineNav}>
        <OutlineHead
          bind:query={outlineQuery}
          found={outlineSearched
            ? outlineTree.filter((row) => outlineMatches(row.id)).length
            : undefined}
          tools={sectionTools}
          ondown={() => {
            outlineView?.focus();
          }}
        />
        <div class="draft__outline-tree" {@attach scrollArea('y')}>
          <Tree
            bind:this={outlineView}
            label={i18n.t('draft.outline')}
            onleave={() => {
              focusWindowPart(formPane);
            }}
            rows={outlineTree}
            selected={outlineAt}
            shown={outlineAt}
            ontoggle={(target: OutlineTarget, open: boolean) => {
              if (target.kind === 'section') {
                setSectionOpen(sectionKey(target.section), open);
              }
            }}
            onchoose={(target: OutlineTarget) => {
              void chooseInOutline(target);
            }}
            menu={outlineMenu}
          />
        </div>
      </nav>
    {/snippet}
    {#snippet outlineSplitter()}
      <Splitter
        bind:this={outlineSplit}
        bind:share={() => outlineFirstShare, moveOutline}
        home={outlineHome}
        least={outlineLeast}
        label={i18n.t('draft.outline.split')}
        onsettle={keepOutlineShare}
      />
    {/snippet}
    <!-- The outline, the PDF and the form stand in the order they are seen,
         so that the keyboard goes through them from left to right. -->
    <div
      class="draft__frame"
      class:draft__frame--outline={outlineShown}
      class:draft__frame--outline-right={outlineShown && outlineRight}
      class:draft__frame--pdf={pdfSeen}
      style:--outline-share={outlineFirstShare}
      bind:this={frame}
    >
      {#if outlineShown && !outlineRight}
        {@render outlineColumn()}
        {@render outlineSplitter()}
      {/if}
      <div
        class="draft__panes"
        class:draft__panes--pdf={pdfSeen}
        class:draft__panes--pdf-right={pdfSeen && pdfRight}
        style:--first-share={firstShare}
      >
        {#if pdfSeen && !pdfRight}
          {@render pdfColumn()}
          <Splitter
            bind:share={() => firstShare, (first: number) => (pdfShare = pdfShareOf(first))}
            home={firstHome}
            label={i18n.t('draft.pdf.split')}
            onsettle={keepPdfShare}
          />
        {/if}
        {@render formColumn()}
        {#if pdfSeen && pdfRight}
          <Splitter
            bind:share={() => firstShare, (first: number) => (pdfShare = pdfShareOf(first))}
            home={firstHome}
            label={i18n.t('draft.pdf.split')}
            onsettle={keepPdfShare}
          />
          {@render pdfColumn()}
        {/if}
      </div>
      {#if outlineShown && outlineRight}
        {@render outlineSplitter()}
        {@render outlineColumn()}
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

  /* The outline at an edge of the window, the gutter, and the PDF with the
     form: the side on the left takes its share of the width, the one on the
     right the rest, and neither goes below its least width. The rest needs
     the least width of the form, and that of the PDF with its gutter where
     the PDF is shown. Without the outline the panes take the whole width. */
  .draft__frame {
    --outline-rest-min: var(--form-pane-min-width);

    display: grid;
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr);
    flex: 1;
    width: 100%;
    min-height: 0;
  }

  .draft__frame--pdf {
    --outline-rest-min: calc(
      var(--pdf-pane-min-width) + var(--split-gutter) + var(--form-pane-min-width)
    );
  }

  .draft__frame--outline {
    --split-min-first: var(--outline-pane-min-width);
    --split-min-second: var(--outline-rest-min);

    grid-template-columns:
      minmax(
        0,
        clamp(
          var(--split-min-first),
          (100% - var(--split-gutter)) * var(--outline-share),
          100% - var(--split-gutter) - var(--split-min-second)
        )
      )
      var(--split-gutter)
      minmax(0, 1fr);
  }

  .draft__frame--outline-right {
    --split-min-first: var(--outline-rest-min);
    --split-min-second: var(--outline-pane-min-width);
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

  /* The head stays, the tree below it scrolls. */
  .draft__outline {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }

  .draft__outline-tree {
    flex: 1;
    min-height: 0;
  }

  /* The form alone keeps the width of the content; beside the PDF it takes
     what the PDF leaves. */
  .draft__panes {
    display: grid;
    grid-template-columns: min(var(--content-width), 100%);
    justify-content: center;
    grid-template-rows: minmax(0, 1fr);
    gap: var(--draft-panes-gap);
    min-width: 0;
    min-height: 0;
  }

  /* Beside the PDF: the side on the left, the gutter and the side on the
     right; the left one takes its share of the width both leave the gutter,
     the right one the rest, and neither goes below its least width, also
     when the window is made narrower after the line was moved. The splitter
     reads the least widths of the sides as they stand. */
  .draft__panes--pdf {
    --split-min-first: var(--pdf-pane-min-width);
    --split-min-second: var(--form-pane-min-width);

    grid-template-columns:
      minmax(
        0,
        clamp(
          var(--split-min-first),
          (100% - var(--split-gutter)) * var(--first-share),
          100% - var(--split-gutter) - var(--split-min-second)
        )
      )
      var(--split-gutter)
      minmax(0, 1fr);
    column-gap: 0;
  }

  .draft__panes--pdf-right {
    --split-min-first: var(--form-pane-min-width);
    --split-min-second: var(--pdf-pane-min-width);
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
    display: flex;
    flex: 1;
    flex-direction: column;
    align-items: center;
    gap: var(--draft-form-gap);
    padding-inline: var(--form-inset);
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

  /* The rows above the fields take the whole width of the form, so that a
     text appearing beside the buttons does not move them. */
  .draft__filters {
    display: flex;
    align-items: center;
    gap: var(--draft-filters-gap);
    min-height: var(--pane-head-height);
    padding-inline: var(--form-inset);
  }

  .draft__tools {
    display: flex;
    flex: none;
    gap: var(--icon-button-gap);
  }

  /* The texts of the row stay on one line, as the row keeps the height of the
     heads beside it, and give way before its buttons do: first the legend of
     the asterisk, then what the filters leave, cut with "…". */
  .draft__shown {
    min-width: 0;
  }

  /* The legend has the room left, at the end of the row, and is seen whole or
     not at all: where it does not fit beside the empty start of its line, it
     goes to a second line, which is not seen. */
  .draft__legend {
    display: flex;
    flex: 1;
    flex-wrap: wrap;
    justify-content: flex-end;
    min-width: 0;
    height: 1lh;
    overflow: hidden;
    white-space: nowrap;
  }

  .draft__legend::before {
    width: 0;
    height: 1lh;
    content: '';
  }

  .draft__hidden {
    display: flex;
    align-self: stretch;
    align-items: center;
    gap: var(--draft-hidden-gap);
  }

  .draft__candidate,
  .draft__actions {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--icon-button-gap);
  }

  .draft__candidate {
    align-items: center;
    min-height: var(--field-note-height);
  }
</style>
