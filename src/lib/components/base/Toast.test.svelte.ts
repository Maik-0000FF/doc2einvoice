// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The table of the notice (Toast.svelte), row by row.

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import Toast from './Toast.svelte';

const DURATION = 1000;

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let told: string[];

beforeEach(() => {
  vi.useFakeTimers();
  told = [];
  target = document.createElement('div');
  document.body.append(target);
  component = mount(Toast, {
    target,
    props: {
      text: 'Undone',
      action: {
        label: 'Redo',
        run: () => told.push('run'),
      },
      closeLabel: 'Close',
      duration: DURATION,
      onover: () => told.push('over'),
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
  vi.useRealTimers();
});

const card = (): HTMLElement | null => target.querySelector('.toast');
const button = (name: string): HTMLButtonElement | undefined =>
  [...target.querySelectorAll('button')].find(
    (each) => each.textContent.trim() === name || each.getAttribute('aria-label') === name,
  );

describe('Toast', () => {
  it('is over once its time is up', () => {
    vi.advanceTimersByTime(DURATION - 1);
    expect(told).toEqual([]);
    vi.advanceTimersByTime(1);
    expect(told).toEqual(['over']);
  });

  it('stands while the pointer is on it, and goes on from where its time stood', () => {
    vi.advanceTimersByTime(DURATION / 2);
    card()?.dispatchEvent(new PointerEvent('pointerenter'));
    flushSync();
    vi.advanceTimersByTime(DURATION * 5);
    expect(told).toEqual([]);
    card()?.dispatchEvent(new PointerEvent('pointerleave'));
    flushSync();
    vi.advanceTimersByTime(DURATION / 2 - 1);
    expect(told).toEqual([]);
    vi.advanceTimersByTime(1);
    expect(told).toEqual(['over']);
  });

  it('stands while the focus is in it', () => {
    button('Redo')?.focus();
    flushSync();
    vi.advanceTimersByTime(DURATION * 2);
    expect(told).toEqual([]);
  });

  it('is over once its button is pressed, then does what it says', () => {
    button('Redo')?.click();
    expect(told).toEqual(['over', 'run']);
  });

  it('is over by its cross, and by Escape in it', () => {
    button('Close')?.click();
    const key = new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true });
    button('Redo')?.dispatchEvent(key);
    expect(told).toEqual(['over', 'over']);
    expect(key.defaultPrevented).toBe(true);
  });
});
