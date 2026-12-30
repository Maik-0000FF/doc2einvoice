// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The area that scrolls, with sizes given as the window would measure them.
//
// | What happens                        | Expected                            |
// | ----------------------------------- | ----------------------------------- |
// | attached, the content fits          | an area, its bar beside it, hidden  |
// | the content is longer than the view | the thumb sized and placed          |
// | the area scrolls                    | the bar marked as scrolling, the    |
// |                                     | thumb follows; unmarked once the    |
// |                                     | time ends                           |
// | attached to an area that keeps room | room as wide as the bar beside the  |
// | always                              | content                             |
// | attached to one that keeps it as    | none while the content fits, then   |
// | needed                              | as wide as the bar, then none again |
// | told that its content is another    | the bar shown and the thumb sized,  |
// |                                     | without a scroll                    |
// | detached                            | the bar gone, the area as before    |

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import {
  contentChanged,
  SCROLL_AREA_ATTRIBUTE,
  SCROLLING_ATTRIBUTE,
  scrollArea,
} from './scroll-area.ts';

const VIEW = 100;
const LINGER = 800;

let area: HTMLElement;
// What holds the area: its bars stand there, beside it.
let frame: HTMLElement;
let content: number;
let detach: (() => void) | undefined;

function sized(element: HTMLElement, name: string, value: () => number): void {
  Object.defineProperty(element, name, { configurable: true, get: value });
}

beforeEach(() => {
  vi.useFakeTimers();
  content = VIEW;
  area = document.createElement('div');
  area.style.setProperty('--scrollbar-size', '10px');
  area.style.setProperty('--scrollbar-inset', '0px');
  area.style.setProperty('--scrollbar-thumb-least', '20px');
  area.style.setProperty('--scrollbar-linger', `${String(LINGER)}ms`);
  sized(area, 'clientHeight', () => VIEW);
  sized(area, 'clientWidth', () => VIEW);
  sized(area, 'scrollHeight', () => content);
  sized(area, 'scrollWidth', () => VIEW);
  frame = document.createElement('div');
  frame.append(area);
  document.body.append(frame);
  detach = scrollArea('y')(area) ?? undefined;
});

afterEach(() => {
  detach?.();
  frame.remove();
  vi.useRealTimers();
});

const bar = (): HTMLElement | null => frame.querySelector('.scroll-bar');
const thumb = (): HTMLElement | null => frame.querySelector('.scroll-bar__thumb');

function scrollTo(top: number): void {
  area.scrollTop = top;
  area.dispatchEvent(new Event('scroll'));
}

describe('scrollArea', () => {
  it('makes an area with a bar of its own, hidden while the content fits', () => {
    expect(area.getAttribute(SCROLL_AREA_ATTRIBUTE)).toBe('y');
    expect(bar()?.hidden).toBe(true);
    expect(bar()?.getAttribute('aria-hidden')).toBe('true');
  });

  it('sizes and places the thumb, and marks the area while it scrolls', () => {
    content = 4 * VIEW;
    scrollTo(3 * VIEW);
    expect(bar()?.hidden).toBe(false);
    expect(thumb()?.style.height).toBe('25px');
    expect(thumb()?.style.transform).toBe('translateY(75px)');
    expect(bar()?.hasAttribute(SCROLLING_ATTRIBUTE)).toBe(true);
    vi.advanceTimersByTime(LINGER);
    expect(bar()?.hasAttribute(SCROLLING_ATTRIBUTE)).toBe(false);
  });

  it('follows a content no size tells of, once told', () => {
    content = 4 * VIEW;
    expect(bar()?.hidden).toBe(true);
    contentChanged(area);
    expect(bar()?.hidden).toBe(false);
    expect(thumb()?.style.height).toBe('25px');
    expect(bar()?.hasAttribute(SCROLLING_ATTRIBUTE)).toBe(false);
  });

  it('keeps room for its bar always, or only while there is something to scroll', () => {
    expect(area.style.paddingInlineEnd).toBe('10px');
    detach?.();
    detach = scrollArea('y', { room: 'needed' })(area) ?? undefined;
    expect(bar()).not.toBeNull();
    const roomWith = (long: number): string => {
      content = long;
      window.dispatchEvent(new Event('resize'));
      return area.style.paddingInlineEnd;
    };
    expect([VIEW, 4 * VIEW, VIEW].map(roomWith)).toEqual(['', '10px', '']);
  });

  it('leaves the area as it was once detached', () => {
    detach?.();
    detach = undefined;
    expect(bar()).toBeNull();
    expect(area.hasAttribute(SCROLL_AREA_ATTRIBUTE)).toBe(false);
    expect(area.style.paddingInlineEnd).toBe('');
  });
});
