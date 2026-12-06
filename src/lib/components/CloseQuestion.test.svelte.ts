// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The question before a changed draft is closed, row by row of its table
// (CloseQuestion.svelte).

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import { i18n } from '#lib/i18n/i18n.svelte.ts';

import CloseQuestion from './CloseQuestion.svelte';

const NAME = 'invoice-2026-12.pdf';

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let asked = $state<string>();
let closed: number;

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
  closed = 0;
  target = document.createElement('div');
  document.body.append(target);
  component = mount(CloseQuestion, {
    target,
    props: {
      get asked() {
        return asked;
      },
      set asked(next: string | undefined) {
        asked = next;
      },
      onclose: () => {
        closed += 1;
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
    asked = NAME;
    flushSync();
    expect(dialog()?.textContent).toContain(i18n.t('app.closeDraft.title', { name: NAME }));
  });

  it('closes the draft by the button that closes it, and is gone', () => {
    asked = NAME;
    flushSync();
    press(i18n.t('app.closeDraft.confirm'));
    expect(closed).toBe(1);
    expect(asked).toBeUndefined();
  });

  it('leaves the draft open on Cancel', () => {
    asked = NAME;
    flushSync();
    press(i18n.t('app.closeDraft.cancel'));
    expect(closed).toBe(0);
    expect(asked).toBeUndefined();
  });
});
