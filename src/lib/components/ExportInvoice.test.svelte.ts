// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The export of the e-invoice of a draft, row by row of its table
// (ExportInvoice.svelte).

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { DEFAULT_SETTINGS, settings } from '#lib/app/settings.svelte.ts';
import type { ExportAsked } from '#lib/draft/export.ts';
import { i18n } from '#lib/i18n/i18n.svelte.ts';
import type { ExportOutcome } from '#lib/ipc/bindings/ExportOutcome.ts';
import type { Settings } from '#lib/ipc/bindings/Settings.ts';
import type { SyntaxKind } from '#lib/ipc/bindings/SyntaxKind.ts';

import ExportInvoice from './ExportInvoice.svelte';

// What the core was asked to export, and what it answers.
const sent: [number, number, SyntaxKind][] = [];
let answer: () => Promise<ExportOutcome>;
vi.mock('#lib/ipc/export-invoice.ts', () => ({
  exportInvoice: (draft: number, revision: number, syntax: SyntaxKind): Promise<ExportOutcome> => {
    sent.push([draft, revision, syntax]);
    return answer();
  },
}));
vi.mock('#lib/ipc/settings.ts', () => ({
  keepSettings: (kept: Settings): Promise<Settings> => Promise.resolve(kept),
}));

const ASKED: ExportAsked = {
  draft: 7,
  revision: 3,
  lookAt: [{ name: 'export.lookAt.derivedOne' }],
  ofInvoice: false,
};

let target: HTMLElement;
let component: { start: (asked: ExportAsked) => void } | undefined;
let exported: string[];

const dialog = (): HTMLDialogElement | null => document.querySelector('dialog[open]');
const button = (label: string): HTMLButtonElement => {
  const found = [
    ...document.querySelectorAll<HTMLButtonElement>('dialog[open] .dialog__actions button'),
    ...document.querySelectorAll<HTMLButtonElement>('dialog[open] button'),
  ].find((each) => each.textContent.trim() === label);
  if (found === undefined) {
    throw new Error(`no button ${label}`);
  }
  return found;
};
const tickBox = (): void => {
  document.querySelector<HTMLButtonElement>('dialog[open] [role="checkbox"]')?.click();
  flushSync();
};
const settled = async (): Promise<void> => {
  await new Promise((resolve) => setTimeout(resolve, 0));
  flushSync();
};
async function press(label: string): Promise<void> {
  button(label).click();
  await settled();
}

function begin(agreed: boolean): void {
  settings.start({ ...DEFAULT_SETTINGS, exportNoticeAgreed: agreed });
  component?.start(ASKED);
  flushSync();
}

const CONFIRM = 'app.export';

beforeEach(() => {
  HTMLDialogElement.prototype.showModal = function (this: HTMLDialogElement) {
    this.setAttribute('open', '');
  };
  HTMLDialogElement.prototype.close = function (this: HTMLDialogElement) {
    this.removeAttribute('open');
    this.dispatchEvent(new Event('close'));
  };
  sent.length = 0;
  exported = [];
  answer = () => Promise.resolve({ kind: 'exported', name: 'invoice.xml' });
  target = document.createElement('div');
  document.body.append(target);
  component = mount(ExportInvoice, {
    target,
    props: { onexported: (name: string) => exported.push(name) },
  });
  flushSync();
});

afterEach(() => {
  if (component !== undefined) {
    void unmount(component);
    component = undefined;
  }
  target.remove();
  settings.start(DEFAULT_SETTINGS);
});

describe('before the first export', () => {
  it('asks to agree to the notice, keeps that, and goes on to the dialog', async () => {
    begin(false);
    expect(dialog()?.textContent).toContain(i18n.t('export.notice.liability'));
    expect(button(i18n.t('export.notice.continue')).disabled).toBe(true);
    tickBox();
    await press(i18n.t('export.notice.continue'));
    expect(settings.kept.exportNoticeAgreed).toBe(true);
    expect(dialog()?.textContent).toContain(i18n.t('export.title'));
  });

  it('asks again the next time where it was cancelled', async () => {
    begin(false);
    await press(i18n.t('export.cancel'));
    expect(dialog()).toBeNull();
    expect(settings.kept.exportNoticeAgreed).toBe(false);
    component?.start(ASKED);
    flushSync();
    expect(dialog()?.textContent).toContain(i18n.t('export.notice.title'));
  });
});

