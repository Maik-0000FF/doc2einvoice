// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The view of the PDF beside the draft.
//
// | Done                                              | The view                    |
// | ------------------------------------------------- | --------------------------- |
// | a second PDF read after a first                   | the pages of the second only |
// | the focus goes from a row into the view           | the frame of the row stays  |
// | the focus leaves the view for a control elsewhere | the frame goes              |
// | a switch to another window from the view and back | the frame stays             |
// | the view hidden with the focus in it, shown again | no frame                    |
// | another PDF read with a row framed or pointed at  | neither frame nor highlight |
//
// What can be added to the draft.
//
// | Done                                              | Offered, or done            |
// | ------------------------------------------------- | --------------------------- |
// | a draft read, no field touched                    | what the invoice lacks      |
// | the focus was in a field of a group, then left    | what that group lacks       |
// | a press on free ground of a group                 | what that group lacks       |
// | a press in a group within a group                 | what the inner group lacks  |
// | any of these                                      | that section alone marked   |
// |                                                   | as the one worked in        |
// | a draft read, no section chosen yet               | no section marked           |
// | a term of the invoice added, its section closed   | that section opened, the    |
// |                                                   | field focused               |
// | another file read while an entry is added         | no further place asked for  |
// | an entry added                                    | the core asked for each of  |
// |                                                   | its places; the section of  |
// |                                                   | the first opened, its field |
// |                                                   | focused                     |
// | an added field that is empty                      | can be removed, and stays   |
// |                                                   | under every filter          |
//
// Discarding an occurrence, and what removing says.
//
// | Done                                              | Offered, or done            |
// | ------------------------------------------------- | --------------------------- |
// | an occurrence the core says can go                | a button at its heading     |
// | every other section                               | none                        |
// | that button pressed, the fields empty             | asked, told it holds nothing |
// | that button pressed, a field holds a value        | asked, the value and its    |
// |                                                   | name shown, a demanded one  |
// |                                                   | marked                      |
// | asked, cancelled                                  | nothing discarded           |
// | asked, confirmed                                  | discarded                   |
// | another file read while it is asked               | the question goes           |
// | the button of a field that deletes                | says that it deletes the    |
// |                                                   | field and asks first, a     |
// |                                                   | demand before that          |
// | that button pressed                               | asked: a demand as a        |
// |                                                   | warning; a value read is    |
// |                                                   | kept, or undoing alone      |
// |                                                   | restores it where its term  |
// |                                                   | cannot stand; an entry is   |
// |                                                   | deleted with it; an empty   |
// |                                                   | field is empty              |
// | asked about a field, confirmed                    | the core asked to remove it; |
// |                                                   | the focus on the field at   |
// |                                                   | its place                   |
//
// The keys of the form.
//
// | Done                                              | The list of the filters     |
// | ------------------------------------------------- | --------------------------- |
// | Ctrl+Shift+L while the draft is covered           | stays closed, the key is    |
// |                                                   | left to the window          |
// | Ctrl+Shift+L while the form is seen               | opens                       |
//
// The profile of the draft.
//
// | Done                                              | The profile shown           |
// | ------------------------------------------------- | --------------------------- |
// | a profile chosen, the core not yet answered       | the chosen one              |
// | the core answers with the draft                   | that of the draft           |
// | the core cannot be reached                        | the old one                 |

