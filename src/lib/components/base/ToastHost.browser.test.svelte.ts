// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Where the notice stands, and that the real pointer holds it anywhere on
// its card.

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { userEvent } from 'vitest/browser';

import '#lib/styles/look.css';
import '#lib/styles/roles.css';
import '#lib/styles/states.css';

import { say } from '#lib/i18n/i18n.svelte.ts';
import type { NotificationPlace } from '#lib/ipc/bindings/NotificationPlace.ts';

import { toast } from './toast.svelte.ts';
import ToastHost from './ToastHost.svelte';

// What is said to assistive technology stands in the page for a moment as
// well: the pointer here is to find the text of the card alone.
vi.mock('./announce.ts', () => ({ announce: () => undefined }));

let target: HTMLElement;
let component: ReturnType<typeof mount>;
let place = $state<NotificationPlace>('bottomRight');

beforeEach(() => {
  target = document.createElement('div');
  target.style.cssText = 'position: relative; width: 800px; height: 500px';
  document.body.append(target);
  component = mount(ToastHost, {
    target,
    props: {
      say,
      visible: true,
      seconds: 30,
      get place() {
        return place;
      },
    },
  });
  toast.tell({ text: 'Undone: something', action: { label: 'Redo', run: () => undefined } });
  flushSync();
});

afterEach(() => {
  toast.dismiss();
  void unmount(component);
  target.remove();
});

function card(): HTMLElement {
  const found = target.querySelector<HTMLElement>('.toast');
  if (found === null) {
    throw new Error('no card');
  }
  return found;
}

describe('the notice in its window', () => {
  it.each<[NotificationPlace, number, number]>([
    ['topLeft', 0, 0],
    ['top', 0, 1],
    ['topRight', 0, 2],
    ['left', 1, 0],
    ['centre', 1, 1],
    ['right', 1, 2],
    ['bottomLeft', 2, 0],
    ['bottom', 2, 1],
    ['bottomRight', 2, 2],
  ])('stands at %s on line %s, column %s', (chosen, line, column) => {
    place = chosen;
    flushSync();
    const within = target.getBoundingClientRect();
    const box = card().getBoundingClientRect();
    const third = (middle: number, start: number, size: number): number =>
      Math.floor(((middle - start) / size) * 3);
    expect(third(box.top + box.height / 2, within.top, within.height)).toBe(line);
    expect(third(box.left + box.width / 2, within.left, within.width)).toBe(column);
  });

  it('is held by the pointer on its text, not only on its buttons', async () => {
    const text = card().querySelector('.toast__text');
    if (text === null) {
      throw new Error('no text');
    }
    await userEvent.hover(text);
    flushSync();
    expect(card().classList.contains('toast--held')).toBe(true);
    const ring = card().querySelector('.toast__ring circle');
    expect(ring === null ? '' : getComputedStyle(ring).animationPlayState).toBe('paused');
    await userEvent.unhover(text);
    flushSync();
    expect(card().classList.contains('toast--held')).toBe(false);
  });
});
