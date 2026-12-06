// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The offer to recover backups left behind, row by row of its table
// (RecoveryQuestion.svelte).

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { i18n } from '#lib/i18n/i18n.svelte.ts';
import type { BackupEntry } from '#lib/ipc/bindings/BackupEntry.ts';

import RecoveryQuestion from './RecoveryQuestion.svelte';

const NOW = 1_800_000_000;
const OLDER: BackupEntry = { id: 'a', name: 'invoice.pdf', writtenAt: NOW - 60, savedNewer: false };
const SAVED: BackupEntry = { id: 'b', name: 'march.d2e', writtenAt: NOW - 120, savedNewer: true };

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let open = $state(false);
let entries = $state<readonly BackupEntry[]>([]);
let done: string[];

const dialog = (): HTMLDialogElement | null => document.querySelector('dialog[open]');
const press = (name: string): void => {
  [...document.querySelectorAll<HTMLButtonElement>('dialog[open] button')]
    .find((each) => each.textContent.trim() === name || each.getAttribute('aria-label') === name)
    ?.click();
  flushSync();
};

beforeEach(() => {
  // A row asks how dense the screen is, to ask for a sharp picture.
  vi.stubGlobal('matchMedia', () => ({
    addEventListener: (): void => undefined,
    removeEventListener: (): void => undefined,
  }));
  // A row measures the slot of its picture; nothing is drawn here to measure.
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe(): void {
        // Nothing is measured.
      }
      unobserve(): void {
        // Nothing is measured.
      }
      disconnect(): void {
        // Nothing is measured.
      }
    },
  );
  HTMLDialogElement.prototype.showModal = function (this: HTMLDialogElement) {
    this.setAttribute('open', '');
  };
  HTMLDialogElement.prototype.close = function (this: HTMLDialogElement) {
    this.removeAttribute('open');
    this.dispatchEvent(new Event('close'));
  };
  open = true;
  entries = [OLDER, SAVED];
  done = [];
  target = document.createElement('div');
  document.body.append(target);
  component = mount(RecoveryQuestion, {
    target,
    props: {
      get open() {
        return open;
      },
      set open(next: boolean) {
        open = next;
      },
      get entries() {
        return entries;
      },
      now: NOW,
      onrecover: (entry: BackupEntry) => done.push(`recover ${entry.id}`),
      ondiscard: (entry: BackupEntry) => {
        done.push(`discard ${entry.id}`);
        entries = entries.filter((each) => each.id !== entry.id);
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
  vi.unstubAllGlobals();
});

describe('RecoveryQuestion', () => {
  it('names each backup, and says where its saved file is newer', () => {
    const text = dialog()?.textContent ?? '';
    expect(text).toContain('invoice.pdf');
    expect(text).toContain('march.d2e');
    expect(text).toContain(i18n.t('app.recovery.savedNewer'));
  });

  it('takes up a backup chosen, and is gone', () => {
    [...document.querySelectorAll<HTMLElement>('dialog[open] button')]
      .find((each) => each.textContent.includes('invoice.pdf'))
      ?.click();
    flushSync();
    expect(done).toEqual(['recover a']);
    expect(open).toBe(false);
  });

  it('asks before a backup is removed, and removes nothing when cancelled', () => {
    press(i18n.t('app.recovery.discardOne', { name: 'invoice.pdf' }));
    expect(document.body.textContent).toContain(
      i18n.t('app.recovery.discardTitle', { name: 'invoice.pdf' }),
    );
    press(i18n.t('app.recovery.discardCancel'));
    expect(done).toEqual([]);
  });

  it('removes one backup once confirmed and offers the others, and goes with the last', () => {
    const confirm = (name: string): void => {
      press(i18n.t('app.recovery.discardOne', { name }));
      const question = [...document.querySelectorAll<HTMLDialogElement>('dialog[open]')].at(-1);
      [...(question?.querySelectorAll<HTMLButtonElement>('button') ?? [])]
        .find((each) => each.textContent.trim() === i18n.t('app.recovery.discard'))
        ?.click();
      flushSync();
    };
    confirm('invoice.pdf');
    expect(done).toEqual(['discard a']);
    expect(open).toBe(true);
    confirm('march.d2e');
    expect(open).toBe(false);
  });

  it('keeps the backups for the next start on Later', () => {
    press(i18n.t('app.recovery.later'));
    expect(done).toEqual([]);
    expect(open).toBe(false);
  });
});
