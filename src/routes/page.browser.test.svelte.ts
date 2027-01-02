// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The whole window in a real browser, its core played by a fake that answers
// the commands as the core does (mockIPC). Keys and clicks are sent as the
// user sends them.
//
// | What happens                                  | Expected                          |
// | --------------------------------------------- | --------------------------------- |
// | a file opened                                 | a tab of its own, shown           |
// | a second file opened                          | its tab after the one shown       |
// | a file open already, opened again             | its tab shown, no tab added       |
// | the tab of an unchanged draft closed          | closed without a question         |
// | the tab of a changed draft closed, Cancel     | asked; the tab stays              |
// | the same, Don't save                          | asked; closed, the core lets go   |
// | the same, Save                                | asked; saved, then closed         |
// | a changed draft saved by Ctrl+S, then closed  | closed without a question         |
// | a draft opened from its draft file, closed    | closed without a question         |
// | the core asks to close the window, two drafts | asked once, both listed; Save     |
// | changed                                       | saves both, then the window       |
// |                                               | closes                            |
// | the same, one draft unticked                  | only the ticked one saved         |
// | the same, Don't save                          | the window closes, nothing saved  |
// | the same, Cancel                              | the window stays open             |
// | Ctrl+Tab, Ctrl+Shift+Tab                      | the next tab, the one before,     |
// |                                               | round                             |
// | a notification over a draft, another tab      | the notification gone, also back  |
// | or the start page shown                       | on the draft                      |
// | a tab scrolled, another shown and this one    | it stands where it was scrolled   |
// | again                                         | to                                |

import type { InvokeArgs } from '@tauri-apps/api/core';
import { emit } from '@tauri-apps/api/event';
import { clearMocks, mockConvertFileSrc, mockIPC } from '@tauri-apps/api/mocks';
import { flushSync, mount, tick, unmount } from 'svelte';
import { afterAll, afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cdp, commands, page, server, userEvent } from 'vitest/browser';

import { ZOOM_STEPS, ZOOM_WHOLE } from '#lib/app/interface-zoom.ts';
import { DEFAULT_SETTINGS, settings } from '#lib/app/settings.svelte.ts';
import { followKeyboard, KEYBOARD_ATTRIBUTE } from '#lib/components/base/focus.ts';
import { FOCUS_DELAY_TOKEN } from '#lib/components/base/tooltip.ts';
import { refuseSystemMenus, SUBMENU_DELAY_TOKEN } from '#lib/components/base/menu.ts';
import { drawnFocused, SUBPIXEL } from '#lib/components/base/layout-testing.ts';
import { ANNOUNCER_CLASS, announced } from '#lib/components/base/announce.ts';
import { toast } from '#lib/components/base/toast.svelte.ts';
import { SAVED_ALL_NOTICE_MS, SAVED_ALL_SEPARATOR } from '#lib/draft/summary.ts';
import { i18n } from '#lib/i18n/i18n.svelte.ts';
import { APP_INFO_COMMAND } from '#lib/ipc/app-info.ts';
import type { AppInfo } from '#lib/ipc/bindings/AppInfo.ts';
import type { CheckOutcome } from '#lib/ipc/bindings/CheckOutcome.ts';
import type { DraftOutcome } from '#lib/ipc/bindings/DraftOutcome.ts';
import type { DraftSlot } from '#lib/ipc/bindings/DraftSlot.ts';
import type { GroupStep } from '#lib/ipc/bindings/GroupStep.ts';
import type { EditOutcome } from '#lib/ipc/bindings/EditOutcome.ts';
import type { InvoiceCheck } from '#lib/ipc/bindings/InvoiceCheck.ts';
import type { InvoiceDraft } from '#lib/ipc/bindings/InvoiceDraft.ts';
import type { InvoiceSourceView } from '#lib/ipc/bindings/InvoiceSourceView.ts';
import type { UntakenList } from '#lib/ipc/bindings/UntakenList.ts';
import type { SaveOutcome } from '#lib/ipc/bindings/SaveOutcome.ts';
import { CHECK_ASKED_COMMAND, CHECK_INVOICE_COMMAND } from '#lib/ipc/check-invoice.ts';
import { OPEN_START_FILE_COMMAND } from '#lib/ipc/start-file.ts';
import type { StartOutcome } from '#lib/ipc/bindings/StartOutcome.ts';
import { CLIPBOARD_TEXT_COMMAND, COPY_TEXT_COMMAND } from '#lib/ipc/clipboard.ts';
import { KEEP_SETTINGS_COMMAND } from '#lib/ipc/settings.ts';
import { CLOSE_ASKED_EVENT, CLOSE_WINDOW_ANYWAY_COMMAND } from '#lib/ipc/close-window.ts';
import {
  BACKUPS_LEFT_COMMAND,
  CLOSE_DRAFT_COMMAND,
  DRAFT_ASKED_COMMAND,
  DRAFT_CHECKED_COMMAND,
  DRAFT_STATED_PLACE_COMMAND,
  DRAFT_UNTAKEN_COMMAND,
  DRAFT_INVOICE_COMMAND,
  RELEASE_DOCUMENTS_COMMAND,
  SAVE_DRAFT_COMMAND,
} from '#lib/ipc/draft-invoice.ts';
import { EXPORT_INVOICE_COMMAND, REVEAL_EXPORT_COMMAND } from '#lib/ipc/export-invoice.ts';
import type { ExportOutcome } from '#lib/ipc/bindings/ExportOutcome.ts';
import { ADD_DRAFT_PLACES_COMMAND, SET_DRAFT_VALUE_COMMAND } from '#lib/ipc/edit-draft.ts';
import {
  DOCUMENT_XML_COMMAND,
  DOCUMENT_XML_PLACE_COMMAND,
  DOCUMENT_XML_REPEATED_COMMAND,
} from '#lib/ipc/document-xml.ts';
import type { XmlLineView } from '#lib/ipc/bindings/XmlLineView.ts';
import type { XmlOutcome } from '#lib/ipc/bindings/XmlOutcome.ts';
import { CHECK_PAGES_COMMAND } from '#lib/ipc/check-pages.ts';
import { RECENT_FILES_COMMAND } from '#lib/ipc/recent-files.ts';

import Page from './+page.svelte';

// How many turns of the event loop the window is given to take up what the
// core answered: a reading and the drawing it sets off take a few.
const SETTLE_ROUNDS = 5;

// How long the core takes to answer a value set, in milliseconds.
const SET_ANSWER_MS = 100;

// How far down a long check is scrolled, in pixels.
const SCROLLED_DOWN = 400;

