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

import { flushSync, mount, tick, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { DraftOutcome } from '#lib/ipc/bindings/DraftOutcome.ts';
import type { DraftPage } from '#lib/ipc/bindings/DraftPage.ts';
import type { DraftSlot } from '#lib/ipc/bindings/DraftSlot.ts';
import type { InvoiceDraft as Draft } from '#lib/ipc/bindings/InvoiceDraft.ts';

import InvoiceDraft from './InvoiceDraft.svelte';

/** The drafts the core answers with, one for each file read, in order. */
const answers: DraftOutcome[] = [];

vi.mock('#lib/ipc/draft-invoice.ts', () => ({
  draftInvoice: (): Promise<DraftOutcome> =>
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
    },
  ],
  read: null,
  problems: [],
  adjustment: null,
};

function drafted(id: number, pages: number, slots: DraftSlot[] = []): DraftOutcome {
  const draft: Draft = {
    id,
    revision: 0,
    fileName: `invoice-${String(id)}.pdf`,
    profile: 'en16931',
    conversion: 'incomplete',
    slots,
    groupProblems: [],
    pages: Array.from({ length: pages }, () => A4),
    pagesDrawable: true,
  };
  return { kind: 'drafted', draft };
}

/** The width the view has in these tests, in CSS pixels. */
const VIEW_WIDTH = 600;

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;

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
  // Nor does it scroll; the view scrolls to a framed place.
  HTMLElement.prototype.scrollTo = (): void => undefined;
  target = document.createElement('div');
  document.body.append(target);
});

afterEach(() => {
  if (component !== undefined) {
    void unmount(component);
    component = undefined;
  }
  target.remove();
  answers.length = 0;
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

/** Reads the next file, as a click on the button does, and lets the pages arrive. */
async function readNext(): Promise<void> {
  const open = target.querySelector('button');
  open?.click();
  await vi.runAllTimersAsync();
  flushSync();
  await tick();
  await vi.runAllTimersAsync();
  flushSync();
}

/** The addresses of the pages the view shows. */
function shownPages(): string[] {
  return [...target.querySelectorAll<HTMLImageElement>('.pdf-view__image')].map(
    (image) => image.getAttribute('src') ?? '',
  );
}

describe('InvoiceDraft beside the pages of its PDF', () => {
  it('shows the pages of the file read last, and none of the one before', async () => {
    answers.push(drafted(1, 1), drafted(2, 2));
    component = mount(InvoiceDraft, { target });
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
    component = mount(InvoiceDraft, { target });
    flushSync();
    await readNext();
    const frames = (): number => target.querySelectorAll('.pdf-view__mark--focused').length;
    const field = target.querySelector<HTMLElement>('.draft__form input');
    const pages = target.querySelector<HTMLElement>('.pdf-view__scroller');
    const elsewhere = target.querySelector<HTMLElement>('.draft > button');
    if (field === null || pages === null || elsewhere === null) {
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

    elsewhere.focus();
    await vi.runAllTimersAsync();
    flushSync();
    expect(frames()).toBe(0);
  });

  /** Draws a draft with one framed row, the focus from that row into the view. */
  async function lookIntoView(): Promise<{
    frames: () => number;
    pages: HTMLElement;
    toggle: HTMLElement;
  }> {
    answers.push(drafted(1, 1, [READ_NUMBER]));
    component = mount(InvoiceDraft, { target });
    flushSync();
    await readNext();
    const field = target.querySelector<HTMLElement>('.draft__form input');
    const pages = target.querySelector<HTMLElement>('.pdf-view__scroller');
    const toggle = target.querySelector<HTMLElement>('.draft > button');
    if (field === null || pages === null || toggle === null) {
      throw new Error('the draft was not drawn');
    }
    field.focus();
    pages.focus();
    await settle();
    return {
      frames: () => target.querySelectorAll('.pdf-view__mark--focused').length,
      pages,
      toggle,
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

  it('forgets the frame when the view is hidden with the focus in it', async () => {
    const { toggle } = await lookIntoView();
    toggle.click();
    await settle();
    toggle.click();
    await settle();
    expect(target.querySelectorAll('.pdf-view__mark--focused')).toHaveLength(0);
  });
});