import { flushSync, mount, tick, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { ExportAsked } from '#lib/draft/export.ts';
import type { DraftEntry } from '#lib/ipc/bindings/DraftEntry.ts';
import type { DraftOutcome } from '#lib/ipc/bindings/DraftOutcome.ts';
import type { SaveOutcome } from '#lib/ipc/bindings/SaveOutcome.ts';
import type { UntakenList } from '#lib/ipc/bindings/UntakenList.ts';
import type { SaveAsked } from '#lib/ipc/draft-invoice.ts';
import type { EditOutcome } from '#lib/ipc/bindings/EditOutcome.ts';
import type { EditRefusal } from '#lib/ipc/bindings/EditRefusal.ts';
import type { DraftPage } from '#lib/ipc/bindings/DraftPage.ts';
import type { DraftSlot } from '#lib/ipc/bindings/DraftSlot.ts';
import { KEY } from './base/keys.ts';
import type { InvoiceDraft as Draft } from '#lib/ipc/bindings/InvoiceDraft.ts';
import type { OriginKind } from '#lib/ipc/bindings/OriginKind.ts';
import type { MovedView } from '#lib/ipc/bindings/MovedView.ts';
import type { StepView } from '#lib/ipc/bindings/StepView.ts';
import type { HistoryChoice, HistoryWay } from '#lib/draft/steps.ts';
import type { ProfileKind } from '#lib/ipc/bindings/ProfileKind.ts';
import type { TaxLawChoiceView } from '#lib/ipc/bindings/TaxLawChoiceView.ts';
import { placeKey } from '#lib/draft/slots.ts';
import type { DraftStatus, ProblemTarget } from '#lib/draft/problems.ts';
import type { SaveAllResult, TaxLawMenu } from '#lib/draft/summary.ts';

import { DEFAULT_SETTINGS, settings } from '#lib/app/settings.svelte.ts';
import { toast } from '#lib/components/base/toast.svelte.ts';
import { i18n } from '#lib/i18n/i18n.svelte.ts';
import type { MessageKey } from '#lib/i18n/translate.ts';
import { joinParts } from '#lib/i18n/format.ts';

import { itemsOf } from '#lib/components/base/menu.ts';
import { setSectionOpen } from '#lib/components/base/sections.svelte.ts';
import { SELECT_ATTRIBUTE } from '#lib/components/base/select.ts';
import { chooseIn, optionsOf } from '#lib/components/base/select-testing.ts';
import type { Addition, Additions } from '#lib/draft/additions.ts';

import InvoiceDraft from './InvoiceDraft.svelte';

/** The drafts the core answers with, one for each file read, in order. */
const answers: DraftOutcome[] = [];

// What the core answers to saving, once a test sets it, and whether each
// save asked for a file to be chosen, in order.
let saveAnswer: (overwrite: boolean, withHistory: boolean | null) => Promise<SaveOutcome> = () =>
  Promise.resolve({ kind: 'cancelled' });
const savesChoosing: boolean[] = [];
// Whether each save said to write over a draft file changed elsewhere.
const savesOverwriting: boolean[] = [];
// The name each save offered a copy under; none for a draft not read-only.
const savesCopyNames: (string | null)[] = [];
// Whether each was to keep the history; null where that was not asked yet.
const savesWithHistory: (boolean | null)[] = [];
// What the user answers where it is asked; undefined where they cancel.
let historyAnswer: boolean | undefined;
const onaskhistory = (): Promise<boolean | undefined> => Promise.resolve(historyAnswer);

// The language of the tests, which one that looks at another sets back to.
const INTERFACE_LOCALE = i18n.locale;

// The drafts the core was told to let go of, in order.
const closedDrafts: number[] = [];

// What the core has of the e-invoice of a draft that is not in it; none where it
// cannot be asked.
let untakenAnswer: UntakenList | undefined;
// Answers given before that one, in order, as a test holds them back.
const untakenAnswers: Promise<UntakenList>[] = [];

// The XML of the e-invoice of a draft: whether it can be shown, and how often it
// was asked for.
let xmlShown = true;
let xmlAsked = 0;
let xmlRead: Promise<void> = Promise.resolve();
// Where the e-invoice states a value, as the core answers; and what it was asked.
let statedPlace: string | null = null;
let statedFails = false;
const statedAsked: { term: number; value: number }[] = [];
// Whether the XML has the places looked up.
let placeThere = true;

vi.mock('#lib/ipc/document-xml.ts', () => {
  const line = (kind: string, end: number, head: string, tail = ''): unknown => ({
    kind,
    depth: kind === 'whole' ? 1 : 0,
    end,
    head,
    headLength: head.length,
    value: '',
    valueLength: 0,
    tail,
  });
  return {
    documentXml: () => {
      xmlAsked += 1;
      return xmlRead.then(() =>
        xmlShown
          ? {
              kind: 'lines',
              lines: [
                line('open', 2, '<Invoice>'),
                line('whole', 1, '<Note/>'),
                line('close', 2, '', '</Invoice>'),
              ],
            }
          : { kind: 'tooMany', most: 200_000 },
      );
    },
    documentXmlPlace: () => Promise.resolve(placeThere ? { line: 1, exact: true } : null),
    documentXmlRepeated: () => Promise.resolve([]),
    documentXmlSearch: () => Promise.resolve({ count: 0, hits: [] }),
    documentXmlValue: () => Promise.resolve(null),
    documentXmlTag: () => Promise.resolve(null),
    documentXmlCopy: () => Promise.resolve(true),
  };
});

vi.mock('#lib/ipc/draft-invoice.ts', () => ({
  draftStatedPlace: ({ term }: { term: number }, value: number): Promise<string | null> => {
    statedAsked.push({ term, value });
    return statedFails ? Promise.reject(new Error('gone')) : Promise.resolve(statedPlace);
  },
  draftUntaken: (): Promise<UntakenList> =>
    untakenAnswers.shift() ??
    (untakenAnswer === undefined
      ? Promise.reject(new Error('gone'))
      : Promise.resolve(untakenAnswer)),
  draftInvoice: (): Promise<DraftOutcome> =>
    Promise.resolve(answers.shift() ?? { kind: 'cancelled' }),
  closeDraft: (draft: number): Promise<void> => {
    closedDrafts.push(draft);
    return Promise.resolve();
  },
  recoverBackup: (): Promise<DraftOutcome> =>
    Promise.resolve(answers.shift() ?? { kind: 'cancelled' }),
  saveDraft: (
    _draft: number,
    { choose, overwrite, withHistory }: SaveAsked,
    copyName: string | null = null,
  ): Promise<SaveOutcome> => {
    savesChoosing.push(choose);
    savesOverwriting.push(overwrite);
    savesWithHistory.push(withHistory);
    savesCopyNames.push(copyName);
    return saveAnswer(overwrite, withHistory);
  },
}));

// The values the core was asked to set, with the scheme sent, in order.
const sentValues: { term: number; text: string; scheme: string | null }[] = [];

// The terms of the places the core was asked to remove, in order.
const removedTerms: number[] = [];

// The groups the core was asked to discard, each written out.
const discarded: string[] = [];

// The terms of the places the core was asked to add, in order.
const addedTerms: number[] = [];
// How often the core was asked to take an action back, or to do one again.
const movedSteps: string[] = [];

// What the core answers to a place added; at once with `changed` unless a
// test holds the answer back.
let addAnswer = (): Promise<EditOutcome> => Promise.resolve(changed);

// What the core answers to a change, once a test sets it.
let changed: EditOutcome = { kind: 'closed' };

// What the core answers to a change of the profile; at once with `changed`
// unless a test holds the answer back.
let profileAnswer = (): Promise<EditOutcome> => Promise.resolve(changed);

// What the core answers to a choice of the tax law; at once with `changed`
// unless a test holds the answer back.
let taxLawAnswer = (): Promise<EditOutcome> => Promise.resolve(changed);

vi.mock('#lib/ipc/edit-draft.ts', () => ({
  setDraftProfile: (): Promise<EditOutcome> => profileAnswer(),
  setDraftTaxLaw: (): Promise<EditOutcome> => taxLawAnswer(),
  setDraftValue: (
    place: { term: number },
    text: string,
    scheme: { identifier: string } | null,
  ): Promise<EditOutcome> => {
    sentValues.push({ term: place.term, text, scheme: scheme?.identifier ?? null });
    return Promise.resolve(changed);
  },
  removeDraftValue: (place: { term: number }): Promise<EditOutcome> => {
    removedTerms.push(place.term);
    return Promise.resolve(changed);
  },
  addDraftPlaces: (_draft: number, places: readonly { number: number }[]): Promise<EditOutcome> => {
    addedTerms.push(...places.map((place) => place.number));
    return addAnswer();
  },
  historyBack: (): Promise<EditOutcome> => {
    movedSteps.push('undo');
    return Promise.resolve(changed);
  },
  historyOn: (): Promise<EditOutcome> => {
    movedSteps.push('redo');
    return Promise.resolve(changed);
  },
  historySuppress: (
    _draft: number,
    steps: readonly number[],
    suppressed: boolean,
  ): Promise<EditOutcome> => {
    movedSteps.push(`${suppressed ? 'suppress' : 'unsuppress'} ${steps.join(',')}`);
    return Promise.resolve(changed);
  },
  historyTakeAlone: (_draft: number, step: number, back: boolean): Promise<EditOutcome> => {
    movedSteps.push(`${back ? 'take back' : 'make again'} ${String(step)}`);
    return Promise.resolve(changed);
  },
  historyApply: (_draft: number, step: number): Promise<EditOutcome> => {
    movedSteps.push(`apply ${String(step)}`);
    return Promise.resolve(changed);
  },
  historyDelete: (_draft: number, steps: readonly number[]): Promise<EditOutcome> => {
    movedSteps.push(`delete ${steps.join(',')}`);
    return Promise.resolve(changed);
  },
  historyGroup: (_draft: number, steps: readonly number[], name: string): Promise<EditOutcome> => {
    movedSteps.push(`group ${steps.join(',')} "${name}"`);
    return Promise.resolve(changed);
  },
  historyRename: (_draft: number, step: number, name: string): Promise<EditOutcome> => {
    movedSteps.push(`rename ${String(step)} "${name}"`);
    return Promise.resolve(changed);
  },
  historyRenameFolder: (_draft: number, folder: number, name: string): Promise<EditOutcome> => {
    movedSteps.push(`rename folder ${String(folder)} "${name}"`);
    return Promise.resolve(changed);
  },
  historyUngroup: (_draft: number, folder: number): Promise<EditOutcome> => {
    movedSteps.push(`ungroup ${String(folder)}`);
    return Promise.resolve(changed);
  },
  historyDependents: (_draft: number, steps: readonly number[]): Promise<number[]> =>
    Promise.resolve(steps.includes(1) ? [2] : []),
  historyRevise: (_draft: number, step: number | null): Promise<EditOutcome> => {
    movedSteps.push(`revise ${String(step)}`);
    return Promise.resolve(changed);
  },
  historySeek: (_draft: number, slot: number, moving: boolean): Promise<EditOutcome> => {
    movedSteps.push(`seek ${String(slot)}${moving ? ' moving' : ''}`);
    return Promise.resolve(changed);
  },
  restoreDraftValue: (): Promise<EditOutcome> => Promise.resolve(changed),
  discardDraftGroup: (
    _draft: number,
    group: { group: number; within: readonly { group: number; index: number }[] },
  ): Promise<EditOutcome> => {
    const within = group.within.map((each) => `${String(each.group)}#${String(each.index)}`);
    discarded.push(within.length === 0 ? String(group.group) : within.join(' '));
    return Promise.resolve(changed);
  },
}));

// A file of the list is read from the same answers.
vi.mock('#lib/ipc/recent-files.ts', () => ({
  draftRecent: (): Promise<DraftOutcome> =>
    Promise.resolve(answers.shift() ?? { kind: 'cancelled' }),
}));

// The address of a page names the draft and the page, as the core's does.
vi.mock('#lib/ipc/page-image.ts', () => ({
  pageImageUrl: (draft: number, page: number, width: number): string =>
    `page://localhost/${String(draft)}/${String(page)}/${String(width)}`,
}));

const A4: DraftPage = {
  width: 595,
  height: 842,
  notes: { unreadable: 0, offAxis: 0, copied: 0 },
};

/** The invoice number, read where it stands on the first page. */
const READ_NUMBER: DraftSlot = {
  number: 1,
  term: { identifier: 'BT-1', dataType: 'identifier' },
  within: [],
  path: [],
  settable: true,
  entries: [
    {
      number: 1,
      term: { identifier: 'BT-1', dataType: 'identifier' },
      within: [],
      text: 'RE-1',
      scheme: null,
      origin: 'rule',
      location: { page: 0, left: 10, top: 20, right: 50, bottom: 30 },
      stated: false,
    },
  ],
  read: null,
  added: false,
  problems: [],
  adjustment: null,
  hints: [],
  pageDifference: null,
  offered: false,
  demandedBy: [],
  removal: 'deletes',
  requirement: 'optional',
  requiredByLaw: [],
};

function drafted(id: number, pages: number, slots: DraftSlot[] = []): DraftOutcome {
  const draft: Draft = {
    id,
    revision: 0,
    fileName: `invoice-${String(id)}.pdf`,
    profile: 'en16931',
    conversion: 'incomplete',
    slots,
    discardable: [],
    kept: [],
    groupProblems: [],
    pages: Array.from({ length: pages }, () => A4),
    pdf: 'drawable',
    unsaved: false,
    history: { steps: [], marker: 0, folders: [], canBack: false, canOn: false },
    savedName: null,
    readOnly: false,
    historyNote: null,
    embeddedNote: null,
    madeFromInvoice: null,
    taxLaw: {
      choice: { kind: 'automatic' },
      detected: { kind: 'country', country: 'DE', found: 'sellerCountry' },
      seller: 'DE',
      kept: null,
      check: { kind: 'checked', country: 'DE' },
      automatic: { kind: 'checked', country: 'DE' },
      countries: [{ country: 'DE', held: true }],
    },
  };
  return { kind: 'drafted', draft };
}

/** The width the view has in these tests, in CSS pixels. */
const VIEW_WIDTH = 600;

let target: HTMLElement;
// What the window does with the draft: read a file, show or hide the PDF.
let component:
  | {
      togglePdf: () => void;
      add: (places: Addition) => Promise<void>;
      close: () => void;
      undo: () => Promise<void>;
      chooseInHistory: (way: HistoryWay, choice: HistoryChoice) => Promise<void>;
    }
  | undefined;
// What the draft is mounted with once a file is read: the window mounts a
// draft for each file it read, with the draft the core answered.
let prepared: { target: HTMLElement; props?: Record<string, unknown> } | undefined;

/** Keeps what the draft is to be mounted with once a file is read. */
function prepare(options: { target: HTMLElement; props?: Record<string, unknown> }): void {
  prepared = options;
}
// A control outside the draft, to move the focus to.
let outside: HTMLButtonElement;

beforeEach(() => {
  vi.useFakeTimers();
  // The window of the tests has no layout, no screens and no images; each is
  // given what the view asks of it.
  vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(VIEW_WIDTH);
  vi.stubGlobal('matchMedia', () => ({
    addEventListener: (): void => undefined,
    removeEventListener: (): void => undefined,
  }));
  vi.stubGlobal(
    'ResizeObserver',
    class {
      constructor(private readonly report: (entries: { target: Element }[]) => void) {}
      observe(element: Element): void {
        queueMicrotask(() => {
          this.report([{ target: element }]);
        });
      }
      unobserve(): void {
        // Nothing is watched beyond the first report.
      }
      disconnect(): void {
        // Nothing is watched beyond the first report.
      }
    },
  );
  vi.stubGlobal(
    'Image',
    class {
      onload: (() => void) | null = null;
      onerror: (() => void) | null = null;
      set src(_address: string) {
        queueMicrotask(() => this.onload?.());
      }
    },
  );
  // Nor does it open a dialog as a browser does; opening and closing set and
  // take the attribute, and closing is reported.
  HTMLDialogElement.prototype.showModal = function (this: HTMLDialogElement) {
    this.setAttribute('open', '');
  };
  HTMLDialogElement.prototype.close = function (this: HTMLDialogElement) {
    this.removeAttribute('open');
    this.dispatchEvent(new Event('close'));
  };
  // Nor does it scroll; the view scrolls to a framed place.
  HTMLElement.prototype.scrollTo = (): void => undefined;
  // Nor does it bring an element into view; the form does so with a field.
  HTMLElement.prototype.scrollIntoView = (): void => undefined;
  target = document.createElement('div');
  outside = document.createElement('button');
  document.body.append(target, outside);
});

afterEach(() => {
  if (component !== undefined) {
    void unmount(component);
    component = undefined;
  }
  target.remove();
  outside.remove();
  answers.length = 0;
  prepared = undefined;
  closedDrafts.length = 0;
  addedTerms.length = 0;
  movedSteps.length = 0;
  discarded.length = 0;
  removedTerms.length = 0;
  sentValues.length = 0;
  changed = { kind: 'closed' };
  settings.start(DEFAULT_SETTINGS);
  i18n.locale = INTERFACE_LOCALE;
  addAnswer = (): Promise<EditOutcome> => Promise.resolve(changed);
  toast.dismiss();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

/**
 * Reads the next file, as the window does: a draft read is mounted in place
 * of the one before, as the tab of that file is, and its pages arrive. An
 * answer that is no draft leaves what is mounted.
 */
async function readNext(unfolded = true): Promise<void> {
  const outcome = answers.shift();
  if (outcome?.kind === 'drafted' && prepared !== undefined) {
    if (component !== undefined) {
      void unmount(component);
    }
    const props = Object.defineProperties(
      { initial: outcome.draft, onaskhistory },
      Object.getOwnPropertyDescriptors(prepared.props ?? {}),
    );
    component = mount(InvoiceDraft, { target: prepared.target, props });
  }
  await vi.runAllTimersAsync();
  flushSync();
  await tick();
  await vi.runAllTimersAsync();
  flushSync();
  if (unfolded) {
    unfold();
  }
}

/** Opens every row of the form, which start closed. */
function unfold(): void {
  // A row opened may hold others.
  for (;;) {
    const closed = target.querySelector<HTMLElement>('[data-row][aria-expanded="false"]');
    if (closed === null) {
      return;
    }
    // From outside, so that no row counts as the one worked in.
    setSectionOpen(closed.getAttribute('data-row') ?? '', true);
    flushSync();
  }
}

/** The row of a section by its title. */
function rowNamed(title: string): HTMLElement {
  return rowTitled((each) => each === title, title);
}

/** The row whose title meets a test; `said` names it where there is none. */
function rowTitled(meets: (title: string) => boolean, said: string): HTMLElement {
  const row = [...target.querySelectorAll<HTMLElement>('[data-row]')].find((each) =>
    meets(each.querySelector('.row-section__title')?.textContent ?? ''),
  );
  if (row === undefined) {
    throw new Error(`no row ${said}`);
  }
  return row;
}

/** The row of a line by its number, whatever its item is named. */
function lineRow(number: number): HTMLElement {
  return rowTitled((title) => title.startsWith(`${String(number)} `), `line ${String(number)}`);
}

/** What the menu of a row offers, opened; none where the row has no menu. */
function menuOfRow(title: string): HTMLElement[] {
  rowNamed(title)
    .closest('section')
    ?.querySelector<HTMLButtonElement>('[data-row-menu] button')
    ?.click();
  flushSync();
  return [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')];
}

function pressOn(element: Element | null, key: string): void {
  element?.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }));
  flushSync();
}
/** The addresses of the pages the view shows. */
function shownPages(): string[] {
  return [...target.querySelectorAll<HTMLImageElement>('.pdf-view__image')].map(
    (image) => image.getAttribute('src') ?? '',
  );
}

/** The control of the field of a term, found by its visible label, as a user finds it. */
function fieldOf(identifier: string): HTMLInputElement | null {
  const group = [...target.querySelectorAll('[role="group"]')].find((each) =>
    each.textContent.includes(identifier),
  );
  const label = group?.querySelector('label');
  const control =
    label === null || label === undefined ? null : document.getElementById(label.htmlFor);
  return control instanceof HTMLInputElement ? control : null;
}

/** The total of the invoice, an amount a user can type. */
const TOTAL: DraftSlot = {
  ...READ_NUMBER,
  number: 2,
  term: { identifier: 'BT-112', dataType: 'amount' },
  entries: [],
};

/** Chooses an entry of the list of the filters, opening it first. */
function chooseInFilters(name: string): void {
  const button = target.querySelector<HTMLButtonElement>(
    `button[aria-label="${i18n.t('draft.filter.button')}"]`,
  );
  if (button?.getAttribute('aria-expanded') !== 'true') {
    button?.click();
    flushSync();
  }
  [...target.querySelectorAll<HTMLElement>('[role^="menuitem"]')]
    .find((entry) => entry.textContent.includes(name))
    ?.click();
  flushSync();
}

describe('InvoiceDraft and where the PDF stands', () => {
  afterEach(() => {
    settings.start(DEFAULT_SETTINGS);
  });

  /**
   * The tracks of the dock, from the first to the last, by what they hold:
   * the document has them in the order they are seen.
   */
  function tracks(): string[] {
    const dock = target.querySelector('.dock');
    return [...(dock?.children ?? [])]
      .filter((child) => !child.classList.contains('dock__pane--folded'))
      .map((child) =>
        child.querySelector('.draft__pdf') !== null
          ? 'pdf'
          : child.getAttribute('role') === 'separator'
            ? 'line'
            : child.classList.contains('dock__strip')
              ? 'strip'
              : 'form',
      );
  }

  it.each([
    ['left', ['pdf', 'line', 'form'], 0.4],
    ['right', ['form', 'line', 'pdf'], 0.6],
    ['top', ['pdf', 'line', 'form'], 0.3],
    ['bottom', ['form', 'line', 'pdf'], 0.7],
  ] as const)(
    'stands the PDF %s of the form, the grid giving the first its share',
    async (pdfPlace, order, share) => {
      settings.start({
        ...DEFAULT_SETTINGS,
        pdfPlace,
        pdfWidthShare: 400,
        pdfHeightShare: 300,
      });
      answers.push(drafted(1, 1));
      prepare({ target });
      flushSync();
      await readNext();
      expect(tracks()).toEqual(order);
      const dock = target.querySelector<HTMLElement>('.dock');
      expect(Number(dock?.style.getPropertyValue('--first-share'))).toBeCloseTo(share);
    },
  );

  it('moves the PDF to the edge chosen in the menu of its title row', async () => {
    answers.push(drafted(1, 1));
    prepare({ target });
    flushSync();
    await readNext();
    const menus = target.querySelectorAll<HTMLButtonElement>(
      `button[aria-label="${i18n.t('draft.dock.place')}"]`,
    );
    const form = target.querySelector('.draft__form-column');
    const pdf = target.querySelector('.draft__pdf');
    // The form first, then the PDF on its right.
    menus[1]?.click();
    flushSync();
    [...target.querySelectorAll<HTMLElement>('[role^="menuitem"]')]
      .find((entry) => entry.textContent.includes(i18n.t('settings.placeTop')))
      ?.click();
    flushSync();
    expect(settings.shown.pdfPlace).toBe('top');
    expect(tracks()).toEqual(['pdf', 'line', 'form']);
    // Both are the panes they were, so that each keeps what it shows.
    expect(target.querySelector('.draft__form-column')).toBe(form);
    expect(target.querySelector('.draft__pdf')).toBe(pdf);
  });

  it('offers neither moving nor folding where the form stands alone', async () => {
    answers.push(drafted(1, 1));
    prepare({ target, props: { pdfShown: false } });
    flushSync();
    await readNext();
    for (const label of ['draft.dock.place', 'draft.dock.fold'] as const) {
      expect(target.querySelector(`button[aria-label="${i18n.t(label)}"]`)).toBeNull();
    }
    expect(target.querySelector('[data-control="grip"]')).toBeNull();
  });

  it('counts no page of a folded PDF as the one seen', async () => {
    settings.start({ ...DEFAULT_SETTINGS, paneFolded: 'pdf' });
    answers.push(drafted(1, 1, [READ_NUMBER]));
    prepare({ target });
    flushSync();
    await readNext();
    target
      .querySelector<HTMLButtonElement>(`button[aria-label="${i18n.t('draft.filter.button')}"]`)
      ?.click();
    flushSync();
    const visible = [...target.querySelectorAll<HTMLElement>('[role^="menuitem"]')].find((entry) =>
      entry.textContent.includes(i18n.t('draft.filter.visiblePage')),
    );
    expect(visible?.getAttribute('aria-disabled')).toBe('true');
  });

  it('folds one pane at a time to a strip, and opens it from there', async () => {
    answers.push(drafted(1, 1));
    prepare({ target });
    flushSync();
    await readNext();
    const fold = (): HTMLButtonElement[] => [
      ...target.querySelectorAll<HTMLButtonElement>(
        `button[aria-label="${i18n.t('draft.dock.fold')}"]`,
      ),
    ];
    fold()[1]?.click();
    flushSync();
    expect(settings.shown.paneFolded).toBe('pdf');
    expect(tracks()).toEqual(['form', 'strip']);
    // Folding the form opens the PDF.
    fold()[0]?.click();
    flushSync();
    expect(settings.shown.paneFolded).toBe('form');
    expect(tracks()).toEqual(['strip', 'pdf']);
    const strip = target.querySelector<HTMLButtonElement>('.dock__strip button');
    expect(strip?.getAttribute('aria-expanded')).toBe('false');
    strip?.click();
    flushSync();
    expect(settings.shown.paneFolded).toBe('none');
    expect(tracks()).toEqual(['form', 'line', 'pdf']);
  });
});

describe('InvoiceDraft made from an e-invoice', () => {
  const HOURS = 'hours.pdf';

  beforeEach(() => {
    xmlShown = true;
    xmlAsked = 0;
    xmlRead = Promise.resolve();
    statedPlace = '/Invoice[1]/Note[1]';
    statedAsked.length = 0;
    statedFails = false;
    placeThere = true;
  });

  async function openOf(pdf: Draft['pdf'], slots: DraftSlot[] = [READ_NUMBER]): Promise<void> {
    const outcome = drafted(1, pdf === 'drawable' ? 1 : 0, slots);
    if (outcome.kind === 'drafted') {
      outcome.draft.pdf = pdf;
      outcome.draft.madeFromInvoice = {
        attachments: [HOURS],
        documentFiles: [],
        others: 2,
        specification: null,
        test: false,
        groupingLines: [],
      };
    }
    answers.push(outcome);
    prepare({ target });
    flushSync();
    await readNext();
  }

  const button = (label: string): HTMLButtonElement | undefined =>
    [...target.querySelectorAll('button')].find((each) => each.textContent.trim() === label);
  const tree = (): HTMLElement | null => target.querySelector('.document [role="tree"]');
  const dialog = (): HTMLDialogElement | null =>
    target.querySelector<HTMLDialogElement>('dialog[open]');
  const backButton = (): HTMLElement | null =>
    target.querySelector(`button[aria-label="${i18n.t('draft.document.back')}"]`);
  const passed = async (): Promise<void> => {
    await vi.runAllTimersAsync();
    flushSync();
    await tick();
    await vi.runAllTimersAsync();
    flushSync();
  };
  const escape = async (from: Element | null): Promise<void> => {
    from?.dispatchEvent(
      new KeyboardEvent('keydown', { key: KEY.Escape, bubbles: true, cancelable: true }),
    );
    await passed();
  };
  /** Opens the list of what is left out and presses the place of its row. */
  async function leadIntoXml(): Promise<void> {
    untakenAnswer = {
      listed: [{ place: '/Invoice[1]/Note[1]', text: 'left out', missing: null }],
      more: 4,
    };
    button(i18n.t('draft.source.details'))?.click();
    await passed();
    button('Note')?.click();
    await passed();
  }

  it('says what is missing, and lists it', async () => {
    untakenAnswer = {
      listed: [{ place: '/Invoice[1]/Note[1]', text: 'left out', missing: null }],
      more: 4,
    };
    await openOf('none');
    expect(target.querySelector('.draft__source')?.textContent).toContain(HOURS);
    button(i18n.t('draft.source.details'))?.click();
    await passed();
    expect(dialog()?.textContent).toContain('left out');
    expect(dialog()?.textContent).toContain(i18n.t('draft.source.more', { count: 4 }));
  });

  it('says so where the list cannot be shown', async () => {
    untakenAnswer = undefined;
    await openOf('none');
    button(i18n.t('draft.source.details'))?.click();
    await passed();
    expect(dialog()?.querySelector('[role="alert"]')?.textContent).toBe(
      i18n.t('draft.source.failed'),
    );
  });

  it('has its XML beside the form without a PDF, and no other view to choose', async () => {
    await openOf('none');
    expect(tree()).not.toBeNull();
    expect(target.querySelector('.document')?.textContent).toContain(
      i18n.t('draft.document.title'),
    );
    expect(target.querySelector('.document [role="radiogroup"]')).toBeNull();
    component?.togglePdf();
    flushSync();
    expect(tree()).toBeNull();
    component?.togglePdf();
    await passed();
    expect(tree()).not.toBeNull();
    expect(xmlAsked).toBe(1);
  });

  it('shows the pages first where it has some, and asks for no XML until then', async () => {
    await openOf('drawable');
    expect(target.querySelector('.document .pdf-view__image')).not.toBeNull();
    expect(xmlAsked).toBe(0);
    [...target.querySelectorAll<HTMLElement>('.document [role="radio"]')]
      .find((each) => each.textContent.trim() === i18n.t('xml.title'))
      ?.click();
    await passed();
    expect(tree()).not.toBeNull();
    expect(settings.shown.draftView).toBe('xml');
    expect(settings.shown.checkView).toBe('xml');
  });

  it('shows the XML first where the pages cannot be shown, and does not keep that', async () => {
    await openOf('undrawable');
    expect(tree()).not.toBeNull();
    expect(settings.shown.draftView).toBe('pdf');
  });

  it('filters by no page', async () => {
    await openOf('drawable');
    target
      .querySelector<HTMLButtonElement>(`button[aria-label="${i18n.t('draft.filter.button')}"]`)
      ?.click();
    flushSync();
    const entries = [...target.querySelectorAll('[role^="menuitem"]')].map(
      (each) => each.textContent,
    );
    expect(entries.some((each) => each.includes(i18n.t('draft.filter.problems')))).toBe(true);
    expect(entries.some((each) => each.includes(i18n.t('draft.filter.allPages')))).toBe(false);
  });

  it('leads from the list to a place in the XML, also hidden, and back to its row', async () => {
    await openOf('drawable');
    component?.togglePdf();
    flushSync();
    await leadIntoXml();
    expect(dialog()).toBeNull();
    expect(document.activeElement).toBe(tree());
    expect(target.querySelector('[aria-selected="true"]')?.textContent).toContain('Note');
    await escape(tree());
    expect(dialog()).not.toBeNull();
    expect(document.activeElement).toBe(button('Note'));
    // The way back is used once: the list closed again stays closed.
    dialog()?.close();
    await passed();
    await escape(tree());
    expect(dialog()).toBeNull();
    expect(backButton()).toBeNull();
  });

  it('leads back no more once the document was hidden', async () => {
    await openOf('none');
    await leadIntoXml();
    expect(backButton()).not.toBeNull();
    component?.togglePdf();
    flushSync();
    component?.togglePdf();
    await passed();
    await escape(tree());
    expect(dialog()).toBeNull();
  });

  it('shows the document at once, and leads to the place when the XML is there', async () => {
    let answer: () => void = () => undefined;
    xmlRead = new Promise((resolve) => {
      answer = resolve;
    });
    await openOf('drawable');
    component?.togglePdf();
    flushSync();
    await leadIntoXml();
    expect(target.querySelector('.document')).not.toBeNull();
    expect(tree()).toBeNull();
    answer();
    await passed();
    expect(document.activeElement).toBe(tree());
  });

  it('names the attribute a value stands in', async () => {
    const at = '/Invoice[1]/File[1]';
    untakenAnswer = {
      listed: [
        { place: at, text: 'hours.pdf', missing: null },
        { place: `${at}/@mimeCode`, text: 'application/pdf', missing: null },
      ],
      more: 0,
    };
    await openOf('none');
    button(i18n.t('draft.source.details'))?.click();
    await passed();
    expect(button('File')).toBeDefined();
    expect(button('File › @mimeCode')).toBeDefined();
  });

  it('leaves Escape to a field of the form, also where the XML cannot be shown', async () => {
    xmlShown = false;
    await openOf('none');
    await leadIntoXml();
    expect(dialog()).toBeNull();
    // The button that leads back has the focus, so that the key does as it says.
    expect(document.activeElement).toBe(backButton());
    await escape(target.querySelector('.draft__form input, .draft__form textarea'));
    expect(dialog()).toBeNull();
    await escape(backButton());
    expect(dialog()).not.toBeNull();
  });

  // The ways from a field to its place in the XML, and back.
  const stated = (text: string): DraftSlot['entries'][number] => ({
    number: 1,
    term: { identifier: 'BT-1', dataType: 'identifier' },
    within: [],
    text,
    scheme: null,
    origin: 'invoice',
    location: null,
    stated: true,
  });
  const typed = { ...stated('RE-9'), origin: 'user', stated: false } as const;
  const STATED: DraftSlot = { ...READ_NUMBER, entries: [stated('RE-1')] };
  const field = (): HTMLElement | null =>
    target.querySelector('.draft__form .field input, .draft__form .field textarea');
  const named = (label: string): HTMLElement | null =>
    target.querySelector(`button[aria-label="${label}"]`);
  const showButton = (): HTMLElement | null =>
    named(i18n.t('check.xml.showPlace', { place: termNamed('BT-1') }));
  const termNamed = (identifier: string): string => `${identifier} ${i18n.termName(identifier)}`;
  const toField = (): HTMLElement | null => named(i18n.t('draft.document.backToField'));

  it.each([
    ['as it was read', STATED],
    ['changed', { ...STATED, entries: [typed], read: [stated('RE-1')] }],
    ['emptied', { ...STATED, entries: [], read: [stated('RE-1')], added: true }],
  ])('leads from a field %s to its place in the XML, and back into it', async (_, slot) => {
    await openOf('none', [slot]);
    expect(showButton()?.tabIndex).toBe(-1);
    showButton()?.click();
    await passed();
    expect(statedAsked).toEqual([{ term: 1, value: 0 }]);
    expect(document.activeElement).toBe(tree());
    expect(target.querySelector('[aria-selected="true"]')?.textContent).toContain('Note');
    expect(toField()).not.toBeNull();
    await escape(tree());
    expect(document.activeElement).toBe(field());
    expect(toField()).toBeNull();
  });

  it('has no button where the e-invoice states no value, and its key does nothing', async () => {
    await openOf('none', [{ ...STATED, entries: [typed] }]);
    expect(showButton()).toBeNull();
    field()?.dispatchEvent(
      new KeyboardEvent('keydown', { key: KEY.F4, bubbles: true, cancelable: true }),
    );
    await passed();
    expect(statedAsked).toEqual([]);
  });

  it('has a button at each of several values, in their order', async () => {
    await openOf('none', [{ ...STATED, entries: [stated('RE-1'), stated('RE-2')] }]);
    expect(showButton()).toBeNull();
    const at = (value: string): HTMLElement | null =>
      named(i18n.t('check.xml.showPlace', { place: `${termNamed('BT-1')}, ${value}` }));
    expect(at('RE-1')).not.toBeNull();
    at('RE-2')?.click();
    await passed();
    expect(statedAsked).toEqual([{ term: 1, value: 1 }]);
  });

  it('tells values shown alike apart, and its key leads to the one of the row', async () => {
    const day = { ...stated('2026-11-21'), number: 2 };
    await openOf('none', [
      {
        ...STATED,
        number: 2,
        term: { identifier: 'BT-2', dataType: 'date' },
        entries: [day, { ...day }, { ...day, stated: false }],
      },
    ]);
    const rows = [...target.querySelectorAll<HTMLElement>('.draft__candidate')];
    const labels = rows.map((row) => row.querySelector('button')?.getAttribute('aria-label') ?? '');
    expect(labels[0]).toContain(i18n.t('app.position', { at: 1, count: 3 }));
    expect(labels[1]).toContain(i18n.t('app.position', { at: 2, count: 3 }));
    expect(labels[0]).not.toContain('2026-11-21');
    const press = async (from: Element | null | undefined): Promise<void> => {
      from?.dispatchEvent(
        new KeyboardEvent('keydown', { key: KEY.F4, bubbles: true, cancelable: true }),
      );
      await passed();
    };
    await press(rows[1]?.querySelector('button'));
    await press(field());
    await press(rows[2]);
    expect(statedAsked.map(({ value }) => value)).toEqual([1, 0]);
  });

  it('leaves the focus where the user moved it while the XML is loaded', async () => {
    let answer: () => void = () => undefined;
    xmlRead = new Promise((resolve) => {
      answer = resolve;
    });
    await openOf('none', [STATED]);
    showButton()?.click();
    await passed();
    // In the document at once, so that Escape leads back already.
    expect(document.activeElement).toBe(toField());
    field()?.focus();
    answer();
    await passed();
    expect(tree()).not.toBeNull();
    expect(document.activeElement).toBe(field());
    expect(target.querySelector('[aria-selected="true"]')?.textContent).toContain('Note');
  });

  it('takes a place that cannot be asked for as one not found, also before the XML', async () => {
    let answer: () => void = () => undefined;
    xmlRead = new Promise((resolve) => {
      answer = resolve;
    });
    statedFails = true;
    await openOf('none', [STATED]);
    showButton()?.click();
    await passed();
    answer();
    await passed();
    expect(target.querySelector('.document')?.textContent).toContain(
      i18n.t('check.xml.placeMissing'),
    );
  });

  it('leads back to the button of a field that takes no value', async () => {
    await openOf('none', [{ ...STATED, settable: false }]);
    showButton()?.click();
    await passed();
    await escape(tree());
    expect(document.activeElement).toBe(showButton());
  });

  it.each([
    ['the core names none', () => (statedPlace = null)],
    ['the XML does not have it', () => (placeThere = false)],
  ])('says that the place was not found where %s', async (_, without) => {
    without();
    await openOf('none', [STATED]);
    showButton()?.click();
    await passed();
    expect(target.querySelector('.document')?.textContent).toContain(
      i18n.t('check.xml.placeMissing'),
    );
    await escape(tree());
    expect(document.activeElement).toBe(field());
  });

  it('leads back into the field where the XML cannot be shown', async () => {
    xmlShown = false;
    await openOf('none', [STATED]);
    showButton()?.click();
    await passed();
    expect(document.activeElement).toBe(toField());
    await escape(toField());
    expect(document.activeElement).toBe(field());
  });

  it('leads back to where it was led from last', async () => {
    await openOf('none', [STATED]);
    await leadIntoXml();
    expect(backButton()).not.toBeNull();
    showButton()?.click();
    await passed();
    expect(backButton()).toBeNull();
    await escape(tree());
    expect(dialog()).toBeNull();
    expect(document.activeElement).toBe(field());
  });

  it('leads back to the field now at the place of one gone meanwhile', async () => {
    const other: DraftSlot = {
      ...STATED,
      number: 2,
      term: { identifier: 'BT-2', dataType: 'date' },
      entries: [{ ...stated('2026-11-21'), number: 2 }],
    };
    await openOf('none', [STATED, other]);
    showButton()?.click();
    await passed();
    const outcome = drafted(1, 0, [other]);
    if (outcome.kind !== 'drafted') {
      throw new Error('no draft');
    }
    outcome.draft.revision += 1;
    outcome.draft.madeFromInvoice = {
      attachments: [],
      documentFiles: [],
      others: 0,
      specification: null,
      test: false,
      groupingLines: [],
    };
    outcome.draft.pdf = 'none';
    changed = { kind: 'changed', draft: outcome.draft };
    await component?.undo();
    await passed();
    expect(showButton()).toBeNull();
    toField()?.click();
    await passed();
    expect(field()).not.toBeNull();
    expect(document.activeElement).toBe(field());
  });

  it('says at each file why it is not exported, as the draft stands then', async () => {
    const at = '/Invoice[1]/File[1]';
    untakenAnswer = {
      listed: [{ place: at, text: HOURS, missing: { reason: 'noReference' } }],
      more: 0,
    };
    await openOf('none');
    button(i18n.t('draft.source.details'))?.click();
    await passed();
    expect(dialog()?.textContent).toContain(i18n.t('draft.file.noReference'));
    dialog()?.close();
    await passed();
    untakenAnswer = { listed: [], more: 0 };
    button(i18n.t('draft.source.details'))?.click();
    await passed();
    expect(dialog()?.textContent).not.toContain(HOURS);
  });

  it('asks for the reasons anew once led back to, and keeps the focus at the row', async () => {
    const file = { place: '/Invoice[1]/File[1]', text: HOURS };
    const note = { place: '/Invoice[1]/Note[1]', text: 'left out', missing: null };
    untakenAnswer = { listed: [{ ...file, missing: { reason: 'noReference' } }, note], more: 0 };
    await openOf('none');
    button(i18n.t('draft.source.details'))?.click();
    await passed();
    button('Note')?.click();
    await passed();
    // Meanwhile the reference was given: the file is exported.
    untakenAnswer = { listed: [note], more: 0 };
    await escape(tree());
    expect(dialog()?.textContent).not.toContain(HOURS);
    expect(document.activeElement).toBe(button('Note'));
    // The row led back to is gone itself: the focus stays in the list.
    button('Note')?.click();
    await passed();
    untakenAnswer = { listed: [{ ...file, missing: { reason: 'empty' } }], more: 0 };
    await escape(tree());
    expect(document.activeElement).toBe(button('File'));
  });

  it('lists two values at places of one name, and leads back to the one pressed', async () => {
    const at = { place: '/Invoice[1]/E[1]/P[1]', missing: null };
    untakenAnswer = {
      listed: [
        { ...at, text: 'first' },
        { ...at, text: 'second' },
      ],
      more: 0,
    };
    await openOf('none');
    button(i18n.t('draft.source.details'))?.click();
    await passed();
    const buttons = (): HTMLButtonElement[] => [
      ...(dialog()?.querySelectorAll<HTMLButtonElement>('table button') ?? []),
    ];
    expect(dialog()?.textContent).toContain('second');
    expect(buttons()).toHaveLength(2);
    buttons()[1]?.click();
    await passed();
    await escape(tree());
    expect(document.activeElement).toBe(buttons()[1]);
  });

  it('says that nothing is missing any more, with the focus in the dialog', async () => {
    await openOf('none');
    await leadIntoXml();
    untakenAnswer = { listed: [], more: 0 };
    await escape(tree());
    expect(dialog()?.textContent).toContain(i18n.t('draft.source.nothing'));
    expect(dialog()?.querySelector('table')).toBeNull();
    expect(dialog()?.contains(document.activeElement)).toBe(true);
  });

  it('leads back to the list no more once there is nothing to say of it', async () => {
    await openOf('none');
    await leadIntoXml();
    expect(backButton()).not.toBeNull();
    const outcome = drafted(1, 0, [READ_NUMBER]);
    if (outcome.kind !== 'drafted') {
      throw new Error('no draft');
    }
    outcome.draft.revision += 1;
    outcome.draft.pdf = 'none';
    outcome.draft.madeFromInvoice = {
      attachments: [],
      documentFiles: [],
      others: 0,
      specification: null,
      test: false,
      groupingLines: [],
    };
    changed = { kind: 'changed', draft: outcome.draft };
    await component?.undo();
    await passed();
    expect(target.querySelector('.draft__source')).toBeNull();
    expect(backButton()).toBeNull();
  });

  it('finds the row also where the list was opened anew before it is led back to', async () => {
    await openOf('none');
    await leadIntoXml();
    button(i18n.t('draft.source.details'))?.click();
    await passed();
    dialog()?.close();
    await passed();
    await escape(tree());
    expect(document.activeElement).toBe(button('Note'));
  });

  it('shows the last answer, whatever an older request comes to', async () => {
    let fail: () => void = () => undefined;
    let answer: (list: UntakenList) => void = () => undefined;
    untakenAnswers.push(
      new Promise((_, reject) => {
        fail = () => {
          reject(new Error('gone'));
        };
      }),
      new Promise((resolve) => {
        answer = resolve;
      }),
    );
    await openOf('none');
    const open = async (): Promise<void> => {
      button(i18n.t('draft.source.details'))?.click();
      await passed();
    };
    await open();
    dialog()?.close();
    await passed();
    await open();
    fail();
    await passed();
    expect(dialog()?.querySelector('[role="alert"]')).toBeNull();
    answer({ listed: [{ place: '/Invoice[1]/Note[1]', text: 'late', missing: null }], more: 0 });
    await passed();
    expect(dialog()?.textContent).toContain('late');
  });

  // The supporting document of a file, with its reference and its description.
  const ofDocument = (number: number, index: number): DraftSlot => ({
    ...STATED,
    number,
    term: { identifier: `BT-${String(number)}`, dataType: 'text' },
    within: [{ occurrence: { group: 24, index, id: index }, groupIdentifier: 'BG-24' }],
    path: [{ group: 24, groupIdentifier: 'BG-24', index, id: index }],
  });
  async function openWithFiles(slots: DraftSlot[]): Promise<void> {
    const outcome = drafted(1, 0, slots);
    if (outcome.kind !== 'drafted') {
      throw new Error('no draft');
    }
    outcome.draft.pdf = 'none';
    outcome.draft.madeFromInvoice = {
      attachments: ['b.pdf'],
      documentFiles: [
        { document: 0, name: 'a.pdf', missing: null },
        { document: 0, name: 'b.pdf', missing: { reason: 'another' } },
      ],
      others: 0,
      specification: null,
      test: false,
      groupingLines: [],
    };
    answers.push(outcome);
    prepare({ target });
    flushSync();
    await readNext();
  }

  it('names the files of a supporting document in its row, and no other', async () => {
    await openWithFiles([ofDocument(122, 0), ofDocument(122, 1)]);
    const said = target.querySelector('.draft__form')?.textContent ?? '';
    const exported = i18n.t('draft.file.exported', { name: 'a.pdf' });
    expect(said.split(exported)).toHaveLength(2);
    expect(said).toContain(i18n.t('draft.file.notExported', { name: 'b.pdf' }));
    expect(said).toContain(i18n.t('draft.file.another'));
  });

  it('says that the files go with the last field of their document, not before', async () => {
    const both = i18n.t('draft.discard.files', { names: i18n.together(['a.pdf', 'b.pdf']) });
    const ask = async (): Promise<string> => {
      target
        .querySelector<HTMLButtonElement>(
          `button[aria-label^="${i18n.t('draft.action.remove.label', { term: 'BT-122' })}"]`,
        )
        ?.click();
      await passed();
      const text = dialog()?.textContent ?? '';
      dialog()?.close();
      await passed();
      return text;
    };
    await openWithFiles([ofDocument(122, 0), ofDocument(123, 0)]);
    const first = await ask();
    expect(first).toContain(i18n.termName('BT-122'));
    expect(first).not.toContain(both);
    await openWithFiles([ofDocument(122, 0)]);
    expect(await ask()).toContain(both);
  });

  it('names the e-invoice where nothing was found in it', async () => {
    await openOf('none', []);
    expect(target.textContent).toContain(i18n.t('draft.nothingInInvoice'));
  });
});

describe('InvoiceDraft and its filters', () => {
  /** The total, missing: a problem on no page. */
  const MISSING_TOTAL: DraftSlot = { ...TOTAL, problems: ['missing'] };

  function labels(): string[] {
    return [...target.querySelectorAll('[role="group"] label')].map((label) => label.textContent);
  }

  it('opens the list of its filters with Ctrl+Shift+L, unless something covers it', async () => {
    const keyed = (): boolean => {
      const event = new KeyboardEvent('keydown', {
        key: 'L',
        ctrlKey: true,
        shiftKey: true,
        cancelable: true,
      });
      window.dispatchEvent(event);
      flushSync();
      return event.defaultPrevented;
    };
    const open = (): boolean =>
      target
        .querySelector(`button[aria-label="${i18n.t('draft.filter.button')}"]`)
        ?.getAttribute('aria-expanded') === 'true';
    let covered = $state(true);
    answers.push(drafted(41, 1, [READ_NUMBER]));
    prepare({
      target,
      props: {
        get covered() {
          return covered;
        },
      },
    });
    flushSync();
    await readNext();

    expect(keyed()).toBe(false);
    expect(open()).toBe(false);

    covered = false;
    flushSync();
    expect(keyed()).toBe(true);
    await tick();
    flushSync();
    expect(open()).toBe(true);
  });

  it('opens a folded form before its filters and its search', async () => {
    settings.start({ ...DEFAULT_SETTINGS, paneFolded: 'form' });
    try {
      answers.push(drafted(41, 1, [READ_NUMBER]));
      prepare({ target });
      flushSync();
      await readNext();
      const press = (key: string, shiftKey: boolean): void => {
        window.dispatchEvent(
          new KeyboardEvent('keydown', { key, ctrlKey: true, shiftKey, cancelable: true }),
        );
        flushSync();
      };
      press('L', true);
      // Opened by the program: the form stands open, how the next draft
      // starts is left as it was.
      expect(target.querySelector('.dock__pane--folded')).toBeNull();
      expect(settings.shown.paneFolded).toBe('form');
      await tick();
      flushSync();
      expect(
        target
          .querySelector(`button[aria-label="${i18n.t('draft.filter.button')}"]`)
          ?.getAttribute('aria-expanded'),
      ).toBe('true');
      // The search as well, once the form was folded again.
      target
        .querySelectorAll<HTMLButtonElement>(`button[aria-label="${i18n.t('draft.dock.fold')}"]`)[0]
        ?.click();
      await tick();
      flushSync();
      expect(settings.shown.paneFolded).toBe('form');
      press('f', false);
      expect(settings.shown.paneFolded).toBe('form');
      expect(target.querySelector('.dock__pane--folded')).toBeNull();
    } finally {
      settings.start(DEFAULT_SETTINGS);
    }
  });

  it('opens the search of the PDF with Ctrl+F where the focus is in it, not that of the form', async () => {
    answers.push(drafted(42, 1, [READ_NUMBER]));
    prepare({ target });
    flushSync();
    await readNext();
    const pages = target.querySelector<HTMLElement>('.pdf-view__scroller');
    pages?.focus();
    pages?.dispatchEvent(
      new KeyboardEvent('keydown', { key: 'f', ctrlKey: true, bubbles: true, cancelable: true }),
    );
    await tick();
    flushSync();
    expect(target.querySelector('.pdf-view__find')).not.toBeNull();
    expect(target.querySelector('.draft__search')).toBeNull();
  });

  it('shows only the fields with a problem, and says how many of all', async () => {
    answers.push(drafted(61, 1, [READ_NUMBER, MISSING_TOTAL]));
    prepare({ target });
    flushSync();
    await readNext();
    expect(labels()).toHaveLength(2);

    chooseInFilters(i18n.t('draft.filter.problems'));
    expect(labels()).toEqual([i18n.termName('BT-112')]);
    expect(target.querySelector('[role="status"]')?.textContent).toContain(
      i18n.t('draft.filter.shown', { shown: 1, all: 2 }),
    );
  });

  it('keeps the field being edited while it leaves the filter, until the focus goes', async () => {
    answers.push(drafted(63, 1, [READ_NUMBER, MISSING_TOTAL]));
    prepare({ target });
    flushSync();
    await readNext();
    chooseInFilters(i18n.t('draft.filter.problems'));
    expect(labels()).toEqual([i18n.termName('BT-112')]);

    // The core takes the total typed: its problem is gone, and the filter
    // would hide it, but the field still has the focus.
    const typed: DraftEntry = {
      number: 112,
      term: null,
      within: [],
      text: '5',
      scheme: null,
      origin: 'user',
      location: null,
      stated: false,
    };
    const fixed = drafted(63, 1, [READ_NUMBER, { ...TOTAL, entries: [typed], read: [] }]);
    if (fixed.kind !== 'drafted') {
      throw new Error('no draft');
    }
    changed = { kind: 'changed', draft: { ...fixed.draft, revision: 1 } };
    const total = fieldOf('BT-112');
    total?.focus();
    flushSync();
    if (total !== null) {
      total.value = '5';
      total.dispatchEvent(new Event('input', { bubbles: true }));
      total.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
    }
    await vi.runAllTimersAsync();
    flushSync();
    expect(labels()).toEqual([i18n.termName('BT-112')]);
    expect(target.textContent).not.toContain(i18n.t('draft.filter.hiddenProblems', { count: 1 }));

    outside.focus();
    await vi.runAllTimersAsync();
    flushSync();
    expect(labels()).toEqual([]);
    changed = { kind: 'closed' };
  });

  it('says what problems a page hides, and shows all pages again on a click', async () => {
    answers.push(drafted(62, 1, [READ_NUMBER, MISSING_TOTAL]));
    prepare({ target });
    flushSync();
    await readNext();
    chooseInFilters(i18n.t('draft.filter.onePage', { page: '1' }));
    expect(labels()).toEqual([i18n.termName('BT-1')]);
    const hidden = i18n.t('draft.filter.hiddenProblems', { count: 1 });
    expect(target.textContent).toContain(hidden);

    [...target.querySelectorAll('button')]
      .find((button) => button.textContent.trim() === i18n.t('draft.filter.showAllPages'))
      ?.click();
    flushSync();
    expect(labels()).toHaveLength(2);
    expect(target.textContent).not.toContain(hidden);
  });
});

describe('InvoiceDraft and the marks on the PDF', () => {
  afterEach(() => {
    settings.start(DEFAULT_SETTINGS);
  });

  /** Points at the field of the invoice number, and counts the highlights on the pages. */
  function pointedMarks(): number {
    const group = [...target.querySelectorAll('[role="group"]')].find((each) =>
      each.textContent.includes('BT-1'),
    );
    group?.dispatchEvent(new PointerEvent('pointerenter'));
    flushSync();
    return target.querySelectorAll('.pdf-view__mark--pointed').length;
  }

  it.each([
    ['shown', true, 1],
    ['switched off', false, 0],
  ])(
    'highlights the values pointed at where the highlighter is %s',
    async (_name, shown, marks) => {
      settings.start({ ...DEFAULT_SETTINGS, markFillShown: shown });
      answers.push(drafted(81, 1, [READ_NUMBER]));
      prepare({ target });
      flushSync();
      await readNext();
      expect(pointedMarks()).toBe(marks);
    },
  );
});

// | A row of the form                        | Marked on the pages                 |
// | ---------------------------------------- | ----------------------------------- |
// | pointed at, folded                       | every value read within it          |
// | pointed at, open, on its title           | the same                            |
// | folded, with the focus                   | every value read within it, framed  |
// | open, with the focus                     | nothing framed: its fields mark     |
// | a value typed within it                  | not marked: it is not on the page   |
describe('InvoiceDraft and the marks of a row', () => {
  const seller = { group: 4, groupIdentifier: 'BG-4', index: null, id: null };
  const within = (number: number, read: boolean): DraftSlot => ({
    ...READ_NUMBER,
    number,
    term: { identifier: `BT-${String(number)}`, dataType: 'text' },
    path: [seller],
    entries: READ_NUMBER.entries.map((entry) => ({
      ...entry,
      number,
      origin: read ? entry.origin : 'user',
      location: read && entry.location !== null ? { ...entry.location, top: number } : null,
    })),
  });
  const marked = (kind: 'pointed' | 'focused'): number =>
    target.querySelectorAll(`.pdf-view__mark--${kind}`).length;

  async function draw(): Promise<HTMLElement> {
    settings.start(DEFAULT_SETTINGS);
    answers.push(drafted(118, 1, [within(27, true), within(28, true), within(29, false)]));
    prepare({ target });
    flushSync();
    await readNext(false);
    // Rows keep being open or not beyond one draft: each test starts folded.
    const row = rowNamed('Seller');
    setSectionOpen(row.getAttribute('data-row') ?? '', false);
    flushSync();
    return row;
  }

  it('marks every value read within a row pointed at, and lets go with the pointer', async () => {
    const row = await draw();
    const head = row.closest('.control-row-head');
    head?.dispatchEvent(new PointerEvent('pointerenter'));
    flushSync();
    expect(marked('pointed')).toBe(2);
    row.click();
    flushSync();
    expect(marked('pointed')).toBe(2);
    head?.dispatchEvent(new PointerEvent('pointerleave'));
    flushSync();
    expect(marked('pointed')).toBe(0);
  });

  it('frames every value read within a folded row with the focus, not within an open one', async () => {
    const row = await draw();
    // The view of the PDF brings the first of them into sight, as for a field.
    const scrolled = vi.spyOn(HTMLElement.prototype, 'scrollTo');
    row.focus();
    flushSync();
    await tick();
    expect(marked('focused')).toBe(2);
    expect(scrolled).toHaveBeenCalled();
    row.click();
    flushSync();
    expect(marked('focused')).toBe(0);
  });
});

describe('InvoiceDraft and its status', () => {
  let status = $state<DraftStatus>();
  // What the draft says now: read anew, as the draft sets it from outside.
  const statusNow = (): DraftStatus | undefined => status;

  async function drawStatus(slots: DraftSlot[]): Promise<void> {
    status = undefined;
    answers.push(drafted(92, 1, slots));
    prepare({
      target,
      props: {
        get status() {
          return status;
        },
        set status(next: DraftStatus | undefined) {
          status = next;
        },
      },
    });
    flushSync();
    await readNext();
  }

  // | Shown at a field or counted      | Both on | Both off |
  // | -------------------------------- | ------- | -------- |
  // | read, entered, with the page     | yes     | no       |
  // | calculated, suggested            | yes     | yes      |
  // | an amount that differs           | yes     | no       |
  // | a problem, another written form, | yes     | yes      |
  // | what is said of the tax law      |         |          |
  it('hides origins and differences by choice, and nothing the invoice depends on', async () => {
    const of = (number: number, origin: OriginKind, part: Partial<DraftSlot> = {}): DraftSlot => ({
      ...READ_NUMBER,
      number,
      term: { identifier: `BT-${String(number)}`, dataType: 'amount' },
      read: null,
      entries: READ_NUMBER.entries.map((entry) => ({ ...entry, number, text: '10.00', origin })),
      ...part,
    });
    await drawStatus([
      of(106, 'rule', {
        hints: [{ calculation: { kind: 'vatTotal' }, calculated: '12.00', written: '10.00' }],
      }),
      of(107, 'rule', { adjustment: { reason: 'signByTotals', written: '-10.00' } }),
      of(109, 'derived'),
      of(110, 'model'),
      of(112, 'user', { problems: ['totalsDoNotAddUp'] }),
    ]);
    const marked = (): string[] =>
      [...target.querySelectorAll('.field')]
        .filter((field) => field.querySelector('.field__meta') !== null)
        .map((field) => field.querySelector('.field__identifier')?.textContent ?? '');
    const counted = (): string[] => status?.origins.map((each) => each.origin) ?? [];
    const notes = (): number => target.querySelectorAll('.field__notes .note--notice').length;
    const kept = (): unknown => ({
      problems: status?.problems,
      lawNotice: status?.lawNotice,
      errors: status?.errors,
      adjusted: target.querySelectorAll('.field__notes .note--warning').length,
      wrong: target.querySelectorAll('.field__notes .note--danger').length,
    });

    expect(marked()).toEqual(['BT-106', 'BT-107', 'BT-109', 'BT-110', 'BT-112']);
    expect(counted()).toEqual(['rule', 'derived', 'model', 'user']);
    expect([notes(), status?.hints === undefined]).toEqual([1, false]);
    const before = kept();
    expect(before).toMatchObject({ adjusted: 1, wrong: 1 });

    settings.show({ originsShown: false, differencesShown: false });
    flushSync();
    expect(marked()).toEqual(['BT-109', 'BT-110']);
    expect(counted()).toEqual(['derived', 'model']);
    expect([notes(), status?.hints === undefined]).toEqual([0, true]);
    expect(kept()).toEqual(before);
  });

  it('lists the problems of the draft, and says its state', async () => {
    await drawStatus([{ ...READ_NUMBER, entries: [], problems: ['missing'] }]);
    expect(status?.problems).toHaveLength(1);
    const [only] = itemsOf(status?.problems.flatMap((list) => list.entries) ?? []);
    expect(only?.kind === 'item' ? only.label : '').toContain(i18n.termName('BT-1'));
    expect(status?.text).toBe(i18n.t('draft.conversion.incomplete', { count: 1 }));
  });

  it('lists the problems apart by what asks for them, each named with its count', async () => {
    const city = {
      ...READ_NUMBER,
      number: 37,
      term: { identifier: 'BT-37', dataType: 'text' },
      entries: [],
      problems: ['missingByLaw'],
    } satisfies DraftSlot;
    await drawStatus([{ ...READ_NUMBER, entries: [], problems: ['missing'] }, city]);
    const standard = i18n.t('app.problemsOfSource', {
      source: i18n.t('draft.problemSource.standard'),
      counts: i18n.t('app.problemsLackingOne', { count: 1 }),
    });
    const taxLaw = i18n.t('app.problemsOfSource', {
      source: i18n.t('app.taxLaw'),
      counts: i18n.t('app.problemsLackingOne', { count: 1 }),
    });
    expect(status?.problems.map((list) => list.label)).toEqual([standard, taxLaw]);
    expect(status?.problems.map((list) => list.entries.length)).toEqual([1, 1]);
    expect(status?.missing).toBe(2);
    expect(status?.lawNotice).toBeUndefined();
  });

  it('lists the problems by section, each named by its field and its kind shortly', async () => {
    const source = '§ 14 Abs. 4 Satz 1 Nr. 1 UStG';
    await drawStatus([
      { ...READ_NUMBER, entries: [], problems: ['missing'], demandedBy: [{ source, or: [] }] },
    ]);
    const [section] = status?.problems.flatMap((list) => list.entries) ?? [];
    expect(section?.kind).toBe('submenu');
    const [only] = section?.kind === 'submenu' ? section.items : [];
    expect(only?.kind === 'item' ? [only.label, only.note] : []).toEqual([
      'Invoice number',
      i18n.t('draft.problemKind.missing'),
    ]);
  });

  it('counts what a source still lacks and what is wrong apart', async () => {
    await drawStatus([{ ...READ_NUMBER, entries: [], problems: ['missing', 'blank'] }]);
    expect(status?.problems[0]?.label).toBe(
      i18n.t('app.problemsOfSource', {
        source: i18n.t('draft.problemSource.standard'),
        counts: joinParts([
          i18n.t('app.problemsLackingOne', { count: 1 }),
          i18n.t('app.problemsWrongOne', { count: 1 }),
        ]),
      }),
    );
    expect(status?.problems[0]?.wrong).toBe(true);
  });

  it('names the source of the standard alone where tax law asks for nothing', async () => {
    await drawStatus([{ ...READ_NUMBER, entries: [], problems: ['missing'] }]);
    expect(status?.problems.map((list) => list.source)).toEqual(['standard']);
    expect(status?.problems[0]?.label).toBe(
      i18n.t('app.problemsOfSource', {
        source: i18n.t('draft.problemSource.standard'),
        counts: i18n.t('app.problemsLackingOne', { count: 1 }),
      }),
    );
  });

  it('says why no tax law is checked, where none is', async () => {
    status = undefined;
    const outcome = drafted(94, 1, [READ_NUMBER]);
    if (outcome.kind !== 'drafted') {
      throw new Error('no draft');
    }
    answers.push({
      kind: 'drafted',
      draft: {
        ...outcome.draft,
        taxLaw: {
          ...outcome.draft.taxLaw,
          detected: { kind: 'notACountry', code: 'XX' },
          check: { kind: 'notACountry' },
        },
      },
    });
    prepare({
      target,
      props: {
        get status() {
          return status;
        },
        set status(next: DraftStatus | undefined) {
          status = next;
        },
      },
    });
    flushSync();
    await readNext();
    expect(statusNow()?.lawNotice).toBe(i18n.t('draft.taxLaw.notACountry', { code: 'XX' }));
  });

  it('leads to the field of a problem chosen', async () => {
    await drawStatus([{ ...READ_NUMBER, entries: [], problems: ['missing'] }]);
    const [only] = itemsOf(status?.problems.flatMap((list) => list.entries) ?? []);
    if (only?.kind !== 'item') {
      throw new Error('no problem listed');
    }
    await (
      component as unknown as { showProblem: (target: ProblemTarget) => Promise<void> }
    ).showProblem(only.id);
    flushSync();
    expect(document.activeElement?.closest('[data-field]')).not.toBeNull();
  });

  it('opens a folded form to lead to the field of a problem', async () => {
    settings.start({ ...DEFAULT_SETTINGS, paneFolded: 'form' });
    try {
      await drawStatus([{ ...READ_NUMBER, entries: [], problems: ['missing'] }]);
      const [only] = itemsOf(status?.problems.flatMap((list) => list.entries) ?? []);
      if (only?.kind !== 'item') {
        throw new Error('no problem listed');
      }
      await (
        component as unknown as { showProblem: (target: ProblemTarget) => Promise<void> }
      ).showProblem(only.id);
      flushSync();
      expect(settings.shown.paneFolded).toBe('form');
      expect(target.querySelector('.dock__pane--folded')).toBeNull();
      expect(document.activeElement?.closest('[data-field]')).not.toBeNull();
    } finally {
      settings.start(DEFAULT_SETTINGS);
    }
  });

  it('leads to the field of a problem also where a filter hides it', async () => {
    await drawStatus([{ ...READ_NUMBER, entries: [], problems: ['missing'] }]);
    const button = target.querySelector<HTMLButtonElement>(
      `button[aria-label="${i18n.t('draft.filter.button')}"]`,
    );
    button?.click();
    flushSync();
    [...target.querySelectorAll<HTMLElement>('[role^="menuitem"]')]
      .find((entry) => entry.textContent.includes(i18n.t('draft.filter.changed')))
      ?.click();
    flushSync();
    expect(target.querySelector('.draft__form [data-field]')).toBeNull();
    const [only] = itemsOf(status?.problems.flatMap((list) => list.entries) ?? []);
    if (only?.kind !== 'item') {
      throw new Error('no problem listed');
    }
    await (
      component as unknown as { showProblem: (target: ProblemTarget) => Promise<void> }
    ).showProblem(only.id);
    flushSync();
    expect(document.activeElement?.closest('.draft__form [data-field]')).not.toBeNull();
  });

  it('leads to the section of the invoice for a problem of a group without one', async () => {
    status = undefined;
    const outcome = drafted(93, 1, [READ_NUMBER]);
    if (outcome.kind !== 'drafted') {
      throw new Error('no draft');
    }
    answers.push({
      kind: 'drafted',
      draft: {
        ...outcome.draft,
        groupProblems: [{ groupIdentifier: 'BG-25', within: [], kind: 'missing' }],
      },
    });
    prepare({
      target,
      props: {
        get status() {
          return status;
        },
        set status(next: DraftStatus | undefined) {
          status = next;
        },
      },
    });
    flushSync();
    await readNext();
    const [only] = itemsOf(statusNow()?.problems.flatMap((list) => list.entries) ?? []);
    if (only?.kind !== 'item') {
      throw new Error('no problem listed');
    }
    await (
      component as unknown as { showProblem: (target: ProblemTarget) => Promise<void> }
    ).showProblem(only.id);
    flushSync();
    expect(document.activeElement?.getAttribute('aria-expanded')).not.toBeNull();
    expect(document.activeElement?.closest('.draft__form')).not.toBeNull();
  });

  it('says nothing without a draft', () => {
    status = undefined;
    prepare({
      target,
      props: {
        get status() {
          return status;
        },
        set status(next: DraftStatus | undefined) {
          status = next;
        },
      },
    });
    flushSync();
    expect(status).toBeUndefined();
  });
});

describe('InvoiceDraft and the invoice standard of its draft', () => {
  const CHOSEN: ProfileKind = 'xrechnung';
  // The standard the draft says it is written to, as its owner reads it.
  let standard = $state<ProfileKind>();

  afterEach(() => {
    profileAnswer = (): Promise<EditOutcome> => Promise.resolve(changed);
  });

  /** Draws a draft and chooses another standard for it, as the ribbon does. */
  async function chooseStandard(): Promise<void> {
    standard = undefined;
    answers.push(drafted(91, 1, [READ_NUMBER]));
    prepare({
      target,
      props: {
        get standard() {
          return standard;
        },
        set standard(next: ProfileKind | undefined) {
          standard = next;
        },
      },
    });
    flushSync();
    await readNext();
    expect(standard).toBe('en16931');
    (component as unknown as { chooseStandard: (profile: ProfileKind) => void }).chooseStandard(
      CHOSEN,
    );
    flushSync();
    await tick();
    await tick();
    flushSync();
  }

  async function answered(): Promise<void> {
    await vi.runAllTimersAsync();
    flushSync();
    await tick();
    flushSync();
  }

  it('says the standard chosen while the core has not answered, and then that of the draft', async () => {
    let answer: (outcome: EditOutcome) => void = () => undefined;
    profileAnswer = (): Promise<EditOutcome> =>
      new Promise((resolve) => {
        answer = resolve;
      });
    await chooseStandard();
    expect(standard).toBe(CHOSEN);

    const fixed = drafted(91, 1, [READ_NUMBER]);
    if (fixed.kind !== 'drafted') {
      throw new Error('no draft');
    }
    answer({ kind: 'changed', draft: { ...fixed.draft, revision: 1, profile: CHOSEN } });
    await answered();
    expect(standard).toBe(CHOSEN);
  });

  it('says the old standard again where the core cannot be reached', async () => {
    let fail: (error: Error) => void = () => undefined;
    profileAnswer = (): Promise<EditOutcome> =>
      new Promise((_resolve, reject) => {
        fail = reject;
      });
    await chooseStandard();
    expect(standard).toBe(CHOSEN);

    fail(new Error('no core'));
    await answered();
    expect(standard).toBe('en16931');
  });
});

describe('InvoiceDraft and the tax law of its draft', () => {
  // The menu of the tax law, as its owner reads it.
  let taxLaw = $state<TaxLawMenu>();
  // The menu now: read anew, as the draft sets it from outside.
  const taxLawNow = (): TaxLawMenu | undefined => taxLaw;

  afterEach(() => {
    taxLawAnswer = (): Promise<EditOutcome> => Promise.resolve(changed);
  });

  it('names the tax law chosen while the core has not answered, and the old one where it cannot be reached', async () => {
    let fail: (error: Error) => void = () => undefined;
    taxLawAnswer = (): Promise<EditOutcome> =>
      new Promise((_resolve, reject) => {
        fail = reject;
      });
    taxLaw = undefined;
    answers.push(drafted(95, 1, [READ_NUMBER]));
    prepare({
      target,
      props: {
        get taxLaw() {
          return taxLaw;
        },
        set taxLaw(next: TaxLawMenu | undefined) {
          taxLaw = next;
        },
      },
    });
    flushSync();
    await readNext();
    expect(taxLawNow()?.label).toBe(i18n.systemCodeName('country', 'DE'));

    (component as unknown as { chooseTaxLaw: (choice: TaxLawChoiceView) => void }).chooseTaxLaw({
      kind: 'unchecked',
    });
    flushSync();
    await tick();
    flushSync();
    expect(taxLawNow()?.label).toBe(i18n.t('draft.taxLaw.none'));

    fail(new Error('no core'));
    await vi.runAllTimersAsync();
    flushSync();
    await tick();
    flushSync();
    expect(taxLawNow()?.label).toBe(i18n.systemCodeName('country', 'DE'));
  });
});

describe('InvoiceDraft and saving it', () => {
  let unsaved = $state(false);
  let openName = $state<string>();

  afterEach(() => {
    saveAnswer = (): Promise<SaveOutcome> => Promise.resolve({ kind: 'cancelled' });
    savesOverwriting.length = 0;
    savesChoosing.length = 0;
    savesCopyNames.length = 0;
    savesWithHistory.length = 0;
    historyAnswer = undefined;
  });

  /** The draft shown, with changes not saved; it is the one the core holds. */
  function changedDraft(): Draft {
    const outcome = drafted(95, 1, [READ_NUMBER]);
    if (outcome.kind !== 'drafted') {
      throw new Error('no draft');
    }
    return { ...outcome.draft, revision: 2, unsaved: true };
  }

  async function shown(
    opened: Draft = changedDraft(),
  ): Promise<{ save: (choose: boolean) => Promise<void> }> {
    answers.push({ kind: 'drafted', draft: opened });
    prepare({
      target,
      props: {
        get unsaved() {
          return unsaved;
        },
        set unsaved(next: boolean) {
          unsaved = next;
        },
        get openName() {
          return openName;
        },
        set openName(next: string | undefined) {
          openName = next;
        },
      },
    });
    flushSync();
    await readNext();
    return component as unknown as { save: (choose: boolean) => Promise<void> };
  }

  it('says the draft is unsaved, and saved once the core saved it, under the name of its file', async () => {
    const draft = await shown();
    expect(unsaved).toBe(true);
    expect(openName).toBe('invoice-95.pdf');

    saveAnswer = () =>
      Promise.resolve({
        kind: 'saved',
        draft: { ...changedDraft(), unsaved: false, savedName: 'invoice.d2e' },
      });
    await draft.save(false);
    flushSync();
    expect(savesChoosing).toEqual([false]);
    expect(unsaved).toBe(false);
    expect(openName).toBe('invoice.d2e');
  });

  describe('over a draft file changed elsewhere', () => {
    const SAVED: SaveOutcome = {
      kind: 'saved',
      draft: { ...changedDraft(), unsaved: false, savedName: 'invoice.d2e' },
    };

    /** Saves, then gives the answer named to the question that comes. */
    async function saveAnswering(
      draft: { save: (choose: boolean) => Promise<void> },
      answer: string,
    ): Promise<void> {
      // The core asks only about the file the draft has, not one chosen.
      saveAnswer = (overwrite) =>
        Promise.resolve(
          overwrite || savesChoosing.at(-1) === true ? SAVED : { kind: 'changedElsewhere' },
        );
      const saving = draft.save(false);
      await vi.waitFor(() => {
        if (document.querySelector('dialog[open]') === null) {
          throw new Error('no question yet');
        }
      });
      const button = [...document.querySelectorAll<HTMLButtonElement>('dialog[open] button')].find(
        (each) => each.textContent.trim() === answer,
      );
      button?.click();
      flushSync();
      await saving;
      flushSync();
    }

    it('asks, and writes over the file where the user says so', async () => {
      const draft = await shown();
      await saveAnswering(draft, i18n.t('draft.changed.overwrite'));
      expect(savesOverwriting).toEqual([false, true]);
      expect(unsaved).toBe(false);
    });

    it('asks for another file where the user saves as', async () => {
      const draft = await shown();
      await saveAnswering(draft, i18n.t('app.saveAs'));
      expect(savesChoosing).toEqual([false, true]);
      expect(savesOverwriting).toEqual([false, false]);
    });

    it('leaves the draft unsaved where the user cancels', async () => {
      const draft = await shown();
      await saveAnswering(draft, i18n.t('draft.discard.cancel'));
      expect(savesChoosing).toEqual([false]);
      expect(unsaved).toBe(true);
    });
  });

  describe('with a history', () => {
    const SAVED: SaveOutcome = {
      kind: 'saved',
      draft: { ...changedDraft(), unsaved: false, savedName: 'invoice.d2e' },
    };
    // The core asks until it is told whether the history is saved, then of a
    // file whose own history was not taken up.
    const asking: typeof saveAnswer = (overwrite, withHistory) =>
      Promise.resolve(
        withHistory === null
          ? { kind: 'asksHistory' }
          : overwrite || savesChoosing.at(-1) === true
            ? SAVED
            : { kind: 'losesHistory' },
      );

    it.each([true, false])('is saved as answered: %s', async (withHistory) => {
      const draft = await shown();
      historyAnswer = withHistory;
      saveAnswer = (_, answered) =>
        Promise.resolve(answered === null ? { kind: 'asksHistory' } : SAVED);
      await draft.save(false);
      flushSync();
      expect(savesWithHistory).toEqual([null, withHistory]);
      expect(unsaved).toBe(false);
    });

    it('is not saved where the user cancels', async () => {
      const draft = await shown();
      historyAnswer = undefined;
      saveAnswer = asking;
      await draft.save(false);
      flushSync();
      expect(savesWithHistory).toEqual([null]);
      expect(unsaved).toBe(true);
    });

    it.each([
      ['app.save', [false, false, false], [false, false, true]],
      ['app.saveAs', [false, false, true], [false, false, false]],
    ] as const)(
      'asks before the history of its file is lost, and keeps the first answer: %s',
      async (label, choosing, overwriting) => {
        const draft = await shown();
        historyAnswer = true;
        saveAnswer = asking;
        const saving = draft.save(false);
        await vi.waitFor(() => {
          if (document.querySelector('dialog[open]') === null) {
            throw new Error('no question yet');
          }
        });
        expect(document.querySelector('dialog[open]')?.textContent).toContain(
          i18n.t('draft.losesHistory.title'),
        );
        [...document.querySelectorAll<HTMLButtonElement>('dialog[open] button')]
          .find((each) => each.textContent.trim() === i18n.t(label))
          ?.click();
        flushSync();
        await saving;
        expect(savesWithHistory).toEqual([null, true, true]);
        expect(savesChoosing).toEqual(choosing);
        expect(savesOverwriting).toEqual(overwriting);
      },
    );

    it.each([
      ['damaged', 'draft.historyNote.damaged'],
      ['newer', 'draft.historyNote.newer'],
      ['differs', 'draft.historyNote.differs'],
      ['leftOut', 'draft.historyNote.leftOut'],
      ['backupLeftOut', 'draft.historyNote.backupLeftOut'],
      ['noBackup', 'draft.historyNote.noBackup'],
    ] as const)('says what became of it until it is saved: %s', async (historyNote, text) => {
      const draft = await shown({ ...changedDraft(), historyNote });
      expect(target.textContent).toContain(i18n.t(text));
      saveAnswer = () => Promise.resolve(SAVED);
      await draft.save(false);
      flushSync();
      expect(target.textContent).not.toContain(i18n.t(text));
    });
  });

  // The table of InvoiceDraft.saveQuietly, row by row.
  describe('saved with all the others', () => {
    const SAVED_FILE: Draft = { ...changedDraft(), savedName: 'invoice.d2e' };

    /** Saves the draft shown quietly, and what that came to. */
    async function quietly(opened: Draft): Promise<SaveAllResult> {
      await shown(opened);
      return (component as unknown as { saveQuietly: () => Promise<SaveAllResult> }).saveQuietly();
    }

    it('leaves a draft without changes', async () => {
      expect(await quietly({ ...SAVED_FILE, unsaved: false })).toEqual({ kind: 'unchanged' });
      expect(savesChoosing).toEqual([]);
    });

    it('leaves a read-only draft and one without draft file, without asking', async () => {
      expect(await quietly({ ...SAVED_FILE, readOnly: true })).toEqual({
        kind: 'skipped',
        name: 'invoice.d2e',
        reason: 'readOnly',
      });
      // Never saved: named as its tab names it, by its PDF.
      const unsaved = changedDraft();
      expect(await quietly(unsaved)).toEqual({
        kind: 'skipped',
        name: unsaved.fileName,
        reason: 'noFile',
      });
      expect(savesChoosing).toEqual([]);
    });

    it('saves to its draft file without a dialog', async () => {
      saveAnswer = () =>
        Promise.resolve({ kind: 'saved', draft: { ...SAVED_FILE, unsaved: false } });
      expect(await quietly(SAVED_FILE)).toEqual({ kind: 'saved', name: 'invoice.d2e' });
      expect(savesChoosing).toEqual([false]);
      expect(savesOverwriting).toEqual([false]);
    });

    it('leaves a draft file changed elsewhere, without asking', async () => {
      saveAnswer = () => Promise.resolve({ kind: 'changedElsewhere' });
      expect(await quietly(SAVED_FILE)).toEqual({
        kind: 'skipped',
        name: 'invoice.d2e',
        reason: 'changedElsewhere',
      });
      expect(document.querySelector('dialog[open]')).toBeNull();
    });

    it('leaves a draft file whose history was not taken up, without asking', async () => {
      saveAnswer = () => Promise.resolve({ kind: 'losesHistory' });
      expect(await quietly(SAVED_FILE)).toEqual({
        kind: 'skipped',
        name: 'invoice.d2e',
        reason: 'losesHistory',
      });
      expect(document.querySelector('dialog[open]')).toBeNull();
    });

    it('asks whether the history is saved, and ends where the user cancels', async () => {
      saveAnswer = (_, withHistory) =>
        Promise.resolve(
          withHistory === null
            ? { kind: 'asksHistory' }
            : { kind: 'saved', draft: { ...SAVED_FILE, unsaved: false } },
        );
      historyAnswer = undefined;
      expect(await quietly(SAVED_FILE)).toEqual({ kind: 'cancelled' });
      historyAnswer = false;
      expect(await quietly(SAVED_FILE)).toEqual({ kind: 'saved', name: 'invoice.d2e' });
      expect(savesWithHistory).toEqual([null, null, false]);
    });

    it('says a draft could not be saved', async () => {
      saveAnswer = () => Promise.resolve({ kind: 'failed', reason: 'unwritable' });
      expect(await quietly(SAVED_FILE)).toEqual({ kind: 'failed', name: 'invoice.d2e' });
      flushSync();
      expect(target.querySelector('[role="alert"]')).not.toBeNull();
    });
  });

  describe('opened read-only', () => {
    const READ_ONLY: Draft = {
      ...changedDraft(),
      savedName: 'invoice.v2.d2e',
      readOnly: true,
    };

    it('says so, and offers a copy of its draft file when saved', async () => {
      const draft = await shown(READ_ONLY);
      expect(target.textContent).toContain(i18n.t('draft.readOnly'));
      saveAnswer = () =>
        Promise.resolve({
          kind: 'saved',
          draft: { ...READ_ONLY, unsaved: false, savedName: 'copy.d2e', readOnly: false },
        });
      await draft.save(false);
      flushSync();
      expect(savesCopyNames).toEqual([i18n.t('draft.copyName', { name: 'invoice.v2' })]);
      expect(target.textContent).not.toContain(i18n.t('draft.readOnly'));
    });

    it('offers a copy of its PDF where it was taken up without its draft file', async () => {
      const draft = await shown({ ...READ_ONLY, savedName: null, fileName: 'invoice-95.pdf' });
      await draft.save(false);
      expect(savesCopyNames).toEqual([i18n.t('draft.copyName', { name: 'invoice-95' })]);
    });

    it('offers no copy for a draft not read-only', async () => {
      const draft = await shown();
      await draft.save(false);
      expect(savesCopyNames).toEqual([null]);
    });
  });

  it('asks for a file where the user saves as', async () => {
    const draft = await shown();
    await draft.save(true);
    flushSync();
    expect(savesChoosing).toEqual([true]);
    expect(unsaved).toBe(true);
  });

  it('says why the draft was not saved, and keeps it unsaved', async () => {
    const draft = await shown();
    saveAnswer = () => Promise.resolve({ kind: 'failed', reason: 'unwritable' });
    await draft.save(false);
    flushSync();
    expect(target.querySelector('[role="alert"]')?.textContent).toContain(
      'the file could not be written',
    );
    expect(unsaved).toBe(true);
  });

  it('says saving failed where the core cannot be reached', async () => {
    const draft = await shown();
    saveAnswer = () => Promise.reject(new Error('no core'));
    await draft.save(false);
    flushSync();
    expect(target.querySelector('[role="alert"]')?.textContent).toContain('saving failed');
  });
});

describe('InvoiceDraft and its sections', () => {
  /** The heading of the section of the invoice itself. */
  function invoiceHeading(): HTMLButtonElement | null {
    return target.querySelector<HTMLButtonElement>('h3 [aria-expanded]');
  }

  it('starts with every row closed, also where one was opened in the draft before', async () => {
    // Drafts of their own: a section opened stays open for its draft.
    answers.push(drafted(51, 1, [READ_NUMBER]), drafted(52, 1, [READ_NUMBER]));
    prepare({ target });
    flushSync();
    await readNext(false);
    expect(invoiceHeading()?.getAttribute('aria-expanded')).toBe('false');
    invoiceHeading()?.click();
    flushSync();
    expect(invoiceHeading()?.getAttribute('aria-expanded')).toBe('true');

    await readNext(false);
    expect(invoiceHeading()?.getAttribute('aria-expanded')).toBe('false');
  });

  it('says the main values of a closed row, and nothing of an open one', async () => {
    answers.push(drafted(53, 1, [READ_NUMBER]));
    prepare({ target });
    flushSync();
    await readNext(false);
    const row = invoiceHeading();
    const value = READ_NUMBER.entries[0]?.text ?? '';
    expect(value).not.toBe('');
    expect(row?.textContent).toContain(value);
    row?.click();
    flushSync();
    expect(row?.textContent).not.toContain(value);
  });

  it('opens the rows with hits of a search, closes the others, and gives them back as they were', async () => {
    const seller: DraftSlot = {
      ...READ_NUMBER,
      number: 27,
      term: { identifier: 'BT-27', dataType: 'text' },
      path: [{ group: 4, groupIdentifier: 'BG-4', index: null, id: null }],
    };
    answers.push(drafted(54, 1, [READ_NUMBER, seller]));
    prepare({ target });
    flushSync();
    await readNext(false);
    invoiceHeading()?.click();
    flushSync();
    const open = (): (string | null)[] =>
      [...target.querySelectorAll('[data-row]')].map((each) => each.getAttribute('aria-expanded'));
    expect(open()).toEqual(['true', 'false']);
    target
      .querySelector<HTMLButtonElement>(`button[aria-label="${i18n.t('draft.search.label')}"]`)
      ?.click();
    await vi.runAllTimersAsync();
    flushSync();
    const search = target.querySelector<HTMLInputElement>('.draft__search input');
    expect(document.activeElement).toBe(search);
    const type = (text: string): void => {
      if (search !== null) {
        search.value = text;
        search.dispatchEvent(new Event('input', { bubbles: true }));
      }
      flushSync();
    };
    type('BT-27');
    expect(open()).toEqual(['false', 'true']);
    expect(target.querySelector('.draft__search')?.textContent).toContain(
      i18n.t('draft.search.found', { count: 1 }),
    );
    type('seller');
    expect(target.querySelectorAll('.found-text').length).toBeGreaterThan(1);
    type('zzz');
    expect(open()).toEqual(['false', 'false']);
    type('');
    expect(open()).toEqual(['true', 'false']);
  });

  it('opens and closes the rows within a row with it, each of them by itself as well', async () => {
    const at = (number: number, groups: number[]): DraftSlot => ({
      ...READ_NUMBER,
      number,
      term: { identifier: `BT-${String(number)}`, dataType: 'text' },
      path: groups.map((group) => ({
        group,
        groupIdentifier: `BG-${String(group)}`,
        index: null,
        id: null,
      })),
    });
    answers.push(drafted(562, 1, [at(27, [4]), at(37, [4, 5]), at(41, [4, 6]), at(44, [7])]));
    prepare({ target });
    flushSync();
    await readNext(false);
    const open = (): (string | null)[] =>
      [...target.querySelectorAll('[data-row]')].map((each) => each.getAttribute('aria-expanded'));
    const seller = rowNamed('Seller');
    // The invoice, the seller, its address and its contact, the buyer.
    seller.click();
    flushSync();
    expect(open()).toEqual(['false', 'true', 'true', 'true', 'false']);
    rowNamed('Seller postal address').click();
    flushSync();
    expect(open()).toEqual(['false', 'true', 'false', 'true', 'false']);
    // Enter on an open row leads into it and opens nothing.
    seller.focus();
    pressOn(seller, 'Enter');
    await tick();
    flushSync();
    expect(document.activeElement).toBe(fieldOf('BT-27'));
    expect(open()).toEqual(['false', 'true', 'false', 'true', 'false']);
    seller.click();
    flushSync();
    expect(open()).toEqual(['false', 'false', 'false']);
    pressOn(seller, 'ArrowRight');
    expect(open()).toEqual(['false', 'true', 'true', 'true', 'false']);
  });

  // While a search or a filter narrows the rows, opening and closing holds
  // for that long alone, and leading to a field is stronger than the search.
  describe('while the rows are narrowed', () => {
    const SELLER: DraftSlot = {
      ...READ_NUMBER,
      number: 27,
      term: { identifier: 'BT-27', dataType: 'text' },
      path: [{ group: 4, groupIdentifier: 'BG-4', index: null, id: null }],
      problems: ['blank'],
    };
    const open = (): (string | null)[] =>
      [...target.querySelectorAll('[data-row]')].map((each) => each.getAttribute('aria-expanded'));

    async function searchFor(text: string): Promise<void> {
      if (target.querySelector('.draft__search') === null) {
        target
          .querySelector<HTMLButtonElement>(`button[aria-label="${i18n.t('draft.search.label')}"]`)
          ?.click();
        await vi.runAllTimersAsync();
        flushSync();
      }
      const search = target.querySelector<HTMLInputElement>('.draft__search input');
      if (search !== null) {
        search.value = text;
        search.dispatchEvent(new Event('input', { bubbles: true }));
      }
      flushSync();
    }

    async function drawn(id: number): Promise<void> {
      answers.push(drafted(id, 1, [READ_NUMBER, SELLER]));
      prepare({ target });
      flushSync();
      await readNext(false);
    }

    it('turns a row at once, and forgets it once the search is gone', async () => {
      await drawn(56);
      await searchFor('BT-27');
      expect(open()).toEqual(['false', 'true']);
      invoiceHeading()?.click();
      flushSync();
      expect(open()).toEqual(['true', 'true']);
      await searchFor('');
      expect(open()).toEqual(['false', 'false']);
    });

    it('turns a row at once while a filter is in force, and forgets it after', async () => {
      await drawn(57);
      const count = (): void => {
        target.querySelector<HTMLButtonElement>('.control-pane-count')?.click();
        flushSync();
      };
      count();
      expect(open().at(-1)).toBe('true');
      rowNamed('Seller').click();
      flushSync();
      expect(open().at(-1)).toBe('false');
      count();
      expect(open()).toEqual(['false', 'false']);
    });

    it('leads to a field that is no hit, the search giving way', async () => {
      await drawn(58);
      await searchFor('BT-1');
      expect(fieldOf('BT-27')).toBeNull();
      await (
        component as unknown as { showProblem: (target: ProblemTarget) => Promise<void> }
      ).showProblem({ kind: 'field', key: placeKey(27, []) });
      flushSync();
      expect(fieldOf('BT-27')).not.toBeNull();
      expect(document.activeElement).toBe(fieldOf('BT-27'));
      expect(target.querySelector<HTMLInputElement>('.draft__search input')?.value).toBe('');
    });
  });

  it('counts a value that is wrong at its row, closed or open, apart from what is missing', async () => {
    const at = (number: number, part: Partial<DraftSlot>): DraftSlot => ({
      ...READ_NUMBER,
      number,
      term: { identifier: `BT-${String(number)}`, dataType: 'text' },
      path: [{ group: 4, groupIdentifier: 'BG-4', index: null, id: null }],
      ...part,
    });
    answers.push(
      drafted(59, 1, [
        at(27, { problems: ['blank'] }),
        at(31, { entries: [], problems: ['missing'], requirement: 'required' }),
      ]),
    );
    prepare({ target });
    flushSync();
    await readNext(false);
    const counts = (): (string | undefined)[] =>
      [...rowNamed('Seller').querySelectorAll('.row-section__count')].map((each) =>
        each.querySelector('.announcer')?.textContent.trim(),
      );
    const both = [
      i18n.t('draft.row.missingOne', { count: 1 }),
      i18n.t('app.problemsWrongOne', { count: 1 }),
    ];
    expect(counts()).toEqual(both);
    rowNamed('Seller').click();
    flushSync();
    expect(counts()).toEqual(both);
  });

  it('counts a group that is missing whole beside the title, with no field to show for it', async () => {
    const read = drafted(60, 1, [READ_NUMBER]);
    if (read.kind !== 'drafted') {
      throw new Error('no draft');
    }
    answers.push({
      kind: 'drafted',
      draft: {
        ...read.draft,
        groupProblems: [{ groupIdentifier: 'BG-25', within: [], kind: 'gap' }],
      },
    });
    prepare({ target });
    flushSync();
    await readNext(false);
    const count = target.querySelector<HTMLButtonElement>('.control-pane-count');
    expect(count?.textContent.trim()).toBe(i18n.t('draft.form.open', { count: 1 }));
    expect(count?.disabled).toBe(true);
  });

  it('gives up a refused text by Escape first, and goes back to the row by the next', async () => {
    answers.push(drafted(61, 1, [READ_NUMBER]));
    prepare({ target });
    flushSync();
    await readNext();
    changed = { kind: 'refused', refusal: { reason: 'invalid', problem: 'blank' } };
    const field = fieldOf('BT-1');
    field?.focus();
    if (field !== null) {
      field.value = 'RE-9';
      field.dispatchEvent(new Event('input', { bubbles: true }));
    }
    pressOn(field, 'Enter');
    await vi.runAllTimersAsync();
    flushSync();
    const open = (): string | undefined =>
      target.querySelector('.control-pane-count')?.textContent.trim();
    expect(open()).toBe(i18n.t('draft.form.open', { count: 1 }));
    // The field shows the value of the core again: nothing typed is left.
    expect(field?.hasAttribute('data-typing')).toBe(false);

    pressOn(field, 'Escape');
    expect(document.activeElement).toBe(field);
    expect(open()).toBe(i18n.t('draft.form.complete'));
    pressOn(field, 'Escape');
    expect(document.activeElement).toBe(rowNamed('General'));
  });

  it('describes a group in its help, though the group demands nothing', async () => {
    settings.start(DEFAULT_SETTINGS);
    const processType: DraftSlot = {
      ...READ_NUMBER,
      number: 23,
      term: { identifier: 'BT-23', dataType: 'text' },
      path: [{ group: 2, groupIdentifier: 'BG-2', index: null, id: null }],
    };
    answers.push(drafted(55, 1, [READ_NUMBER, processType]));
    prepare({ target });
    flushSync();
    await readNext();

    const label = i18n.t('field.help.label', { name: i18n.groupName('BG-2') });
    const mark = [
      ...target.querySelectorAll<HTMLButtonElement>('button[data-control="mark"]'),
    ].find((each) => each.getAttribute('aria-label') === label);
    mark?.click();
    flushSync();
    expect(target.querySelector('[role="dialog"]')?.textContent).toContain(
      i18n.description('BG-2'),
    );
  });
});

describe('InvoiceDraft and the scheme of a value', () => {
  const BUYER = { group: 7, groupIdentifier: 'BG-7', index: null, id: null };
  /** The buyer's electronic address, which names a scheme from the EAS list. */
  const ADDRESS: DraftSlot = {
    ...READ_NUMBER,
    number: 49,
    term: { identifier: 'BT-49', dataType: 'identifier' },
    path: [BUYER],
    entries: [],
    read: null,
    problems: ['missing'],
  };
  const schemeChoice = (): HTMLButtonElement | null =>
    target.querySelector<HTMLButtonElement>(
      `[${SELECT_ATTRIBUTE}][aria-label^="${i18n.t('draft.scheme.label', { term: 'BT-49' })}"]`,
    );

  async function choose(control: HTMLButtonElement, value: string): Promise<void> {
    await chooseIn(control, value);
    await vi.runAllTimersAsync();
    flushSync();
  }

  /** The options of the choice of a scheme, opened to read them. */
  function schemeOptions(): HTMLElement[] {
    const control = schemeChoice();
    if (control === null) {
      return [];
    }
    control.click();
    flushSync();
    return optionsOf(control);
  }

  async function drawWith(slot: DraftSlot, ...others: DraftSlot[]): Promise<void> {
    settings.start(DEFAULT_SETTINGS);
    answers.push(drafted(99, 1, [slot, ...others]));
    prepare({ target });
    flushSync();
    await readNext();
  }

  it('offers the schemes of its list before the value, the common ones first and named', async () => {
    await drawWith(ADDRESS);
    const shown = schemeOptions();
    const options = shown.map((option) => option.dataset['value']);
    expect(options.slice(0, 4)).toEqual(['', 'EM', '0088', '0060']);
    expect(options).toContain('9930');
    expect(shown[1]?.textContent.trim()).toBe(
      i18n.t('draft.scheme.named', {
        code: 'EM',
        name: i18n.codeName('electronicAddress', 'EM') ?? '',
      }),
    );
  });

  it("offers the Leitweg-ID first for the buyer's address under XRechnung", async () => {
    settings.start(DEFAULT_SETTINGS);
    const outcome = drafted(99, 1, [ADDRESS]);
    if (outcome.kind !== 'drafted') {
      throw new Error('a draft was expected');
    }
    answers.push({ ...outcome, draft: { ...outcome.draft, profile: 'xrechnung' } });
    prepare({ target });
    flushSync();
    await readNext();
    const options = schemeOptions().map((option) => option.dataset['value']);
    expect(options.slice(0, 3)).toEqual(['', '0204', 'EM']);
    expect(options.filter((code) => code === '0204')).toHaveLength(1);
  });

  it("offers the usual schemes of the buyer's country first, then the common ones", async () => {
    const country: DraftSlot = {
      ...READ_NUMBER,
      number: 55,
      term: { identifier: 'BT-55', dataType: 'code' },
      path: [BUYER],
      entries: READ_NUMBER.entries.map((entry) => ({
        ...entry,
        number: 55,
        term: { identifier: 'BT-55', dataType: 'code' },
        text: 'DE',
      })),
    };
    await drawWith(ADDRESS, country);
    const options = schemeOptions().map((option) => option.dataset['value']);
    expect(options.slice(0, 7)).toEqual(['', '0204', '9930', '0246', 'EM', '0088', '0060']);
  });

  it('frames the choice of a scheme still lacking, until one is chosen', async () => {
    await drawWith(ADDRESS);
    const choice = schemeChoice();
    if (choice === null) {
      throw new Error('no choice of the scheme');
    }
    expect(choice.dataset['problem']).toBe('warning');
    expect(choice.getAttribute('aria-invalid')).toBe('true');
    await choose(choice, 'EM');
    expect(schemeChoice()?.dataset['problem']).toBeUndefined();
    expect(schemeChoice()?.hasAttribute('aria-invalid')).toBe(false);
  });

  it('sends a scheme chosen at once with the value that stands there', async () => {
    await drawWith({
      ...ADDRESS,
      entries: [
        {
          ...READ_NUMBER.entries[0],
          number: 49,
          term: ADDRESS.term,
          text: 'bills@example.org',
          scheme: null,
        },
      ],
      problems: ['schemeMissing'],
    } as DraftSlot);
    const choice = schemeChoice();
    if (choice === null) {
      throw new Error('no choice of the scheme');
    }
    await choose(choice, 'EM');
    expect(sentValues).toEqual([{ term: 49, text: 'bills@example.org', scheme: 'EM' }]);
  });

  it('sends a scheme chosen at once where the same value was read twice', async () => {
    const twice = {
      ...READ_NUMBER.entries[0],
      number: 49,
      term: ADDRESS.term,
      text: 'bills@example.org',
      scheme: null,
    };
    await drawWith({
      ...ADDRESS,
      entries: [twice, twice],
      problems: ['schemeMissing'],
    } as DraftSlot);
    const choice = schemeChoice();
    if (choice === null) {
      throw new Error('no choice of the scheme');
    }
    expect(choice.dataset['problem']).toBe('danger');
    await choose(choice, 'EM');
    expect(sentValues).toEqual([{ term: 49, text: 'bills@example.org', scheme: 'EM' }]);
  });

  it('keeps a scheme chosen at an empty place for the first value typed', async () => {
    await drawWith(ADDRESS);
    const choice = schemeChoice();
    if (choice === null) {
      throw new Error('no choice of the scheme');
    }
    await choose(choice, '0204');
    expect(sentValues).toEqual([]);
    const field = target.querySelector<HTMLInputElement>(
      'input#' + CSS.escape(choice.id.replace(/-scheme$/, '')),
    );
    if (field === null) {
      throw new Error('no field');
    }
    field.focus();
    field.value = '991-12345-67';
    field.dispatchEvent(new Event('input', { bubbles: true }));
    field.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
    await vi.runAllTimersAsync();
    flushSync();
    expect(sentValues).toEqual([{ term: 49, text: '991-12345-67', scheme: '0204' }]);
  });

  it('sends what is typed in a field before it is closed, so that it counts as a change', async () => {
    await drawWith(ADDRESS);
    const field = [
      ...target.querySelectorAll<HTMLInputElement>('.draft__form input[data-field-value]'),
    ][0];
    if (field === undefined) {
      throw new Error('no field');
    }
    field.focus();
    field.value = 'bills@example.org';
    field.dispatchEvent(new Event('input', { bubbles: true }));
    flushSync();
    expect(sentValues).toEqual([]);
    const settled = (component as unknown as { settle: () => Promise<void> }).settle();
    await vi.runAllTimersAsync();
    await settled;
    expect(sentValues).toEqual([{ term: 49, text: 'bills@example.org', scheme: null }]);
    expect(document.activeElement).not.toBe(field);
  });

  it('keeps no scheme chosen once it is sent with a value', async () => {
    await drawWith({
      ...ADDRESS,
      entries: [
        {
          ...READ_NUMBER.entries[0],
          number: 49,
          term: ADDRESS.term,
          text: 'bills@example.org',
          scheme: null,
        },
      ],
      problems: ['schemeMissing'],
    } as DraftSlot);
    const choice = schemeChoice();
    if (choice === null) {
      throw new Error('no choice of the scheme');
    }
    await choose(choice, 'EM');
    // The core answered with the draft as before: the scheme it holds is shown.
    expect(schemeChoice()?.value).toBe('');
  });

  it('starts the next draft without the schemes chosen in the one before', async () => {
    answers.push(drafted(100, 1, [ADDRESS]));
    await drawWith(ADDRESS);
    const choice = schemeChoice();
    if (choice === null) {
      throw new Error('no choice of the scheme');
    }
    await choose(choice, '0204');
    expect(schemeChoice()?.value).toBe('0204');

    await readNext();
    expect(schemeChoice()?.value).toBe('');
  });

  it('offers no choice of a scheme beside a value that names none', async () => {
    await drawWith(READ_NUMBER);
    expect(
      target.querySelector(
        'select[aria-label^="' + i18n.t('draft.scheme.label', { term: '' }).trim() + '"]',
      ),
    ).toBeNull();
  });
});

describe('InvoiceDraft and the lines of its fields', () => {
  /** A place of a text, holding a value. */
  function textSlot(number: number, text: string): DraftSlot {
    const [entry] = READ_NUMBER.entries;
    if (entry === undefined) {
      throw new Error('No value to take after');
    }
    const term = { identifier: `BT-${String(number)}`, dataType: 'text' as const };
    return { ...READ_NUMBER, number, term, entries: [{ ...entry, term, text }] };
  }

  const controlOf = (number: number): Element | null =>
    target.querySelector(`[data-field="${String(number)}"] [data-field-value]`);

  it('gives running text several lines, and another text once it has a break', async () => {
    answers.push(
      drafted(62, 1, [
        READ_NUMBER,
        textSlot(20, '30 days'),
        textSlot(27, 'Sample GmbH'),
        textSlot(44, 'Mr\nMax'),
      ]),
    );
    prepare({ target });
    flushSync();
    await readNext();
    expect(controlOf(20)).toBeInstanceOf(HTMLTextAreaElement);
    expect(controlOf(27)).toBeInstanceOf(HTMLInputElement);
    expect(controlOf(44)).toBeInstanceOf(HTMLTextAreaElement);
    expect((controlOf(44) as HTMLTextAreaElement).value).toBe('Mr\nMax');
    expect(controlOf(1)).toBeInstanceOf(HTMLInputElement);
  });
});

describe('InvoiceDraft and what can be added to it', () => {
  const SELLER = { group: 4, groupIdentifier: 'BG-4', index: null, id: null };
  /** The name of the seller, in its group. */
  const SELLER_NAME: DraftSlot = {
    ...READ_NUMBER,
    number: 27,
    term: { identifier: 'BT-27', dataType: 'text' },
    path: [SELLER],
  };
  /** The trading name of the seller, added and still empty. */
  const TRADING_NAME: DraftSlot = {
    ...SELLER_NAME,
    number: 28,
    term: { identifier: 'BT-28', dataType: 'text' },
    entries: [],
    added: true,
  };

  let offered: Additions | undefined;

  function mountDraft(): void {
    prepare({
      target,
      props: {
        get additions() {
          return offered;
        },
        set additions(entries: Additions | undefined) {
          offered = entries;
        },
      },
    });
    flushSync();
  }

  /** The names of what is offered, the menu put together as it opens. */
  function labels(): string[] {
    return (offered?.entries() ?? []).flatMap((entry) =>
      entry.kind === 'separator' ? [] : [entry.label],
    );
  }
  /** The names of the fields in the first submenu of that name. */
  function fieldsIn(name: string): string[] {
    const found = offered
      ?.entries()
      .find((entry) => entry.kind === 'submenu' && entry.label === name);
    return itemsOf(found === undefined ? [] : [found]).map((item) => item.label);
  }

  function sellerHeading(): HTMLButtonElement | undefined {
    return [...target.querySelectorAll<HTMLButtonElement>('[aria-expanded]')].find((each) =>
      each.textContent.includes('Seller'),
    );
  }

  it('offers the whole invoice, the group worked in last on top', async () => {
    answers.push(drafted(61, 1, [READ_NUMBER, SELLER_NAME]));
    mountDraft();
    expect(offered).toBeUndefined();

    await readNext();
    expect(labels()[0]).toBe('General');
    expect(labels()).toContain('Seller');
    expect(fieldsIn('General')).not.toContain('Invoice number');

    fieldOf('BT-27')?.focus();
    flushSync();
    outside.focus();
    flushSync();
    expect(labels().slice(0, 3)).toEqual(['Recently edited', 'Seller', 'General']);
    expect(fieldsIn('Seller')).toContain('Seller trading name');
    expect(fieldsIn('Seller')).not.toContain('Seller name (required)');
  });

  it('offers what a group lacks after a press anywhere in it, the innermost first', async () => {
    const address = { group: 5, groupIdentifier: 'BG-5', index: null, id: null };
    const country: DraftSlot = {
      ...SELLER_NAME,
      number: 40,
      term: { identifier: 'BT-40', dataType: 'code' },
      path: [SELLER, address],
    };
    answers.push(drafted(67, 1, [READ_NUMBER, SELLER_NAME, country]));
    mountDraft();
    await readNext();
    const contentOf = (name: string): HTMLElement | null => {
      const heading = [...target.querySelectorAll<HTMLButtonElement>('[aria-expanded]')].find(
        (each) => each.querySelector('.row-section__title')?.textContent === name,
      );
      return document.getElementById(heading?.getAttribute('aria-controls') ?? '');
    };
    const press = (element: HTMLElement | null): void => {
      element?.dispatchEvent(new Event('pointerdown', { bubbles: true }));
      flushSync();
    };

    /** The titles of the sections marked as worked in. */
    const marked = (): (string | undefined)[] =>
      [...target.querySelectorAll('[aria-current="true"]')].map(
        (each) => each.querySelector('.row-section__title')?.textContent,
      );
    // Nothing is marked before a section was chosen.
    expect(marked()).toEqual([]);

    press(contentOf('Seller'));
    expect(labels()[1]).toBe('Seller');
    expect(marked()).toEqual(['Seller']);

    press(contentOf('Seller postal address'));
    expect(labels()[1]).toBe('Seller postal address');
    expect(marked()).toEqual(['Seller postal address']);
  });

  it('adds the places of an entry, opens their section and focuses the first field', async () => {
    answers.push(drafted(62, 1, [READ_NUMBER, SELLER_NAME]));
    mountDraft();
    await readNext();
    sellerHeading()?.click();
    flushSync();
    expect(fieldOf('BT-28')).toBeNull();
    const after = drafted(62, 1, [READ_NUMBER, SELLER_NAME, TRADING_NAME]);
    if (after.kind === 'drafted') {
      changed = { kind: 'changed', draft: { ...after.draft, revision: 1 } };
    }

    await component?.add([
      { term: 28, identifier: 'BT-28', within: [] },
      { term: 29, identifier: 'BT-29', within: [] },
    ]);
    flushSync();

    expect(addedTerms).toEqual([28, 29]);
    expect(sellerHeading()?.getAttribute('aria-expanded')).toBe('true');
    expect(fieldOf('BT-28')).not.toBeNull();
    expect(document.activeElement).toBe(fieldOf('BT-28'));
  });

  it('leads to a field that is there already, and changes nothing', async () => {
    answers.push(drafted(118, 1, [READ_NUMBER, SELLER_NAME]));
    mountDraft();
    await readNext();
    const [found] = offered?.find('BT-27').entries ?? [];
    expect(found).toMatchObject({ label: 'Seller name (already there), Seller' });
    await component?.add(found?.kind === 'item' ? found.id : []);
    flushSync();
    expect(addedTerms).toEqual([]);
    expect(document.activeElement).toBe(fieldOf('BT-27'));
  });

  it('opens the section of the invoice for a term of the invoice itself', async () => {
    answers.push(drafted(64, 1, [READ_NUMBER]));
    mountDraft();
    await readNext();
    const invoice = target.querySelector<HTMLButtonElement>('h3 [aria-expanded]');
    invoice?.click();
    flushSync();
    expect(invoice?.getAttribute('aria-expanded')).toBe('false');
    const issueDate: DraftSlot = {
      ...READ_NUMBER,
      number: 2,
      term: { identifier: 'BT-2', dataType: 'date' },
      entries: [],
      added: true,
    };
    const after = drafted(64, 1, [READ_NUMBER, issueDate]);
    if (after.kind === 'drafted') {
      changed = { kind: 'changed', draft: { ...after.draft, revision: 1 } };
    }

    await component?.add([{ term: 2, identifier: 'BT-2', within: [] }]);
    flushSync();

    expect(invoice?.getAttribute('aria-expanded')).toBe('true');
    expect(fieldOf('BT-2')).not.toBeNull();
    expect(document.activeElement).toBe(fieldOf('BT-2'));
  });

  it('adds from the menu at the heading of a section what can be added there', async () => {
    answers.push(drafted(66, 1, [READ_NUMBER, SELLER_NAME]));
    mountDraft();
    await readNext();
    const tradingName = menuOfRow('Seller').find((item) =>
      item.textContent.includes('Seller trading name'),
    );
    tradingName?.click();
    await vi.runAllTimersAsync();

    expect(addedTerms).toEqual([28]);
  });

  it('adds the places of an entry as one change, and leaves a draft closed meanwhile', async () => {
    answers.push(drafted(65, 1, [READ_NUMBER, SELLER_NAME]));
    mountDraft();
    await readNext();
    let answer: (outcome: EditOutcome) => void = () => undefined;
    addAnswer = (): Promise<EditOutcome> =>
      new Promise((resolve) => {
        answer = resolve;
      });

    const adding = component?.add([
      { term: 28, identifier: 'BT-28', within: [] },
      { term: 29, identifier: 'BT-29', within: [] },
    ]);
    await vi.runAllTimersAsync();
    component?.close();
    flushSync();
    answer({ kind: 'closed' });
    await vi.runAllTimersAsync();
    await adding;

    expect(addedTerms).toEqual([28, 29]);
    expect(target.querySelector('[data-field]')).toBeNull();
  });

  it('lets an added field that is empty be removed, and keeps it under a filter', async () => {
    answers.push(drafted(63, 1, [READ_NUMBER, SELLER_NAME, TRADING_NAME]));
    mountDraft();
    await readNext();
    const removeOf = (identifier: string): HTMLButtonElement | undefined =>
      [...target.querySelectorAll<HTMLButtonElement>('button')].find(
        (each) =>
          each.getAttribute('aria-label')?.startsWith('Delete field') === true &&
          each.getAttribute('aria-label')?.includes(identifier) === true,
      );

    expect(removeOf('BT-28')?.disabled).toBe(false);
  });
});

describe('InvoiceDraft and the occurrence that is discarded', () => {
  const line = (index: number, id = index) => ({
    group: 25,
    groupIdentifier: 'BG-25',
    index,
    id,
  });
  const ITEM = { group: 31, groupIdentifier: 'BG-31', index: null, id: null };
  const within = (index: number, id = index) => [
    { occurrence: { group: 25, index, id }, groupIdentifier: 'BG-25' },
  ];
  /** The name of the item of a line, typed or still empty. */
  function itemName(index: number, text?: string, id = index): DraftSlot {
    return {
      ...READ_NUMBER,
      number: 153,
      term: { identifier: 'BT-153', dataType: 'text' },
      within: within(index, id),
      path: [line(index, id), ITEM],
      entries:
        text === undefined
          ? []
          : [
              {
                number: 153,
                term: { identifier: 'BT-153', dataType: 'text' },
                within: within(index),
                text,
                scheme: null,
                origin: 'user',
                location: null,
                stated: false,
              },
            ],
      read: text === undefined ? null : [],
      added: true,
    };
  }

  /** A draft whose second line the core says can be discarded. */
  function withSecondLine(id: number, slots: DraftSlot[]): DraftOutcome {
    const outcome = drafted(id, 1, slots);
    if (outcome.kind === 'drafted') {
      outcome.draft.discardable = [{ group: 25, within: [{ group: 25, index: 1, id: 1 }] }];
    }
    return outcome;
  }

  async function drawWith(id: number, slots: DraftSlot[]): Promise<void> {
    answers.push(withSecondLine(id, slots));
    prepare({ target });
    flushSync();
    await readNext();
  }

  /** Asks to delete the second line, by the key on its row. */
  const askForSecond = (): void => {
    pressOn(lineRow(2), 'Delete');
  };
  const dialog = (): HTMLDialogElement | null => document.querySelector('dialog[open]');
  function press(name: string): void {
    [...(dialog()?.querySelectorAll('button') ?? [])]
      .find((each) => each.textContent.trim() === name)
      ?.click();
    flushSync();
  }

  it('offers it at the heading of the occurrence that can go, and nowhere else', async () => {
    await drawWith(71, [itemName(0, 'First'), itemName(1)]);

    const deletes = (title: string): boolean => {
      const offered = menuOfRow(title).some((each) => each.textContent.includes('Delete'));
      pressOn(document.activeElement, 'Escape');
      return offered;
    };
    expect(['General', '1 First', '2 (no item name)'].map(deletes)).toEqual([false, false, true]);
    pressOn(lineRow(1), 'Delete');
    expect(dialog()).toBeNull();
  });

  it('names a line by its item, its number before it, under the row of the lines in German', async () => {
    i18n.locale = 'de';
    await drawWith(102, [itemName(0, 'First'), itemName(1)]);

    expect(
      [...target.querySelectorAll('.row-section__title')].map((each) => each.textContent.trim()),
    ).toEqual(expect.arrayContaining(['Rechnungspositionen', '1. First', '2. (ohne Artikelname)']));
  });

  it('opens the row of the lines with each line still closed', async () => {
    // Drawn as a draft is read, every row closed.
    answers.push(withSecondLine(140, [READ_NUMBER, itemName(0, 'First'), itemName(1)]));
    prepare({ target });
    flushSync();
    await readNext(false);
    const lines = rowNamed('Invoice lines');
    expect(lines.getAttribute('aria-expanded')).toBe('false');

    lines.click();
    flushSync();
    expect(lines.getAttribute('aria-expanded')).toBe('true');
    expect([lineRow(1), lineRow(2)].map((each) => each.getAttribute('aria-expanded'))).toEqual([
      'false',
      'false',
    ]);
    expect(fieldOf('BT-153')).toBeNull();
  });

  it('offers a further line at the row of the lines, and nothing else of the invoice', async () => {
    await drawWith(141, [itemName(0, 'First')]);
    const offered = menuOfRow('Invoice lines').map((each) => each.textContent.trim());
    pressOn(document.activeElement, 'Escape');

    expect(offered.some((each) => each.includes(i18n.groupName('BG-25')))).toBe(true);
    expect(offered.some((each) => each.includes(i18n.groupName('BG-4')))).toBe(false);
    expect(offered.some((each) => each.includes('Delete'))).toBe(false);
  });

  it('keeps the name of a line under a filter that hides its item', async () => {
    const quantity: DraftSlot = {
      ...itemName(0, 'x'),
      number: 129,
      term: { identifier: 'BT-129', dataType: 'quantity' },
      path: [line(0)],
      problems: ['missing'],
    };
    await drawWith(144, [itemName(0, 'Server'), quantity]);
    chooseInFilters(i18n.t('draft.filter.problems'));

    expect(fieldOf('BT-153')).toBeNull();
    expect(lineRow(1).querySelector('.row-section__title')?.textContent).toBe('1 Server');
  });

  it('marks no section as worked in where a line is added from the row of the lines', async () => {
    await drawWith(143, [READ_NUMBER, itemName(0, 'First')]);
    const further = menuOfRow('Invoice lines').find((each) =>
      each.textContent.includes(i18n.groupName('BG-25')),
    );
    further?.click();
    await vi.runAllTimersAsync();
    flushSync();

    expect(addedTerms.length).toBeGreaterThan(0);
    expect(target.querySelectorAll('[aria-current="true"]')).toHaveLength(0);
  });

  it('finds a numbered row by the letter of its name in German', async () => {
    i18n.locale = 'de';
    await drawWith(103, [itemName(0, 'First'), itemName(1, 'Second')]);
    rowNamed('1. First').focus();
    pressOn(rowNamed('1. First'), 's');
    await vi.runAllTimersAsync();
    flushSync();
    expect(document.activeElement).toBe(rowNamed('2. Second'));
  });

  it('asks before it discards an empty occurrence, and says that it holds nothing', async () => {
    await drawWith(72, [itemName(0, 'First'), itemName(1)]);

    askForSecond();
    expect(dialog()?.textContent).toContain('Delete Invoice line 2?');
    expect(dialog()?.textContent).toContain('It holds no entries.');
    expect(discarded).toEqual([]);

    press('Delete');
    await vi.runAllTimersAsync();
    expect(dialog()).toBeNull();
    expect(discarded).toEqual(['25#1']);
  });

  it('shows the values that go, and discards nothing where it is cancelled', async () => {
    await drawWith(73, [itemName(0, 'First'), itemName(1, 'Typed')]);

    askForSecond();
    expect(dialog()?.textContent).toContain('Item name (required)');
    expect(dialog()?.textContent).not.toContain(i18n.t('draft.discard.kept'));
    expect(dialog()?.textContent).toContain('Typed');
    press('Cancel');
    expect(dialog()).toBeNull();
    expect(discarded).toEqual([]);
  });

  it('keeps what is typed in a later line as that moves up', async () => {
    const before = withSecondLine(130, [itemName(0, 'A'), itemName(1, 'B'), itemName(2, 'C')]);
    answers.push(before);
    prepare({ target });
    flushSync();
    await readNext();
    const fields = (): HTMLInputElement[] =>
      [...target.querySelectorAll<HTMLInputElement>('.draft__form input[type="text"]')].filter(
        (each) => each.labels?.[0]?.textContent.includes('Item name') === true,
      );
    const third = fields()[2];
    if (third === undefined) {
      throw new Error('no third line');
    }
    third.value = 'not sent yet';
    third.dispatchEvent(new InputEvent('input', { bubbles: true }));

    // The second line goes: the third is the second now, and the same one.
    if (before.kind === 'drafted') {
      const slots = [itemName(0, 'A'), itemName(1, 'C', 2)];
      changed = { kind: 'changed', draft: { ...before.draft, revision: 1, slots } };
    }
    askForSecond();
    press('Delete');
    await vi.runAllTimersAsync();
    flushSync();

    expect(discarded).toEqual(['25#1']);
    expect(fields().map((each) => each.value)).toEqual(['A', 'not sent yet']);
    expect(fields()[1]).toBe(third);
  });

  it('says that a line goes with all it holds, and where what was read comes back', async () => {
    const allowance = { group: 27, groupIdentifier: 'BG-27', index: 0, id: 0 };
    const reason = (added: boolean): DraftSlot => ({
      ...itemName(1, 'Discount'),
      number: 139,
      term: { identifier: 'BT-139', dataType: 'text' },
      within: [
        ...within(1),
        { occurrence: { group: 27, index: 0, id: 0 }, groupIdentifier: 'BG-27' },
      ],
      path: [line(1), allowance],
      read: READ_NUMBER.entries,
      added,
    });
    const around = i18n.t('draft.discard.around', { section: 'Invoice line 2' });
    for (const [id, slots, goes] of [
      [131, [itemName(0, 'A'), reason(true)], true],
      [132, [itemName(0, 'A'), itemName(1, 'B'), reason(true)], false],
    ] as const) {
      const outcome = drafted(id, 1, [...slots]);
      if (outcome.kind === 'drafted') {
        const { path } = reason(true);
        outcome.draft.discardable = [
          {
            group: 27,
            within: path.map(({ group, index, id: at }) => ({ group, index: index ?? 0, id: at })),
          },
        ];
      }
      answers.push(outcome);
      prepare({ target });
      flushSync();
      await readNext();
      // The allowance stands last, in the second line.
      pressOn([...target.querySelectorAll('[data-row]')].at(-1) ?? null, 'Delete');
      const text = dialog()?.textContent ?? '';
      expect(text.includes(around), String(id)).toBe(goes);
      expect(text).toContain(i18n.t('draft.discard.keptLast'));
      press('Cancel');
    }
  });

  it('offers it at a group that stands once, and says that what was read is kept', async () => {
    const name: DraftSlot = {
      ...READ_NUMBER,
      number: 59,
      term: { identifier: 'BT-59', dataType: 'text' },
      path: [{ group: 10, groupIdentifier: 'BG-10', index: null, id: null }],
    };
    const outcome = drafted(117, 1, [READ_NUMBER, name]);
    if (outcome.kind === 'drafted') {
      outcome.draft.discardable = [{ group: 10, within: [] }];
    }
    answers.push(outcome);
    prepare({ target });
    flushSync();
    await readNext();

    pressOn(rowNamed(i18n.groupName('BG-10')), 'Delete');
    expect(dialog()?.textContent).toContain(i18n.t('draft.discard.kept'));
    expect(dialog()?.textContent).toContain(i18n.t('draft.discard.text'));
    press('Delete');
    await vi.runAllTimersAsync();
    expect(discarded).toEqual(['10']);
  });

  it('drops the question once another file is read', async () => {
    await drawWith(74, [itemName(0, 'First'), itemName(1)]);
    answers.push(drafted(75, 1, [READ_NUMBER]));

    askForSecond();
    expect(dialog()).not.toBeNull();
    await readNext();

    expect(dialog()).toBeNull();
    expect(discarded).toEqual([]);
  });

  /** The button that deletes the field of a term. */
  const deleteOf = (identifier: string): HTMLButtonElement | undefined =>
    [...target.querySelectorAll<HTMLButtonElement>('button')].find(
      (each) =>
        each.getAttribute('aria-label')?.startsWith('Delete field') === true &&
        each.getAttribute('aria-label')?.includes(identifier) === true,
    );

  it('says at the button of a field that it deletes it, a demand first', async () => {
    const read: DraftSlot = {
      ...READ_NUMBER,
      number: 9,
      term: { identifier: 'BT-9', dataType: 'date' },
    };
    await drawWith(76, [READ_NUMBER, read]);
    const hints = [...target.querySelectorAll('[role="tooltip"]')].map((each) => each.textContent);

    expect(hints).toContain('Deletes the field from the invoice after confirmation.');
    expect(
      hints.some(
        (hint) => hint.startsWith('Required in EN 16931') && hint.endsWith('after confirmation.'),
      ),
    ).toBe(true);
  });

  it('asks before it deletes a field, and says what becomes of a value read', async () => {
    await drawWith(77, [READ_NUMBER, itemName(0, 'First')]);

    deleteOf('BT-1')?.click();
    flushSync();
    const text = dialog()?.textContent ?? '';
    expect(text).toContain('Delete the field “Invoice number”?');
    expect(text).toContain('Required in EN 16931');
    expect(text).toContain('The value that was read is kept');
    expect(text).toContain('RE-1');
    press('Cancel');
    expect(removedTerms).toEqual([]);

    deleteOf('BT-1')?.click();
    flushSync();
    press('Delete');
    await vi.runAllTimersAsync();
    expect(removedTerms).toEqual([1]);
  });

  it('offers no deleting of a field that stays', async () => {
    await drawWith(100, [
      { ...READ_NUMBER, read: READ_NUMBER.entries, removal: 'stays' },
      itemName(0, 'First'),
    ]);

    expect(deleteOf('Invoice number')).toBeUndefined();
  });

  it.each([
    ['never changed', null],
    ['typed into where nothing was read', []],
  ] as const)('shows a button only where it does something: %s', async (_case, read) => {
    await drawWith(101, [
      { ...READ_NUMBER, read: read === null ? null : [...read] },
      itemName(0, 'First'),
    ]);
    const actions = target.querySelector('.draft__actions');

    expect(
      [...(actions?.querySelectorAll('button') ?? [])].map((each) =>
        each.getAttribute('aria-label'),
      ),
    ).toEqual(['Delete field BT-1 Invoice number']);
    expect(actions?.children).toHaveLength(1);
  });

  it('marks the fields the rules demand, explains the mark, and shows them alone', async () => {
    const required: DraftSlot = {
      ...READ_NUMBER,
      requirement: 'required',
      requiredByLaw: [{ source: '§ 14 Abs. 4 Satz 1 Nr. 4 UStG', or: [] }],
    };
    await drawWith(102, [required, itemName(0, 'First')]);
    const names = (): string[] =>
      [...target.querySelectorAll('.field__name')].map((each) => each.textContent.replace('*', ''));

    expect(target.textContent).toContain('* Required');
    expect(target.querySelectorAll('.field__required')).toHaveLength(1);
    expect(target.querySelector('[aria-required="true"]')).not.toBeNull();
    // No check of the browser: the program says what is missing itself.
    expect(target.querySelector('[required]')).toBeNull();
    [...target.querySelectorAll<HTMLButtonElement>('button')]
      .find((each) => each.getAttribute('aria-label') === 'Help on Invoice number')
      ?.click();
    flushSync();
    expect(document.body.textContent).toContain('Required by § 14 Abs. 4 Satz 1 Nr. 4 UStG.');
    press('Escape');

    const filters = [...target.querySelectorAll<HTMLButtonElement>('button')].find((each) =>
      (each.getAttribute('aria-label') ?? each.textContent).includes('Filter the fields'),
    );
    filters?.click();
    flushSync();
    [...document.querySelectorAll<HTMLElement>('[role="menuitemcheckbox"]')]
      .find((each) => each.textContent.includes('Only required'))
      ?.click();
    flushSync();
    expect(names()).toEqual(['Invoice number']);
  });

  it('closes and opens every row from above the form', async () => {
    await drawWith(97, [READ_NUMBER, itemName(0, 'First'), itemName(1)]);
    const headings = (): (string | null)[] =>
      [...target.querySelectorAll('h3 [aria-expanded]')].map((each) =>
        each.getAttribute('aria-expanded'),
      );
    const press = (name: string): void => {
      target.querySelector<HTMLButtonElement>(`button[aria-label="${name}"]`)?.click();
      flushSync();
    };

    press(i18n.t('draft.sections.closeAll'));
    expect(headings().length).toBeGreaterThan(1);
    expect(headings().every((open) => open === 'false')).toBe(true);

    press(i18n.t('draft.sections.openAll'));
    expect(headings().every((open) => open === 'true')).toBe(true);
  });

  it('shows one state of the filter for problems at the count and in the menu', async () => {
    await drawWith(95, [{ ...READ_NUMBER, problems: ['blank'] }, itemName(0, 'First')]);
    const button = (): HTMLButtonElement | null => target.querySelector('.control-pane-count');
    expect(button()?.textContent.trim()).toBe(i18n.t('draft.form.open', { count: 1 }));
    chooseInFilters(i18n.t('draft.filter.problems'));
    expect(button()?.getAttribute('aria-pressed')).toBe('true');
    button()?.click();
    flushSync();
    expect(button()?.getAttribute('aria-pressed')).toBe('false');
  });

  it('says that nothing is open, and offers nothing to show then', async () => {
    await drawWith(98, [READ_NUMBER, itemName(0, 'First')]);
    const count = target.querySelector<HTMLButtonElement>('.control-pane-count');
    expect(count?.textContent.trim()).toBe(i18n.t('draft.form.complete'));
    expect(count?.disabled).toBe(true);
  });

  it('leads a gap in a group of a line to that line', async () => {
    const read = drafted(99, 1, [
      READ_NUMBER,
      itemName(0, 'A'),
      itemName(1, 'B'),
      itemName(2, 'C'),
    ]);
    if (read.kind !== 'drafted') {
      throw new Error('no draft');
    }
    answers.push({
      kind: 'drafted',
      draft: {
        ...read.draft,
        groupProblems: [
          {
            groupIdentifier: 'BG-27',
            within: [
              { occurrence: { group: 25, index: 2, id: 2 }, groupIdentifier: 'BG-25' },
              { occurrence: { group: 27, index: 1, id: 1 }, groupIdentifier: 'BG-27' },
            ],
            kind: 'gap',
          },
        ],
      },
    });
    prepare({ target });
    flushSync();
    await readNext();
    await (
      component as unknown as { showProblem: (target: ProblemTarget) => Promise<void> }
    ).showProblem({ kind: 'group', index: 0 });
    flushSync();
    const section = document.activeElement?.closest<HTMLElement>('[data-section-key]');
    expect(section?.dataset['sectionKey']?.endsWith('BG-25#2')).toBe(true);
  });

  it('says that only undoing restores a value read where its term cannot stand', async () => {
    const misplaced: DraftSlot = { ...READ_NUMBER, settable: false };
    await drawWith(80, [misplaced]);

    deleteOf('BT-1')?.click();
    flushSync();
    const text = dialog()?.textContent ?? '';
    expect(text).toContain('Only “Undo” restores it');
    expect(text).not.toContain('is kept');
  });

  it('says that an entry is deleted, and that an empty field is empty', async () => {
    await drawWith(78, [itemName(0, 'First'), itemName(1)]);
    const [typed, empty] = [...target.querySelectorAll<HTMLButtonElement>('button')].filter(
      (each) => each.getAttribute('aria-label')?.startsWith('Delete field') === true,
    );

    typed?.click();
    flushSync();
    expect(dialog()?.textContent).toContain('The entry is deleted with it.');
    press('Cancel');

    empty?.click();
    flushSync();
    expect(dialog()?.textContent).toContain('The field is empty.');
  });

  it('moves on to the next field after Enter where the setting asks for it', async () => {
    settings.show({ enterKey: 'moveOn' });
    await drawWith(90, [READ_NUMBER, itemName(0, 'First')]);
    const typedNumber: DraftSlot = {
      ...READ_NUMBER,
      entries: READ_NUMBER.entries.map((entry) => ({ ...entry, text: 'RE-9', origin: 'user' })),
    };
    const after = withSecondLine(90, [typedNumber, itemName(0, 'First')]);
    if (after.kind === 'drafted') {
      changed = { kind: 'changed', draft: { ...after.draft, revision: 1 } };
    }
    const number = fieldOf('BT-1');
    number?.focus();
    flushSync();
    if (number !== null) {
      number.value = 'RE-9';
      number.dispatchEvent(new Event('input', { bubbles: true }));
      number.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
    }
    await vi.runAllTimersAsync();
    flushSync();

    const next = fieldOf('BT-153');
    expect(next).not.toBeNull();
    expect(document.activeElement).toBe(next);
    settings.show({ enterKey: 'take' });
  });

  it('moves on in a line from its number to its item, as the line is read', async () => {
    settings.show({ enterKey: 'moveOn' });
    const own = (number: number, identifier: string): DraftSlot => ({
      ...itemName(0, 'x'),
      number,
      term: { identifier, dataType: 'text' },
      path: [line(0)],
    });
    // In the order the core gives them: number, item, quantity.
    await drawWith(142, [own(126, 'BT-126'), itemName(0, 'First'), own(129, 'BT-129')]);
    const number = fieldOf('BT-126');
    number?.focus();
    pressOn(number, 'Enter');
    await vi.runAllTimersAsync();
    flushSync();
    expect(document.activeElement).toBe(fieldOf('BT-153'));
    settings.show({ enterKey: 'take' });
  });

  it('opens the closed row of the next field after Enter', async () => {
    settings.show({ enterKey: 'moveOn' });
    await drawWith(91, [READ_NUMBER, itemName(0, 'First')]);
    const line = lineRow(1);
    line.click();
    flushSync();
    expect(fieldOf('BT-153')).toBeNull();
    const number = fieldOf('BT-1');
    number?.focus();
    pressOn(number, 'Enter');
    await vi.runAllTimersAsync();
    flushSync();
    expect(line.getAttribute('aria-expanded')).toBe('true');
    expect(document.activeElement).toBe(fieldOf('BT-153'));
    settings.show({ enterKey: 'take' });
  });

  it('hands the focus to the row that takes the place of the section deleted', async () => {
    await drawWith(92, [itemName(0, 'First'), itemName(1)]);
    const after = withSecondLine(92, [itemName(0, 'First')]);
    if (after.kind === 'drafted') {
      changed = { kind: 'changed', draft: { ...after.draft, revision: 1 } };
    }
    askForSecond();
    press('Delete');
    await vi.runAllTimersAsync();
    flushSync();
    // The last line went: the row before it is the last one now.
    const rows = [...target.querySelectorAll('[data-row]')];
    expect(document.activeElement).toBe(rows.at(-1));
  });

  it('hands the focus to the field that takes the place of the one deleted', async () => {
    await drawWith(79, [READ_NUMBER, itemName(0, 'First')]);
    const after = withSecondLine(79, [itemName(0, 'First')]);
    if (after.kind === 'drafted') {
      changed = { kind: 'changed', draft: { ...after.draft, revision: 1 } };
    }

    deleteOf('BT-1')?.click();
    flushSync();
    press('Delete');
    await vi.runAllTimersAsync();
    flushSync();

    // The field of the invoice number is gone; that of the item name took its place.
    expect(target.textContent).not.toContain('Invoice number');
    expect(document.activeElement).toBe(fieldOf('BT-153'));
  });
});

describe('InvoiceDraft when the notation changes', () => {
  afterEach(() => {
    i18n.chooseNotation('automatic');
  });

  it('drops a text typed and refused, and its refusal, never reading it in the other', async () => {
    i18n.chooseNotation('automatic');
    answers.push(drafted(1, 1, [TOTAL]));
    prepare({ target });
    flushSync();
    await readNext();
    const field = (): HTMLInputElement | null => fieldOf('BT-112');
    const input = field();
    if (input === null) {
      throw new Error('no field');
    }
    // Doubtful in the notation of the tests (en-US): thousands, or decimals?
    input.value = '1,234';
    input.dispatchEvent(new Event('input', { bubbles: true }));
    input.dispatchEvent(new FocusEvent('blur'));
    flushSync();
    const refusal = i18n.t('draft.read.ambiguousNumber', { example: '', whole: '' }).slice(0, 12);
    expect(target.textContent).toContain(refusal);

    i18n.chooseNotation('de-DE');
    flushSync();
    expect(field()?.value).toBe('');
    expect(target.textContent).not.toContain(refusal);
  });
});

describe('InvoiceDraft beside the pages of its PDF', () => {
  it('shows the pages of the file read last, and none of the one before', async () => {
    answers.push(drafted(1, 1), drafted(2, 2));
    prepare({ target });
    flushSync();

    await readNext();
    expect(shownPages().every((address) => address.includes('/1/0/'))).toBe(true);
    expect(shownPages()).toHaveLength(1);

    await readNext();
    expect(shownPages()).toHaveLength(2);
    expect(shownPages().some((address) => address.includes('localhost/1/'))).toBe(false);
  });

  it('keeps the frame of a row while the focus is in the view, and drops it after', async () => {
    answers.push(drafted(1, 1, [READ_NUMBER]));
    prepare({ target });
    flushSync();
    await readNext();
    const frames = (): number => target.querySelectorAll('.pdf-view__mark--focused').length;
    const field = target.querySelector<HTMLElement>('.draft__form input');
    const pages = target.querySelector<HTMLElement>('.pdf-view__scroller');
    if (field === null || pages === null) {
      throw new Error('the draft was not drawn');
    }

    field.focus();
    await vi.runAllTimersAsync();
    flushSync();
    expect(frames()).toBe(1);

    pages.focus();
    await vi.runAllTimersAsync();
    flushSync();
    expect(frames()).toBe(1);

    outside.focus();
    await vi.runAllTimersAsync();
    flushSync();
    expect(frames()).toBe(0);
  });

  /** Draws a draft with one framed row, the focus from that row into the view. */
  async function lookIntoView(): Promise<{
    frames: () => number;
    pages: HTMLElement;
  }> {
    answers.push(drafted(1, 1, [READ_NUMBER]));
    prepare({ target });
    flushSync();
    await readNext();
    const field = target.querySelector<HTMLElement>('.draft__form input');
    const pages = target.querySelector<HTMLElement>('.pdf-view__scroller');
    if (field === null || pages === null) {
      throw new Error('the draft was not drawn');
    }
    field.focus();
    pages.focus();
    await settle();
    return {
      frames: () => target.querySelectorAll('.pdf-view__mark--focused').length,
      pages,
    };
  }

  async function settle(): Promise<void> {
    await vi.runAllTimersAsync();
    flushSync();
  }

  it('keeps the frame through a switch to another window from the view and back', async () => {
    const { frames, pages } = await lookIntoView();
    const windowFocused = vi.spyOn(document, 'hasFocus').mockReturnValue(false);
    pages.blur();
    await settle();
    windowFocused.mockReturnValue(true);
    pages.focus();
    await settle();
    expect(frames()).toBe(1);
  });

  it('shows neither the frame nor the highlight of a row in the next PDF', async () => {
    const { frames } = await lookIntoView();
    target
      .querySelector('.draft__form [role="group"]')
      ?.dispatchEvent(new PointerEvent('pointerenter'));
    flushSync();
    expect(frames()).toBe(1);

    answers.push(drafted(2, 1, [READ_NUMBER]));
    await readNext();
    expect(frames()).toBe(0);
    expect(target.querySelectorAll('.pdf-view__mark--pointed')).toHaveLength(0);
  });

  it('forgets the frame when the view is hidden with the focus in it', async () => {
    await lookIntoView();
    component?.togglePdf();
    await settle();
    component?.togglePdf();
    await settle();
    expect(target.querySelectorAll('.pdf-view__mark--focused')).toHaveLength(0);
  });
});

describe('InvoiceDraft and what the tax law asks for', () => {
  const SELLER = { group: 4, groupIdentifier: 'BG-4', index: null, id: null };
  const ADDRESS = { group: 5, groupIdentifier: 'BG-5', index: null, id: null };
  /** A provision of tax law, as the core cites it. */
  const PROVISION = '§ 14 Abs. 4 Satz 1 Nr. 1 UStG';
  /** The seller's city, offered with the address, holding nothing. */
  const CITY: DraftSlot = {
    ...READ_NUMBER,
    number: 37,
    term: { identifier: 'BT-37', dataType: 'text' },
    path: [SELLER, ADDRESS],
    entries: [],
    offered: true,
  };

  async function drawWith(slot: DraftSlot): Promise<void> {
    settings.start(DEFAULT_SETTINGS);
    answers.push(drafted(99, 1, [slot]));
    prepare({ target });
    flushSync();
    await readNext();
  }

  /** The text of the help of the field, opened. */
  function helpText(): string {
    target.querySelector<HTMLButtonElement>('.field button[aria-label^="Help on"]')?.click();
    flushSync();
    return document.body.textContent;
  }
  const MISSING = (): string => i18n.t('draft.problemKind.missing');

  // | Place                                       | Note below it          | Help                  |
  // | ------------------------------------------- | ---------------------- | --------------------- |
  // | offered, nothing asks for it                | none, nothing in head  | no provision          |
  // | a provision asks for it                     | "Missing", once        | its provision         |
  // | another value will do                       | as above               | and what will do      |
  // | two provisions                              | as above               | both, what will do    |
  // |                                             |                        | once                  |
  it('says nothing of an offered field nothing asks for', async () => {
    await drawWith(CITY);
    expect(target.querySelector('.field__meta')).toBeNull();
    expect(target.textContent).not.toContain(MISSING());
  });

  it('says shortly and at once that a value the law asks for is missing', async () => {
    const law = { source: PROVISION, or: [] };
    await drawWith({
      ...CITY,
      demandedBy: [law],
      requiredByLaw: [law],
      requirement: 'required',
      problems: ['missingByLaw'],
    });
    const notes = [...target.querySelectorAll('.field__notes p')].map((each) => each.textContent);
    expect(notes).toEqual([MISSING()]);
    expect(target.querySelector('.field__meta')).toBeNull();
    expect(helpText()).toContain(i18n.t('draft.duty.byLaw', { source: PROVISION }));
  });

  it('names in the help what will do instead of the value the law asks for', async () => {
    const source = '§ 14 Abs. 4 Satz 1 Nr. 6 UStG';
    const law = { source, or: ['BT-32', 'BG-14'] };
    await drawWith({
      ...CITY,
      number: 72,
      term: { identifier: 'BT-72', dataType: 'date' },
      path: [],
      offered: false,
      demandedBy: [law],
      requiredByLaw: [law],
      requirement: 'required',
    });
    const others = i18n.either([
      `${i18n.termName('BT-32')} (BT-32)`,
      `${i18n.groupName('BG-14')} (BG-14)`,
    ]);
    expect(helpText()).toContain(
      `${i18n.t('draft.duty.byLaw', { source })} ${i18n.t('draft.duty.or', { others })}`,
    );
  });

  it('names two provisions in the help together, and what will do once', async () => {
    const first = '§ 14 Abs. 4 Satz 1 Nr. 1 UStG';
    const second = '§ 14 Abs. 4 Satz 1 Nr. 2 UStG';
    const laws = [
      { source: first, or: ['BT-32'] },
      { source: second, or: ['BT-32'] },
    ];
    await drawWith({
      ...CITY,
      demandedBy: laws,
      requiredByLaw: laws,
      requirement: 'required',
      problems: ['missingByLaw'],
    });
    const text = helpText();
    expect(text).toContain(i18n.t('draft.duty.byLaw', { source: i18n.together([first, second]) }));
    const others = i18n.either([`${i18n.termName('BT-32')} (BT-32)`]);
    expect(text.split(i18n.t('draft.duty.or', { others })).length).toBe(2);
  });
});

// What undoing leads to, so that no change goes unnoticed:
//
// | The change undone                        | Afterwards                         |
// | ---------------------------------------- | ---------------------------------- |
// | of a field the form shows                | the field has the focus            |
// | of a field a filter hides                | the same: it is shown for that     |
// | a field added, gone with it              | the field at its place has the     |
// |                                          | focus                              |
// | an occurrence deleted, there again       | its heading has the focus          |
// | nothing left to undo                     | the focus stays, nothing said      |
// | none, though the draft changed meanwhile | the same: the core says what it    |
// |                                          | undid, not what the draft names    |
// | of a field with a text refused in it     | the text and what was said of it   |
// |                                          | gone, the value of the core shown  |
// | of another field than the one typed in   | what is typed stays                |
// | the clearing of the history              | the same, also at its steps        |
describe('InvoiceDraft and undoing', () => {
  const LINE = { group: 25, groupIdentifier: 'BG-25', index: 1, id: 1 };
  const item = (index: number): DraftSlot => ({
    ...READ_NUMBER,
    number: 153,
    term: { identifier: 'BT-153', dataType: 'text' },
    within: [{ occurrence: { group: 25, index, id: index }, groupIdentifier: 'BG-25' }],
    path: [{ ...LINE, index, id: index }],
    read: null,
  });
  const total: DraftSlot = { ...TOTAL, path: [], entries: READ_NUMBER.entries };

  /** A change as the core tells that it undid it. */
  const movedOf = (undone: StepView): MovedView => ({
    step: undone,
    places: undone.place === null ? [] : [undone.place],
  });

  /** The draft as it is drawn, then as the core answers the undoing. */
  async function undoing(
    before: DraftSlot[],
    after: DraftSlot[],
    undone: StepView | null,
    prepareView: () => void = () => undefined,
  ): Promise<void> {
    settings.start(DEFAULT_SETTINGS);
    answers.push(drafted(110, 1, before));
    prepare({ target });
    flushSync();
    await readNext();
    prepareView();
    const now = drafted(110, 1, after);
    if (now.kind === 'drafted') {
      changed = {
        kind: 'changed',
        draft: {
          ...now.draft,
          revision: undone === null ? 0 : 1,
          history: { ...now.draft.history, canOn: undone !== null },
        },
        ...(undone === null ? {} : { moved: movedOf(undone) }),
      };
    }
    await component?.undo();
    flushSync();
  }
  const marked = (): string | undefined =>
    document.activeElement?.closest<HTMLElement>('[data-field]')?.dataset['field'];
  const step = (part: Partial<StepView>): StepView => ({
    id: 1,
    name: null,
    folder: null,
    value: null,
    valueBefore: null,
    suppressed: false,
    failed: null,
    kind: 'set',
    place: null,
    inStead: null,
    path: [],
    term: null,
    ...part,
  });

  it('gives the focus to the field whose change it undid', async () => {
    const undone = step({ term: TOTAL.term, place: { number: 2, within: [] } });
    await undoing([READ_NUMBER, total], [READ_NUMBER, total], undone);
    expect(marked()).toBe('2');
  });

  it('shows a field a filter hides once its change is undone', async () => {
    const undone = step({ term: TOTAL.term, place: { number: 2, within: [] } });
    const wrong: DraftSlot = { ...READ_NUMBER, problems: ['blank'] };
    await undoing([wrong, total], [wrong, total], undone, () => {
      chooseInFilters(i18n.t('draft.filter.problems'));
      expect(target.querySelector('[data-field="2"]')).toBeNull();
    });
    expect(marked()).toBe('2');
  });

  it('gives the focus to the field now at the place of one that went', async () => {
    const undone = step({ kind: 'added', term: TOTAL.term, place: { number: 2, within: [] } });
    settings.start(DEFAULT_SETTINGS);
    const before = drafted(111, 1, [READ_NUMBER, total]);
    if (before.kind === 'drafted') {
      const history = { steps: [undone], marker: 1, folders: [], canBack: true, canOn: false };
      answers.push({ kind: 'drafted', draft: { ...before.draft, history } });
    }
    prepare({ target });
    flushSync();
    await readNext();
    const now = drafted(111, 1, [READ_NUMBER]);
    if (now.kind === 'drafted') {
      changed = {
        kind: 'changed',
        draft: { ...now.draft, revision: 1 },
        moved: movedOf(undone),
      };
    }
    await component?.undo();
    flushSync();
    expect(marked()).toBe('1');
  });

  it('gives the focus to the heading of an occurrence that is there again', async () => {
    const undone = step({ kind: 'discarded', path: [LINE] });
    await undoing([READ_NUMBER, item(0)], [READ_NUMBER, item(0), item(1)], undone);
    expect(document.activeElement?.closest('.row-section')?.textContent).toContain(
      `2 ${READ_NUMBER.entries[0]?.text ?? ''}`,
    );
  });

  it('leaves the focus where nothing was undone', async () => {
    await undoing([READ_NUMBER, total], [READ_NUMBER, total], null);
    expect(marked()).toBeUndefined();
  });

  it('says nothing where the core undid nothing, though the draft changed meanwhile', async () => {
    const other = step({ term: TOTAL.term, place: { number: 2, within: [] } });
    settings.start(DEFAULT_SETTINGS);
    answers.push(drafted(113, 1, [READ_NUMBER, total]));
    prepare({ target });
    flushSync();
    await readNext();
    const now = drafted(113, 1, [READ_NUMBER, total]);
    if (now.kind === 'drafted') {
      const history = { steps: [other], marker: 1, folders: [], canBack: true, canOn: false };
      changed = { kind: 'changed', draft: { ...now.draft, revision: 4, history } };
    }
    await component?.undo();
    flushSync();
    expect(marked()).toBeUndefined();
  });

  /** Types a day that is none into the date and leaves it. */
  async function typeRefused(): Promise<HTMLInputElement> {
    const date = target.querySelector<HTMLInputElement>('[data-field="2"] input[data-field-value]');
    if (date === null) {
      throw new Error('no date');
    }
    date.focus();
    date.value = '99.99.2026';
    date.dispatchEvent(new Event('input', { bubbles: true }));
    date.blur();
    await vi.runAllTimersAsync();
    flushSync();
    expect(target.querySelector('[data-field="2"] [role="alert"]')).not.toBeNull();
    return date;
  }
  const date: DraftSlot = {
    ...total,
    term: { identifier: 'BT-2', dataType: 'date' },
    entries: READ_NUMBER.entries.map((entry) => ({ ...entry, text: '2026-11-21' })),
  };
  const shownDate = (): string | undefined =>
    target.querySelector<HTMLInputElement>('[data-field="2"] input[data-field-value]')?.value;

  it('drops a text refused in the field whose change it undid', async () => {
    settings.start(DEFAULT_SETTINGS);
    answers.push(drafted(114, 1, [READ_NUMBER, date]));
    prepare({ target });
    flushSync();
    await readNext();
    const before = shownDate();
    await typeRefused();
    const undone = step({ term: date.term, place: { number: 2, within: [] } });
    const now = drafted(114, 1, [READ_NUMBER, date]);
    if (now.kind === 'drafted') {
      changed = {
        kind: 'changed',
        draft: { ...now.draft, revision: 1 },
        moved: movedOf(undone),
      };
    }
    await component?.undo();
    flushSync();
    expect(shownDate()).toBe(before);
    expect(target.querySelector('[data-field="2"] [role="alert"]')).toBeNull();
    expect(marked()).toBe('2');
  });

  it('keeps a text refused in another field than the one whose change it undid', async () => {
    settings.start(DEFAULT_SETTINGS);
    answers.push(drafted(115, 1, [READ_NUMBER, date]));
    prepare({ target });
    flushSync();
    await readNext();
    await typeRefused();
    const undone = step({ term: READ_NUMBER.term, place: { number: 1, within: [] } });
    const now = drafted(115, 1, [READ_NUMBER, date]);
    if (now.kind === 'drafted') {
      changed = {
        kind: 'changed',
        draft: { ...now.draft, revision: 1 },
        moved: movedOf(undone),
      };
    }
    await component?.undo();
    flushSync();
    expect(shownDate()).toBe('99.99.2026');
    expect(target.querySelector('[data-field="2"] [role="alert"]')).not.toBeNull();
  });

  it.each([
    ['keeps', true, '99.99.2026'],
    ['drops', false, undefined],
  ])(
    '%s a text refused at a step that came back, the clearing undone: %s',
    async (_, cleared, text) => {
      settings.start(DEFAULT_SETTINGS);
      answers.push(drafted(117, 1, [READ_NUMBER, date]));
      prepare({ target });
      flushSync();
      await readNext();
      const before = shownDate();
      await typeRefused();
      const now = drafted(117, 1, [READ_NUMBER, date]);
      if (now.kind === 'drafted') {
        const steps = [step({ term: date.term, place: { number: 2, within: [] } })];
        const history = { steps, marker: 1, folders: [], canBack: true, canOn: true };
        changed = {
          kind: 'changed',
          draft: { ...now.draft, revision: 1, history },
          ...(cleared ? { cleared } : {}),
        };
      }
      await component?.undo();
      flushSync();
      expect(shownDate()).toBe(text ?? before);
    },
  );

  it('tells whether an action can be taken back and one done again', async () => {
    let status: DraftStatus | undefined;
    settings.start(DEFAULT_SETTINGS);
    const named = drafted(112, 1, [READ_NUMBER]);
    if (named.kind === 'drafted') {
      answers.push({
        kind: 'drafted',
        draft: {
          ...named.draft,
          history: {
            steps: [step({ id: 4 })],
            marker: 1,
            folders: [],
            canBack: true,
            canOn: false,
          },
        },
      });
    }
    prepare({
      target,
      props: {
        get status() {
          return status;
        },
        set status(next: DraftStatus | undefined) {
          status = next;
        },
      },
    });
    flushSync();
    await readNext();
    expect(status?.history).toEqual({ undo: true, redo: false });
  });

  it('tells for a moment what was undone, with a button that does it again and ends it', async () => {
    const undone = step({ term: TOTAL.term, place: { number: 2, within: [] } });
    await undoing([READ_NUMBER, total], [READ_NUMBER, total], undone);
    expect(toast.shown?.text).toBe(
      i18n.t('draft.undone', { step: `${i18n.termName('BT-112')} changed` }),
    );
    if (changed.kind === 'changed') {
      changed = {
        kind: 'changed',
        draft: { ...changed.draft, revision: 2 },
        moved: movedOf(undone),
      };
    }
    expect(toast.shown?.action.label).toBe('Redo');
    const { run } = toast.shown?.action ?? { run: () => undefined };
    toast.dismiss();
    run();
    await vi.advanceTimersByTimeAsync(0);
    flushSync();
    // Done again, and no card that offers the opposite in turn.
    expect(marked()).toBe('2');
    expect(toast.shown).toBeUndefined();
  });

  it('shows the steps of the draft in the bar of the history, and sets its marker', async () => {
    settings.start(DEFAULT_SETTINGS);
    const before = drafted(114, 1, [READ_NUMBER, total]);
    if (before.kind === 'drafted') {
      const steps = [
        step({ id: 1, term: TOTAL.term, place: { number: 2, within: [] }, value: '1' }),
        step({ id: 2, kind: 'taxLaw' }),
      ];
      const history = { steps, marker: 1, folders: [], canBack: true, canOn: true };
      answers.push({ kind: 'drafted', draft: { ...before.draft, history } });
    }
    prepare({ target });
    flushSync();
    await readNext();
    const chips = [...target.querySelectorAll<HTMLElement>('[data-control="step"]')];
    expect(chips.map((chip) => chip.getAttribute('aria-label'))).toEqual([
      `${i18n.termName('BT-112')} changed`,
      'Tax law changed',
    ]);
    expect(chips.map((chip) => chip.hasAttribute('data-faint'))).toEqual([false, true]);
    target.querySelector<HTMLButtonElement>('button[aria-label="Go to end"]')?.click();
    await vi.advanceTimersByTimeAsync(0);
    expect(movedSteps).toEqual(['seek 2']);
  });

  it('stops the history playing before a change is taken back, so that no step comes after', async () => {
    settings.start(DEFAULT_SETTINGS);
    const before = drafted(116, 1, [READ_NUMBER, total]);
    if (before.kind === 'drafted') {
      const steps = [step({ id: 1, kind: 'taxLaw' }), step({ id: 2, kind: 'taxLaw' })];
      const at = (marker: number) => ({ steps, marker, folders: [], canBack: true, canOn: false });
      answers.push({ kind: 'drafted', draft: { ...before.draft, history: at(0) } });
      changed = { kind: 'changed', draft: { ...before.draft, revision: 1, history: at(1) } };
    }
    prepare({ target });
    flushSync();
    await readNext();
    target.querySelector<HTMLButtonElement>('button[aria-label="Play history"]')?.click();
    await vi.advanceTimersToNextTimerAsync();
    flushSync();
    await component?.undo();
    await vi.runAllTimersAsync();
    expect(movedSteps).toEqual(['seek 1 moving', 'seek 1', 'undo']);
  });

  it('stops the history playing before the draft is exported, at the revision then shown', async () => {
    settings.start(DEFAULT_SETTINGS);
    const before = drafted(116, 1, [READ_NUMBER, total]);
    if (before.kind === 'drafted') {
      const steps = [step({ id: 1, kind: 'taxLaw' }), step({ id: 2, kind: 'taxLaw' })];
      const at = (marker: number) => ({ steps, marker, folders: [], canBack: true, canOn: false });
      const draft = { ...before.draft, conversion: 'complete' } as const;
      answers.push({ kind: 'drafted', draft: { ...draft, history: at(0) } });
      changed = { kind: 'changed', draft: { ...draft, revision: 4, history: at(1) } };
    }
    prepare({ target });
    flushSync();
    await readNext();
    target.querySelector<HTMLButtonElement>('button[aria-label="Play history"]')?.click();
    await vi.advanceTimersToNextTimerAsync();
    flushSync();
    const exporting = component as unknown as {
      exportAsked: () => Promise<ExportAsked | undefined>;
    };
    const asking = exporting.exportAsked();
    await vi.runAllTimersAsync();
    expect(await asking).toMatchObject({ draft: 116, revision: 4 });
    // It stopped where it was: no step is played behind the dialog.
    expect(movedSteps).toEqual(['seek 1 moving', 'seek 1']);
  });

  // A draft of two steps, the second resting on the first, both made.
  async function twoSteps(
    marker = 2,
    first: Partial<StepView> = {},
    props: Record<string, unknown> = {},
  ): Promise<void> {
    settings.start(DEFAULT_SETTINGS);
    const before = drafted(119, 1, [READ_NUMBER, total]);
    if (before.kind === 'drafted') {
      const steps = [
        step({ id: 1, term: TOTAL.term, place: { number: 2, within: [] }, value: '1', ...first }),
        step({ id: 2, kind: 'taxLaw' }),
      ];
      const history = { steps, marker, folders: [], canBack: true, canOn: false };
      answers.push({ kind: 'drafted', draft: { ...before.draft, history } });
      changed = { kind: 'changed', draft: { ...before.draft, revision: 1, history } };
    }
    prepare({ target, props });
    flushSync();
    await readNext();
  }
  const historyChip = (at: number): HTMLElement | undefined =>
    [...target.querySelectorAll<HTMLElement>('[data-control="step"]')][at];

  it('asks before a step is deleted that another rests on, and deletes both', async () => {
    await twoSteps();
    historyChip(0)?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Delete', bubbles: true }));
    await vi.waitFor(() => {
      if (document.querySelector('dialog[open]') === null) {
        throw new Error('no question yet');
      }
    });
    expect(document.querySelector('dialog[open]')?.textContent).toContain('Tax law changed');
    [...document.querySelectorAll<HTMLButtonElement>('dialog[open] button')]
      .find((each) => each.textContent.trim() === i18n.t('draft.discard.confirm'))
      ?.click();
    await vi.advanceTimersByTimeAsync(0);
    expect(movedSteps).toEqual(['delete 1,2']);
  });

  // The menu of a step, and its entry named.
  function askStepMenu(at: number): HTMLElement[] {
    historyChip(at)?.dispatchEvent(
      new MouseEvent('contextmenu', { bubbles: true, cancelable: true }),
    );
    flushSync();
    return [...target.querySelectorAll<HTMLElement>('.history-bar [role="menuitem"]')];
  }
  async function pickInMenu(at: number, label: string): Promise<void> {
    askStepMenu(at)
      .find((entry) => entry.textContent.includes(label))
      ?.click();
    await vi.advanceTimersByTimeAsync(0);
    flushSync();
  }
  const nameField = (): HTMLInputElement | null =>
    target.querySelector<HTMLInputElement>('.history-bar__name input');

  it('offers to name and to group a step after editing it, as the model has them', async () => {
    await twoSteps();
    const labels = askStepMenu(0).map((entry) => entry.textContent.trim());
    expect(labels.slice(0, 4)).toEqual([
      i18n.t('draft.history.edit'),
      expect.stringContaining(i18n.t('draft.history.rename')),
      i18n.t('draft.history.group'),
      i18n.t('draft.history.suppress'),
    ]);
  });

  it('puts a step into a folder and asks for its name', async () => {
    await twoSteps();
    if (changed.kind === 'changed') {
      const { history } = changed.draft;
      const steps = history.steps.map((each) => (each.id === 1 ? { ...each, folder: 7 } : each));
      const folders = [{ id: 7, name: 'Folder 1', parent: null }];
      changed = {
        ...changed,
        draft: { ...changed.draft, history: { ...history, steps, folders } },
      };
    }
    await pickInMenu(0, i18n.t('draft.history.group'));
    expect(movedSteps).toEqual(['group 1 "Folder 1"']);
    const field = nameField();
    expect(field?.value).toBe('Folder 1');
    if (field !== null) {
      field.value = 'Totals';
      field.dispatchEvent(new Event('input', { bubbles: true }));
      field.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
    }
    await vi.advanceTimersByTimeAsync(0);
    expect(movedSteps.at(-1)).toBe('rename folder 7 "Totals"');
  });

  it('names a step by the name given to it everywhere, and what it did in its hint', async () => {
    await twoSteps(2, { name: 'Total put right' });
    const chip = historyChip(0);
    expect(chip?.getAttribute('aria-label')).toBe('Total put right');
    const hint = document.getElementById(chip?.getAttribute('aria-describedby') ?? '');
    expect(hint?.textContent).toContain(`${i18n.termName('BT-112')} changed`);
    await component?.chooseInHistory('undo', 1);
    expect(toast.shown?.text).toBe(i18n.t('draft.undone', { step: 'Total put right' }));
  });

  it('deletes a step at once where none rests on it', async () => {
    await twoSteps();
    historyChip(1)?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Delete', bubbles: true }));
    await vi.advanceTimersByTimeAsync(0);
    expect(document.querySelector('dialog[open]')).toBeNull();
    expect(movedSteps).toEqual(['delete 2']);
  });

  it('takes one change back alone from the list, with those that rest on it', async () => {
    await twoSteps();
    await component?.chooseInHistory('undo', 1);
    expect(movedSteps).toEqual(['take back 1']);
    expect(toast.shown?.text).toBe(
      i18n.t('draft.undone', { step: `${i18n.termName('BT-112')} changed` }),
    );
  });

  it('edits a step behind the marker, then says it is not applied, with a way past it', async () => {
    await twoSteps(0);
    historyChip(0)?.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
    await vi.advanceTimersByTimeAsync(0);
    flushSync();
    expect(movedSteps).toEqual(['revise 1']);
    const field = target.querySelector<HTMLElement>('[data-field="2"] input[data-field-value]');
    expect(document.activeElement).toBe(field);
    field?.blur();
    flushSync();
    await vi.advanceTimersByTimeAsync(0);
    flushSync();
    expect(movedSteps).toEqual(['revise 1', 'revise null']);
    expect(toast.shown?.action.label).toBe(i18n.t('draft.history.markerPast'));
    toast.shown?.action.run();
    await vi.advanceTimersByTimeAsync(0);
    expect(movedSteps).toEqual(['revise 1', 'revise null', 'apply 1']);
  });

  // The step as the core answers from now on: not made, for the reason given.
  function failsFromNowOn(failed: EditRefusal): void {
    if (changed.kind === 'changed') {
      const { history } = changed.draft;
      const [first, ...others] = history.steps;
      if (first !== undefined) {
        const steps = [{ ...first, failed }, ...others];
        changed = { ...changed, draft: { ...changed.draft, history: { ...history, steps } } };
      }
    }
  }

  it.each<[EditRefusal, MessageKey]>([
    [{ reason: 'gone' }, 'draft.history.placeMissing'],
    [{ reason: 'stillDemanded' }, 'draft.edit.refusal.stillDemanded'],
  ])('says why an edited step could not be applied: %o', async (failed, reason) => {
    await twoSteps(0);
    historyChip(0)?.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
    await vi.advanceTimersByTimeAsync(0);
    flushSync();
    target.querySelector<HTMLElement>('[data-field="2"] input[data-field-value]')?.blur();
    flushSync();
    await vi.advanceTimersByTimeAsync(0);
    flushSync();
    failsFromNowOn(failed);
    toast.shown?.action.run();
    await vi.advanceTimersByTimeAsync(0);
    expect(toast.shown?.text).toBe(
      i18n.t('draft.history.notApplied', {
        name: `${i18n.termName('BT-112')} changed`,
        reason: i18n.t(reason),
      }),
    );
    expect(toast.shown?.action.label).toBe(i18n.t('app.undo'));
    toast.shown?.action.run();
    await vi.advanceTimersByTimeAsync(0);
    expect(movedSteps).toEqual(['revise 1', 'revise null', 'apply 1', 'undo']);
  });

  it('says so where a change made again from the list could not be applied', async () => {
    await twoSteps();
    failsFromNowOn({ reason: 'gone' });
    await component?.chooseInHistory('redo', 1);
    expect(movedSteps).toEqual(['make again 1']);
    expect(toast.shown?.text).toBe(
      i18n.t('draft.history.notApplied', {
        name: `${i18n.termName('BT-112')} changed`,
        reason: i18n.t('draft.history.placeMissing'),
      }),
    );
  });

  it('leaves the editing of a step by undoing, as the core does', async () => {
    await twoSteps(0);
    historyChip(0)?.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
    await vi.advanceTimersByTimeAsync(0);
    flushSync();
    await component?.undo();
    flushSync();
    movedSteps.length = 0;
    target.querySelector<HTMLElement>('[data-field="2"] input[data-field-value]')?.blur();
    flushSync();
    await vi.advanceTimersByTimeAsync(0);
    expect(movedSteps).toEqual([]);
  });

  it('edits a step at the field it has once the marker stands behind it', async () => {
    await twoSteps(0, { place: { number: 2, within: [{ group: 25, index: 0, id: 7 }] } });
    if (changed.kind === 'changed') {
      const { history } = changed.draft;
      const [first, ...others] = history.steps;
      if (first !== undefined) {
        const moved = { ...first, place: { number: 2, within: [] } };
        changed = {
          ...changed,
          draft: { ...changed.draft, history: { ...history, steps: [moved, ...others] } },
        };
      }
    }
    historyChip(0)?.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
    await vi.advanceTimersByTimeAsync(0);
    flushSync();
    expect(movedSteps).toEqual(['revise 1']);
    expect(document.activeElement).toBe(
      target.querySelector('[data-field="2"] input[data-field-value]'),
    );
  });

  it('edits a suppressed step, then says it is not applied, with a way to unsuppress it', async () => {
    await twoSteps(2, { suppressed: true });
    historyChip(0)?.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
    await vi.advanceTimersByTimeAsync(0);
    flushSync();
    target.querySelector<HTMLElement>('[data-field="2"] input[data-field-value]')?.blur();
    flushSync();
    await vi.advanceTimersByTimeAsync(0);
    flushSync();
    expect(toast.shown?.text).toBe(
      i18n.t('draft.history.editedSuppressed', { name: `${i18n.termName('BT-112')} changed` }),
    );
    toast.shown?.action.run();
    await vi.advanceTimersByTimeAsync(0);
    expect(movedSteps).toEqual(['revise 1', 'revise null', 'apply 1']);
  });

  it('edits a suppressed step behind the marker, then offers to apply it by one button', async () => {
    await twoSteps(0, { suppressed: true });
    historyChip(0)?.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
    await vi.advanceTimersByTimeAsync(0);
    flushSync();
    target.querySelector<HTMLElement>('[data-field="2"] input[data-field-value]')?.blur();
    flushSync();
    await vi.advanceTimersByTimeAsync(0);
    flushSync();
    expect(toast.shown?.text).toBe(
      i18n.t('draft.history.editedSuppressedRolledBack', {
        name: `${i18n.termName('BT-112')} changed`,
      }),
    );
    toast.shown?.action.run();
    await vi.advanceTimersByTimeAsync(0);
    expect(movedSteps).toEqual(['revise 1', 'revise null', 'apply 1']);
  });

  it('says aloud alone that an edited step is not applied while the draft is covered', async () => {
    let covered = $state(false);
    await twoSteps(
      2,
      { suppressed: true },
      {
        get covered() {
          return covered;
        },
      },
    );
    historyChip(0)?.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
    await vi.advanceTimersByTimeAsync(0);
    flushSync();
    covered = true;
    flushSync();
    target.querySelector<HTMLElement>('[data-field="2"] input[data-field-value]')?.blur();
    flushSync();
    await vi.advanceTimersByTimeAsync(0);
    flushSync();
    expect(movedSteps).toEqual(['revise 1', 'revise null']);
    expect(toast.shown).toBeUndefined();
  });

  it('lights a step not made by the field demanded in its stead', async () => {
    await twoSteps(2, {
      suppressed: true,
      place: { number: 2, within: [{ group: 17, index: 0, id: 0 }] },
      inStead: { number: 2, within: [] },
    });
    const lit = (): boolean | undefined =>
      historyChip(0)?.closest('.history-bar')?.querySelector('[data-lit]') !== null;
    expect(lit()).toBe(false);
    target.querySelector<HTMLElement>('[data-field="2"] input[data-field-value]')?.focus();
    flushSync();
    expect(lit()).toBe(true);
  });

  it('leaves the bar of the history out where the settings hide it', async () => {
    settings.start({ ...DEFAULT_SETTINGS, historyBarShown: false });
    answers.push(drafted(115, 1, [READ_NUMBER]));
    prepare({ target });
    flushSync();
    await readNext();
    expect(target.querySelector('.history-bar')).toBeNull();
  });

  it('leads to the field demanded in the stead of a step undone', async () => {
    const undone = step({
      place: { number: 1, within: [{ group: 17, index: 0, id: 0 }] },
      inStead: { number: 1, within: [] },
    });
    await undoing([READ_NUMBER, item(0)], [READ_NUMBER, item(0)], undone);
    await vi.advanceTimersByTimeAsync(0);
    flushSync();
    expect(marked()).toBe('1');
  });

  it('does again what the notification names by its button', async () => {
    const undone = step({ id: 5, kind: 'added', path: [LINE] });
    await undoing([READ_NUMBER, item(0)], [READ_NUMBER, item(0)], undone);
    const { run } = toast.shown?.action ?? { run: () => undefined };
    movedSteps.length = 0;
    run();
    await vi.advanceTimersByTimeAsync(0);
    flushSync();
    expect(movedSteps).toEqual(['redo']);
  });

  it('only says what was undone where the draft is covered by then', async () => {
    const said = i18n.t('draft.undone', { step: `${i18n.termName('BT-112')} changed` });
    let covered = $state(false);
    settings.start(DEFAULT_SETTINGS);
    answers.push(drafted(116, 1, [READ_NUMBER, total]));
    prepare({
      target,
      props: {
        get covered() {
          return covered;
        },
      },
    });
    flushSync();
    await readNext();
    const undone = step({ term: TOTAL.term, place: { number: 2, within: [] } });
    const now = drafted(116, 1, [READ_NUMBER, total]);
    if (now.kind === 'drafted') {
      changed = {
        kind: 'changed',
        draft: { ...now.draft, revision: 1 },
        moved: movedOf(undone),
      };
    }
    const going = component?.undo();
    covered = true;
    await going;
    flushSync();
    await vi.runAllTimersAsync();
    expect(toast.shown).toBeUndefined();
    expect(marked()).toBeUndefined();
    expect(document.body.textContent).toContain(said);
  });

  it('tells nothing where nothing was undone', async () => {
    await undoing([READ_NUMBER, total], [READ_NUMBER, total], null);
    expect(toast.shown).toBeUndefined();
  });
});