/** A place of the draft with a value read, so that its form shows its filters. */
const SLOT: DraftSlot = {
  number: 1,
  term: { identifier: 'BT-1', dataType: 'identifier' },
  within: [],
  path: [],
  settable: true,
  entries: [],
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
// The styles draw the focus of the keyboard by what was used last, as in the
// window (+layout.svelte).
afterAll(followKeyboard());
// No menu of the web view opens, as in the window (+layout.svelte).
afterAll(refuseSystemMenus());

// The tabs of the open files, found by the name of their list in the
// language shown.
const documentTabs = (): string =>
  `[role="tablist"][aria-label="${i18n.t('app.documents')}"] [role="tab"]`;

/** The size of the window the page is drawn in, as a desktop window has it. */
const WINDOW_WIDTH = 1280;
const WINDOW_HEIGHT = 800;
/** A window as wide as a large screen. */
const WIDE_WINDOW_WIDTH = 1920;

const APP_INFO: AppInfo = {
  name: 'doc2einvoice',
  version: '0.0.0',
  copyrightHolder: '',
  license: '',
  repository: '',
  ruleSets: [],
  xmlSchemas: [],
  materials: [],
  standard: { edition: 'EN 16931-1:2017+A1:2019', agreement: '2018-12-18' },
};

/** A draft as the core answers it, of the file named. */
function draftOf(
  id: number,
  fileName: string,
  unsaved: boolean,
  savedName: string | null = null,
): InvoiceDraft {
  return {
    id,
    revision: 0,
    fileName,
    profile: 'en16931',
    conversion: 'incomplete',
    slots: [],
    discardable: [],
    kept: [],
    groupProblems: [],
    pages: [],
    pdf: 'drawable',
    unsaved,
    history: { steps: [], marker: 0, folders: [], canBack: false, canOn: false },
    savedName,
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
}

/** The XML of a check: an invoice of so many elements. */
function xmlOf(count: number): XmlOutcome {
  const line = (
    kind: XmlLineView['kind'],
    end: number,
    head: string,
    tail: string,
  ): XmlLineView => ({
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
    kind: 'lines',
    lines: [
      line('open', count + 1, '<Invoice>', ''),
      ...Array.from({ length: count }, (_, at) =>
        line('whole', at + 1, `<Part${String(at)}/>`, ''),
      ),
      line('close', count + 1, '', '</Invoice>'),
    ],
  };
}

/** The pages of the PDF an invoice is embedded in, as the core answers them. */
let pagesOfCheck: { width: number; height: number }[] | null;
const TWO_PAGES = [
  { width: 595, height: 842 },
  { width: 595, height: 842 },
];

/** A check as the core answers it, with `findings` notes of its schema. */
function checkOf(fileName: string, findings: number): InvoiceCheck {
  return {
    fileName,
    embedded: false,
    draftable: true,
    syntax: 'ubl',
    profile: 'en16931',
    specificationIdentifier: null,
    ruleCoverage: 'notNamed',
    conforms: false,
    schemaFindings: Array.from({ length: findings }, (_, at) => ({
      code: `E${String(at)}`,
      location: `/Invoice[${String(at)}]`,
      message: 'An element is missing.',
    })),
    ruleSets: [],
  };
}

// What the fake core answers to the next files asked for, in order.
const toOpen: (DraftOutcome | CheckOutcome)[] = [];
// What of the e-invoice of a draft is not in it.
let untaken: UntakenList = { listed: [], more: 0 };
// Where its e-invoice states a value of a field.
const STATED_AT = '/Invoice[1]/ID[1]';
// The drafts it holds, by their identifiers.
let drafts: Record<number, InvoiceDraft> = {};
// Whether it asks whether the history is saved, where it is not told.
let asksHistory = false;
// What it was asked to do, in order.
let done: string[];
// Every command it was given, in order.
let calls: string[];
// What the program was started with, as the core opened it.
let startedWith: StartOutcome | null = null;
// What the clipboard of the system holds, and what was put on it, in order.
let clipboard: string | null;
let copied: string[];

function core(command: string, payload?: InvokeArgs): unknown {
  const args = payload as Readonly<Record<string, unknown>> | undefined;
  calls.push(command);
  switch (command) {
    case CLIPBOARD_TEXT_COMMAND:
      return clipboard;
    case COPY_TEXT_COMMAND:
      copied.push(String(args?.['text']));
      return true;
    case APP_INFO_COMMAND:
      return APP_INFO;
    case RECENT_FILES_COMMAND:
    case BACKUPS_LEFT_COMMAND:
      return [];
    case OPEN_START_FILE_COMMAND:
      return startedWith;
    case CHECK_PAGES_COMMAND:
      return pagesOfCheck;
    case DOCUMENT_XML_COMMAND:
      return xmlOf(3);
    case DOCUMENT_XML_REPEATED_COMMAND:
      return [];
    case DOCUMENT_XML_PLACE_COMMAND:
      done.push(`place ${String(args?.['location'])}`);
      return { line: 2, exact: true };
    case DRAFT_UNTAKEN_COMMAND:
      return untaken;
    case DRAFT_STATED_PLACE_COMMAND:
      done.push(`stated ${String(args?.['term'])} ${String(args?.['value'])}`);
      return STATED_AT;
    case DRAFT_CHECKED_COMMAND:
      done.push(`${command} ${String(args?.['check'])}`);
      return toOpen.shift() ?? { kind: 'cancelled' };
    case CHECK_ASKED_COMMAND:
    case DRAFT_ASKED_COMMAND: {
      const answer = args?.['answer'];
      done.push(
        `${command} ${String(args?.['asked'])}${typeof answer === 'string' ? ` ${answer}` : ''}`,
      );
      return answer === 'cancel'
        ? { kind: 'cancelled' }
        : (toOpen.shift() ?? { kind: 'cancelled' });
    }
    case KEEP_SETTINGS_COMMAND:
      return args?.['settings'];
    case DRAFT_INVOICE_COMMAND:
    case CHECK_INVOICE_COMMAND: {
      const outcome = toOpen.shift() ?? { kind: 'cancelled' };
      if (outcome.kind === 'drafted') {
        drafts[outcome.draft.id] = outcome.draft;
      }
      return outcome;
    }
    case SAVE_DRAFT_COMMAND: {
      const id = Number(args?.['draft']);
      done.push(`save ${String(id)}`);
      const draft = drafts[id];
      if (asksHistory && args?.['withHistory'] === null) {
        return { kind: 'asksHistory' } satisfies SaveOutcome;
      }
      if (asksHistory) {
        done.push(`history ${String(args?.['withHistory'])}`);
      }
      const outcome: SaveOutcome =
        draft === undefined
          ? { kind: 'closed' }
          : { kind: 'saved', draft: { ...draft, unsaved: false } };
      return outcome;
    }
    case EXPORT_INVOICE_COMMAND:
      done.push(
        `export ${String(args?.['draft'])} at ${String(args?.['revision'])} ${String(args?.['syntax'])}`,
      );
      return { kind: 'exported', name: 'first.xml' } satisfies ExportOutcome;
    case REVEAL_EXPORT_COMMAND:
      done.push('folder shown');
      return null;
    case ADD_DRAFT_PLACES_COMMAND: {
      done.push(`add ${JSON.stringify(args?.['places'])}`);
      const draft = drafts[Number(args?.['draft'])];
      const outcome: EditOutcome =
        draft === undefined ? { kind: 'closed' } : { kind: 'changed', draft };
      return outcome;
    }
    case SET_DRAFT_VALUE_COMMAND: {
      const id = Number(args?.['draft']);
      const draft = drafts[id];
      if (draft === undefined) {
        return { kind: 'closed' } satisfies EditOutcome;
      }
      const changed = { ...draft, revision: draft.revision + 1, unsaved: true };
      drafts[id] = changed;
      // Not at once, as the core judges the draft anew: what is done right
      // after the typing comes before its answer.
      return new Promise<EditOutcome>((resolve) => {
        setTimeout(() => {
          resolve({ kind: 'changed', draft: changed });
        }, SET_ANSWER_MS);
      });
    }
    case CLOSE_DRAFT_COMMAND:
      done.push(`let go ${String(args?.['draft'])}`);
      return null;
    case CLOSE_WINDOW_ANYWAY_COMMAND:
      done.push('window closed');
      return null;
    default:
      return null;
  }
}

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;

/** Lets the window take up what the core answered. */
async function settled(): Promise<void> {
  for (let round = 0; round < SETTLE_ROUNDS; round += 1) {
    await tick();
    await new Promise((resolve) => setTimeout(resolve, 0));
  }
  flushSync();
}

/** The names of the tabs, in their order, the one shown marked with a star. */
function tabNames(): string[] {
  return [...document.querySelectorAll<HTMLElement>(documentTabs())]
    .filter((each) => !each.classList.contains('document-tab--out'))
    .map((each) => {
      const name = each.querySelector('.document-tab__name')?.textContent ?? '';
      return each.getAttribute('aria-selected') === 'true' ? `*${name}` : name;
    });
}

/** The element a selector finds, which has to be there. */
function found(selector: string): HTMLElement {
  const element = document.querySelector<HTMLElement>(selector);
  if (element === null) {
    throw new Error(`no ${selector}`);
  }
  return element;
}

function tabNamed(name: string): HTMLElement {
  const found = [...document.querySelectorAll<HTMLElement>(documentTabs())].find(
    (each) => each.querySelector('.document-tab__name')?.textContent === name,
  );
  if (found === undefined) {
    throw new Error(`no tab of ${name}`);
  }
  return found;
}

const dialog = (): HTMLDialogElement | null => document.querySelector('dialog[open]');

/** Presses a button at the foot of the open dialog by its text, not one of its rows. */
async function press(text: string): Promise<void> {
  const button = [
    ...document.querySelectorAll<HTMLButtonElement>(
      'dialog[open] .dialog__actions button, dialog[open] .dialog__actions-start button',
    ),
  ].find((each) => each.textContent.trim() === text);
  if (button === undefined) {
    throw new Error(`no button ${text}`);
  }
  await userEvent.click(button);
  await settled();
}

/** Opens the next draft the core holds ready, as Ctrl+O does. */
async function openDraft(unfolded = true): Promise<void> {
  await userEvent.keyboard('{Control>}o{/Control}');
  await settled();
  if (unfolded) {
    await unfold();
  }
}

/** Opens every row of the form: they start closed, and most tests look at the fields. */
async function unfold(): Promise<void> {
  for (;;) {
    const closed = document.querySelector<HTMLElement>(
      '[role="tabpanel"]:not([inert]) [data-row][aria-expanded="false"]',
    );
    if (closed === null) {
      return;
    }
    closed.click();
    await settled();
  }
}

/** Opens the next check the core holds ready, as Ctrl+Shift+O does. */
async function openCheck(): Promise<void> {
  await userEvent.keyboard('{Control>}{Shift>}o{/Shift}{/Control}');
  await settled();
}

/** Closes the tab of the file named by its ×. */
async function closeTab(name: string): Promise<void> {
  const close = tabNamed(name).querySelector<HTMLButtonElement>('.control-document-close');
  if (close === null) {
    throw new Error(`no × on ${name}`);
  }
  await userEvent.click(close, { force: true });
  await settled();
}

beforeEach(async () => {
  done = [];
  calls = [];
  clipboard = null;
  copied = [];
  drafts = {};
  toOpen.length = 0;
  settings.start(DEFAULT_SETTINGS);
  mockIPC(core, { shouldMockEvents: true });
  mockConvertFileSrc('linux');
  // A window as wide as a desktop one, so that the tabs fit in the bar.
  await page.viewport(WINDOW_WIDTH, WINDOW_HEIGHT);
  target = document.createElement('div');
  document.body.append(target);
  component = mount(Page, { target });
  await settled();
});

afterEach(async () => {
  if (component !== undefined) {
    await unmount(component);
    component = undefined;
  }
  // The window stops listening to the core once it is gone; the fake core
  // goes only after that.
  await settled();
  target.remove();
  clearMocks();
});

describe('the window and its tabs', () => {
  it('opens each file in a tab of its own, after the one shown', async () => {
    toOpen.push(
      { kind: 'drafted', draft: draftOf(1, 'first.pdf', false) },
      { kind: 'drafted', draft: draftOf(2, 'second.pdf', false) },
    );
    await openDraft();
    expect(tabNames()).toEqual(['*first.pdf']);
    await openDraft();
    expect(tabNames()).toEqual(['first.pdf', '*second.pdf']);
  });

  it('shows the tab of a file open already, and adds none', async () => {
    toOpen.push(
      { kind: 'drafted', draft: draftOf(1, 'first.pdf', false) },
      { kind: 'drafted', draft: draftOf(2, 'second.pdf', false) },
      { kind: 'open', id: 1, version: 'same' },
    );
    await openDraft();
    await openDraft();
    await openDraft();
    expect(tabNames()).toEqual(['*first.pdf', 'second.pdf']);
  });

  it('goes round the tabs by Ctrl+Tab and Ctrl+Shift+Tab', async () => {
    toOpen.push(
      { kind: 'drafted', draft: draftOf(1, 'first.pdf', false) },
      { kind: 'drafted', draft: draftOf(2, 'second.pdf', false) },
    );
    await openDraft();
    await openDraft();
    await userEvent.keyboard('{Control>}{Tab}{/Control}');
    await settled();
    expect(tabNames()).toEqual(['*first.pdf', 'second.pdf']);
    await userEvent.keyboard('{Control>}{Shift>}{Tab}{/Shift}{/Control}');
    await settled();
    expect(tabNames()).toEqual(['first.pdf', '*second.pdf']);
  });

  it('takes a notification away with the draft it lies over', async () => {
    toOpen.push({ kind: 'drafted', draft: draftOf(1, 'a.pdf', false) });
    toOpen.push({ kind: 'drafted', draft: draftOf(2, 'b.pdf', false) });
    await openDraft();
    await openDraft();
    const card = (): Element | null => document.querySelector('.toast');
    const tell = async (): Promise<void> => {
      toast.tell({ text: 'Undone', action: { label: 'Redo', run: () => undefined } });
      await settled();
      expect(card()).not.toBeNull();
    };
    await tell();
    await userEvent.click(tabNamed('a.pdf'));
    await settled();
    expect(card()).toBeNull();

    await tell();
    await userEvent.click(page.getByRole('button', { name: i18n.t('app.startPage') }).first());
    await settled();
    expect(document.querySelector('.shell--hidden')).not.toBeNull();
    expect(card()).toBeNull();
    await userEvent.click(tabNamed('a.pdf'));
    await settled();
    expect(card()).toBeNull();
  });
});

describe('the question before a draft is closed', () => {
  it('closes an unchanged draft without a question', async () => {
    toOpen.push({ kind: 'drafted', draft: draftOf(1, 'first.pdf', false) });
    await openDraft();
    await closeTab('first.pdf');
    expect(dialog()).toBeNull();
    expect(tabNames()).toEqual([]);
    expect(done).toEqual(['let go 1']);
  });

  it('closes a draft saved since it was changed without a question', async () => {
    toOpen.push({ kind: 'drafted', draft: draftOf(1, 'first.pdf', true) });
    await openDraft();
    await userEvent.keyboard('{Control>}s{/Control}');
    await expect.poll(() => done).toEqual(['save 1']);
    await settled();
    await closeTab('first.pdf');
    expect(dialog()).toBeNull();
    expect(done).toEqual(['save 1', 'let go 1']);
  });

  it('closes a draft opened from its draft file, unchanged, without a question', async () => {
    toOpen.push({ kind: 'drafted', draft: draftOf(1, 'first.pdf', false, 'first.d2e') });
    await openDraft();
    expect(tabNames()).toEqual(['*first.d2e']);
    await closeTab('first.d2e');
    expect(dialog()).toBeNull();
    expect(done).toEqual(['let go 1']);
  });

  it('keeps a changed draft on Cancel', async () => {
    toOpen.push({ kind: 'drafted', draft: draftOf(1, 'first.pdf', true) });
    await openDraft();
    await closeTab('first.pdf');
    expect(dialog()?.textContent).toContain(i18n.t('app.closeDraft.title', { name: 'first.pdf' }));
    await press(i18n.t('app.closeDraft.cancel'));
    expect(tabNames()).toEqual(['*first.pdf']);
    expect(done).toEqual([]);
  });

  it("closes a changed draft unsaved on Don't save", async () => {
    toOpen.push({ kind: 'drafted', draft: draftOf(1, 'first.pdf', true) });
    await openDraft();
    await closeTab('first.pdf');
    await press(i18n.t('app.closeDraft.discard'));
    expect(tabNames()).toEqual([]);
    expect(done).toEqual(['let go 1']);
  });

  it('saves a changed draft on Save, then closes it', async () => {
    toOpen.push({ kind: 'drafted', draft: draftOf(1, 'first.pdf', true) });
    await openDraft();
    await closeTab('first.pdf');
    await press(i18n.t('app.closeDraft.save'));
    expect(tabNames()).toEqual([]);
    await expect.poll(() => done).toEqual(['save 1', 'let go 1']);
  });
});

describe('the question before the window closes', () => {
  /** Opens two changed drafts and asks to close the window, as the core does. */
  async function askedToClose(): Promise<void> {
    toOpen.push(
      { kind: 'drafted', draft: draftOf(1, 'first.pdf', true) },
      { kind: 'drafted', draft: draftOf(2, 'second.pdf', true) },
    );
    await openDraft();
    await openDraft();
    await emit(CLOSE_ASKED_EVENT);
    await settled();
  }

  it('asks once for both, saves both on Save, and closes the window', async () => {
    await askedToClose();
    expect(dialog()?.textContent).toContain(i18n.t('app.closeDrafts.title', { count: 2 }));
    await press(i18n.t('app.closeDraft.save'));
    await expect.poll(() => done).toEqual(['save 1', 'save 2', 'window closed']);
  });

  it('saves only the drafts still ticked', async () => {
    await askedToClose();
    const ticks = document.querySelectorAll<HTMLButtonElement>('dialog[open] [role="checkbox"]');
    const second = ticks[1];
    if (second === undefined) {
      throw new Error('no tick of the second draft');
    }
    await userEvent.click(second);
    await press(i18n.t('app.closeDraft.save'));
    await expect.poll(() => done).toEqual(['save 1', 'window closed']);
  });

  it("closes the window without saving on Don't save", async () => {
    await askedToClose();
    await press(i18n.t('app.closeDraft.discard'));
    await expect.poll(() => done).toEqual(['window closed']);
  });

  it('keeps the window open on Cancel', async () => {
    await askedToClose();
    await press(i18n.t('app.closeDraft.cancel'));
    expect(dialog()).toBeNull();
    expect(done).toEqual([]);
    expect(tabNames()).toEqual(['first.pdf', '*second.pdf']);
  });
});

describe('saving all drafts', () => {
  /** What the status bar says, or nothing where it is not there. */
  const bar = (): string => document.querySelector('footer')?.textContent ?? '';

  /** What saving all says of the draft opened by `openThree` that was never saved. */
  const skippedText = (): string =>
    i18n.t('app.saveAllSkipped', {
      names: i18n.t('app.saveAllSkippedItem', {
        name: 'second.pdf',
        reason: i18n.t('app.saveAllNoFile'),
      }),
    });

  /** What saving all says of the drafts opened by `openThree`. */
  const savedAllText = (): string =>
    [i18n.t('app.saveAllSaved', { names: 'first.d2e' }), skippedText()].join(SAVED_ALL_SEPARATOR);

  /** Opens a draft saved, one never saved and one without changes. */
  async function openThree(): Promise<void> {
    toOpen.push(
      { kind: 'drafted', draft: draftOf(1, 'first.pdf', true, 'first.d2e') },
      { kind: 'drafted', draft: draftOf(2, 'second.pdf', true) },
      { kind: 'drafted', draft: draftOf(3, 'third.pdf', false, 'third.d2e') },
    );
    await openDraft();
    await openDraft();
    await openDraft();
  }

  /** Saves all, as the button of the ribbon does. */
  async function saveAll(): Promise<void> {
    const button = [...document.querySelectorAll<HTMLButtonElement>('button')].find(
      (each) => each.textContent.trim() === i18n.t('app.saveAll'),
    );
    if (button === undefined) {
      throw new Error('no button to save all');
    }
    await userEvent.click(button);
    await settled();
  }

  /** The region the interface says things to assistive technology in. */
  const announcer = (): Element | null => document.querySelector(`.${ANNOUNCER_CLASS}`);

  // What one case said is not read as said in another: all of it is written
  // and gone before the next begins. Texts are written in turn by timers;
  // where a case faked them, they are let run out before the real ones come
  // back, so that none is left waiting on a timer that never fires.
  afterEach(async () => {
    if (vi.isFakeTimers()) {
      vi.runAllTimers();
    }
    vi.useRealTimers();
    await announced();
  });

  it('saves each draft with changes and a draft file, and names those left', async () => {
    await openThree();
    await saveAll();
    expect(done).toEqual(['save 1']);
    expect(dialog()).toBeNull();
    await expect.poll(bar).toContain(savedAllText());
    // Said to assistive technology as well.
    await expect.poll(() => announcer()?.textContent).toBe(savedAllText());
    // Another tab shown: what was said may not hold for it any more.
    await userEvent.keyboard('{Control>}{Tab}{/Control}');
    await settled();
    expect(bar()).not.toContain(savedAllText());
  });

  describe('with their histories', () => {
    /** Presses the button named of the question that is open. */
    async function answer(name: string): Promise<void> {
      const button = [...document.querySelectorAll<HTMLButtonElement>('dialog[open] button')].find(
        (each) => each.textContent.trim() === name,
      );
      if (button === undefined) {
        throw new Error(`no button "${name}"`);
      }
      await userEvent.click(button);
      await settled();
    }

    /** Ticks the box named, or takes its tick off. */
    async function tickBox(name: string): Promise<void> {
      const label = [...document.querySelectorAll<HTMLElement>('dialog[open] label')].find(
        (each) => each.textContent.trim() === name,
      );
      if (label === undefined) {
        throw new Error(`no box "${name}"`);
      }
      await userEvent.click(label);
      await settled();
    }

    /** Saves the drafts opened before each test, so that they have no changes. */
    async function saveThose(): Promise<void> {
      await saveAll();
      await answer(i18n.t('app.save'));
    }

    beforeEach(async () => {
      asksHistory = true;
      toOpen.push(
        { kind: 'drafted', draft: draftOf(1, 'first.pdf', true, 'first.d2e') },
        { kind: 'drafted', draft: draftOf(2, 'second.pdf', true, 'second.d2e') },
      );
      await openDraft();
      await openDraft();
    });
    afterEach(() => {
      asksHistory = false;
      settings.start(DEFAULT_SETTINGS);
    });

    it('asks once for all of them', async () => {
      await saveAll();
      expect(dialog()?.textContent).toContain(i18n.t('draft.saveHistory.titleSeveral'));
      expect(dialog()?.textContent).toContain(i18n.t('draft.saveHistory.textSeveral'));
      expect(done).toEqual(['save 1']);
      await tickBox(i18n.t('draft.saveHistory.include'));
      await answer(i18n.t('app.save'));
      expect(dialog()).toBeNull();
      expect(done).toEqual([
        'save 1',
        'save 1',
        'history false',
        'save 2',
        'save 2',
        'history false',
      ]);
      expect(settings.kept.historyInFile).toBe('ask');
    });

    // One without a draft file, one read-only and one without changes are not
    // saved with the others: the question is of those that are.
    it('names one draft where only one of those open is saved', async () => {
      await saveThose();
      toOpen.push(
        { kind: 'drafted', draft: draftOf(3, 'third.pdf', true, 'third.d2e') },
        { kind: 'drafted', draft: draftOf(4, 'fourth.pdf', true) },
        {
          kind: 'drafted',
          draft: { ...draftOf(5, 'fifth.pdf', true, 'fifth.d2e'), readOnly: true },
        },
        { kind: 'drafted', draft: draftOf(6, 'sixth.pdf', false, 'sixth.d2e') },
      );
      for (let opened = 0; opened < 4; opened += 1) {
        await openDraft();
      }
      await saveAll();
      expect(dialog()?.textContent).toContain(i18n.t('draft.saveHistory.text'));
      expect(dialog()?.textContent).not.toContain(i18n.t('draft.saveHistory.titleSeveral'));
      await answer(i18n.t('app.save'));
    });

    // What is typed and not sent yet makes a draft one of those saved.
    it('names several where one is changed only by what is typed', async () => {
      await saveThose();
      toOpen.push(
        { kind: 'drafted', draft: draftOf(3, 'third.pdf', true, 'third.d2e') },
        {
          kind: 'drafted',
          draft: { ...draftOf(4, 'fourth.pdf', false, 'fourth.d2e'), slots: [SLOT] },
        },
      );
      await openDraft();
      await openDraft();
      const heading = [
        ...document.querySelectorAll<HTMLButtonElement>('button[aria-expanded]'),
      ].find((each) => each.closest('.draft__form-column') !== null && each.checkVisibility());
      if (document.querySelector('[data-field="1"] input[data-field-value]') === null) {
        heading?.click();
        await settled();
      }
      const field = document.querySelector<HTMLInputElement>(
        '[data-field="1"] input[data-field-value]',
      );
      if (field === null) {
        throw new Error('no field to type in');
      }
      await userEvent.fill(field, 'RE-2');
      await saveAll();
      await expect
        .poll(() => dialog()?.textContent)
        .toContain(i18n.t('draft.saveHistory.textSeveral'));
      await answer(i18n.t('app.save'));
    });

    it('keeps the answer where it is not to be asked again', async () => {
      await saveAll();
      await tickBox(i18n.t('draft.saveHistory.always'));
      await answer(i18n.t('app.save'));
      expect(done).toContain('history true');
      expect(settings.kept.historyInFile).toBe('always');
    });

    it('saves none where it is cancelled, and says nothing', async () => {
      await saveAll();
      await answer(i18n.t('draft.discard.cancel'));
      expect(done).toEqual(['save 1']);
      expect(bar()).not.toContain(i18n.t('app.saveAllNothing'));
      // Asked again the next time, ticked as at first.
      await saveAll();
      const boxes = [...document.querySelectorAll('dialog[open] [role="checkbox"]')];
      expect(boxes.map((box) => box.getAttribute('aria-checked'))).toEqual(['true', 'false']);
      await answer(i18n.t('draft.discard.cancel'));
    });
  });

  it('says it for a while, and a second time for the while anew', async () => {
    await openThree();
    // Only the timers of the notice are faked, once the drafts are open; the
    // real time that passes meanwhile is far less than half its while.
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'], shouldAdvanceTime: true });
    await saveAll();
    await expect.poll(bar).toContain(savedAllText());
    vi.advanceTimersByTime(SAVED_ALL_NOTICE_MS / 2);
    await saveAll();
    // The second says only what is left: the first draft is saved now.
    const left = skippedText();
    await expect.poll(bar).not.toContain(savedAllText());
    await expect.poll(() => announcer()?.textContent).toBe(left);
    // The first while is over; the second is not.
    vi.advanceTimersByTime(SAVED_ALL_NOTICE_MS / 2 + 1);
    await settled();
    expect(bar()).toContain(left);
    vi.advanceTimersByTime(SAVED_ALL_NOTICE_MS);
    await settled();
    expect(bar()).not.toContain(left);
  });
});

describe('the check of an e-invoice', () => {
  const WIDE = 1200;
  const SLIM = 480;
  const tree = (): HTMLElement | null => document.querySelector('[role="tree"]');
  const place = (): HTMLButtonElement | undefined =>
    [...document.querySelectorAll<HTMLButtonElement>('td button')].at(1);
  const seen = (element: Element | null | undefined): boolean =>
    element?.checkVisibility({ visibilityProperty: true }) === true;

  async function openCheck(width: number): Promise<void> {
    await page.viewport(width, 800);
    toOpen.push({ kind: 'checked', id: 2, check: checkOf('march.xml', 2) });
    await userEvent.keyboard('{Control>}{Shift>}o{/Shift}{/Control}');
    await settled();
  }

  beforeEach(() => {
    pagesOfCheck = TWO_PAGES;
  });

  afterEach(() => {
    settings.start(DEFAULT_SETTINGS);
  });

  it('stands beside its XML, and a finding leads there and back', async () => {
    await openCheck(WIDE);
    expect(tree()?.textContent).toContain('<Part1/>');
    // Both panes lie side by side, neither over the other.
    const panes = [...document.querySelectorAll('.check__pane, .document')].map((each) =>
      each.getBoundingClientRect(),
    );
    expect(panes).toHaveLength(2);
    expect(panes[0]?.right).toBeLessThanOrEqual(panes[1]?.left ?? 0);
    place()?.click();
    await settled();
    expect(done).toEqual(['place /Invoice[1]']);
    expect(document.activeElement).toBe(tree());
    expect(tree()?.querySelector('[aria-selected="true"]')?.textContent).toContain('<Part1/>');
    await userEvent.keyboard('{Escape}');
    await settled();
    expect(document.activeElement).toBe(place());
  });

  it('hides its XML by the key that hides the PDF of a draft', async () => {
    await openCheck(WIDE);
    await userEvent.keyboard('{Control>}b{/Control}');
    await settled();
    expect(tree()).toBeNull();
    await userEvent.keyboard('{Control>}b{/Control}');
    await settled();
    expect(seen(tree())).toBe(true);
  });

  describe('embedded in a PDF', () => {
    const locale = i18n.locale;
    afterEach(() => {
      i18n.locale = locale;
    });

    const pages = (): HTMLElement | null => document.querySelector('.pdf-view__scroller');
    const choice = (text: string): HTMLElement | undefined =>
      [...document.querySelectorAll<HTMLElement>('[role="radio"]')].find(
        (each) => each.textContent.trim() === text,
      );
    const both = (): HTMLElement | undefined => choice(i18n.t('check.document.both'));
    const chosen = (): string | undefined =>
      document.querySelector('[role="radio"][aria-checked="true"]')?.textContent.trim();
    const boxOf = (element: Element | null): DOMRect =>
      element?.getBoundingClientRect() ?? new DOMRect();

    /** A window with room for both views one below the other, and one with none. */
    const NARROW = 900;
    const HIGH = 800;
    const LOW = 420;

    async function openEmbedded(width: number, height = HIGH): Promise<void> {
      await page.viewport(width, height);
      const check = { ...checkOf('march.pdf', 2), embedded: true };
      toOpen.push({ kind: 'checked', id: 2, check });
      await userEvent.keyboard('{Control>}{Shift>}o{/Shift}{/Control}');
      await settled();
    }
    async function press(element: HTMLElement | undefined): Promise<void> {
      element?.click();
      await settled();
    }

    it('begins with its XML, and shows the pages in its place and back', async () => {
      await openEmbedded(WIDE);
      expect(chosen()).toBe(i18n.t('xml.title'));
      expect(pages()).toBeNull();
      await press(choice(i18n.t('draft.pdf.title')));
      expect(seen(pages())).toBe(true);
      expect(seen(tree())).toBe(false);
      await press(choice(i18n.t('xml.title')));
      expect(seen(tree())).toBe(true);
      expect(pages()).toBeNull();
    });

    it('splits both by the shape of the pane', async () => {
      // The pane beside the result is higher than wide.
      await openEmbedded(WIDE);
      await press(both());
      expect(boxOf(tree()).bottom).toBeLessThanOrEqual(boxOf(pages()).top);
      expect(boxOf(tree()).left).toBeCloseTo(boxOf(pages()).left, 0);
      expect(settings.shown.checkView).toBe('both');
      // Below the result it is wider than high.
      settings.show({ checkPlace: 'bottom' });
      await expect.poll(() => boxOf(tree()).right <= boxOf(pages()).left).toBe(true);
      expect(boxOf(pages()).right).toBeLessThanOrEqual(WIDE);
    });

    it('stands both as before within the margin, also once hidden or without room', async () => {
      const across = (): boolean => boxOf(tree()).right <= boxOf(pages()).left;
      const view = (): Element | null => document.querySelector('.split-views');
      settings.show({ checkView: 'both' });
      await openEmbedded(WIDE, 560);
      expect(across()).toBe(true);
      // Now a little wider than high: at first both would stand one below the
      // other.
      await page.viewport(WIDE, 740);
      await expect.poll(() => boxOf(view()).height).toBeGreaterThan(500);
      const ratio = boxOf(view()).width / boxOf(view()).height;
      expect(ratio).toBeGreaterThan(1);
      expect(ratio).toBeLessThan(1.2);
      await settled();
      expect(across()).toBe(true);
      await userEvent.keyboard('{Control>}b{/Control}');
      await settled();
      expect(view()).toBeNull();
      await userEvent.keyboard('{Control>}b{/Control}');
      await expect.poll(() => seen(pages())).toBe(true);
      expect(across()).toBe(true);
      // Without room for both, and with it again.
      await page.viewport(SLIM, 300);
      await expect.poll(() => seen(pages())).toBe(false);
      await page.viewport(WIDE, 740);
      await expect.poll(() => seen(pages())).toBe(true);
      expect(across()).toBe(true);
    });

    it('keeps where the line between both was set, for each way of its own', async () => {
      settings.show({ checkView: 'both', checkSplitHeightShare: 700, checkSplitWidthShare: 600 });
      await openEmbedded(WIDE);
      const line = document.querySelector('.split-views [role="separator"]');
      expect(boxOf(tree()).height).toBeGreaterThan(boxOf(pages()).height);
      line?.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
      await settled();
      expect(settings.shown.checkSplitHeightShare).toBe(DEFAULT_SETTINGS.checkSplitHeightShare);
      expect(settings.shown.checkSplitWidthShare).toBe(600);
    });

    it('keeps the choice of both where they do not fit, and says why it waits', async () => {
      // Room for both only one below the other, and then for neither way.
      await openEmbedded(NARROW);
      await press(both());
      await page.viewport(NARROW, LOW);
      await expect.poll(() => both()?.getAttribute('aria-disabled')).toBe('true');
      expect(chosen()).toBe(i18n.t('xml.title'));
      expect(document.body.textContent).toContain(i18n.t('check.document.bothNoRoom'));
      await press(both());
      expect(pages()).toBeNull();
      await page.viewport(NARROW, HIGH);
      await expect.poll(chosen).toBe(i18n.t('check.document.both'));
      expect(seen(pages())).toBe(true);
    });

    it.each([
      ['the pages', () => pages()],
      ['the switch', () => both()],
      [
        'the line between',
        () => document.querySelector<HTMLElement>('.split-views [role="separator"]'),
      ],
    ] as const)('keeps the focus in the document where %s had it', async (_, held) => {
      settings.show({ checkView: 'both' });
      await openEmbedded(NARROW);
      held()?.focus();
      expect(document.activeElement).toBe(held());
      await page.viewport(NARROW, LOW);
      await expect.poll(() => both()?.getAttribute('aria-disabled')).toBe('true');
      await settled();
      expect(document.activeElement).not.toBe(document.body);
      expect(document.activeElement?.closest('.document, .split-views')).not.toBeNull();
      expect(document.activeElement?.closest('[inert]')).toBeNull();
    });

    it.each(['en', 'de'] as const)(
      'has room for its switch at the least width (%s)',
      async (language) => {
        i18n.locale = language;
        settings.show({ checkWidthShare: 100 });
        await openEmbedded(WIDE);
        await press(place());
        const head = document.querySelector('.document .pane-title');
        const back = document.querySelector(`.document [aria-label="${i18n.t('check.xml.back')}"]`);
        expect(back).not.toBeNull();
        expect(boxOf(both() ?? null).right).toBeLessThanOrEqual(boxOf(back).left);
        expect(head?.scrollWidth).toBeLessThanOrEqual(head?.clientWidth ?? 0);
      },
    );

    it('leads a finding to the XML, in place of the pages seen alone', async () => {
      settings.show({ checkView: 'pdf' });
      await openEmbedded(WIDE);
      expect(seen(pages())).toBe(true);
      await press(place());
      expect(document.activeElement).toBe(tree());
      expect(chosen()).toBe(i18n.t('xml.title'));
      // It was not chosen, so the next check begins as before.
      expect(settings.shown.checkView).toBe('pdf');
    });

    it('goes back to the finding from the pages too', async () => {
      settings.show({ checkView: 'both' });
      await openEmbedded(WIDE);
      await press(place());
      expect(chosen()).toBe(i18n.t('check.document.both'));
      pages()?.focus();
      await userEvent.keyboard('{Escape}');
      await settled();
      expect(document.activeElement).toBe(place());
    });

    it('searches the view with the focus, else the XML', async () => {
      const field = (): string | null | undefined =>
        document.activeElement?.closest('.pdf-view, .xml-view')?.className.split(' ')[0];
      settings.show({ checkView: 'both' });
      await openEmbedded(WIDE);
      place()?.focus();
      await userEvent.keyboard('{Control>}f{/Control}');
      await settled();
      expect(field()).toBe('xml-view');
      pages()?.focus();
      await userEvent.keyboard('{Control>}f{/Control}');
      await settled();
      expect(field()).toBe('pdf-view');
    });

    it('says where the pages cannot be shown, the XML stays', async () => {
      pagesOfCheck = null;
      settings.show({ checkView: 'both' });
      await openEmbedded(WIDE);
      expect(document.body.textContent).toContain(i18n.t('draft.pdf.undrawable'));
      expect(seen(tree())).toBe(true);
    });
  });

  it('has no choice of views without a PDF', async () => {
    settings.show({ checkView: 'pdf' });
    await openCheck(WIDE);
    expect(document.querySelector('.document [role="radiogroup"]')).toBeNull();
    expect(seen(tree())).toBe(true);
  });

  it('changes between the two in a narrow window, there and back', async () => {
    await openCheck(SLIM);
    expect(seen(tree())).toBe(false);
    place()?.click();
    await settled();
    expect(seen(tree())).toBe(true);
    expect(seen(place())).toBe(false);
    await userEvent.keyboard('{Escape}');
    await settled();
    expect(seen(place())).toBe(true);
    expect(document.activeElement).toBe(place());
  });
});

describe('a PDF that holds an e-invoice', () => {
  const holding = (scan = false): DraftOutcome => ({
    kind: 'holdsInvoice',
    asked: 7,
    name: 'march.pdf',
    invoiceRefused: null,
    pagesRefused: scan ? { reason: 'noText' } : null,
  });
  const press = async (label: string): Promise<void> => {
    const button = [...document.querySelectorAll<HTMLButtonElement>('dialog[open] button')].find(
      (each) => each.textContent.includes(label),
    );
    expect(button, label).toBeDefined();
    button?.click();
    await settled();
  };

  /** The draft made of the e-invoice of that PDF, which holds all of it. */
  const ofInvoice = (id: number): InvoiceDraft => ({
    ...draftOf(id, 'march.pdf', false),
    madeFromInvoice: {
      attachments: [],
      documentFiles: [],
      others: 0,
      specification: null,
      test: false,
      groupingLines: [],
    },
  });

  it('is checked where the user wants that', async () => {
    toOpen.push(holding(), {
      kind: 'checked',
      id: 2,
      check: { ...checkOf('march.pdf', 0), embedded: true },
    });
    await openDraft();
    expect(dialog()?.textContent).toContain('march.pdf');
    await press(i18n.t('app.check'));
    expect(done).toEqual(['check_asked 7']);
    expect(dialog()).toBeNull();
    expect(document.body.textContent).toContain(i18n.t('check.verdict.embedded'));
  });

  it('becomes a draft where the user wants that, and nothing where it is cancelled', async () => {
    toOpen.push(holding(), { kind: 'drafted', draft: draftOf(3, 'march.pdf', false) });
    await openDraft();
    await press(i18n.t('embedded.invoice'));
    expect(done).toEqual(['draft_asked 7 invoice']);
    expect(dialog()).toBeNull();
    toOpen.push(holding());
    await openDraft();
    await press(i18n.t('embedded.cancel'));
    expect(done).toEqual(['draft_asked 7 invoice', 'draft_asked 7 cancel']);
  });

  it('is asked about on where a way was refused, until another is gone', async () => {
    toOpen.push(
      holding(),
      { kind: 'refused', refusal: { reason: 'invoiceTooLarge' } },
      { kind: 'drafted', draft: draftOf(3, 'march.pdf', false) },
    );
    await openDraft();
    await press(i18n.t('embedded.invoice'));
    expect(dialog()?.querySelector('[role="alert"]')?.textContent).toBe(
      i18n.t('draft.refusal.invoiceTooLarge'),
    );
    await press(i18n.t('embedded.pages'));
    expect(done).toEqual(['draft_asked 7 invoice', 'draft_asked 7 pages']);
    expect(dialog()).toBeNull();
  });

  it('becomes a draft from its check, which stays open and says why not', async () => {
    toOpen.push(
      holding(),
      { kind: 'checked', id: 2, check: { ...checkOf('march.pdf', 0), embedded: true } },
      { kind: 'refused', refusal: { reason: 'invoiceTooLarge' } },
      { kind: 'drafted', draft: ofInvoice(3) },
      { kind: 'open', id: 3, version: 'checkEarlier' },
    );
    await openDraft();
    await press(i18n.t('app.check'));
    const draft = (): HTMLButtonElement | undefined =>
      [...document.querySelectorAll<HTMLButtonElement>('.result button')].find(
        (each) => each.textContent.trim() === i18n.t('check.draft'),
      );
    draft()?.click();
    await settled();
    expect(document.querySelector('.result [role="alert"]')?.textContent).toBe(
      i18n.t('draft.refusal.invoiceTooLarge'),
    );
    draft()?.click();
    await settled();
    // The tab of the check gave way with the focus in it.
    expect(document.activeElement).toBe(document.querySelector('main'));
    // Of one name, each says what it is.
    const check = tabNamed(i18n.t('app.tab.check', { name: 'march.pdf' }));
    tabNamed(i18n.t('app.tab.draftOfInvoice', { name: 'march.pdf' }));
    check.click();
    await settled();
    draft()?.click();
    await settled();
    expect(done).toEqual([
      'check_asked 7',
      'draft_checked 2',
      'draft_checked 2',
      'draft_checked 2',
    ]);
    // The note is of the draft shown, and goes with it.
    const note = i18n.t('draft.version.checkEarlier');
    expect(document.body.textContent).toContain(note);
    await userEvent.keyboard('{Control>}{Tab}{/Control}');
    await settled();
    expect(document.body.textContent).not.toContain(note);
  });

  it('leaves the focus in the work once its way is gone, asked from the start page', async () => {
    toOpen.push(holding(), { kind: 'drafted', draft: ofInvoice(3) });
    await openDraft();
    await press(i18n.t('embedded.invoice'));
    expect(dialog()).toBeNull();
    expect(document.activeElement).toBe(document.querySelector('main'));
  });

  it('says nothing of what was left out of pages it did not read', async () => {
    const draft = ofInvoice(3);
    const notes = { unreadable: 0, offAxis: 12, copied: 0 };
    draft.pages = [{ width: 595, height: 842, notes }];
    toOpen.push(holding(), { kind: 'drafted', draft });
    await openDraft();
    await press(i18n.t('embedded.invoice'));
    expect(document.body.textContent).not.toContain(
      i18n.t('draft.note.offAxis', { page: 1, count: 12 }),
    );
  });

  /** Opens the draft of the e-invoice of that PDF, and shows what is beside it. */
  async function openOriginal(change: Partial<InvoiceDraft> = {}): Promise<void> {
    toOpen.push(holding(), { kind: 'drafted', draft: { ...ofInvoice(3), ...change } });
    await openDraft();
    await press(i18n.t('embedded.invoice'));
  }
  const buttonOf = (label: string): HTMLButtonElement | undefined =>
    [...document.querySelectorAll<HTMLButtonElement>('button')].find(
      (each) => each.textContent.trim() === label,
    );
  const shownTree = (): HTMLElement | null =>
    document.querySelector('[role="tabpanel"]:not([inert]) .document [role="tree"]');

  it('has its XML beside its draft without a PDF, and no marks to show', async () => {
    await openOriginal({ pdf: 'none' });
    expect(shownTree()).not.toBeNull();
    [...document.querySelectorAll<HTMLElement>('[role="tab"]')]
      .find((each) => each.textContent.trim() === i18n.t('app.tabView'))
      ?.click();
    await settled();
    const beside = buttonOf(i18n.t('check.document.title'));
    expect(beside?.disabled).toBe(false);
    expect(buttonOf(i18n.t('app.markFill'))?.disabled).toBe(true);
    expect(buttonOf(i18n.t('app.markFrame'))?.disabled).toBe(true);
    beside?.click();
    await settled();
    expect(shownTree()).toBeNull();
  });

  it('is searched beside its draft where the pointer is on it, else the form', async () => {
    const page = { width: 595, height: 842, notes: { unreadable: 0, offAxis: 0, copied: 0 } };
    settings.show({ draftView: 'xml' });
    await openOriginal({ pages: [page], slots: [SLOT] });
    // The focus is in neither, the pointer on the XML.
    const tree = shownTree();
    expect(tree).not.toBeNull();
    await userEvent.hover(tree ?? document.body);
    await userEvent.keyboard('{Control>}f{/Control}');
    await settled();
    const inOriginal = (): boolean =>
      document.querySelector('.document')?.contains(document.activeElement) === true;
    expect(inOriginal()).toBe(true);
    // The pointer still on the XML, the focus in the form: that is searched.
    document.querySelector<HTMLElement>('.draft__form button, .draft__form input')?.focus();
    await userEvent.keyboard('{Control>}f{/Control}');
    await settled();
    expect(inOriginal()).toBe(false);
    expect(document.querySelector('.draft__form-column')?.contains(document.activeElement)).toBe(
      true,
    );
  });

  it('cuts its title short before its tools lie over each other', async () => {
    settings.show({ draftView: 'xml', pdfPlace: 'right', pdfWidthShare: 1 });
    untaken = { listed: [{ place: '/Invoice[1]/ID[1]', text: 'x', missing: null }], more: 0 };
    const source = { ...ofInvoice(3).madeFromInvoice, others: 1 } as InvoiceSourceView;
    await openOriginal({ madeFromInvoice: source });
    buttonOf(i18n.t('draft.source.details'))?.click();
    await settled();
    const row = document.querySelector<HTMLElement>('dialog[open] table button');
    expect(row, 'the place of the row').not.toBeNull();
    row?.click();
    await settled();
    const box = (selector: string): DOMRect | undefined =>
      document.querySelector(`.document ${selector}`)?.getBoundingClientRect();
    const [name, views, tools] = [
      box('.pane-title__name'),
      box('.pane-title__middle > *'),
      box('.pane-title__tools'),
    ];
    expect(
      document.querySelector(`[aria-label="${i18n.t('draft.document.back')}"]`),
    ).not.toBeNull();
    expect(name?.right ?? Infinity).toBeLessThanOrEqual(views?.left ?? 0);
    expect(views?.right ?? Infinity).toBeLessThanOrEqual(tools?.left ?? 0);
  });

  // A field whose value the e-invoice states, one typed by the user, and one in
  // a row of its own.
  const statedSlot = (number: number, part: Partial<DraftSlot> = {}): DraftSlot => {
    const term = { identifier: `BT-${String(number)}`, dataType: 'text' } as const;
    return {
      ...SLOT,
      number,
      term,
      entries: [
        {
          number,
          term,
          within: [],
          text: `value ${String(number)}`,
          scheme: null,
          origin: 'invoice',
          location: null,
          stated: true,
        },
      ],
      ...part,
    };
  };
  const SELLER_ROW = { group: 4, groupIdentifier: 'BG-4', index: null, id: null };
  const fieldOf = (number: number): HTMLElement => {
    const field = [...document.querySelectorAll<HTMLElement>('.draft__form .field')].find(
      (each) => each.querySelector('.field__identifier')?.textContent === `BT-${String(number)}`,
    );
    if (field === undefined) {
      throw new Error(`no field of BT-${String(number)}`);
    }
    return field;
  };
  const controlIn = (number: number): HTMLElement =>
    fieldOf(number).querySelector<HTMLElement>('input, textarea') ?? document.body;
  const showIn = (number: number): HTMLElement | null =>
    fieldOf(number).querySelector(
      `button[aria-label="${i18n.t('check.xml.showPlace', { place: `BT-${String(number)} ${i18n.termName(`BT-${String(number)}`)}` })}"]`,
    );

  it('is led to from a field by F4, a text typed there taken first, and back', async () => {
    settings.show({ draftView: 'xml' });
    await openOriginal({ slots: [statedSlot(1)] });
    await unfold();
    await userEvent.click(controlIn(1));
    await userEvent.keyboard('7{F4}');
    await settled();
    expect(done).toContain('stated 1 0');
    expect(done).toContain(`place ${STATED_AT}`);
    expect(calls).toContain(SET_DRAFT_VALUE_COMMAND);
    expect(document.activeElement).toBe(shownTree());
    await userEvent.keyboard('{Escape}');
    await settled();
    expect(fieldOf(1).contains(document.activeElement)).toBe(true);
  });

  it('leaves a search of the form as it was on the way back to a field it shows', async () => {
    settings.show({ draftView: 'xml' });
    await openOriginal({ slots: [statedSlot(1)] });
    await unfold();
    await userEvent.click(controlIn(1));
    await userEvent.keyboard('{Control>}f{/Control}');
    await settled();
    await userEvent.keyboard(i18n.termName('BT-1'));
    await settled();
    const searched = document.activeElement;
    expect(searched instanceof HTMLInputElement ? searched.value : '').toBe(i18n.termName('BT-1'));
    showIn(1)?.click();
    await settled();
    await userEvent.keyboard('{Escape}');
    await settled();
    expect(fieldOf(1).contains(document.activeElement)).toBe(true);
    expect(searched instanceof HTMLInputElement ? searched.value : '').toBe(i18n.termName('BT-1'));
  });

  it('gives way to the form on the way back in a narrow window', async () => {
    settings.show({ draftView: 'xml' });
    // Without room for the form and the XML beside each other.
    const NARROW = 700;
    await page.viewport(NARROW, WINDOW_HEIGHT);
    await openOriginal({ slots: [statedSlot(1)] });
    await unfold();
    await userEvent.click(controlIn(1));
    await userEvent.keyboard('{F4}');
    await settled();
    expect(document.activeElement).toBe(shownTree());
    const shown = (): boolean => controlIn(1).closest('.dock__pane--folded') === null;
    expect(shown(), 'the form beside the XML').toBe(false);
    await userEvent.keyboard('{Escape}');
    await settled();
    expect(fieldOf(1).contains(document.activeElement)).toBe(true);
    expect(shown()).toBe(true);
  });

  // A field whose value the second page shows otherwise, near its end or where
  // it is said.
  const differing = (top = 700): DraftSlot =>
    statedSlot(1, {
      pageDifference: {
        stated: 'value 1',
        printed: 'printed 1',
        location: { page: 1, left: 72, top, right: 160, bottom: top + 12 },
      },
    });
  const SHEET = { width: 595, height: 842, notes: { unreadable: 0, offAxis: 0, copied: 0 } };
  const showOnPage = (): HTMLElement | null =>
    fieldOf(1).querySelector(
      `button[aria-label="${i18n.t('draft.pageDifference.showPlace', { place: `BT-1 ${i18n.termName('BT-1')}` })}"]`,
    );
  const noteText = (): string | undefined =>
    fieldOf(1).querySelector('.field__notes .note--notice')?.textContent.trim();
  const frame = (): HTMLElement | null =>
    document.querySelector('[role="tabpanel"]:not([inert]) .document .pdf-view__mark--focused');
  /** Whether the frame is in sight in the view that has the focus. */
  const frameSeen = (): boolean => {
    const mark = frame()?.getBoundingClientRect();
    const view = document.activeElement;
    if (mark === undefined || view?.contains(frame()) !== true) {
      return false;
    }
    const sight = view.getBoundingClientRect();
    return mark.top >= sight.top && mark.bottom <= sight.bottom && mark.height > 0;
  };

  it.each(['xml', 'pdf', 'both'] as const)(
    'shows what a page has otherwise, framed there, and leads back (%s first)',
    async (draftView) => {
      // The frame is shown though the one of the field in use is not.
      settings.show({ draftView, markFrameShown: false });
      await openOriginal({ pages: [SHEET, SHEET], slots: [differing()] });
      await unfold();
      expect(noteText()).toBe(
        i18n.t('draft.pageDifference.onPage', {
          page: 2,
          printed: 'printed 1',
          stated: 'value 1',
        }),
      );
      expect(frame()).toBeNull();
      showOnPage()?.click();
      await settled();
      await expect.poll(frameSeen).toBe(true);
      expect(settings.shown.draftView, 'the view chosen').toBe(draftView);
      // Scrolled away and asked for once more, it comes back into sight.
      document.activeElement?.scrollTo({ top: 0 });
      await expect.poll(frameSeen).toBe(false);
      // A window of another size does not bring it back by itself.
      await page.viewport(WINDOW_WIDTH - 60, WINDOW_HEIGHT);
      await settled();
      expect(frameSeen()).toBe(false);
      showOnPage()?.click();
      await settled();
      await expect.poll(frameSeen).toBe(true);
      await userEvent.keyboard('{Escape}');
      await settled();
      expect(fieldOf(1).contains(document.activeElement)).toBe(true);
      expect(frame()).toBeNull();
    },
  );

  it('scrolls to a place near the top of a later page in a view just put up', async () => {
    settings.show({ draftView: 'xml' });
    await openOriginal({ pages: [SHEET, SHEET, SHEET], slots: [differing(40)] });
    await unfold();
    showOnPage()?.click();
    await settled();
    await expect.poll(frameSeen).toBe(true);
  });

  it('shows the pages where both views were chosen and have no room', async () => {
    const LOW = 420;
    settings.show({ draftView: 'both', pdfPlace: 'right', pdfWidthShare: 1 });
    await page.viewport(1000, LOW);
    await openOriginal({ pages: [SHEET, SHEET], slots: [differing()] });
    await unfold();
    expect(frame()).toBeNull();
    expect(shownTree()?.closest('[inert]') ?? null, 'the XML alone').toBeNull();
    showOnPage()?.click();
    await settled();
    await expect.poll(frameSeen).toBe(true);
  });

  it('opens the original where it is hidden to show a place on its pages', async () => {
    settings.show({ draftView: 'xml' });
    await openOriginal({ pages: [SHEET, SHEET], slots: [differing()] });
    await unfold();
    [...document.querySelectorAll<HTMLElement>('[role="tab"]')]
      .find((each) => each.textContent.trim() === i18n.t('app.tabView'))
      ?.click();
    await settled();
    buttonOf(i18n.t('check.document.title'))?.click();
    await settled();
    expect(document.querySelector('.document')).toBeNull();
    showOnPage()?.click();
    await settled();
    await expect.poll(frameSeen).toBe(true);
  });

  it('names the page alone where the pages cannot be shown', async () => {
    await openOriginal({ pdf: 'undrawable', pages: [SHEET, SHEET], slots: [differing()] });
    await unfold();
    expect(noteText()).toContain('printed 1');
    expect(showOnPage()).toBeNull();
  });

  it('keeps the button beside its text, and lists the field in the status bar', async () => {
    settings.show({ draftView: 'xml' });
    await openOriginal({ pages: [SHEET, SHEET], slots: [differing()] });
    await unfold();
    const box = (element: Element | null | undefined): DOMRect | undefined =>
      element?.getBoundingClientRect();
    const field = box(fieldOf(1));
    const text = box(fieldOf(1).querySelector('.field__notes .note--notice'));
    const button = box(showOnPage());
    expect(button?.left ?? 0).toBeGreaterThanOrEqual(text?.right ?? Infinity);
    expect(button?.right ?? Infinity).toBeLessThanOrEqual(field?.right ?? 0);
    expect(button?.top ?? Infinity).toBeLessThan(text?.bottom ?? 0);
    const label = i18n.t('draft.pageDifference.countOne');
    expect(buttonOf(label)).toBeDefined();
    settings.show({ differencesShown: false });
    await settled();
    expect(buttonOf(label)).toBeUndefined();
    expect(noteText()).toBeUndefined();
  });

  it('is led to by a quiet button that stands level with the others', async () => {
    settings.show({ draftView: 'xml' });
    const changed = statedSlot(1);
    const typed = changed.entries.map((entry) => ({
      ...entry,
      origin: 'user' as const,
      stated: false,
    }));
    await openOriginal({
      slots: [
        { ...changed, entries: typed, read: changed.entries },
        statedSlot(2, { entries: typed }),
      ],
    });
    await unfold();
    const show = showIn(1);
    const buttons = [...fieldOf(1).querySelectorAll<HTMLElement>('.draft__actions button')];
    // To look, to bring back, to delete.
    expect(buttons).toHaveLength(3);
    expect(buttons[0]).toBe(show);
    const [first, ...others] = buttons.map((each) => each.getBoundingClientRect());
    for (const other of others) {
      expect(other.top).toBeCloseTo(first?.top ?? 0, 0);
      expect(other.height).toBeCloseTo(first?.height ?? 0, 0);
    }
    expect(show === null ? '' : getComputedStyle(show).backgroundColor).toBe('rgba(0, 0, 0, 0)');
    expect(showIn(2)).toBeNull();
    // Nothing moves as the pointer comes to it.
    const before = controlIn(1).getBoundingClientRect().width;
    await userEvent.hover(show ?? document.body);
    expect(controlIn(1).getBoundingClientRect().width).toBe(before);
  });

  it('leads back to a field in a row folded meanwhile, and to one a filter hides', async () => {
    settings.show({ draftView: 'xml' });
    const inRow = statedSlot(27, { path: [SELLER_ROW] });
    await openOriginal({ slots: [statedSlot(1, { problems: ['blank'] }), inRow] });
    const row = (): HTMLElement | null =>
      [...document.querySelectorAll<HTMLElement>('[data-row]')].find((each) =>
        each.textContent.includes(i18n.groupName('BG-4')),
      ) ?? null;
    const isOpen = (): boolean => row()?.getAttribute('aria-expanded') === 'true';
    if (!isOpen()) {
      row()?.click();
      await settled();
    }
    showIn(27)?.click();
    await settled();
    row()?.click();
    await settled();
    expect(isOpen()).toBe(false);
    shownTree()?.focus();
    await userEvent.keyboard('{Escape}');
    await settled();
    expect(fieldOf(27).contains(document.activeElement)).toBe(true);

    showIn(27)?.click();
    await settled();
    await userEvent.keyboard('{Control>}{Shift>}l{/Shift}{/Control}');
    await settled();
    [...document.querySelectorAll<HTMLElement>('[role^="menuitem"]')]
      .find((each) => each.textContent.includes(i18n.t('draft.filter.problems')))
      ?.click();
    await userEvent.keyboard('{Escape}');
    await settled();
    expect(document.querySelector('.draft__form')?.textContent).not.toContain('BT-27');
    shownTree()?.focus();
    await userEvent.keyboard('{Escape}');
    await settled();
    expect(fieldOf(27).contains(document.activeElement)).toBe(true);
  });

  it('has the focus on "Details" once the list led back to by its button is closed', async () => {
    settings.show({ draftView: 'xml' });
    untaken = { listed: [{ place: '/Invoice[1]/ID[1]', text: 'x', missing: null }], more: 0 };
    const source = { ...ofInvoice(3).madeFromInvoice, others: 1 } as InvoiceSourceView;
    await openOriginal({ madeFromInvoice: source });
    const details = buttonOf(i18n.t('draft.source.details'));
    details?.click();
    await settled();
    document.querySelector<HTMLElement>('dialog[open] table button')?.click();
    await settled();
    document.querySelector<HTMLElement>(`[aria-label="${i18n.t('draft.document.back')}"]`)?.focus();
    await userEvent.keyboard('{Enter}');
    await settled();
    expect(dialog()).not.toBeNull();
    await userEvent.keyboard('{Escape}');
    await settled();
    expect(dialog()).toBeNull();
    expect(document.activeElement).toBe(details);
  });

  it('keeps the view chosen beside a draft, through another tab and for the next one', async () => {
    settings.show({ draftView: 'pdf' });
    await openOriginal();
    expect(shownTree()).toBeNull();
    [...document.querySelectorAll<HTMLElement>('.document [role="radio"]')]
      .find((each) => each.textContent.trim() === i18n.t('xml.title'))
      ?.click();
    await settled();
    expect(shownTree()).not.toBeNull();
    expect(settings.shown.draftView).toBe('xml');
    toOpen.push({ kind: 'checked', id: 9, check: checkOf('other.xml', 0) });
    await userEvent.keyboard('{Control>}{Shift>}o{/Shift}{/Control}');
    await settled();
    await userEvent.keyboard('{Control>}{Tab}{/Control}');
    await settled();
    expect(shownTree()).not.toBeNull();
    // The next draft begins with it.
    toOpen.push({ kind: 'drafted', draft: { ...ofInvoice(4), fileName: 'april.pdf' } });
    await openDraft();
    expect(shownTree()).not.toBeNull();
  });

  it('is asked about as well where the program is started with it', async () => {
    startedWith = { kind: 'draft', outcome: holding(true) };
    try {
      if (component !== undefined) {
        await unmount(component);
      }
      component = mount(Page, { target });
      await settled();
      expect(dialog()?.textContent).toContain(i18n.t('embedded.noText'));
    } finally {
      startedWith = null;
    }
  });
});

describe('exporting the e-invoice', () => {
  function there<Kind extends Element>(found: Kind | null | undefined): Kind {
    if (found === null || found === undefined) {
      throw new Error('not in the dialog');
    }
    return found;
  }
  const inDialog = (label: string): HTMLButtonElement =>
    there(
      [...document.querySelectorAll<HTMLButtonElement>('dialog[open] button')].find(
        (each) => each.textContent.trim() === label,
      ),
    );
  const tickBox = (): Element => there(document.querySelector('dialog[open] [role="checkbox"]'));
  const exportButton = (): HTMLButtonElement | undefined =>
    [...document.querySelectorAll<HTMLButtonElement>('button')].find(
      (each) => each.textContent.trim() === i18n.t('app.export'),
    );

  afterEach(() => {
    settings.start(DEFAULT_SETTINGS);
  });

  it('rests until the draft becomes an invoice', async () => {
    toOpen.push({ kind: 'drafted', draft: draftOf(1, 'first.pdf', false) });
    await openDraft();
    expect(exportButton()?.getAttribute('aria-disabled') ?? exportButton()?.disabled).toBeTruthy();
    await userEvent.keyboard('{Control>}e{/Control}');
    await settled();
    expect(dialog()).toBeNull();
  });

  it('goes from the key over the notice to the file, and shows its folder', async () => {
    toOpen.push({
      kind: 'drafted',
      draft: { ...draftOf(1, 'first.pdf', true), conversion: 'complete' },
    });
    await openDraft();
    await userEvent.keyboard('{Control>}e{/Control}');
    await settled();
    expect(dialog()?.textContent).toContain(i18n.t('export.notice.title'));
    await userEvent.click(tickBox());
    await userEvent.click(inDialog(i18n.t('export.notice.continue')));
    await settled();
    // Nothing of the dialog reaches out of it.
    const box = dialog()?.getBoundingClientRect();
    expect(dialog()?.textContent).toContain(i18n.t('export.title'));
    for (const part of dialog()?.querySelectorAll('button, [role="radio"], label') ?? []) {
      expect(part.getBoundingClientRect().right).toBeLessThanOrEqual(box?.right ?? 0);
    }
    await userEvent.click(tickBox());
    await userEvent.click(inDialog(i18n.t('app.export')));
    await settled();
    expect(done).toEqual(['export 1 at 0 ubl']);
    expect(dialog()).toBeNull();
    const reveal = [...document.querySelectorAll<HTMLButtonElement>('button')].find(
      (each) => each.textContent.trim() === i18n.t('app.reveal'),
    );
    expect(document.body.textContent).toContain(i18n.t('export.done', { name: 'first.xml' }));
    reveal?.click();
    await settled();
    expect(done).toEqual(['export 1 at 0 ubl', 'folder shown']);
  });
});

describe('the window as it starts', () => {
  it('lets go of what the core holds before it opens anything', () => {
    const release = calls.indexOf(RELEASE_DOCUMENTS_COMMAND);
    expect(release).toBeGreaterThanOrEqual(0);
    expect(release).toBeLessThan(calls.indexOf(OPEN_START_FILE_COMMAND));
  });
});

describe('the rows of the form', () => {
  const step = (group: number): GroupStep => ({
    group,
    groupIdentifier: `BG-${String(group)}`,
    index: null,
    id: null,
  });
  const place = (number: number, path: GroupStep[], text: string): DraftSlot => ({
    ...SLOT,
    number,
    term: { identifier: `BT-${String(number)}`, dataType: 'text' },
    path,
    entries:
      text === ''
        ? []
        : [
            {
              number,
              term: null,
              within: [],
              text,
              scheme: null,
              origin: 'rule',
              location: null,
              stated: false,
            },
          ],
    ...(text === '' ? { problems: ['missing' as const], requirement: 'required' as const } : {}),
  });
  const SLOTS = [
    place(1, [], 'RE-1'),
    place(27, [step(4)], 'Muster GmbH'),
    place(37, [step(4), step(5)], 'Berlin'),
    place(44, [step(7)], ''),
  ];
  const rows = (): HTMLElement[] => [...document.querySelectorAll<HTMLElement>('[data-row]')];

  it('close up to each other, as high as each other, each within the one before it', async () => {
    await page.viewport(WIDE_WINDOW_WIDTH, WINDOW_HEIGHT);
    toOpen.push({ kind: 'drafted', draft: { ...draftOf(1, 'first.pdf', false), slots: SLOTS } });
    await openDraft(false);
    const boxes = rows().map((row) => row.getBoundingClientRect());
    expect(boxes).toHaveLength(3);
    for (const [at, box] of boxes.slice(1).entries()) {
      expect(Math.abs(box.top - (boxes[at]?.bottom ?? 0))).toBeLessThanOrEqual(SUBPIXEL);
      expect(Math.abs(box.height - (boxes[0]?.height ?? 0))).toBeLessThanOrEqual(SUBPIXEL);
    }
  });

  it('keep the button at their end within their height', async () => {
    await page.viewport(WIDE_WINDOW_WIDTH, WINDOW_HEIGHT);
    const line = (index: number): DraftSlot =>
      place(153, [{ ...step(25), index, id: index }], `Item ${String(index)}`);
    toOpen.push({
      kind: 'drafted',
      draft: { ...draftOf(1, 'first.pdf', false), slots: [line(0), line(1)] },
    });
    await openDraft(false);
    const buttons = [...document.querySelectorAll<HTMLElement>('[data-row-menu] button')];
    expect(buttons.length).toBeGreaterThan(0);
    for (const button of buttons) {
      const row = button.closest('.control-row-head')?.getBoundingClientRect();
      const box = button.getBoundingClientRect();
      expect(box.top).toBeGreaterThan(row?.top ?? 0);
      expect(box.bottom).toBeLessThan(row?.bottom ?? 0);
    }
  });

  // Only the protocol of Chromium lets a test force the colours.
  it.runIf(server.browser === 'chromium')(
    'show the focus of the keyboard where the system sets the colours',
    async () => {
      const forced = (value: string): Promise<unknown> =>
        cdp().send('Emulation.setEmulatedMedia', { features: [{ name: 'forced-colors', value }] });
      await page.viewport(WIDE_WINDOW_WIDTH, WINDOW_HEIGHT);
      toOpen.push({ kind: 'drafted', draft: { ...draftOf(1, 'first.pdf', false), slots: SLOTS } });
      await openDraft(false);
      try {
        await forced('active');
        expect(window.matchMedia('(forced-colors: active)').matches).toBe(true);
        rows()[0]?.focus();
        await userEvent.keyboard('{ArrowDown}');
        const line = (at: number): string => {
          const head = rows()[at]?.closest('.control-row-head');
          return head === null || head === undefined ? '' : getComputedStyle(head).outlineStyle;
        };
        expect([line(0), line(1)]).toEqual(['none', 'solid']);
      } finally {
        await forced('none');
      }
    },
  );

  it('are gone through by the keys, into a field and back to its row', async () => {
    await page.viewport(WIDE_WINDOW_WIDTH, WINDOW_HEIGHT);
    toOpen.push({ kind: 'drafted', draft: { ...draftOf(1, 'first.pdf', false), slots: SLOTS } });
    await openDraft(false);
    const [invoice, seller] = rows();
    invoice?.focus();
    await userEvent.keyboard('{ArrowDown}');
    expect(document.activeElement).toBe(seller);
    await userEvent.keyboard('{ArrowRight}');
    await settled();
    expect(seller?.getAttribute('aria-expanded')).toBe('true');
    await userEvent.keyboard('{Enter}');
    await settled();
    expect(document.activeElement instanceof HTMLInputElement).toBe(true);
    await userEvent.keyboard('X{Escape}');
    // What was typed is given up first; the focus stays in the field.
    expect(document.activeElement instanceof HTMLInputElement).toBe(true);
    await userEvent.keyboard('{Escape}');
    expect(document.activeElement).toBe(seller);
    await userEvent.keyboard('{ArrowLeft}');
    await settled();
    expect(seller?.getAttribute('aria-expanded')).toBe('false');
  });

  it('name a missing value, and cut the values short before it in little room', async () => {
    await page.viewport(WIDE_WINDOW_WIDTH, WINDOW_HEIGHT);
    toOpen.push({
      kind: 'drafted',
      draft: {
        ...draftOf(1, 'first.pdf', false),
        slots: [
          place(27, [step(4)], 'A name that goes on and on '.repeat(9)),
          place(31, [step(4)], ''),
        ],
      },
    });
    await openDraft(false);
    const values = found('.row-section__values');
    const missing = found('.row-section__missing');
    const row = missing.closest('.control-row')?.getBoundingClientRect();
    expect(values.scrollWidth).toBeGreaterThan(values.clientWidth);
    expect(missing.getBoundingClientRect().right).toBeLessThanOrEqual(row?.right ?? 0);
    expect(missing.getBoundingClientRect().width).toBeGreaterThan(40);
    // A heading is bold by itself: what the row says beside its name is not.
    const regular = getComputedStyle(document.body).fontWeight;
    expect([values, missing].map((each) => getComputedStyle(each).fontWeight)).toEqual([
      regular,
      regular,
    ]);
  });
});

describe('the menu "Add" of the ribbon', () => {
  it('leads under the pointer through the lines to a field of one of them', async () => {
    await page.viewport(WINDOW_WIDTH, WINDOW_HEIGHT);
    const line = (index: number): DraftSlot => ({
      ...SLOT,
      number: 131,
      term: { identifier: 'BT-131', dataType: 'amount' },
      within: [{ groupIdentifier: 'BG-25', occurrence: { group: 25, index, id: index } }],
      path: [{ group: 25, groupIdentifier: 'BG-25', index, id: index }],
    });
    toOpen.push({
      kind: 'drafted',
      draft: { ...draftOf(1, 'first.pdf', false), slots: [SLOT, line(0), line(1)] },
    });
    await openDraft();
    await userEvent.keyboard('{Insert}');
    await settled();
    const named = (level: number, text: string): HTMLElement => {
      const entry = [
        ...document.querySelectorAll<HTMLElement>(`[data-menu-level="${String(level)}"]`),
      ].find((each) => each.querySelector('.menu__label')?.textContent === text);
      if (entry === undefined) {
        throw new Error(`no entry ${text}`);
      }
      return entry;
    };
    const lines = i18n.groupName('BG-25');
    const second = i18n.t('draft.section.counted', { group: lines, number: 2 });
    const open = async (entry: HTMLElement): Promise<void> => {
      await userEvent.hover(entry);
      await vi.waitFor(() => {
        expect(entry.getAttribute('aria-expanded')).toBe('true');
      });
      await settled();
    };
    await open(named(0, lines));
    await open(named(1, second));

    // The menu and both submenus stand side by side, also with the long names
    // of the standard, each beside the entry it belongs to.
    const lists = [...document.querySelectorAll<HTMLElement>('.overlay--beside')].map((each) =>
      each.getBoundingClientRect(),
    );
    const anchors = [named(0, lines), named(1, second)].map((each) => each.getBoundingClientRect());
    // On the side of the entry with more room, so on either.
    for (const [at, list] of lists.entries()) {
      const anchor = anchors[at];
      expect([
        Math.round((anchor?.right ?? 0) - list.left),
        Math.round((anchor?.left ?? 0) - list.right),
      ]).toContain(0);
    }
    expect(lapping()).toBe(false);
    for (const list of lists) {
      expect(list.right).toBeLessThanOrEqual(WINDOW_WIDTH);
      expect(list.bottom).toBeLessThanOrEqual(WINDOW_HEIGHT + SUBPIXEL);
    }

    // The name of the line stays in view while its fields scroll.
    const title = [...document.querySelectorAll<HTMLElement>('.menu__title')].at(-1);
    expect(title?.textContent).toBe(second);
    const list = title?.parentElement;
    list?.scrollTo(0, list.scrollHeight);
    expect(
      (title?.getBoundingClientRect().top ?? 0) - (list?.getBoundingClientRect().top ?? 0),
    ).toBeLessThanOrEqual(SUBPIXEL);
    list?.scrollTo(0, 0);

    await userEvent.click(named(2, i18n.termName('BT-127')));
    await settled();
    const place = { number: 127, within: [{ group: 25, index: 1, id: 1 }] };
    expect(done).toContain(`add ${JSON.stringify([place])}`);
    expect(document.querySelector('[data-menu-level]')).toBeNull();
  });
});

/** Whether one list of an open menu lies over another, beyond the lane of its scroll bar. */
function lapping(): boolean {
  const LANE = 16;
  const boxes = [...document.querySelectorAll<HTMLElement>('.menu--search .overlay--menu')]
    .map((each) => each.getBoundingClientRect())
    .filter((each) => each.height > 0)
    .sort((one, other) => one.left - other.left);
  return boxes.some((box, at) => {
    const next = boxes[at + 1];
    return next !== undefined && next.left < box.right - LANE;
  });
}

describe('the search of the menu "Add"', () => {
  /** More steps than the menu "Add" has entries: a walk through it ends. */
  const MENU_STEPS_MOST = 40;
  it.each([1280, 1600, 1920, 2560])(
    'opens its submenus beside each other in a window of %i pixels, none over another',
    async (width) => {
      await page.viewport(width, WINDOW_HEIGHT);
      const line = (index: number): DraftSlot => ({
        ...SLOT,
        number: 131,
        term: { identifier: 'BT-131', dataType: 'amount' },
        within: [{ groupIdentifier: 'BG-25', occurrence: { group: 25, index, id: index } }],
        path: [{ group: 25, groupIdentifier: 'BG-25', index, id: index }],
      });
      toOpen.push({
        kind: 'drafted',
        draft: { ...draftOf(1, 'first.pdf', false), slots: [SLOT, line(0), line(1)] },
      });
      await openDraft();
      await userEvent.keyboard('{Insert}');
      await settled();
      // Up onto the area of the lines, then into the last of these.
      const lines = i18n.groupName('BG-25');
      const label = (): string | undefined =>
        document.activeElement?.querySelector('.menu__label')?.textContent;
      for (let step = 0; step < MENU_STEPS_MOST && label() !== lines; step += 1) {
        await userEvent.keyboard('{ArrowUp}');
        await settled();
      }
      await userEvent.keyboard('{ArrowRight}');
      await settled();
      await userEvent.keyboard('{End}{ArrowRight}');
      await settled();
      await vi.waitFor(() => {
        expect(document.querySelectorAll('[data-menu-level="2"]').length).toBeGreaterThan(0);
        expect(lapping()).toBe(false);
      });
    },
  );

  it('finds a field by its identifier and adds it by the keys', async () => {
    await page.viewport(WINDOW_WIDTH, WINDOW_HEIGHT);
    toOpen.push({ kind: 'drafted', draft: { ...draftOf(1, 'first.pdf', false), slots: [SLOT] } });
    await openDraft();
    await userEvent.keyboard('{Insert}');
    await settled();
    expect(document.activeElement?.getAttribute('role')).toBe('searchbox');
    const width = found('.overlay--menu').getBoundingClientRect().width;
    // Letter by letter, as it is typed: each narrows what is found.
    for (const letter of 'bt-10') {
      await userEvent.keyboard(letter);
      await settled();
    }
    expect(found('[data-at-hand] .menu__label').textContent).toContain(i18n.termName('BT-10'));
    // What is found changes the entries, not the width of the list.
    const now = found('.overlay--menu').getBoundingClientRect().width;
    expect(Math.abs(now - width)).toBeLessThanOrEqual(SUBPIXEL);
    await userEvent.keyboard('{Enter}');
    await settled();
    expect(done).toContain(`add ${JSON.stringify([{ number: 10, within: [] }])}`);
  });

  it('adds nothing by the keys of the menu of its field, nor by a space after a hit was pointed at', async () => {
    await page.viewport(WINDOW_WIDTH, WINDOW_HEIGHT);
    const line = (index: number): DraftSlot => ({
      ...SLOT,
      number: 131,
      term: { identifier: 'BT-131', dataType: 'amount' },
      within: [{ groupIdentifier: 'BG-25', occurrence: { group: 25, index, id: index } }],
      path: [{ group: 25, groupIdentifier: 'BG-25', index, id: index }],
    });
    toOpen.push({
      kind: 'drafted',
      draft: {
        ...draftOf(1, 'first.pdf', false),
        slots: [SLOT, ...Array.from({ length: 5 }, (_, index) => line(index))],
      },
    });
    await openDraft();
    await userEvent.keyboard('{Insert}');
    await settled();
    await userEvent.keyboard('bt-127');
    await settled();
    const field = found('[data-menu-search] input');
    const added = (): string[] => done.filter((each) => each.startsWith('add '));

    await userEvent.click(field, { button: 'right' });
    await settled();
    expect(document.activeElement).not.toBe(field);
    // Its menu is as wide as its own names need, not as the one around it.
    const inner = found('[data-menu-search] .overlay--menu').getBoundingClientRect().width;
    const outer = field.closest('.overlay--menu')?.getBoundingClientRect().width ?? 0;
    expect(inner).toBeLessThan(outer * 0.8);
    await userEvent.keyboard('{Escape}');
    await settled();
    expect(document.activeElement).toBe(field);
    await userEvent.click(field, { button: 'right' });
    await settled();
    await userEvent.keyboard('{Enter}');
    await settled();
    expect(added()).toEqual([]);
    expect(document.querySelector('[data-menu-search]')).not.toBeNull();
    // "Cut" cannot be chosen without a selection: its menu stands until it
    // is left.
    await userEvent.keyboard('{Escape}');
    await settled();
    expect(document.activeElement).toBe(field);

    // Over an entry of the submenu of the other lines, then back to typing.
    const others = document.querySelector<HTMLElement>(
      '[data-menu-level="0"][aria-haspopup="menu"]',
    );
    if (others === null) {
      throw new Error('no submenu of the other lines');
    }
    await userEvent.hover(others);
    await vi.waitFor(() => {
      expect(document.querySelector('[data-menu-level="1"]')).not.toBeNull();
    });
    await settled();
    await userEvent.hover(found('[data-menu-level="1"]'));
    await settled();
    await userEvent.click(field);
    await settled();
    await userEvent.keyboard(' ');
    await settled();
    expect(added()).toEqual([]);
    expect(document.activeElement).toBe(field);
  });

  it('keeps the entry at hand clear of the field, whichever way the keys go', async () => {
    const LOW_WINDOW = 480;
    await page.viewport(WINDOW_WIDTH, LOW_WINDOW);
    toOpen.push({ kind: 'drafted', draft: { ...draftOf(1, 'first.pdf', false), slots: [SLOT] } });
    await openDraft();
    await userEvent.keyboard('{Insert}');
    await settled();
    await userEvent.keyboard('bt-1');
    await settled();
    const count = document.querySelectorAll('[data-menu-level="0"]').length;
    expect(count).toBeGreaterThan(10);
    const list = found('.overlay--menu [role="menu"]').getBoundingClientRect();
    for (const key of ['{ArrowDown}', '{ArrowUp}']) {
      for (let step = 0; step < count; step += 1) {
        await userEvent.keyboard(key);
        const entry = found('[data-at-hand]').getBoundingClientRect();
        const top = found('[data-menu-search]').getBoundingClientRect().bottom;
        expect(entry.top).toBeGreaterThanOrEqual(top - SUBPIXEL);
        expect(entry.bottom).toBeLessThanOrEqual(list.bottom + SUBPIXEL);
      }
    }
  });
});

describe('the title row of the form', () => {
  it('shows what is open alone as its count is pressed, and says how many that are', async () => {
    await page.viewport(WIDE_WINDOW_WIDTH, WINDOW_HEIGHT);
    const missing: DraftSlot = { ...SLOT, problems: ['missing'], requirement: 'required' };
    toOpen.push({
      kind: 'drafted',
      draft: { ...draftOf(1, 'first.pdf', false), slots: [missing, { ...SLOT, number: 2 }] },
    });
    await openDraft();
    const fields = (): number => document.querySelectorAll('.draft__form .field').length;
    expect(fields()).toBe(2);
    await userEvent.click(page.elementLocator(found('.control-pane-count')));
    await settled();
    expect(fields()).toBe(1);
    expect(found('.draft__shown').textContent).toContain(
      i18n.t('draft.filter.shown', { shown: 1, all: 2 }),
    );
  });

  it('brings the search by its key, the focus in it, and the arrow down leads to the rows', async () => {
    toOpen.push({ kind: 'drafted', draft: { ...draftOf(1, 'first.pdf', false), slots: [SLOT] } });
    await openDraft();
    await userEvent.keyboard('{Control>}f{/Control}');
    await settled();
    expect(document.activeElement?.closest('.draft__search')).not.toBeNull();
    await userEvent.keyboard('{ArrowDown}');
    expect(document.activeElement?.hasAttribute('data-row')).toBe(true);
  });
});

describe('how the whole program is shown', () => {
  /** The button of the ribbon by its name, which for a menu says its value as well. */
  const buttonSaying = (text: string): HTMLElement => {
    const button = [...document.querySelectorAll<HTMLElement>('[data-ribbon-part] button')].find(
      (each) => (each.getAttribute('aria-label') ?? each.textContent.trim()).endsWith(text),
    );
    if (button === undefined) {
      throw new Error(`no button ${text}`);
    }
    return button;
  };
  const percent = (zoom: number): string => i18n.t('app.zoomPercent', { percent: zoom });

  it('is chosen in the ribbon without a draft, and the keys take every step', async () => {
    await page.viewport(WIDE_WINDOW_WIDTH, WINDOW_HEIGHT);
    document.querySelectorAll<HTMLElement>('[data-control="tab"]')[1]?.click();
    await settled();
    await userEvent.click(page.elementLocator(buttonSaying(percent(100))));
    await settled();
    const rows = [...document.querySelectorAll<HTMLElement>('[data-menu-level="0"]')];
    expect(rows.filter((row) => row.getAttribute('aria-checked') === 'true')).toHaveLength(1);
    const chosen = rows.find((row) => row.textContent.trim() === percent(130));
    if (chosen === undefined) {
      throw new Error('no 130 %');
    }
    await userEvent.click(page.elementLocator(chosen));
    await settled();
    expect(settings.shown.zoom).toBe(130);
    expect(buttonSaying(percent(130))).toBeDefined();
    await userEvent.keyboard('{Control>}+{/Control}');
    await settled();
    expect(settings.shown.zoom).toBe(140);
    await userEvent.keyboard('{Control>}0{/Control}');
    await settled();
    expect(settings.shown.zoom).toBe(100);
  });

  it('leads to the other appearance, its button naming the one it leads to', async () => {
    await page.viewport(WIDE_WINDOW_WIDTH, WINDOW_HEIGHT);
    settings.show({ appearance: 'light' });
    document.querySelectorAll<HTMLElement>('[data-control="tab"]')[1]?.click();
    await settled();
    await userEvent.click(page.elementLocator(buttonSaying(i18n.t('app.dark'))));
    await settled();
    expect(settings.shown.appearance).toBe('dark');
    await userEvent.click(page.elementLocator(buttonSaying(i18n.t('app.light'))));
    await settled();
    expect(settings.shown.appearance).toBe('light');
  });
});

describe('the settings in a small window', () => {
  it.each([
    [500, 333],
    [400, 300],
    [333, 250],
  ])(
    'hold every control within their page at %d by %d, the keys of the size working',
    async (width, height) => {
      await page.viewport(width, height);
      await settled();
      await userEvent.keyboard('{Control>},{/Control}');
      await settled();
      const dialog = found('dialog[open]').getBoundingClientRect();
      expect(dialog.right).toBeLessThanOrEqual(width);
      for (const tab of document.querySelectorAll<HTMLElement>('dialog[open] [role="tab"]')) {
        tab.click();
        await settled();
        const area = found('.settings__page');
        const edge = area.getBoundingClientRect().left + area.clientLeft + area.clientWidth;
        expect(area.scrollWidth).toBeLessThanOrEqual(area.clientWidth + 1);
        for (const control of area.querySelectorAll('[data-control]')) {
          expect(
            control.getBoundingClientRect().right,
            control.outerHTML.slice(0, 90),
          ).toBeLessThanOrEqual(edge + SUBPIXEL);
        }
      }
      for (const button of document.querySelectorAll('dialog[open] .dialog__actions button')) {
        const box = button.getBoundingClientRect();
        expect(box.left).toBeGreaterThanOrEqual(dialog.left);
        expect(box.right).toBeLessThanOrEqual(dialog.right);
      }
      await userEvent.keyboard('{Control>}+{/Control}');
      await settled();
      expect(settings.kept.zoom).toBe(110);
      await userEvent.keyboard('{Control>}0{/Control}');
      await settled();
      expect(settings.kept.zoom).toBe(ZOOM_WHOLE);
    },
  );
});

describe('the panes of a draft, which reach to the edge of the window', () => {
  /** The least height of the window (tauri.conf.json). */
  const LEAST_WINDOW_HEIGHT = 600;
  const LOWEST = 400;
  /** The least window with the interface at its largest, in pixels of the page. */
  const LEAST_AT_LARGEST = 250;
  /** The usual window and the least one, with the interface at its largest. */
  const NARROW_WINDOWS = [500, 333];
  /** A height no size of the interface divides evenly. */
  const UNEVEN_HEIGHT = 1063;
  const LONG_FORM: DraftSlot[] = Array.from({ length: 40 }, (_, at) => ({
    ...SLOT,
    number: at + 1,
  }));

  /** Expects the pointer to meet the bar of the form over its whole width, at its upper end. */
  function expectBarOfFormFree(): void {
    const bar = found('.draft__form + .scroll-bar');
    const box = bar.getBoundingClientRect();
    expect(box.height).toBeGreaterThan(0);
    for (let x = box.left + SUBPIXEL; x < box.right; x += 1) {
      const met = document.elementFromPoint(x, box.top + box.width);
      expect(met?.closest('.scroll-bar')).toBe(bar);
    }
  }

  /** The room between an element and the edges its pane cuts off at: left, top, right. */
  function roomInPane(element: HTMLElement): number[] {
    const pane = element.closest<HTMLElement>('.pane');
    const box = pane?.getBoundingClientRect();
    if (pane === null || box === undefined) {
      throw new Error('in no pane');
    }
    const own = element.getBoundingClientRect();
    const left = box.left + pane.clientLeft;
    return [
      own.left - left,
      own.top - box.top - pane.clientTop,
      left + pane.clientWidth - own.right,
    ];
  }

  /** How far the ring of the focus reaches beyond the element. */
  function ringReach(element: HTMLElement): number {
    const style = getComputedStyle(element);
    return Number.parseFloat(style.outlineWidth) + Number.parseFloat(style.outlineOffset);
  }

  it('leave the bar of the form to the form, whatever another tab holds', async () => {
    await page.viewport(WINDOW_WIDTH, WINDOW_HEIGHT);
    toOpen.push({
      kind: 'drafted',
      draft: { ...draftOf(1, 'first.pdf', false), slots: LONG_FORM },
    });
    await openDraft();
    toOpen.push({ kind: 'checked', id: 2, check: checkOf('long.xml', 200) });
    await openCheck();
    await userEvent.click(tabNamed('first.pdf'));
    await settled();
    expectBarOfFormFree();
  });

  it('have no bar without anything to scroll, at any size of the interface', async () => {
    await page.viewport(WIDE_WINDOW_WIDTH, UNEVEN_HEIGHT);
    toOpen.push({ kind: 'drafted', draft: { ...draftOf(1, 'first.pdf', false), slots: [SLOT] } });
    await openDraft();
    const root = document.documentElement;
    try {
      for (const step of ZOOM_STEPS.filter((each) => each <= 150)) {
        const zoom = step / ZOOM_WHOLE;
        root.style.zoom = String(zoom);
        found('.window').style.height = `calc(100vh / ${String(zoom)})`;
        window.dispatchEvent(new Event('resize'));
        await settled();
        const bars = [
          ...document.querySelectorAll<HTMLElement>('main .scroll-bar--y, main + .scroll-bar--y'),
        ];
        expect(bars.length).toBeGreaterThan(0);
        expect(
          bars.filter((bar) => !bar.hidden).map((bar) => bar.previousElementSibling?.className),
          String(step),
        ).toEqual([]);
      }
    } finally {
      root.style.zoom = '';
      found('.window').style.height = '';
    }
  });

  /** What is measured of the panes follows the window by a frame. */
  async function measured(): Promise<void> {
    for (let frame = 0; frame < 2; frame += 1) {
      await new Promise((resolve) => requestAnimationFrame(resolve));
      await settled();
    }
  }

  it('keep the legend of the asterisk at the lower edge of the form while its rows scroll', async () => {
    await page.viewport(WIDE_WINDOW_WIDTH, WINDOW_HEIGHT);
    const required = LONG_FORM.map((slot) => ({ ...slot, requirement: 'required' as const }));
    toOpen.push({ kind: 'drafted', draft: { ...draftOf(1, 'first.pdf', false), slots: required } });
    await openDraft();
    const form = found('.draft__form');
    found('.draft__form-column [aria-expanded="false"]').click();
    await settled();
    const legend = found('.draft__legend');
    const column = found('.draft__form-column');
    for (const top of [0, form.scrollHeight]) {
      form.scrollTop = top;
      await settled();
      // At the inner edge of the frame of the pane.
      const box = legend.getBoundingClientRect();
      const edge =
        column.getBoundingClientRect().bottom -
        Number.parseFloat(getComputedStyle(column).borderBlockEndWidth);
      expect(Math.abs(box.bottom - edge)).toBeLessThanOrEqual(SUBPIXEL);
      expect(box.top).toBeGreaterThanOrEqual(form.getBoundingClientRect().bottom - SUBPIXEL);
      // Its text at the right, not in the middle.
      const text = legend.firstElementChild?.getBoundingClientRect();
      expect((text?.right ?? 0) - box.left).toBeGreaterThan(box.width / 2);
      expect(text?.left ?? 0).toBeGreaterThan(box.left + box.width / 2);
    }
    expect(form.contains(legend)).toBe(false);
  });

  it('move a pane to another edge, keeping the order of the keys as seen and where the form was', async () => {
    await page.viewport(WIDE_WINDOW_WIDTH, WINDOW_HEIGHT);
    toOpen.push({
      kind: 'drafted',
      draft: { ...draftOf(1, 'first.pdf', false), slots: LONG_FORM },
    });
    await openDraft();
    const form = found('.draft__form');
    form.scrollTop = form.scrollHeight / 2;
    const scrolled = form.scrollTop;
    const menu = found(`.draft__form-column button[aria-label="${i18n.t('draft.dock.place')}"]`);
    menu.focus();
    await userEvent.keyboard('{Enter}');
    await settled();
    const right = [...document.querySelectorAll<HTMLElement>('[role^="menuitem"]')].find((entry) =>
      entry.textContent.includes(i18n.t('settings.placeRight')),
    );
    if (right === undefined) {
      throw new Error('no entry for the right');
    }
    await userEvent.click(page.elementLocator(right));
    await settled();
    // The form on the right, the PDF on the left: first in the document as well.
    const panes = [...found('.dock').children].filter((child) =>
      child.classList.contains('dock__pane'),
    );
    expect(panes.map((pane) => pane.querySelector('.draft__pdf') !== null)).toEqual([true, false]);
    expect(found('.draft__form')).toBe(form);
    expect(form.scrollTop).toBe(scrolled);
  });

  it('open the PDF from its strip in a narrow window by folding the form', async () => {
    await page.viewport(WIDE_WINDOW_WIDTH, WINDOW_HEIGHT);
    toOpen.push({ kind: 'drafted', draft: { ...draftOf(1, 'first.pdf', false), slots: [SLOT] } });
    await openDraft();
    await userEvent.click(
      page.elementLocator(found(`.draft__pdf button[aria-label="${i18n.t('draft.dock.fold')}"]`)),
    );
    await settled();
    await page.viewport(NARROW_WINDOWS[0] ?? WINDOW_WIDTH, WINDOW_HEIGHT);
    await measured();
    await userEvent.click(page.elementLocator(found('.dock__strip button')));
    await measured();
    // Forced by the room, the fold of the form is not kept, and the PDF's
    // fold from before is gone with its opening.
    expect(settings.shown.paneFolded).toBe('none');
    expect(found('.dock__strip button').textContent.trim()).toBe(i18n.t('draft.form.title'));
    expect(found('.draft__pdf').checkVisibility({ visibilityProperty: true })).toBe(true);
    expect(document.activeElement).not.toBe(document.body);
  });

  it('fold the form at the size it has in a narrow window as the PDF opens', async () => {
    await page.viewport(NARROW_WINDOWS[0] ?? WINDOW_WIDTH, WINDOW_HEIGHT);
    toOpen.push({ kind: 'drafted', draft: { ...draftOf(1, 'first.pdf', false), slots: [SLOT] } });
    await openDraft();
    await measured();
    const before = found('.dock__pane:has(.draft__form-column)').getBoundingClientRect();
    await userEvent.click(page.elementLocator(found('.dock__strip button')));
    await measured();
    // The room left the form as it stands: the size it had is the one it keeps.
    const folded = found('.dock__pane--folded:has(.draft__form-column)').getBoundingClientRect();
    expect(Math.abs(folded.width - before.width)).toBeLessThanOrEqual(SUBPIXEL);
    expect(Math.abs(folded.height - before.height)).toBeLessThanOrEqual(SUBPIXEL);
  });

  it('keep a strip back to the PDF when a search opens the folded form in a narrow window', async () => {
    settings.start({ ...DEFAULT_SETTINGS, paneFolded: 'form' });
    await page.viewport(NARROW_WINDOWS[0] ?? WINDOW_WIDTH, WINDOW_HEIGHT);
    toOpen.push({ kind: 'drafted', draft: { ...draftOf(1, 'first.pdf', false), slots: [SLOT] } });
    await openDraft();
    await measured();
    // The focus in neither pane and the pointer on neither: the search is the
    // form's (Ctrl+F with the pointer on the PDF is tested below).
    await commands.pointerMove('.status-bar', { x: 4, y: 4 });
    await userEvent.keyboard('{Control>}f{/Control}');
    await measured();
    // Opened by the search, not by the user: how the next draft starts stays.
    expect(settings.shown.paneFolded).toBe('form');
    expect(found('.dock__strip button').textContent.trim()).toBe(i18n.t('draft.pdf.title'));
  });

  // | Ctrl+F, the focus             | the pointer         | Searches  |
  // | ----------------------------- | ------------------- | --------- |
  // | in a field of the form        | on the PDF          | the form  |
  // | in neither pane               | on the PDF          | the PDF   |
  it('search what has the focus with Ctrl+F, and the PDF under the pointer only without it', async () => {
    await page.viewport(WIDE_WINDOW_WIDTH, WINDOW_HEIGHT);
    toOpen.push({ kind: 'drafted', draft: { ...draftOf(1, 'first.pdf', false), slots: [SLOT] } });
    await openDraft();
    await measured();
    await commands.pointerMove('.pdf-view__scroller', { x: 40, y: 40 });
    found('.draft__form-column input[data-field-value]').focus();
    await userEvent.keyboard('{Control>}f{/Control}');
    await measured();
    expect(document.querySelector('.draft__search')).not.toBeNull();
    expect(document.querySelector('.pdf-view__find')).toBeNull();
    (document.activeElement as HTMLElement | null)?.blur();
    await userEvent.keyboard('{Control>}f{/Control}');
    await measured();
    expect(document.querySelector('.pdf-view__find')).not.toBeNull();
  });

  it('show the PDF open again with Ctrl+B where it was folded as it went', async () => {
    settings.start({ ...DEFAULT_SETTINGS, paneFolded: 'pdf' });
    await page.viewport(WIDE_WINDOW_WIDTH, WINDOW_HEIGHT);
    toOpen.push({ kind: 'drafted', draft: { ...draftOf(1, 'first.pdf', false), slots: [SLOT] } });
    await openDraft();
    found('.dock__strip button').focus();
    await userEvent.keyboard('{Control>}b{/Control}');
    await measured();
    // The strip had the focus as it went: the part around the panes has it.
    expect(document.activeElement?.hasAttribute('data-focus-target')).toBe(true);
    await userEvent.keyboard('{Control>}b{/Control}');
    await measured();
    expect(settings.shown.paneFolded).toBe('pdf');
    expect(document.querySelector('.dock__strip')).toBeNull();
  });

  it('hide a list that stood open in a pane as it folds', async () => {
    await page.viewport(WIDE_WINDOW_WIDTH, WINDOW_HEIGHT);
    toOpen.push({ kind: 'drafted', draft: { ...draftOf(1, 'first.pdf', false), slots: [SLOT] } });
    await openDraft();
    await userEvent.click(
      page.elementLocator(found(`button[aria-label="${i18n.t('draft.filter.button')}"]`)),
    );
    await settled();
    expect(document.querySelector('.draft__form-column .overlay--open')).not.toBeNull();
    // Folded as assistive technology would, without a press that closes it.
    found(`.draft__form-column button[aria-label="${i18n.t('draft.dock.fold')}"]`).click();
    await settled();
    const seen = [...document.querySelectorAll('.dock .overlay--open')].filter((overlay) =>
      overlay.checkVisibility({ visibilityProperty: true }),
    );
    expect(seen).toEqual([]);
  });

  it('open a folded form with Ctrl+F in a narrow window while the PDF is hidden', async () => {
    settings.start({ ...DEFAULT_SETTINGS, paneFolded: 'form' });
    await page.viewport(NARROW_WINDOWS[0] ?? WINDOW_WIDTH, WINDOW_HEIGHT);
    toOpen.push({ kind: 'drafted', draft: { ...draftOf(1, 'first.pdf', false), slots: [SLOT] } });
    await openDraft();
    await userEvent.keyboard('{Control>}b{/Control}');
    await measured();
    await userEvent.keyboard('{Control>}f{/Control}');
    await measured();
    expect(document.querySelector('.draft__pdf')).toBeNull();
    expect(found('.draft__form-column').checkVisibility({ visibilityProperty: true })).toBe(true);
    expect(document.activeElement?.closest('.draft__search')).not.toBeNull();
  });

  it('hold the folding of an open draft, whatever the settings write', async () => {
    settings.start({ ...DEFAULT_SETTINGS, paneFolded: 'form' });
    await page.viewport(NARROW_WINDOWS[0] ?? WINDOW_WIDTH, WINDOW_HEIGHT);
    toOpen.push({ kind: 'drafted', draft: { ...draftOf(1, 'first.pdf', false), slots: [SLOT] } });
    await openDraft();
    settings.show({ paneFolded: 'none' });
    await measured();
    // The settings say how the next draft starts; this one keeps its own.
    expect(found('.dock__strip button').textContent.trim()).toBe(i18n.t('draft.form.title'));
  });

  it('show the PDF open with Ctrl+B in a narrow window, the form folded beside it', async () => {
    await page.viewport(NARROW_WINDOWS[0] ?? WINDOW_WIDTH, WINDOW_HEIGHT);
    toOpen.push({ kind: 'drafted', draft: { ...draftOf(1, 'first.pdf', false), slots: [SLOT] } });
    await openDraft();
    await userEvent.keyboard('{Control>}b{/Control}');
    await measured();
    await userEvent.keyboard('{Control>}b{/Control}');
    await measured();
    expect(settings.shown.paneFolded).toBe('none');
    expect(found('.draft__pdf').checkVisibility({ visibilityProperty: true })).toBe(true);
    expect(found('.dock__strip button').textContent.trim()).toBe(i18n.t('draft.form.title'));
    // With room again, both stand open: what the room forced is forgotten.
    await page.viewport(WIDE_WINDOW_WIDTH, WINDOW_HEIGHT);
    await measured();
    expect(document.querySelector('.dock__strip')).toBeNull();
  });

  it('open the form worked in alone when the PDF comes back with Ctrl+B', async () => {
    settings.start({ ...DEFAULT_SETTINGS, paneFolded: 'form' });
    await page.viewport(WIDE_WINDOW_WIDTH, WINDOW_HEIGHT);
    toOpen.push({ kind: 'drafted', draft: { ...draftOf(1, 'first.pdf', false), slots: [SLOT] } });
    await openDraft();
    await userEvent.keyboard('{Control>}b{/Control}');
    await measured();
    await userEvent.keyboard('{Control>}b{/Control}');
    await measured();
    // This draft opened its form; how the next starts is left as it was.
    expect(settings.shown.paneFolded).toBe('form');
    expect(document.querySelector('.dock__strip')).toBeNull();
  });

  it('start the next draft as the user folded, not as a hidden PDF left it', async () => {
    settings.start({ ...DEFAULT_SETTINGS, paneFolded: 'form' });
    await page.viewport(WIDE_WINDOW_WIDTH, WINDOW_HEIGHT);
    toOpen.push({ kind: 'drafted', draft: { ...draftOf(1, 'first.pdf', false), slots: [SLOT] } });
    await openDraft();
    await userEvent.keyboard('{Control>}b{/Control}');
    await measured();
    expect(settings.shown.paneFolded).toBe('form');
  });

  it('show a PDF above at the same place after folding it at its end and opening it', async () => {
    settings.start({ ...DEFAULT_SETTINGS, pdfPlace: 'top' });
    const size = { width: 595, height: 842, notes: { unreadable: 0, offAxis: 0, copied: 0 } };
    await page.viewport(WIDE_WINDOW_WIDTH, WINDOW_HEIGHT);
    toOpen.push({
      kind: 'drafted',
      draft: { ...draftOf(1, 'first.pdf', false), slots: [SLOT], pages: [size, size, size] },
    });
    await openDraft();
    const view = found('.pdf-view__scroller');
    view.scrollTop = view.scrollHeight;
    await settled();
    await settled();
    const before = view.scrollTop;
    await userEvent.click(
      page.elementLocator(found(`.draft__pdf button[aria-label="${i18n.t('draft.dock.fold')}"]`)),
    );
    await settled();
    await userEvent.click(page.elementLocator(found('.dock__strip button')));
    await measured();
    expect(found('.pdf-view__scroller').scrollTop).toBe(before);
  });

  it('show the PDF at the same place after the window is too narrow for a moment', async () => {
    const size = { width: 595, height: 842, notes: { unreadable: 0, offAxis: 0, copied: 0 } };
    await page.viewport(WINDOW_WIDTH, WINDOW_HEIGHT);
    toOpen.push({
      kind: 'drafted',
      draft: { ...draftOf(1, 'first.pdf', false), slots: [SLOT], pages: [size, size, size] },
    });
    await openDraft();
    const view = found('.pdf-view__scroller');
    view.scrollTop = view.scrollHeight / 2;
    await settled();
    await settled();
    const shown = (): string => (found('.pdf-view__tools input') as HTMLInputElement).value;
    await expect.poll(shown).toBe('2');
    await page.viewport(NARROW_WINDOWS[0] ?? WINDOW_WIDTH, WINDOW_HEIGHT);
    await measured();
    expect(document.querySelector('.dock__pane--folded .draft__pdf')).not.toBeNull();
    await page.viewport(WINDOW_WIDTH, WINDOW_HEIGHT);
    await measured();
    expect(document.querySelector('.dock__pane--folded')).toBeNull();
    // Folded, it is as wide as the dock at most, so the page it shows is kept,
    // not the pixel.
    expect(shown()).toBe('2');
  });

  it('keep a folded pane within the place as the window gets smaller', async () => {
    await page.viewport(WIDE_WINDOW_WIDTH, WINDOW_HEIGHT);
    toOpen.push({ kind: 'drafted', draft: { ...draftOf(1, 'first.pdf', false), slots: [SLOT] } });
    await openDraft();
    await userEvent.click(
      page.elementLocator(found(`.draft__pdf button[aria-label="${i18n.t('draft.dock.fold')}"]`)),
    );
    await settled();
    await page.viewport(WINDOW_WIDTH, LEAST_WINDOW_HEIGHT);
    await measured();
    const dock = found('.dock').getBoundingClientRect();
    const folded = found('.dock__pane--folded').getBoundingClientRect();
    expect(folded.right).toBeLessThanOrEqual(dock.right + SUBPIXEL);
    expect(folded.bottom).toBeLessThanOrEqual(dock.bottom + SUBPIXEL);
  });

  it('leave no hint of a pane standing once it is folded', async () => {
    await page.viewport(WIDE_WINDOW_WIDTH, WINDOW_HEIGHT);
    toOpen.push({ kind: 'drafted', draft: { ...draftOf(1, 'first.pdf', false), slots: [SLOT] } });
    await openDraft();
    const fold = found(`.draft__pdf button[aria-label="${i18n.t('draft.dock.fold')}"]`);
    await userEvent.hover(page.elementLocator(fold));
    // Long enough for the hint to come, as the token of its delay says.
    const delay = Number.parseFloat(
      getComputedStyle(document.documentElement).getPropertyValue('--tooltip-delay-hover'),
    );
    await new Promise((resolve) => setTimeout(resolve, 2 * delay));
    expect(document.querySelector('.dock .overlay--open')).not.toBeNull();
    await settled();
    await userEvent.click(page.elementLocator(fold));
    await settled();
    const standing = [...document.querySelectorAll('.dock__pane--folded .overlay')].filter(
      (overlay) => overlay.checkVisibility({ visibilityProperty: true }),
    );
    expect(standing).toEqual([]);
  });

  it('give the form the room: the PDF stands as a strip, and opens again with the room', async () => {
    toOpen.push({ kind: 'drafted', draft: { ...draftOf(1, 'first.pdf', false), slots: [SLOT] } });
    await page.viewport(WINDOW_WIDTH, WINDOW_HEIGHT);
    await openDraft();
    const strip = (): Element | null => document.querySelector('.dock__strip');
    expect(strip()).toBeNull();
    found('.pdf-view__scroller').focus();
    for (const width of NARROW_WINDOWS) {
      await page.viewport(width, WINDOW_HEIGHT);
      await measured();
      expect(found('.dock__strip button').textContent.trim(), String(width)).toBe(
        i18n.t('draft.pdf.title'),
      );
      expect(
        document.querySelector('.dock__pane--folded .draft__pdf'),
        String(width),
      ).not.toBeNull();
      // The form takes all the strip leaves.
      const form = found('.draft__form-column').getBoundingClientRect();
      const taken = found('.dock__strip').getBoundingClientRect();
      const dock = found('.dock').getBoundingClientRect();
      expect(form.width + taken.width, String(width)).toBeLessThanOrEqual(dock.width + SUBPIXEL);
      expect(form.width, String(width)).toBeGreaterThan(dock.width / 2);
    }
    // The focus was in the PDF: the part of the window that takes it has it now.
    expect(document.activeElement?.hasAttribute('data-focus-target')).toBe(true);
    await page.viewport(WINDOW_WIDTH, WINDOW_HEIGHT);
    await measured();
    expect(strip()).toBeNull();
    expect(settings.shown.paneFolded).toBe('none');
  });

  it.each(['given way', 'hidden'] as const)(
    'bring the PDF back with its zoom and at its place once it was %s',
    async (how) => {
      const size = {
        width: 595,
        height: 842,
        notes: { unreadable: 0, offAxis: 0, copied: 0 },
      };
      toOpen.push({
        kind: 'drafted',
        draft: { ...draftOf(1, 'first.pdf', false), slots: [SLOT], pages: [size, size, size] },
      });
      await page.viewport(WINDOW_WIDTH, WINDOW_HEIGHT);
      await openDraft();
      await measured();
      const view = (): HTMLElement => found('.pdf-view__scroller');
      const larger = found(`.pdf-view__tools button[aria-label="${i18n.t('draft.pdf.larger')}"]`);
      for (let step = 0; step < 3; step += 1) {
        larger.click();
        await settled();
      }
      const zoom = (): string => found('.pdf-view__tools [role="combobox"]').textContent;
      view().scrollTop = view().scrollHeight / 2;
      await measured();
      const before = { zoom: zoom(), top: view().scrollTop };
      expect(before.top).toBeGreaterThan(0);

      const away = async (): Promise<void> => {
        if (how === 'hidden') {
          await userEvent.keyboard('{Control>}b{/Control}');
        } else {
          await page.viewport(NARROW_WINDOWS[0] ?? 0, WINDOW_HEIGHT);
        }
        await measured();
      };
      await away();
      // Hidden, the view is taken down; given way, it stands folded, unseen.
      if (how === 'hidden') {
        expect(document.querySelector('.pdf-view')).toBeNull();
      } else {
        expect(document.querySelector('.dock__pane--folded .pdf-view')).not.toBeNull();
      }
      if (how === 'hidden') {
        await away();
      } else {
        await page.viewport(WINDOW_WIDTH, WINDOW_HEIGHT);
        await measured();
      }
      expect(zoom()).toBe(before.zoom);
      expect(Math.abs(view().scrollTop - before.top)).toBeLessThanOrEqual(2);
    },
  );

  it('keep the form high enough for a field in the lowest window, scrolling as a whole', async () => {
    toOpen.push({
      kind: 'drafted',
      draft: { ...draftOf(1, 'first.pdf', false), slots: LONG_FORM },
    });
    await page.viewport(WINDOW_WIDTH, LEAST_AT_LARGEST);
    await openDraft();
    const field = found('.draft__form .field').getBoundingClientRect().height;
    expect(found('.draft__form').clientHeight).toBeGreaterThan(field);
    const panel = found('main [role="tabpanel"]');
    expect(panel.scrollHeight).toBeGreaterThan(panel.clientHeight);
  });

  it('leave the scrolling to the form alone, in all but the lowest windows', async () => {
    toOpen.push({
      kind: 'drafted',
      draft: { ...draftOf(1, 'first.pdf', false), slots: LONG_FORM },
    });
    await openDraft();
    const panel = found('main [role="tabpanel"]');
    // As low as a screen of usual height shows it at the largest size.
    for (const height of [WINDOW_HEIGHT, LEAST_WINDOW_HEIGHT, LOWEST]) {
      await page.viewport(WINDOW_WIDTH, height);
      await settled();
      expect(panel.scrollHeight, String(height)).toBeLessThanOrEqual(panel.clientHeight);
      expect(found('.draft__form').clientHeight, String(height)).toBeGreaterThan(0);
    }
  });

  it('keep room for a bar of their own below a note in a low window, beside that of the form', async () => {
    await page.viewport(WINDOW_WIDTH, LOWEST);
    toOpen.push({
      kind: 'drafted',
      draft: { ...draftOf(1, 'first.pdf', false), slots: LONG_FORM, readOnly: true },
    });
    await openDraft();
    const panel = found('main [role="tabpanel"]');
    expect(panel.scrollHeight).toBeGreaterThan(panel.clientHeight);
    expectBarOfFormFree();
    const outer = [...document.querySelectorAll<HTMLElement>('.tabs > .scroll-bar')].find(
      (bar) => !bar.hidden,
    );
    const last = [...document.querySelectorAll('.pane')].at(-1)?.getBoundingClientRect();
    expect(outer?.getBoundingClientRect().left).toBeGreaterThanOrEqual(
      (last?.right ?? Infinity) - SUBPIXEL,
    );
  });

  it.runIf(server.browser === 'chromium')(
    'tell the gutter with the focus where the system sets the colours',
    async () => {
      const forced = (value: string): Promise<unknown> =>
        cdp().send('Emulation.setEmulatedMedia', { features: [{ name: 'forced-colors', value }] });
      await page.viewport(WIDE_WINDOW_WIDTH, WINDOW_HEIGHT);
      toOpen.push({ kind: 'drafted', draft: { ...draftOf(1, 'first.pdf', false), slots: [SLOT] } });
      await openDraft();
      await userEvent.keyboard('{Shift}');
      const gutter = found('.dock > [role="separator"]');
      const ground = (element: Element): string => getComputedStyle(element).backgroundColor;
      try {
        await forced('active');
        expect(window.matchMedia('(forced-colors: active)').matches).toBe(true);
        gutter.focus();
        await Promise.all(gutter.getAnimations().map((each) => each.finished));
        const chosen = document.createElement('div');
        chosen.style.cssText = 'forced-color-adjust: none; background: Highlight';
        document.body.append(chosen);
        const highlight = ground(chosen);
        chosen.remove();
        expect(ground(gutter)).toBe(highlight);
        // The focus still of the keyboard, the pointer used last and on it.
        await userEvent.hover(page.elementLocator(gutter));
        document.documentElement.removeAttribute(KEYBOARD_ATTRIBUTE);
        await Promise.all(gutter.getAnimations().map((each) => each.finished));
        expect(gutter.matches(':focus-visible:hover')).toBe(true);
        expect(ground(gutter)).toBe(highlight);
      } finally {
        await forced('none');
      }
    },
  );

  it('show the whole ring of the focus, around the pages and in their heads', async () => {
    await page.viewport(WIDE_WINDOW_WIDTH, WINDOW_HEIGHT);
    toOpen.push({ kind: 'drafted', draft: { ...draftOf(1, 'first.pdf', false), slots: [SLOT] } });
    await openDraft();
    await userEvent.keyboard('{Shift}');
    const pages = found('.pdf-view__scroller');
    const inHeads = [...document.querySelectorAll<HTMLElement>('.pane-head button:enabled')];
    expect(inHeads.length).toBeGreaterThan(0);
    for (const control of [pages, ...inHeads.filter((button) => button.tabIndex >= 0)]) {
      control.focus();
      expect(document.activeElement).toBe(control);
      expect(drawnFocused(control)).toBe(true);
      const name = control.getAttribute('aria-label') ?? control.className;
      for (const room of roomInPane(control)) {
        expect(room + SUBPIXEL, name).toBeGreaterThanOrEqual(ringReach(control));
      }
    }
  });
});

describe('the heads of the columns of a draft', () => {
  it('lie on the desk, as far from its edges as from each other and the history', async () => {
    await page.viewport(WIDE_WINDOW_WIDTH, WINDOW_HEIGHT);
    toOpen.push({ kind: 'drafted', draft: { ...draftOf(1, 'first.pdf', false), slots: [SLOT] } });
    await openDraft();
    const desk = document.querySelector('.desk')?.getBoundingClientRect();
    const panes = [...document.querySelectorAll('.pane:not(.history-bar)')].map((pane) =>
      pane.getBoundingClientRect(),
    );
    const history = found('.history-bar').getBoundingClientRect();
    const gutter = Number.parseFloat(
      getComputedStyle(document.documentElement).getPropertyValue('--split-gutter'),
    );
    expect(panes).toHaveLength(2);
    const edges = [
      (panes[0]?.left ?? 0) - (desk?.left ?? 0),
      ...panes.slice(1).map((pane, at) => pane.left - (panes[at]?.right ?? 0)),
      (desk?.right ?? 0) - (panes.at(-1)?.right ?? 0),
      ...panes.map((pane) => pane.top - (desk?.top ?? 0)),
      ...panes.map((pane) => history.top - pane.bottom),
      history.left - (desk?.left ?? 0),
      (desk?.right ?? 0) - history.right,
      (desk?.bottom ?? 0) - history.bottom,
    ];
    for (const room of edges) {
      expect(Math.abs(room - gutter)).toBeLessThanOrEqual(SUBPIXEL);
    }
  });

  it.each(['right', 'bottom'] as const)(
    'fold to a strip whose name stands in its middle, the PDF %s',
    async (pdfPlace) => {
      settings.start({ ...DEFAULT_SETTINGS, pdfPlace });
      await page.viewport(WIDE_WINDOW_WIDTH, WINDOW_HEIGHT);
      toOpen.push({ kind: 'drafted', draft: { ...draftOf(1, 'first.pdf', false), slots: [SLOT] } });
      await openDraft();
      await userEvent.click(
        page.elementLocator(found(`.draft__pdf button[aria-label="${i18n.t('draft.dock.fold')}"]`)),
      );
      await settled();
      const card = found('.dock__strip');
      const strip = card.getBoundingClientRect();
      const button = found('.dock__strip button').getBoundingClientRect();
      const name = found('.dock__strip-name').getBoundingClientRect();
      // The whole strip within its border is the button.
      expect([button.width, button.height]).toEqual([card.clientWidth, card.clientHeight]);
      // Its name is turned where the pane stands beside the other.
      // Its name is turned where the pane stands beside the other: as it
      // is drawn, not only as its style says.
      expect(name.height > name.width).toBe(pdfPlace === 'right');
      expect(
        Math.abs(name.left + name.width / 2 - (strip.left + strip.width / 2)),
      ).toBeLessThanOrEqual(1);
      expect(
        Math.abs(name.top + name.height / 2 - (strip.top + strip.height / 2)),
      ).toBeLessThanOrEqual(1);
    },
  );

  it('keep the zoom and the place of the PDF while it is folded', async () => {
    await page.viewport(WIDE_WINDOW_WIDTH, WINDOW_HEIGHT);
    toOpen.push({ kind: 'drafted', draft: { ...draftOf(1, 'first.pdf', false), slots: [SLOT] } });
    await openDraft();
    const larger = found(`.pdf-view__tools button[aria-label="${i18n.t('draft.pdf.larger')}"]`);
    await userEvent.click(page.elementLocator(larger));
    await userEvent.click(page.elementLocator(larger));
    await settled();
    const zoom = (): string => found('.pdf-view__tools [role="combobox"]').textContent;
    const scroller = found('.pdf-view__scroller');
    scroller.scrollTop = scroller.scrollHeight / 2;
    await settled();
    const before = [zoom(), scroller.scrollTop];
    await userEvent.click(
      page.elementLocator(found(`.draft__pdf button[aria-label="${i18n.t('draft.dock.fold')}"]`)),
    );
    await settled();
    expect(
      found('.dock__pane--folded .draft__pdf').checkVisibility({ visibilityProperty: true }),
    ).toBe(false);
    await userEvent.click(page.elementLocator(found('.dock__strip button')));
    await settled();
    expect([zoom(), found('.pdf-view__scroller').scrollTop]).toEqual(before);
  });

  it('keep the page of a folded PDF shown as the window changes size meanwhile', async () => {
    const size = { width: 595, height: 842, notes: { unreadable: 0, offAxis: 0, copied: 0 } };
    await page.viewport(WIDE_WINDOW_WIDTH, WINDOW_HEIGHT);
    toOpen.push({
      kind: 'drafted',
      draft: { ...draftOf(1, 'first.pdf', false), slots: [SLOT], pages: [size, size, size] },
    });
    await openDraft();
    const view = found('.pdf-view__scroller');
    view.scrollTop = view.scrollHeight / 2;
    await settled();
    await settled();
    const shown = (): string => (found('.pdf-view__tools input') as HTMLInputElement).value;
    // Halfway down three pages, the second is at the top.
    await expect.poll(shown).toBe('2');
    await userEvent.click(
      page.elementLocator(found(`.draft__pdf button[aria-label="${i18n.t('draft.dock.fold')}"]`)),
    );
    await settled();
    await page.viewport(WINDOW_WIDTH, WINDOW_HEIGHT);
    await settled();
    await userEvent.click(page.elementLocator(found('.dock__strip button')));
    await settled();
    expect(shown()).toBe('2');
  });

  it('stand as high as each other, their buttons on one line', async () => {
    // A window wide enough for the tools of the PDF to stand on one line.
    await page.viewport(WIDE_WINDOW_WIDTH, WINDOW_HEIGHT);
    toOpen.push({ kind: 'drafted', draft: { ...draftOf(1, 'first.pdf', false), slots: [SLOT] } });
    await openDraft();
    const heads = ['.draft__pdf .pane-title', '.draft__form-column .pane-title'].map((selector) => {
      const head = document.querySelector<HTMLElement>(selector);
      if (head === null) {
        throw new Error(`no ${selector}`);
      }
      return head.getBoundingClientRect();
    });
    const [first, ...others] = heads;
    for (const each of others) {
      expect(Math.abs(each.height - (first?.height ?? 0))).toBeLessThanOrEqual(SUBPIXEL);
      expect(Math.abs(each.top - (first?.top ?? 0))).toBeLessThanOrEqual(SUBPIXEL);
    }
  });
});

describe('what was read, said below a field', () => {
  it('takes the room kept there, so that nothing below moves', async () => {
    await page.viewport(WIDE_WINDOW_WIDTH, WINDOW_HEIGHT);
    const value = (text: string): DraftSlot['entries'][number] => ({
      number: SLOT.number,
      term: SLOT.term,
      within: [],
      text,
      scheme: null,
      origin: 'rule',
      location: null,
      stated: false,
    });
    const heights: number[] = [];
    // Untouched, and emptied or replaced where a value was read.
    for (const read of [null, [value('RE-1')]]) {
      toOpen.push({
        kind: 'drafted',
        draft: {
          ...draftOf(heights.length + 1, `${String(heights.length)}.pdf`, false),
          slots: [{ ...SLOT, read }],
        },
      });
      await openDraft();
      const notes = [...document.querySelectorAll('.field__notes')].filter(
        (each) => each.closest('[inert]') === null,
      );
      heights.push(notes[0]?.getBoundingClientRect().height ?? 0);
    }
    const [line = 0, one = 0] = heights;
    expect(line).toBeGreaterThan(0);
    expect(Math.abs(one - line)).toBeLessThan(SUBPIXEL);
  });
});

describe('the menu of an origin in the status bar', () => {
  /** A draft of one value read, opened, and the button of the menu of its origin. */
  async function openOrigin(): Promise<HTMLButtonElement> {
    await page.viewport(WIDE_WINDOW_WIDTH, WINDOW_HEIGHT);
    const read: DraftSlot = {
      ...SLOT,
      entries: [
        {
          number: SLOT.number,
          term: SLOT.term,
          within: [],
          text: 'RE-1',
          scheme: null,
          origin: 'rule',
          location: null,
          stated: false,
        },
      ],
    };
    toOpen.push({ kind: 'drafted', draft: { ...draftOf(1, 'first.pdf', false), slots: [read] } });
    await openDraft();
    const origin = document.querySelector<HTMLButtonElement>(
      '.status-bar__items--start button[aria-haspopup="menu"]',
    );
    if (origin === null) {
      throw new Error('no menu of an origin');
    }
    return origin;
  }

  it('shows the icon of an origin as thin and as large as the one beside the field', async () => {
    const button = await openOrigin();
    const drawn = (icon: Element | null | undefined): unknown[] => {
      const line = icon?.firstElementChild;
      if (icon === null || icon === undefined || line === null || line === undefined) {
        throw new Error('no icon');
      }
      const { width, height } = icon.getBoundingClientRect();
      return [width, height, getComputedStyle(line).strokeWidth, getComputedStyle(icon).color];
    };
    expect(drawn(button.querySelector('.app-icon'))).toEqual(
      drawn(document.querySelector('.draft__form .origin-mark .app-icon')),
    );
  });

  it('stands a count of an origin in the middle of the status bar, its text as well', async () => {
    const button = await openOrigin();
    const middle = (element: Element | null): number => {
      if (element === null) {
        throw new Error('nothing to measure');
      }
      const { top, height } = element.getBoundingClientRect();
      return top + height / 2;
    };
    const bar = found('.status-bar');
    const inner =
      middle(bar) + (bar.clientTop - (bar.offsetHeight - bar.clientHeight - bar.clientTop)) / 2;
    const text = document.createRange();
    text.selectNodeContents(button);
    expect(Math.abs(middle(button) - inner)).toBeLessThanOrEqual(1);
    const lines = [...text.getClientRects()].filter((each) => each.height > 0);
    const textMiddle = Math.max(...lines.map((each) => each.top + each.height / 2));
    expect(Math.abs(textMiddle - middle(button))).toBeLessThanOrEqual(1);
  });
  /** The value of the field that holds the focus, where a field does. */
  const focusedValue = (): string | undefined => {
    const field = document.activeElement;
    return field instanceof HTMLInputElement ? field.value : undefined;
  };

  it('leads by the keys through the section of a value to its field', async () => {
    await userEvent.click(await openOrigin());
    await userEvent.keyboard('{ArrowRight}');
    await userEvent.keyboard('{Enter}');
    await settled();
    expect(document.querySelector('[role="menu"]')).toBeNull();
    expect(focusedValue()).toBe('RE-1');
  });

  it('opens the section under the pointer and leads by a click to its field', async () => {
    await userEvent.click(await openOrigin());
    const section = document.querySelector<HTMLElement>('[role="menuitem"][aria-haspopup="menu"]');
    if (section === null) {
      throw new Error('no section in the menu');
    }
    // The pause of the submenu is no part of what is tested here.
    document.documentElement.style.setProperty(SUBMENU_DELAY_TOKEN, '0ms');
    await userEvent.hover(section);
    await settled();
    const field = document.querySelector<HTMLElement>('[data-menu-level="1"]');
    if (field === null) {
      throw new Error('no submenu under the pointer');
    }
    await userEvent.click(field);
    document.documentElement.style.removeProperty(SUBMENU_DELAY_TOKEN);
    await settled();
    expect(document.querySelector('[role="menu"]')).toBeNull();
    expect(focusedValue()).toBe('RE-1');
  });
});

describe('the values read beside a field', () => {
  it('stand each in a row with the button that takes it over', async () => {
    await page.viewport(WIDE_WINDOW_WIDTH, WINDOW_HEIGHT);
    const read = (text: string, origin: 'rule' | 'user') => ({
      number: SLOT.number,
      term: SLOT.term,
      within: [],
      text,
      scheme: null,
      origin,
      location: null,
      stated: false,
    });
    const changed: DraftSlot = {
      ...SLOT,
      entries: [read('RE-2', 'user')],
      read: [read('RE-1', 'rule'), read('RE-3', 'rule')],
    };
    toOpen.push({
      kind: 'drafted',
      draft: { ...draftOf(1, 'first.pdf', false), slots: [changed] },
    });
    await openDraft();
    const row = document.querySelector('.draft__candidate');
    const [text, button] = [row?.querySelector('span'), row?.querySelector('button')];
    if (text === null || text === undefined || button === null || button === undefined) {
      throw new Error('no value read with its button');
    }

    // A row of its own, laid out as one: the text, then its button.
    expect(row === null ? '' : getComputedStyle(row).display).toBe('flex');
    const middle = (box: DOMRect): number => box.top + box.height / 2;
    expect(button.getBoundingClientRect().left).toBeGreaterThan(text.getBoundingClientRect().right);
    expect(
      Math.abs(middle(button.getBoundingClientRect()) - middle(text.getBoundingClientRect())),
    ).toBeLessThanOrEqual(button.getBoundingClientRect().height / 2);
  });
});

describe('a field whose value is missing or wrong', () => {
  /** The colour a token stands for in this window, as the browser computes it. */
  function colorOf(token: string): string {
    const probe = document.createElement('span');
    probe.style.color = `var(${token})`;
    document.body.append(probe);
    const color = getComputedStyle(probe).color;
    probe.remove();
    return color;
  }

  /** The colour of the asterisk after the name of a field. */
  function asteriskColor(field: HTMLInputElement): string {
    const mark = field.closest('.field')?.querySelector('.field__required');
    return mark === null || mark === undefined ? '' : getComputedStyle(mark).color;
  }

  /** Opens a draft of one place and gives its field and the notes below it. */
  async function drawn(slot: DraftSlot): Promise<{ field: HTMLInputElement; notes: string }> {
    await page.viewport(WIDE_WINDOW_WIDTH, WINDOW_HEIGHT);
    toOpen.push({ kind: 'drafted', draft: { ...draftOf(1, 'first.pdf', false), slots: [slot] } });
    await openDraft();
    const field = document.querySelector<HTMLInputElement>('.field input[type="text"]');
    if (field === null) {
      throw new Error('no field');
    }
    const notes = field.closest('.field')?.querySelector('.field__notes')?.textContent.trim() ?? '';
    return { field, notes };
  }

  it('says that a required value is missing at once, framed in the colour of warning', async () => {
    const { field, notes } = await drawn({
      ...SLOT,
      problems: ['missing'],
      requirement: 'required',
    });

    expect(notes).toBe(i18n.t('draft.problemKind.missing'));
    // The word is read aloud alone, in the room every field keeps for a note.
    const below = field.closest('.field')?.querySelector<HTMLElement>('.field__notes');
    const word = below?.querySelector('p');
    expect(word?.getBoundingClientRect().height).toBeLessThanOrEqual(1);
    const room = below?.getBoundingClientRect().height ?? 0;
    expect(room).toBeGreaterThan(0);
    word?.remove();
    expect(below?.getBoundingClientRect().height).toBe(room);
    expect(asteriskColor(field)).toBe(colorOf('--color-warning'));
    expect(field.getAttribute('aria-invalid')).toBe('true');
    expect(getComputedStyle(field).borderTopColor).toBe(colorOf('--color-missing-edge'));
  });

  it('frames the field typed in by the accent on its border, with no ring around it', async () => {
    const { field } = await drawn({ ...SLOT, problems: ['missing'], requirement: 'required' });
    const before = field.getBoundingClientRect();
    await userEvent.click(page.elementLocator(field));
    const style = getComputedStyle(field);
    expect([style.borderTopColor, style.outlineColor]).toEqual([
      colorOf('--color-accent'),
      colorOf('--color-accent'),
    ]);
    expect([style.outlineWidth, style.outlineOffset]).toEqual(['2px', '-2px']);
    expect(field.getBoundingClientRect().height).toBe(before.height);
  });

  it('draws the asterisk as the name once the value demanded is there', async () => {
    const given = {
      number: SLOT.number,
      term: SLOT.term,
      within: [],
      text: 'x',
      scheme: null,
      origin: 'user' as const,
      location: null,
      stated: false,
    };
    const { field } = await drawn({ ...SLOT, entries: [given], requirement: 'required' });

    expect(asteriskColor(field)).toBe(colorOf('--color-text'));
  });

  it('frames a wrong value in the colour of danger', async () => {
    const typed = {
      number: SLOT.number,
      term: SLOT.term,
      within: [],
      text: 'x',
      scheme: null,
      origin: 'user' as const,
      location: null,
      stated: false,
    };
    const { field } = await drawn({ ...SLOT, entries: [typed], problems: ['notADate'] });

    expect(field.getAttribute('aria-invalid')).toBe('true');
    expect(getComputedStyle(field).borderTopColor).toBe(colorOf('--color-danger'));
  });
});

describe('the menu of the problems in the status bar', () => {
  it('leads through the section of a problem to its field', async () => {
    await page.viewport(WIDE_WINDOW_WIDTH, WINDOW_HEIGHT);
    const missing: DraftSlot = { ...SLOT, problems: ['missing'], requirement: 'required' };
    toOpen.push({
      kind: 'drafted',
      draft: { ...draftOf(1, 'first.pdf', false), slots: [missing] },
    });
    await openDraft();
    const problems = document.querySelector<HTMLButtonElement>(
      '.status-bar__items--end button[aria-haspopup="menu"]',
    );
    if (problems === null) {
      throw new Error('no menu of problems');
    }

    await userEvent.click(problems);
    await userEvent.keyboard('{ArrowRight}');
    await userEvent.keyboard('{Enter}');
    await settled();
    expect(document.querySelector('[role="menu"]')).toBeNull();
    expect(document.activeElement?.closest('.field')).not.toBeNull();
  });
});

describe('the view of each tab', () => {
  it('keeps where a tab was scrolled to while another is shown', async () => {
    toOpen.push(
      { kind: 'checked', id: 1, check: checkOf('long.xml', 200) },
      { kind: 'checked', id: 2, check: checkOf('short.xml', 1) },
    );
    await openCheck();
    const panel = (): HTMLElement | null =>
      document.querySelector<HTMLElement>('main [role="tabpanel"]:not([inert]) .check__result');
    const long = panel();
    if (long === null) {
      throw new Error('no panel of the long check');
    }
    long.scrollTop = SCROLLED_DOWN;
    expect(long.scrollTop).toBeGreaterThan(0);
    const scrolled = long.scrollTop;

    await openCheck();
    expect(tabNames()).toEqual(['long.xml', '*short.xml']);
    expect(panel()?.scrollTop).toBe(0);
    await userEvent.click(tabNamed('long.xml'));
    await settled();
    expect(panel()).toBe(long);
    expect(long.scrollTop).toBe(scrolled);
  });
});

describe('the control the keys move to after a click', () => {
  it('is drawn as the focus of the keyboard among the tabs', async () => {
    toOpen.push(
      { kind: 'drafted', draft: draftOf(1, 'first.pdf', false) },
      { kind: 'drafted', draft: draftOf(2, 'second.pdf', false) },
    );
    await openDraft();
    await openDraft();
    await userEvent.click(tabNamed('first.pdf'));
    await settled();
    await userEvent.keyboard('{ArrowRight}');
    await settled();
    const on = document.activeElement;
    expect(on?.closest('[role="tab"]')).toBe(tabNamed('second.pdf'));
    expect(on === null ? false : drawnFocused(on)).toBe(true);
  });

  it('leaves the keys of the zoom to the PDF, from its toolbar as well', async () => {
    toOpen.push({ kind: 'drafted', draft: draftOf(1, 'first.pdf', false) });
    await openDraft();
    const larger = found(`.pdf-view__tools button[aria-label="${i18n.t('draft.pdf.larger')}"]`);
    const zoom = (): string => found('.pdf-view__tools [role="combobox"]').textContent;
    await userEvent.click(page.elementLocator(larger));
    await settled();
    const before = zoom();
    await userEvent.keyboard('{Control>}+{/Control}');
    await settled();
    expect(zoom()).not.toBe(before);
    expect(settings.shown.zoom).toBe(ZOOM_WHOLE);
  });

  it('is drawn as the focus of the keyboard in the toolbar of the PDF', async () => {
    toOpen.push({ kind: 'drafted', draft: draftOf(1, 'first.pdf', false) });
    await openDraft();
    const first = document.querySelector<HTMLElement>('.pdf-view__tools [role="toolbar"] button');
    if (first === null) {
      throw new Error('no toolbar of the PDF');
    }
    await userEvent.click(first);
    await settled();
    await userEvent.keyboard('{ArrowRight}');
    await settled();
    const on = document.activeElement;
    expect(on).not.toBe(first);
    expect(on === null ? false : drawnFocused(on)).toBe(true);
  });
});

describe('the menu of a text field', () => {
  /** The field of the page in the toolbar of the PDF. */
  async function pageField(): Promise<HTMLInputElement> {
    toOpen.push({ kind: 'drafted', draft: draftOf(1, 'first.pdf', false) });
    await openDraft();
    const field = document.querySelector<HTMLInputElement>('.pdf-view__tools input');
    if (field === null) {
      throw new Error('no field of the page');
    }
    return field;
  }

  /** The entries of the open menu of the field, by name, and whether each can be chosen. */
  function entries(): Record<string, boolean> {
    const menu = document.querySelector(`[role="menu"][aria-label="${i18n.t('textMenu.label')}"]`);
    return Object.fromEntries(
      [...(menu?.querySelectorAll('[role="menuitem"]') ?? [])].map((entry) => [
        entry.querySelector('.menu__label')?.textContent.trim() ?? '',
        entry.getAttribute('aria-disabled') !== 'true',
      ]),
    );
  }

  function entryNamed(name: string): HTMLElement {
    const found = [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find(
      (entry) => entry.querySelector('.menu__label')?.textContent.trim() === name,
    );
    if (found === undefined) {
      throw new Error(`no entry ${name}`);
    }
    return found;
  }

  it('opens in place of the one of the web view, with what can be done', async () => {
    clipboard = '3';
    const field = await pageField();
    field.focus();
    field.select();
    await userEvent.click(field, { button: 'right' });
    await settled();
    expect(entries()).toEqual({
      [i18n.t('textMenu.cut')]: true,
      [i18n.t('textMenu.copy')]: true,
      [i18n.t('textMenu.paste')]: true,
      [i18n.t('textMenu.selectAll')]: false,
    });
  });

  it('pastes what the clipboard holds in place of what is selected', async () => {
    clipboard = '3';
    const field = await pageField();
    field.focus();
    field.select();
    await userEvent.click(field, { button: 'right' });
    await settled();
    await userEvent.click(entryNamed(i18n.t('textMenu.paste')));
    await settled();
    expect(field.value).toBe('3');
    expect(document.activeElement).toBe(field);
  });

  it('takes a paste of the menu back on Ctrl+Z', async () => {
    clipboard = '3';
    const field = await pageField();
    field.focus();
    field.select();
    await userEvent.click(field, { button: 'right' });
    await settled();
    await userEvent.click(entryNamed(i18n.t('textMenu.paste')));
    await settled();
    expect(field.value).toBe('3');
    await userEvent.keyboard('{Control>}z{/Control}');
    await settled();
    expect(field.value).toBe('1');
  });

  it('cuts what is selected, and takes it back on Ctrl+Z', async () => {
    const field = await pageField();
    field.focus();
    field.select();
    await userEvent.click(field, { button: 'right' });
    await settled();
    await userEvent.click(entryNamed(i18n.t('textMenu.cut')));
    await settled();
    expect([field.value, ...copied]).toEqual(['', '1']);
    await userEvent.keyboard('{Control>}z{/Control}');
    await settled();
    expect(field.value).toBe('1');
  });

  it('copies what is selected onto the clipboard', async () => {
    const field = await pageField();
    field.focus();
    field.select();
    await userEvent.click(field, { button: 'right' });
    await settled();
    await userEvent.click(entryNamed(i18n.t('textMenu.copy')));
    await settled();
    expect(copied).toEqual(['1']);
  });

  it('offers no Paste where the clipboard holds no text', async () => {
    const field = await pageField();
    await userEvent.click(field, { button: 'right' });
    await settled();
    expect(entries()[i18n.t('textMenu.paste')]).toBe(false);
  });
});

describe('a right click beside every menu', () => {
  it('opens no menu of the web view', () => {
    const asked = new MouseEvent('contextmenu', { bubbles: true, cancelable: true });
    document.body.dispatchEvent(asked);
    expect(asked.defaultPrevented).toBe(true);
  });
});

describe('the help of a field in the form', () => {
  /** Enough places for the form to scroll. */
  const PLACES = 30;

  it('closes once its mark is scrolled out of the form, though its field is still seen, and shows no hint after', async () => {
    const slots = Array.from({ length: PLACES }, (_, index) => ({ ...SLOT, number: index + 1 }));
    toOpen.push({ kind: 'drafted', draft: { ...draftOf(1, 'first.pdf', false), slots } });
    await openDraft();
    const form = document.querySelector<HTMLElement>('.draft__form');
    const field = form?.querySelector<HTMLElement>('.field');
    const mark = field?.querySelector<HTMLElement>('.control-mark');
    if (
      form === null ||
      field === undefined ||
      field === null ||
      mark === undefined ||
      mark === null
    ) {
      throw new Error('no field with a help');
    }
    await userEvent.click(mark);
    await settled();
    expect(mark.getAttribute('aria-expanded')).toBe('true');
    for (const each of document.querySelectorAll<HTMLElement>('.tooltip')) {
      each.style.setProperty(FOCUS_DELAY_TOKEN, '0ms');
    }
    // The pointer goes first: left on the mark, it would bring the hint as
    // the mark comes back under it.
    await userEvent.hover(page.elementLocator(found('.status-bar')));
    // Just past the mark: the rest of its field is still seen.
    form.scrollTop += mark.getBoundingClientRect().bottom - form.getBoundingClientRect().top + 1;
    await settled();
    await settled();
    expect(field.getBoundingClientRect().bottom).toBeGreaterThan(form.getBoundingClientRect().top);
    await expect.poll(() => mark.getAttribute('aria-expanded')).toBe('false');
    // Scrolled back, the mark that has the focus again shows no hint: the
    // pointer, not the keyboard, was used last.
    form.scrollTop = 0;
    await settled();
    await settled();
    expect(document.activeElement).toBe(mark);
    expect(document.querySelector('.overlay--tooltip.overlay--shown')).toBeNull();
  });
});
