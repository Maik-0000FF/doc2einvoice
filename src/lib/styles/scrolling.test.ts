// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later
// @vitest-environment jsdom
// Scrolling is followed on a real document.

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { followScrolling, SCROLLING_ATTRIBUTE } from './scrolling.ts';

/** How long a bar stays in these tests. */
const LINGER = 800;

let area: HTMLElement;
let stop: () => void;

beforeEach(() => {
  vi.useFakeTimers();
  document.documentElement.style.setProperty('--scrollbar-linger', `${String(LINGER)}ms`);
  area = document.createElement('div');
  document.body.append(area);
  stop = followScrolling();
});

afterEach(() => {
  stop();
  area.remove();
  document.documentElement.style.removeProperty('--scrollbar-linger');
  vi.useRealTimers();
});

const scroll = (): void => {
  area.dispatchEvent(new Event('scroll'));
};
const marked = (): boolean => area.hasAttribute(SCROLLING_ATTRIBUTE);

describe('followScrolling', () => {
  it('marks an area while it scrolls, and for the time after', () => {
    scroll();
    expect(marked()).toBe(true);
    vi.advanceTimersByTime(LINGER - 1);
    expect(marked()).toBe(true);
    vi.advanceTimersByTime(1);
    expect(marked()).toBe(false);
  });

  it('keeps it marked while it scrolls again, the time anew', () => {
    scroll();
    vi.advanceTimersByTime(LINGER - 1);
    scroll();
    vi.advanceTimersByTime(LINGER - 1);
    expect(marked()).toBe(true);
    vi.advanceTimersByTime(1);
    expect(marked()).toBe(false);
  });

  it('marks nothing once stopped', () => {
    stop();
    scroll();
    expect(marked()).toBe(false);
  });
});
