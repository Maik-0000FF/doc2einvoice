// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The text of the pages of the view in a real browser: laid over the drawn
// pages, and copied by the menu of the program.
//
// | What happens                              | Expected                       |
// | ----------------------------------------- | ------------------------------ |
// | the view shows a page with text           | its words laid over it         |
// | the page as it is drawn                   | no part of a selection         |
// | a right click on selected text            | the menu of the text, Copy     |
// |                                           | usable                         |
// | Copy chosen                               | the selected text on the       |
// |                                           | clipboard                      |
// | a right click on text, nothing selected   | Copy not usable                |
// | the view without the text of its pages    | no text over them, no menu     |

import '#lib/styles/tokens.css';
import '#lib/styles/base.css';
import '#lib/styles/states.css';

import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { flushSync, mount, tick, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { userEvent } from 'vitest/browser';

import type { PageText } from '#lib/ipc/bindings/PageText.ts';
import { COPY_TEXT_COMMAND } from '#lib/ipc/clipboard.ts';

import PdfView from './PdfView.svelte';

/** The one page of the tests, in points. */
const PAGE = { width: 300, height: 200 };

/** A picture that stands for a drawn page: one white pixel. */
const BLANK =
  'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8/x8AAwMCAO+ip1sAAAAASUVORK5CYII=';

const TEXT: PageText = {
  lines: [
    {
      words: [
        { text: 'Invoice', left: 20, top: 20, width: 60, height: 12 },
        { text: '4711', left: 90, top: 20, width: 30, height: 12 },
      ],
      endsBlock: true,
    },
  ],
};

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let copied: string[];

/** Shows the view of the page, with its text where `withText`. */
async function show(withText: boolean): Promise<void> {
  target = document.createElement('div');
  target.style.width = '500px';
  target.style.height = '400px';
  document.body.append(target);
  component = mount(PdfView, {
    target,
    props: {
      pages: [PAGE],
      source: () => BLANK,
      say: (key: string) => key,
      text: withText ? () => Promise.resolve(TEXT) : undefined,
    },
  });
  flushSync();
  await expect.poll(() => document.querySelector('.text-layer') !== null).toBe(withText);
  await tick();
}

const word = (text: string): HTMLElement => {
  const found = [...document.querySelectorAll<HTMLElement>('.text-layer__word')].find(
    (span) => span.textContent === text,
  );
  if (found === undefined) {
    throw new Error(`no word ${text}`);
  }
  return found;
};

const copyEntry = (): HTMLElement | null =>
  [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find((item) =>
    item.textContent.includes('textMenu.copy'),
  ) ?? null;

beforeEach(() => {
  copied = [];
  mockIPC((command, payload) => {
    if (command === COPY_TEXT_COMMAND) {
      copied.push(String((payload as { text?: unknown } | undefined)?.text));
      return true;
    }
    return null;
  });
});

afterEach(async () => {
  if (component !== undefined) {
    await unmount(component);
    component = undefined;
  }
  target.remove();
  window.getSelection()?.removeAllRanges();
  clearMocks();
});

describe('the text of the pages of the view', () => {
  it('lays the words over the page', async () => {
    await show(true);
    expect(word('Invoice')).toBeTruthy();
    expect(word('4711')).toBeTruthy();
  });

  it('keeps the drawn page out of a selection', async () => {
    await show(true);
    await expect.poll(() => document.querySelector('.pdf-view__image') !== null).toBe(true);
    const image = document.querySelector('.pdf-view__image');
    const style = image === null ? undefined : getComputedStyle(image);
    // As the engine at hand names the property.
    const kept = [style?.userSelect, style?.getPropertyValue('-webkit-user-select')];
    expect(kept).toContain('none');
  });

  it('copies the text selected by the menu of the text', async () => {
    await show(true);
    window.getSelection()?.selectAllChildren(word('Invoice'));
    await userEvent.click(word('Invoice'), { button: 'right' });
    await expect.poll(copyEntry).not.toBeNull();
    expect(copyEntry()?.getAttribute('aria-disabled')).not.toBe('true');
    await userEvent.click(copyEntry() ?? document.body);
    await expect.poll(() => copied).toEqual(['Invoice']);
  });

  it('offers Copy unusable where nothing is selected', async () => {
    await show(true);
    window.getSelection()?.removeAllRanges();
    await userEvent.click(word('4711'), { button: 'right' });
    await expect.poll(copyEntry).not.toBeNull();
    expect(copyEntry()?.getAttribute('aria-disabled')).toBe('true');
  });

  it('lays no text over the page and opens no menu without its text', async () => {
    await show(false);
    expect(document.querySelector('.text-layer')).toBeNull();
    const page = document.querySelector<HTMLElement>('.pdf-view__page');
    await userEvent.click(page ?? document.body, { button: 'right' });
    expect(document.querySelector('[role="menu"]')).toBeNull();
  });
});
