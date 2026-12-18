// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// A dialog of text in a real browser, where it is laid out (Dialog.svelte):
//
// | Content                         | Expected                                   |
// | ------------------------------- | ------------------------------------------ |
// | taller than the window          | the title at the top and the button at the |
// |                                 | bottom in view; only the content scrolls   |
// | the same, scrolled to its end   | the title and the button where they were   |
// | short                           | nothing scrolls                            |
// | wide, in a window wider than it | wider than a dialog that is not wide       |
// | wide, in a narrower window      | within the window, its margin kept         |

import '#lib/styles/look.css';
import '#lib/styles/roles.css';
import '#lib/styles/base.css';
import '#lib/styles/states.css';

import { createRawSnippet, flushSync, mount, unmount } from 'svelte';
import { afterEach, describe, expect, it } from 'vitest';
import { page } from 'vitest/browser';

import Dialog from './Dialog.svelte';
import { SUBPIXEL } from './layout-testing.ts';

/** Lines enough to be taller than any window of the tests. */
const MANY_LINES = 200;
/** A window wider than a wide dialog. */
const WIDE_WINDOW = { width: 1400, height: 800 };
/** A window narrower than a wide dialog (55rem). */
const NARROW_WINDOW = { width: 600, height: 800 };

const TITLE = 'About the program';
const CLOSE = 'Close';

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;

function lines(count: number): ReturnType<typeof createRawSnippet> {
  const text = Array.from({ length: count }, (_, index) => `<p>Line ${String(index)}</p>`).join('');
  return createRawSnippet(() => ({ render: () => `<div>${text}</div>` }));
}

function draw(count: number, wide = false): HTMLDialogElement {
  target = document.createElement('div');
  document.body.append(target);
  component = mount(Dialog, {
    target,
    props: { open: true, title: TITLE, closeLabel: CLOSE, wide, children: lines(count) },
  });
  flushSync();
  const dialog = document.querySelector<HTMLDialogElement>('dialog[open]');
  if (dialog === null) {
    throw new Error('the dialog is not open');
  }
  return dialog;
}

function part(dialog: HTMLDialogElement, selector: string): HTMLElement {
  const found = dialog.querySelector<HTMLElement>(selector);
  if (found === null) {
    throw new Error(`no ${selector}`);
  }
  return found;
}

/** Whether a part lies wholly within the dialog as it is drawn. */
function inView(dialog: HTMLDialogElement, element: HTMLElement): boolean {
  const frame = dialog.getBoundingClientRect();
  const box = element.getBoundingClientRect();
  return box.top >= frame.top - SUBPIXEL && box.bottom <= frame.bottom + SUBPIXEL;
}

/** Takes the dialog drawn away again. */
function remove(): void {
  if (component !== undefined) {
    void unmount(component);
    component = undefined;
  }
  target.remove();
}

afterEach(remove);

describe('Dialog of text', () => {
  it('keeps its title and its button in view while its content scrolls', () => {
    const dialog = draw(MANY_LINES);
    const header = part(dialog, '.dialog__header');
    const actions = part(dialog, '.dialog__actions');
    const body = part(dialog, '.dialog__body');

    expect(body.scrollHeight).toBeGreaterThan(body.clientHeight);
    expect(dialog.scrollHeight).toBeLessThanOrEqual(dialog.clientHeight + SUBPIXEL);
    expect(inView(dialog, header)).toBe(true);
    expect(inView(dialog, actions)).toBe(true);

    const before = [header.getBoundingClientRect().top, actions.getBoundingClientRect().top];
    body.scrollTop = body.scrollHeight;
    expect([header.getBoundingClientRect().top, actions.getBoundingClientRect().top]).toEqual(
      before,
    );
  });

  it('scrolls nothing where its content is short', () => {
    const body = part(draw(1), '.dialog__body');

    expect(body.scrollHeight).toBeLessThanOrEqual(body.clientHeight + SUBPIXEL);
  });

  it('is wider where it is wide, in a window that has the room', async () => {
    await page.viewport(WIDE_WINDOW.width, WIDE_WINDOW.height);
    const normal = draw(1).getBoundingClientRect().width;
    remove();
    const wide = draw(1, true).getBoundingClientRect().width;

    expect(wide).toBeGreaterThan(normal);
  });

  it('stays within a window narrower than it is wide, its margin kept', async () => {
    await page.viewport(NARROW_WINDOW.width, NARROW_WINDOW.height);
    const frame = draw(1, true).getBoundingClientRect();

    expect(frame.left).toBeGreaterThan(0);
    expect(frame.right).toBeLessThan(window.innerWidth);
    expect(Math.abs(frame.left - (window.innerWidth - frame.right))).toBeLessThanOrEqual(SUBPIXEL);
  });
});
