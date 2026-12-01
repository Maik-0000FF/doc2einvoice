// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Which areas are being scrolled: their scroll bar shows while they move and
// for a moment after (base.css), and is hidden otherwise, as the floating
// bars of the model are. CSS alone cannot tell scrolling, so the window
// marks the area that scrolls with an attribute for that moment.

import { millisecondsOf } from '#lib/components/base/tooltip.ts';

/** The attribute an area carries while it is scrolled (base.css reads it). */
export const SCROLLING_ATTRIBUTE = 'data-scrolling';

/** The token of how long a bar stays after the scrolling stopped. */
const LINGER_TOKEN = '--scrollbar-linger';

/**
 * Marks each area of the window while it scrolls and for the time the token
 * says after. Returns what stops it.
 *
 * | What happens                          | The area                         |
 * | ------------------------------------- | -------------------------------- |
 * | it scrolls                            | marked                           |
 * | it scrolls again before the time ends | stays marked, the time anew      |
 * | the time ends                         | not marked                       |
 * | the window itself scrolls             | the root is marked               |
 */
export function followScrolling(root: HTMLElement = document.documentElement): () => void {
  const timers = new WeakMap<Element, ReturnType<typeof setTimeout>>();
  const linger = millisecondsOf(getComputedStyle(root).getPropertyValue(LINGER_TOKEN));
  const onscroll = (event: Event): void => {
    const area = event.target instanceof Element ? event.target : root;
    area.setAttribute(SCROLLING_ATTRIBUTE, '');
    clearTimeout(timers.get(area));
    timers.set(
      area,
      setTimeout(() => {
        area.removeAttribute(SCROLLING_ATTRIBUTE);
        timers.delete(area);
      }, linger),
    );
  };
  // Scroll events do not bubble; caught on their way down, every area is seen.
  document.addEventListener('scroll', onscroll, { capture: true, passive: true });
  return () => {
    document.removeEventListener('scroll', onscroll, { capture: true });
  };
}
