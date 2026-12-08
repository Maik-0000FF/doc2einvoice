// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The question before a draft file is opened that another window holds, row
// by row of its table (OpenElsewhereQuestion.svelte).

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import { i18n } from '#lib/i18n/i18n.svelte.ts';
import type { LockHolder } from '#lib/ipc/bindings/LockHolder.ts';
import type { OpenElsewhereAnswer } from '#lib/ipc/bindings/OpenElsewhereAnswer.ts';
import type { OpenElsewhere } from '#lib/ipc/draft-invoice.ts';

import OpenElsewhereQuestion from './OpenElsewhereQuestion.svelte';

const LOCK: LockHolder = { host: 'OFFICE-PC', user: 'clerk', app: '0.1.0', opened: 1_800_000_000 };
const HOLDER: OpenElsewhere = {
  kind: 'openElsewhere',
  asked: 7,
  name: 'invoice.d2e',
  holder: LOCK,
};

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let asked = $state<OpenElsewhere>();
let answers: OpenElsewhereAnswer[];

const dialog = (): HTMLDialogElement | null => document.querySelector('dialog[open]');
const press = (name: string): void => {
  [...document.querySelectorAll<HTMLButtonElement>('dialog[open] button')]
    .find((each) => each.textContent.trim() === name || each.getAttribute('aria-label') === name)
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
  asked = HOLDER;
  answers = [];
  target = document.createElement('div');
  document.body.append(target);
  component = mount(OpenElsewhereQuestion, {
    target,
    props: {
      get asked() {
        return asked;
      },
      set asked(next: OpenElsewhere | undefined) {
        asked = next;
      },
      onanswer: (answer: OpenElsewhereAnswer) => answers.push(answer),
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

describe('OpenElsewhereQuestion', () => {
  it('names the file, its computer and user, and the version it is open in', () => {
    const text = dialog()?.textContent ?? '';
    expect(text).toContain(i18n.t('draft.elsewhere.title', { name: 'invoice.d2e' }));
    expect(text).toContain(i18n.t('draft.elsewhere.who', { host: 'OFFICE-PC', user: 'clerk' }));
    expect(text).toContain('0.1.0');
  });

  it('names the computer alone where the lock names no user', () => {
    asked = { ...HOLDER, holder: { ...LOCK, user: '' } };
    flushSync();
    const text = dialog()?.textContent ?? '';
    expect(text).toContain('OFFICE-PC');
    expect(text).not.toContain('OFFICE-PC ()');
  });

  it('says so in its language where the computer has no name', () => {
    asked = { ...HOLDER, holder: { ...LOCK, host: '' } };
    flushSync();
    expect(dialog()?.textContent ?? '').toContain(
      i18n.t('draft.elsewhere.who', { host: i18n.t('draft.elsewhere.unnamedHost'), user: 'clerk' }),
    );
  });

  it('says the file seems open where its lock could not be read', () => {
    asked = { ...HOLDER, holder: null };
    flushSync();
    expect(dialog()?.textContent ?? '').toContain(
      i18n.t('draft.elsewhere.unknown', { name: 'invoice.d2e' }),
    );
  });

  it.each<[string, OpenElsewhereAnswer]>([
    ['draft.elsewhere.readOnly', 'readOnly'],
    ['draft.elsewhere.anyway', 'anyway'],
    ['draft.discard.cancel', 'cancel'],
  ])('is gone on %s, and tells %s', (button, answer) => {
    press(i18n.t(button as Parameters<typeof i18n.t>[0]));
    expect(answers).toEqual([answer]);
    expect(asked).toBeUndefined();
    expect(dialog()).toBeNull();
  });

  it('tells nothing where its owner takes it away', () => {
    asked = undefined;
    flushSync();
    expect(answers).toEqual([]);
    expect(dialog()).toBeNull();
  });
});
