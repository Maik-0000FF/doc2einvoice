// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The question before a draft with changes not saved is let go, row by row
// of its table
// (CloseQuestion.svelte).

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import { i18n } from '#lib/i18n/i18n.svelte.ts';

import CloseQuestion from './CloseQuestion.svelte';

const NAME = 'invoice-2026-12.pdf';

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let asked = $state<readonly { key: number; name: string }[]>();
// What was answered, in order.
let answered: string[];

const dialog = (): HTMLDialogElement | null => document.querySelector('dialog[open]');
const press = (name: string): void => {
  [...document.querySelectorAll<HTMLButtonElement>('dialog[open] button')]
    .find((each) => each.textContent.trim() === name)
    ?.click();
  flushSync();
};

beforeEach(() => {
  HTMLDialogElement.prototype.showModal = function (this: HTMLDialogElement) {
    this.setAttribute('open', '');
  };
  HTMLDialogElement.prototype.close = function (this: HTMLDialogElement) {
    this.removeAttribute('open');
    this.dispatchEvent(new Event('close'));
  };
  asked = undefined;
  answered = [];
  target = document.createElement('div');
  document.body.append(target);
  component = mount(CloseQuestion, {
    target,
    props: {
      get asked() {
        return asked;
      },
      set asked(next: readonly { key: number; name: string }[] | undefined) {
        asked = next;
      },
      onsave: (keys: readonly number[]) => {
        answered.push(`save ${keys.join(' ')}`);
      },
      onsaverow: (key: number) => {
        answered.push(`save row ${String(key)}`);
      },
      ondiscardrow: (key: number) => {
        answered.push(`discard row ${String(key)}`);
      },
      ondiscard: () => {
        answered.push('discard');
      },
      oncancel: () => {
        answered.push('cancel');
      },
    },
  });
  flushSync();
});

afterEach(() => {
  if (component !== undefined) {
    void unmount(component);
    component = undefined;
  }
  target.remove();
});

describe('CloseQuestion', () => {
  it('asks only while a draft is named, by its name', () => {
    expect(dialog()).toBeNull();
    asked = [{ key: 1, name: NAME }];
    flushSync();
    expect(dialog()?.textContent).toContain(i18n.t('app.closeDraft.title', { name: NAME }));
  });

  it('saves by Save, and is gone', () => {
    asked = [{ key: 1, name: NAME }];
    flushSync();
    press(i18n.t('app.closeDraft.save'));
    expect(answered).toEqual(['save 1']);
    expect(asked).toBeUndefined();
  });

  it('saves by Enter while the focus rests on the question itself', () => {
    asked = [{ key: 1, name: NAME }];
    flushSync();
    dialog()?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
    flushSync();
    expect(answered).toEqual(['save 1']);
  });

  it("goes on without saving by Don't save", () => {
    asked = [{ key: 1, name: NAME }];
    flushSync();
    press(i18n.t('app.closeDraft.discard'));
    expect(answered).toEqual(['discard']);
    expect(asked).toBeUndefined();
  });

  it("sets Don't save apart on the left, then Cancel before Save, on every system", () => {
    asked = [{ key: 1, name: NAME }];
    flushSync();
    const start = document.querySelector('dialog[open] .dialog__actions-start');
    expect(start?.textContent.trim()).toBe(i18n.t('app.closeDraft.discard'));
    const names = [
      ...document.querySelectorAll<HTMLButtonElement>('dialog[open] .dialog__actions button'),
    ].map((each) => each.textContent.trim());
    expect(names).toEqual([
      i18n.t('app.closeDraft.discard'),
      i18n.t('app.closeDraft.cancel'),
      i18n.t('app.closeDraft.save'),
    ]);
  });

  it('lists several drafts, ticked, and saves only those still ticked', () => {
    const other = 'invoice-2026-11.pdf';
    asked = [
      { key: 1, name: NAME },
      { key: 2, name: other },
    ];
    flushSync();
    expect(dialog()?.textContent).toContain(i18n.t('app.closeDrafts.title', { count: 2 }));
    const ticks = [
      ...document.querySelectorAll<HTMLButtonElement>('dialog[open] [role="checkbox"]'),
    ];
    expect(ticks.map((each) => each.getAttribute('aria-checked'))).toEqual(['true', 'true']);
    ticks[1]?.click();
    flushSync();
    const save = [
      ...document.querySelectorAll<HTMLButtonElement>('dialog[open] .dialog__actions button'),
    ].at(-1);
    save?.click();
    flushSync();
    expect(answered).toEqual(['save 1']);
    expect(asked).toBeUndefined();
  });

  it('saves or discards a single row at once, and keeps asking', () => {
    asked = [
      { key: 1, name: NAME },
      { key: 2, name: 'invoice-2026-11.pdf' },
    ];
    flushSync();
    press(i18n.t('app.closeDrafts.discardRow'));
    const rowSave = document.querySelector<HTMLButtonElement>(
      'dialog[open] .close-question__row button.control-button--small',
    );
    rowSave?.click();
    flushSync();
    expect(answered).toEqual(['discard row 1', 'save row 1']);
    expect(asked).toHaveLength(2);
  });

  it('rests Save while no draft is ticked', () => {
    asked = [
      { key: 1, name: NAME },
      { key: 2, name: 'invoice-2026-11.pdf' },
    ];
    flushSync();
    for (const tick of document.querySelectorAll<HTMLButtonElement>(
      'dialog[open] [role="checkbox"]',
    )) {
      tick.click();
    }
    flushSync();
    const save = [
      ...document.querySelectorAll<HTMLButtonElement>('dialog[open] .dialog__actions button'),
    ].at(-1);
    expect(save?.disabled).toBe(true);
  });

  it('keeps a tick taken off when it asks again after a save', () => {
    const both = [
      { key: 1, name: NAME },
      { key: 2, name: 'invoice-2026-11.pdf' },
      { key: 3, name: 'invoice-2026-10.pdf' },
    ];
    asked = both;
    flushSync();
    document.querySelectorAll<HTMLButtonElement>('dialog[open] [role="checkbox"]')[2]?.click();
    flushSync();
    dialog()?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
    flushSync();
    expect(answered).toEqual(['save 1 2']);
    // The first was not saved: asked again about those left.
    asked = both;
    flushSync();
    const ticks = [
      ...document.querySelectorAll<HTMLButtonElement>('dialog[open] [role="checkbox"]'),
    ].map((each) => each.getAttribute('aria-checked'));
    expect(ticks).toEqual(['true', 'true', 'false']);
  });

  it('reports Cancel, and nothing else', () => {
    asked = [{ key: 1, name: NAME }];
    flushSync();
    press(i18n.t('app.closeDraft.cancel'));
    expect(answered).toEqual(['cancel']);
    expect(asked).toBeUndefined();
  });
});
