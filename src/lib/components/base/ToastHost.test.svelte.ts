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
