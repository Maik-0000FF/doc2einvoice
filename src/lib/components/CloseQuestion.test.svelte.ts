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
let asked = $state<readonly string[]>();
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
      set asked(next: readonly string[] | undefined) {
        asked = next;
      },
      onsave: () => {
        answered.push('save');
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
    asked = [NAME];
    flushSync();
    expect(dialog()?.textContent).toContain(i18n.t('app.closeDraft.title', { name: NAME }));
  });

  it('saves by Save, and is gone', () => {
    asked = [NAME];
    flushSync();
    press(i18n.t('app.closeDraft.save'));
    expect(answered).toEqual(['save']);
    expect(asked).toBeUndefined();
  });

  it('saves by Enter while the focus rests on the question itself', () => {
    asked = [NAME];
    flushSync();
    dialog()?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
    flushSync();
    expect(answered).toEqual(['save']);
  });

  it("goes on without saving by Don't save", () => {
    asked = [NAME];
    flushSync();
    press(i18n.t('app.closeDraft.discard'));
    expect(answered).toEqual(['discard']);
    expect(asked).toBeUndefined();
  });

  it("sets Don't save apart on the left, then Cancel before Save, on every system", () => {
    asked = [NAME];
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

  it('lists several drafts once, and saves them all by Save all', () => {
    const other = 'invoice-2026-11.pdf';
    asked = [NAME, other];
    flushSync();
    const text = dialog()?.textContent ?? '';
    expect(text).toContain(i18n.t('app.closeDrafts.title', { count: 2 }));
    expect(
      [...document.querySelectorAll('dialog[open] li')].map((each) => each.textContent),
    ).toEqual([NAME, other]);
    press(i18n.t('app.closeDrafts.save'));
    expect(answered).toEqual(['save']);
    expect(asked).toBeUndefined();
  });

  it('reports Cancel, and nothing else', () => {
    asked = [NAME];
    flushSync();
    press(i18n.t('app.closeDraft.cancel'));
    expect(answered).toEqual(['cancel']);
    expect(asked).toBeUndefined();
  });
});
