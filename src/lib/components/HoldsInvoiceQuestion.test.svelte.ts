// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The question before a PDF is opened that holds an e-invoice, row by row of
// its table (HoldsInvoiceQuestion.svelte).

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, it } from 'vitest';

import { i18n } from '#lib/i18n/i18n.svelte.ts';
import type { HoldsInvoice } from '#lib/ipc/draft-invoice.ts';

import HoldsInvoiceQuestion from './HoldsInvoiceQuestion.svelte';

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let told: string[];

const dialog = (): HTMLDialogElement | null => target.querySelector('dialog[open]');
const labels = (): string[] =>
  [...target.querySelectorAll('.dialog__actions button')].map((each) => each.textContent.trim());

function ask(canDraft: boolean): void {
  const asked: HoldsInvoice = { kind: 'holdsInvoice', asked: 1, name: 'march.pdf', canDraft };
  component = mount(HoldsInvoiceQuestion, {
    target,
    props: { asked, onanswer: (answer: string) => told.push(answer) },
  });
  flushSync();
}

function press(label: string): void {
  [...target.querySelectorAll<HTMLButtonElement>('.dialog__actions button')]
    .find((each) => each.textContent.trim() === label)
    ?.click();
  flushSync();
}

beforeEach(() => {
  HTMLDialogElement.prototype.showModal = function (this: HTMLDialogElement) {
    this.setAttribute('open', '');
  };
  HTMLDialogElement.prototype.close = function (this: HTMLDialogElement) {
    this.removeAttribute('open');
    this.dispatchEvent(new Event('close'));
  };
  told = [];
  target = document.createElement('div');
  document.body.append(target);
});

afterEach(() => {
  if (component !== undefined) {
    void unmount(component);
    component = undefined;
  }
  target.remove();
});

it.each([
  ['app.check', 'check'],
  ['embedded.draft', 'draft'],
  ['embedded.cancel', 'cancel'],
] as const)('names the PDF, tells the answer %s and goes', (label, answer) => {
  ask(true);
  expect(dialog()?.textContent).toContain('march.pdf');
  press(i18n.t(label));
  expect(told).toEqual([answer]);
  expect(dialog()).toBeNull();
});

it('offers no draft of a scan, and does not speak of one', () => {
  ask(false);
  expect(labels()).toEqual([i18n.t('embedded.cancel'), i18n.t('app.check')]);
  expect(dialog()?.textContent).toContain(i18n.t('embedded.scan', { name: 'march.pdf' }));
});
