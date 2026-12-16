// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What the window tells for a moment:
//
// | Told                                   | Shown                              |
// | -------------------------------------- | ---------------------------------- |
// | nothing                                | nothing                            |
// | one                                    | it, gone after its time            |
// | another while one stands               | the other alone, its whole time    |
// | the first taken away after that        | the other stays                    |
// | its button pressed                     | done, gone                         |
// | its button telling something itself     | what that told                     |
// | the time chosen lets it stay           | it, until it is closed             |
// | none wanted                            | nothing, then and later            |
// | the time chosen changes meanwhile      | it and its ring as it was told     |
//
// The focus in it when it goes:
//
// | It came from                           | Afterwards                         |
// | -------------------------------------- | ---------------------------------- |
// | a control, the cross or Escape pressed | on that control                    |
// | a control, the notice replaced         | on that control                    |
// | a control gone meanwhile, or nothing   | on the part of the window          |
// | its button, which leads elsewhere      | where that leads                   |
// | the focus is elsewhere                 | stays there                        |

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { say } from '#lib/i18n/i18n.svelte.ts';
import type { NotificationPlace } from '#lib/ipc/bindings/NotificationPlace.ts';

import { toast, type ToastMessage } from './toast.svelte.ts';
import ToastHost from './ToastHost.svelte';

const SECONDS = 6;
const DURATION = SECONDS * 1000;

let target: HTMLElement;
let component: ReturnType<typeof mount>;
let chosen: { visible: boolean; place: NotificationPlace; seconds: number | null };

beforeEach(() => {
  vi.useFakeTimers();
  target = document.createElement('div');
  document.body.append(target);
  const choice = $state<typeof chosen>({ visible: true, place: 'bottomRight', seconds: SECONDS });
  chosen = choice;
  component = mount(ToastHost, {
    target,
    props: {
      say,
      get visible() {
        return chosen.visible;
      },
      get place() {
        return chosen.place;
      },
      get seconds() {
        return chosen.seconds;
      },
    },
  });
  flushSync();
});

afterEach(() => {
  toast.dismiss();
  void unmount(component);
  target.remove();
  vi.useRealTimers();
});

const message = (text: string, run = (): void => undefined): ToastMessage => ({
  text,
  action: { label: 'Do', run },
});
const texts = (): (string | null)[] =>
  [...target.querySelectorAll('.toast__text')].map((each) => each.textContent);

function tell(told: ToastMessage): void {
  toast.tell(told);
  flushSync();
}

describe('the notice of the window', () => {
  it('shows what is told for its time', () => {
    expect(texts()).toEqual([]);
    tell(message('First'));
    expect(texts()).toEqual(['First']);
    vi.advanceTimersByTime(DURATION);
    flushSync();
    expect(texts()).toEqual([]);
  });

  it('shows the last one told alone, for its whole time', () => {
    const first = message('First');
    tell(first);
    vi.advanceTimersByTime(DURATION - 1);
    tell(message('Second'));
    toast.dismiss(first);
    vi.advanceTimersByTime(DURATION - 1);
    flushSync();
    expect(texts()).toEqual(['Second']);
    vi.advanceTimersByTime(1);
    flushSync();
    expect(texts()).toEqual([]);
  });

  it('lets one stay where the time chosen says so, without a ring', () => {
    chosen.seconds = null;
    tell(message('First'));
    expect(target.querySelector('.toast__ring')).toBeNull();
    vi.advanceTimersByTime(DURATION * 100);
    flushSync();
    expect(texts()).toEqual(['First']);
  });

  it('shows none where none is wanted, nor one told then once they are', () => {
    chosen.visible = false;
    tell(message('First'));
    expect(texts()).toEqual([]);
    chosen.visible = true;
    flushSync();
    expect(texts()).toEqual([]);
  });

  it('keeps its time and its ring where the time chosen changes meanwhile', () => {
    chosen.seconds = null;
    tell(message('First'));
    chosen.seconds = SECONDS;
    flushSync();
    expect(target.querySelector('.toast__ring')).toBeNull();
    vi.advanceTimersByTime(DURATION * 2);
    flushSync();
    expect(texts()).toEqual(['First']);

    tell(message('Second'));
    chosen.seconds = null;
    flushSync();
    expect(target.querySelector('.toast__ring')).not.toBeNull();
    vi.advanceTimersByTime(DURATION);
    flushSync();
    expect(texts()).toEqual([]);
  });

  describe('holding the focus', () => {
    let part: HTMLElement;
    let field: HTMLInputElement;

    beforeEach(() => {
      part = document.createElement('main');
      part.tabIndex = -1;
      part.setAttribute('data-focus-target', '');
      field = document.createElement('input');
      part.append(field);
      document.body.append(part);
    });

    afterEach(() => {
      part.remove();
    });

    const cross = (): HTMLButtonElement | null =>
      target.querySelector(`button[aria-label="${say('toast.close')}"]`);
    const escape = (): void => {
      document.activeElement?.dispatchEvent(
        new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }),
      );
    };

    it.each([
      ['closed by its cross', () => cross()?.click()],
      ['closed by Escape', escape],
      [
        'replaced by another',
        () => {
          toast.tell(message('Second'));
        },
      ],
      [
        'taken away',
        () => {
          toast.dismiss();
        },
      ],
      [
        'no more wanted',
        () => {
          chosen.visible = false;
        },
      ],
    ])('gives it back to where it came from, %s', (_case, go) => {
      tell(message('First'));
      field.focus();
      cross()?.focus();
      flushSync();
      go();
      flushSync();
      expect(document.activeElement).toBe(field);
    });

    it('gives it to the part of the window where it came from nothing, or that went', () => {
      tell(message('First'));
      cross()?.focus();
      escape();
      flushSync();
      expect(document.activeElement).toBe(part);

      tell(message('Second'));
      field.focus();
      cross()?.focus();
      field.remove();
      escape();
      flushSync();
      expect(document.activeElement).toBe(part);
    });

    it('leaves it where its button leads, and where it is elsewhere', () => {
      const other = document.createElement('input');
      part.append(other);
      tell(
        message('First', () => {
          other.focus();
        }),
      );
      field.focus();
      const button = [...target.querySelectorAll('button')].find(
        (each) => each.textContent.trim() === 'Do',
      );
      button?.focus();
      button?.click();
      flushSync();
      expect(document.activeElement).toBe(other);

      tell(message('Second'));
      toast.dismiss();
      flushSync();
      expect(document.activeElement).toBe(other);
    });
  });

  it('keeps what its button tells in turn', () => {
    tell(
      message('Undone', () => {
        toast.tell(message('Redone'));
      }),
    );
    [...target.querySelectorAll('button')]
      .find((each) => each.textContent.trim() === 'Do')
      ?.click();
    flushSync();
    expect(texts()).toEqual(['Redone']);
  });
});
