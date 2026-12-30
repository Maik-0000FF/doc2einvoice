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
const ways = (): HTMLButtonElement[] => [
  ...target.querySelectorAll<HTMLButtonElement>('li button'),
];
const button = (label: string): HTMLButtonElement | undefined =>
  [...target.querySelectorAll('button')].find((each) => each.textContent.includes(label));

const BOTH: HoldsInvoice = {
  kind: 'holdsInvoice',
  asked: 1,
  name: 'march.pdf',
  invoiceRefused: null,
  pagesRefused: null,
};

function ask(props: {
  asked?: HoldsInvoice;
  running?: 'check' | 'invoice' | 'pages';
  refused?: string;
}): void {
  component = mount(HoldsInvoiceQuestion, {
    target,
    props: { asked: BOTH, ...props, onanswer: (answer: string) => told.push(answer) },
  });
  flushSync();
}

function press(label: string): void {
  button(label)?.click();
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
  ['embedded.invoice', 'invoice'],
  ['embedded.pages', 'pages'],
] as const)('names the PDF, tells the way %s and stays until it is gone', (label, answer) => {
  ask({});
  expect(dialog()?.textContent).toContain('march.pdf');
  press(i18n.t(label));
  expect(told).toEqual([answer]);
  expect(dialog()).not.toBeNull();
});

it('begins at the check, the first of the three', () => {
  ask({});
  expect(ways()).toHaveLength(3);
  expect(document.activeElement).toBe(ways()[0]);
  expect(ways()[0]?.textContent).toContain(i18n.t('app.check'));
});

it('goes when it is cancelled', () => {
  ask({});
  press(i18n.t('embedded.cancel'));
  expect(told).toEqual(['cancel']);
  expect(dialog()).toBeNull();
});

it('says of a scan and of an e-invoice too large why they are not drafted', () => {
  ask({
    asked: {
      ...BOTH,
      invoiceRefused: { reason: 'invoiceTooLarge' },
      pagesRefused: { reason: 'noText' },
    },
  });
  expect(ways()[1]?.textContent).toContain(i18n.t('draft.refusal.invoiceTooLarge'));
  expect(ways()[2]?.textContent).toContain(i18n.t('embedded.noText'));
  press(i18n.t('embedded.invoice'));
  press(i18n.t('embedded.pages'));
  expect(told).toEqual([]);
});

it('is held while a way runs', () => {
  ask({ running: 'invoice' });
  press(i18n.t('embedded.cancel'));
  press(i18n.t('app.check'));
  expect(told).toEqual([]);
  expect(dialog()).not.toBeNull();
});

it('says why a way was refused, and takes another', () => {
  ask({ refused: 'Too large.' });
  expect(target.querySelector('[role="alert"]')?.textContent).toBe('Too large.');
  press(i18n.t('embedded.pages'));
  expect(told).toEqual(['pages']);
});