describe('the dialog', () => {
  it('names what is worth a look and exports only once confirmed', async () => {
    begin(true);
    expect(dialog()?.textContent).toContain(i18n.t('export.lookAt.derivedOne'));
    expect(button(i18n.t(CONFIRM)).disabled).toBe(true);
    tickBox();
    await press(i18n.t(CONFIRM));
    expect(sent).toEqual([[7, 3, 'ubl']]);
    expect(exported).toEqual(['invoice.xml']);
    expect(dialog()).toBeNull();
    // Each export is confirmed anew.
    component?.start(ASKED);
    flushSync();
    expect(button(i18n.t(CONFIRM)).disabled).toBe(true);
  });

  it('keeps the format chosen for the next time', async () => {
    begin(true);
    const [, cii] = document.querySelectorAll<HTMLButtonElement>('dialog[open] [role="radio"]');
    cii?.click();
    await settled();
    expect(settings.kept.exportSyntax).toBe('cii');
    tickBox();
    await press(i18n.t(CONFIRM));
    expect(sent).toEqual([[7, 3, 'cii']]);
  });

  it('cannot be closed or sent twice while the core is at work', async () => {
    let finish: (outcome: ExportOutcome) => void = () => undefined;
    answer = () =>
      new Promise((resolve) => {
        finish = resolve;
      });
    begin(true);
    tickBox();
    await press(i18n.t(CONFIRM));
    expect(button(i18n.t(CONFIRM)).disabled).toBe(true);
    expect(button(i18n.t('export.cancel')).disabled).toBe(true);
    finish({ kind: 'cancelled' });
    await settled();
    // The file dialog cancelled: as it was, still confirmed.
    expect(sent).toHaveLength(1);
    expect(exported).toEqual([]);
    expect(button(i18n.t(CONFIRM)).disabled).toBe(false);
  });

  it('stays and says why nothing was written, until another format is chosen', async () => {
    answer = () =>
      Promise.resolve({
        kind: 'notExpressible',
        gap: { reason: 'lacks', needed: 'BT-110' },
        otherCan: true,
      });
    begin(true);
    tickBox();
    await press(i18n.t(CONFIRM));
    const alert = dialog()?.querySelector('[role="alert"]');
    expect(alert?.textContent).toContain(i18n.termName('BT-110'));
    expect(alert?.textContent).toContain('CII');
    document.querySelectorAll<HTMLButtonElement>('dialog[open] [role="radio"]')[1]?.click();
    await settled();
    expect(dialog()?.querySelector('[role="alert"]')).toBeNull();
  });

  it('lists the rules an invoice breaks', async () => {
    answer = () =>
      Promise.resolve({
        kind: 'rejected',
        check: {
          fileName: 'invoice.xml',
          embedded: false,
          draftable: true,
          syntax: 'ubl',
          profile: 'en16931',
          specificationIdentifier: null,
          ruleCoverage: 'applied',
          conforms: false,
          schemaFindings: [{ code: 'cvc-1', message: 'Missing.', location: '/Invoice' }],
          ruleSets: [],
        },
      });
    begin(true);
    tickBox();
    await press(i18n.t(CONFIRM));
    expect(dialog()?.textContent).toContain(i18n.t('export.rejected'));
    expect(dialog()?.textContent).toContain('cvc-1');
  });

  it('exports nothing more once the draft is not the one compared', async () => {
    answer = () => Promise.resolve({ kind: 'changed' });
    begin(true);
    tickBox();
    await press(i18n.t(CONFIRM));
    expect(dialog()?.textContent).toContain(i18n.t('export.changed'));
    tickBox();
    expect(button(i18n.t(CONFIRM)).disabled).toBe(true);
    document.querySelectorAll<HTMLButtonElement>('dialog[open] [role="radio"]')[1]?.click();
    await settled();
    expect(dialog()?.textContent).toContain(i18n.t('export.changed'));
    expect(sent).toHaveLength(1);
  });

  it('says that exporting failed where the core cannot be reached', async () => {
    answer = () => Promise.reject(new Error('no core'));
    begin(true);
    tickBox();
    await press(i18n.t(CONFIRM));
    expect(dialog()?.textContent).toContain(i18n.t('export.internal'));
  });

  it('goes with the tab of its draft', async () => {
    answer = () => Promise.resolve({ kind: 'closed' });
    begin(true);
    tickBox();
    await press(i18n.t(CONFIRM));
    expect(dialog()).toBeNull();
    expect(exported).toEqual([]);
  });
});
