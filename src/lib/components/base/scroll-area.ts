// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The one way an area of the interface scrolls: every area that scrolls is
// given this ({@attach scrollArea(...)}), and no other rule lets anything
// scroll (stylelint.config.mjs). The area scrolls as the system scrolls it;
// its bar is drawn here, as the model draws its own, because the bars of the
// system cannot be shown and hidden reliably. The bar stands beside the area,
// over the room the area keeps for it, so it stands still while the content
// moves: only the thumb moves. It shows while the area scrolls and a moment
// after, and while the pointer is on it (base.css); its thumb can be dragged,
// and a press beside the thumb pages towards it.
//
// | What happens                          | The bar                           |
// | ------------------------------------- | --------------------------------- |
// | the content fits                      | none                              |
// | the area cannot be reached (`inert`), | none (base.css)                   |
// | as that of a tab not shown            |                                   |
// | the area scrolls, by any means        | shown, the thumb follows          |
// | the scrolling stopped, the time over  | hidden                            |
// | the pointer on the bar                | shown                             |
// | the pointer over the area only        | hidden                            |
// | the thumb dragged                     | the area follows the thumb        |
// | a press on the track beside the thumb | the area moves a page towards it  |
// | the area, its content or what stands  | placed anew                       |
// | around it changes size                |                                   |
// | the text typed into the area, once    | placed anew                       |
// | said (`contentChanged`)               |                                   |

import type { Attachment } from 'svelte/attachments';

import { millisecondsOf } from '#lib/styles/time.ts';

import { overflows, scrolledBy, thumbOn } from './scroll-bar.ts';
import { MAIN_BUTTON } from './pointer.ts';

/** The ways an area scrolls: down, across, or both. */
export type ScrollAxes = 'y' | 'x' | 'both';

/** When an area keeps room for its bars beside its content. */
export type ScrollRoom = 'always' | 'needed';

/** The attribute that makes an element an area that scrolls (base.css). */
export const SCROLL_AREA_ATTRIBUTE = 'data-scroll-area';

/** The ways of an area that scroll down. */
const DOWN_AXES: readonly ScrollAxes[] = ['y', 'both'];

/** The attribute a bar carries while its area scrolls (base.css). */
export const SCROLLING_ATTRIBUTE = 'data-scrolling';

/** The attribute a bar carries while its thumb is dragged (base.css). */
const DRAGGING_ATTRIBUTE = 'data-dragging';

/** The classes of a bar and its thumb (base.css). */
export const BAR_CLASS = 'scroll-bar';
const THUMB_CLASS = 'scroll-bar__thumb';

/** What tells an area that its content is another, see `contentChanged`. */
const CONTENT_EVENT = 'scroll-area-content';

/**
 * Tells an area that its content is another where nothing else does: the text
 * of a field of several lines is no element, so that no size of one changes
 * with it.
 */
export function contentChanged(area: HTMLElement): void {
  area.dispatchEvent(new Event(CONTENT_EVENT));
}

/** The tokens the bars are measured by (roles.css). */
const SIZE_TOKEN = '--scrollbar-size';
const INSET_TOKEN = '--scrollbar-inset';
const LEAST_TOKEN = '--scrollbar-thumb-least';
const LINGER_TOKEN = '--scrollbar-linger';

/** What a page is, of the view, when the track beside the thumb is pressed. */
const PAGE_SHARE = 0.9;

interface Bar {
  readonly axis: 'y' | 'x';
  readonly track: HTMLElement;
  readonly thumb: HTMLElement;
}

function pixels(style: CSSStyleDeclaration, property: string): number {
  return Number.parseFloat(style.getPropertyValue(property)) || 0;
}

const px = (value: number): string => `${String(value)}px`;

/**
 * Brings an element into view within the area that scrolls around it, and
 * moves nothing else: `scrollIntoView` would scroll every area around it as
 * well, as the whole draft in a low window, and take another element out of
 * view that way.
 *
 * | The element                               | The area                    |
 * | ----------------------------------------- | --------------------------- |
 * | in view within its area                   | stays                       |
 * | above the view of its area                | scrolls up until its top    |
 * |                                           | is in view                  |
 * | below the view of its area                | scrolls down until its      |
 * |                                           | bottom is in view           |
 * | in no area that scrolls down              | nothing scrolls             |
 * | in an area that scrolls across only,      | that area does not count:   |
 * | within one that scrolls down              | the one around it scrolls   |
 * | in an area that scrolls both ways         | the room kept for its bar   |
 * |                                           | across is not counted as in |
 * |                                           | view                        |
 * | asked for `across`, in such an area       | scrolls to its left or      |
 * |                                           | right side as well          |
 */
export function scrollIntoArea(
  element: HTMLElement,
  { across = false }: { across?: boolean } = {},
): void {
  const area = element.parentElement?.closest<HTMLElement>(
    DOWN_AXES.map((axes) => `[${SCROLL_AREA_ATTRIBUTE}="${axes}"]`).join(', '),
  );
  if (area === null || area === undefined) {
    return;
  }
  const box = element.getBoundingClientRect();
  const view = area.getBoundingClientRect();
  const top = view.top + area.clientTop;
  const kept =
    area.getAttribute(SCROLL_AREA_ATTRIBUTE) === 'both'
      ? pixels(getComputedStyle(area), SIZE_TOKEN)
      : 0;
  if (across) {
    const left = view.left + area.clientLeft;
    const right = left + area.clientWidth - kept;
    if (box.left < left) {
      area.scrollLeft -= left - box.left;
    } else if (box.right > right) {
      area.scrollLeft += box.right - right;
    }
  }
  const bottom = top + area.clientHeight - kept;
  if (box.top < top) {
    area.scrollTop -= top - box.top;
  } else if (box.bottom > bottom) {
    area.scrollTop += box.bottom - bottom;
  }
}

/**
 * Makes an element an area that scrolls along the given axes, with bars of
 * its own. It keeps room for them beside its content: always, so that
 * nothing moves as the content grows, or only while there is something to
 * scroll, for an area whose content reaches to its edge and fits it but in a
 * very low window, as the panes of a draft.
 */
export function scrollArea(
  axes: ScrollAxes,
  { room = 'always' }: { room?: ScrollRoom } = {},
): Attachment<HTMLElement> {
  return (area) => {
    const frame = area.parentElement;
    if (frame === null) {
      return undefined;
    }
    const style = getComputedStyle(area);
    const size = pixels(style, SIZE_TOKEN);
    const inset = pixels(style, INSET_TOKEN);
    const least = pixels(style, LEAST_TOKEN);
    const linger = millisecondsOf(style.getPropertyValue(LINGER_TOKEN));
    const before = {
      framePosition: frame.style.position,
      paddingInlineEnd: area.style.paddingInlineEnd,
      paddingBlockEnd: area.style.paddingBlockEnd,
    };

    area.setAttribute(SCROLL_AREA_ATTRIBUTE, axes);
    // The bars stand beside the area, in what holds it; one laid out as it
    // comes is made their frame.
    if (getComputedStyle(frame).position === 'static') {
      frame.style.position = 'relative';
    }
    const down = axes !== 'x';
    const across = axes !== 'y';
    const roomKept = { down: false, across: false };

    /** Keeps room for the bars, beside whatever padding the area has, or gives it back. */
    function keepRoom(): void {
      const always = room === 'always';
      const wanted = {
        down: down && (always || overflows(area.scrollHeight, area.clientHeight)),
        across: across && (always || overflows(area.scrollWidth, area.clientWidth)),
      };
      if (wanted.down !== roomKept.down) {
        roomKept.down = wanted.down;
        area.style.paddingInlineEnd = before.paddingInlineEnd;
        if (wanted.down) {
          area.style.paddingInlineEnd = px(pixels(style, 'padding-inline-end') + size);
        }
      }
      if (wanted.across !== roomKept.across) {
        roomKept.across = wanted.across;
        area.style.paddingBlockEnd = before.paddingBlockEnd;
        if (wanted.across) {
          area.style.paddingBlockEnd = px(pixels(style, 'padding-block-end') + size);
        }
      }
    }

    const axesOfBars: ('y' | 'x')[] = [];
    if (down) {
      axesOfBars.push('y');
    }
    if (across) {
      axesOfBars.push('x');
    }
    let after: Element = area;
    const bars: Bar[] = axesOfBars.map((axis) => {
      const track = document.createElement('div');
      track.className = `${BAR_CLASS} ${BAR_CLASS}--${axis}`;
      track.setAttribute('aria-hidden', 'true');
      // Above the area, whatever layer it lies in.
      if (style.zIndex !== 'auto') {
        track.style.zIndex = style.zIndex;
      }
      const thumb = document.createElement('div');
      thumb.className = THUMB_CLASS;
      track.append(thumb);
      after.after(track);
      after = track;
      return { axis, track, thumb };
    });

    /** Where the bars stand: over the room the area keeps, beside its content. */
    function frameBars(): void {
      const left = area.offsetLeft + area.clientLeft;
      const top = area.offsetTop + area.clientTop;
      for (const bar of bars) {
        if (bar.axis === 'y') {
          bar.track.style.left = px(left + area.clientWidth - size);
          bar.track.style.top = px(top);
          bar.track.style.width = px(size);
          bar.track.style.height = px(area.clientHeight);
        } else {
          bar.track.style.left = px(left);
          bar.track.style.top = px(top + area.clientHeight - size);
          bar.track.style.width = px(area.clientWidth);
          bar.track.style.height = px(size);
        }
      }
    }

    /** Where the thumbs stand: only they move as the area scrolls. */
    function placeThumbs(): void {
      for (const bar of bars) {
        const y = bar.axis === 'y';
        const view = y ? area.clientHeight : area.clientWidth;
        const found = thumbOn({
          view,
          content: y ? area.scrollHeight : area.scrollWidth,
          scrolled: y ? area.scrollTop : area.scrollLeft,
          track: view - 2 * inset,
          least,
        });
        bar.track.hidden = found === undefined;
        if (found !== undefined) {
          const at = inset + found.start;
          bar.thumb.style.transform = y ? `translateY(${px(at)})` : `translateX(${px(at)})`;
          if (y) {
            bar.thumb.style.height = px(found.length);
          } else {
            bar.thumb.style.width = px(found.length);
          }
        }
      }
    }

    function placeAll(): void {
      keepRoom();
      frameBars();
      placeThumbs();
    }

    let lingering: ReturnType<typeof setTimeout> | undefined;
    function onscroll(): void {
      placeThumbs();
      for (const bar of bars) {
        if (!bar.track.hasAttribute(SCROLLING_ATTRIBUTE)) {
          bar.track.setAttribute(SCROLLING_ATTRIBUTE, '');
        }
      }
      clearTimeout(lingering);
      lingering = setTimeout(() => {
        for (const bar of bars) {
          bar.track.removeAttribute(SCROLLING_ATTRIBUTE);
        }
      }, linger);
    }

    // Dragging the thumb, or paging from the track.
    const ends: (() => void)[] = bars.map((bar) => {
      const y = bar.axis === 'y';
      const onpointerdown = (event: PointerEvent): void => {
        if (event.button !== MAIN_BUTTON) {
          return;
        }
        event.preventDefault();
        if (event.target !== bar.thumb) {
          const box = bar.thumb.getBoundingClientRect();
          const towardsEnd = y ? event.clientY > box.bottom : event.clientX > box.right;
          const page = (y ? area.clientHeight : area.clientWidth) * PAGE_SHARE;
          const by = towardsEnd ? page : -page;
          area.scrollBy(y ? { top: by } : { left: by });
          return;
        }
        const from = y ? event.clientY : event.clientX;
        const start = y ? area.scrollTop : area.scrollLeft;
        bar.thumb.setPointerCapture(event.pointerId);
        bar.track.setAttribute(DRAGGING_ATTRIBUTE, '');
        const move = (moved: PointerEvent): void => {
          const view = y ? area.clientHeight : area.clientWidth;
          const by = scrolledBy(
            view - 2 * inset,
            y ? bar.thumb.offsetHeight : bar.thumb.offsetWidth,
            y ? area.scrollHeight : area.scrollWidth,
            view,
            (y ? moved.clientY : moved.clientX) - from,
          );
          if (y) {
            area.scrollTop = start + by;
          } else {
            area.scrollLeft = start + by;
          }
        };
        const stop = (): void => {
          bar.track.removeAttribute(DRAGGING_ATTRIBUTE);
          bar.thumb.removeEventListener('pointermove', move);
          bar.thumb.removeEventListener('lostpointercapture', stop);
        };
        bar.thumb.addEventListener('pointermove', move);
        bar.thumb.addEventListener('lostpointercapture', stop);
      };
      bar.track.addEventListener('pointerdown', onpointerdown);
      return () => {
        bar.track.removeEventListener('pointerdown', onpointerdown);
      };
    });

    // The bars follow the area, its content and what stands around it as
    // they change size. Every WebView watches sizes; a document that cannot,
    // as that of the tests, places them as the area scrolls and its content
    // changes.
    const watch = typeof ResizeObserver === 'undefined' ? undefined : new ResizeObserver(placeAll);
    const watchAll = (): void => {
      watch?.observe(area);
      watch?.observe(frame);
      for (const child of [...area.children, ...frame.children]) {
        watch?.observe(child);
      }
    };
    watchAll();
    const changes = new MutationObserver(() => {
      watchAll();
      placeAll();
    });
    changes.observe(area, { childList: true });
    changes.observe(frame, { childList: true });
    window.addEventListener('resize', placeAll);

    area.addEventListener('scroll', onscroll, { passive: true });
    area.addEventListener(CONTENT_EVENT, placeAll);
    placeAll();

    return () => {
      clearTimeout(lingering);
      area.removeEventListener('scroll', onscroll);
      area.removeEventListener(CONTENT_EVENT, placeAll);
      window.removeEventListener('resize', placeAll);
      watch?.disconnect();
      changes.disconnect();
      ends.forEach((end) => {
        end();
      });
      bars.forEach((bar) => {
        bar.track.remove();
      });
      area.removeAttribute(SCROLL_AREA_ATTRIBUTE);
      frame.style.position = before.framePosition;
      area.style.paddingInlineEnd = before.paddingInlineEnd;
      area.style.paddingBlockEnd = before.paddingBlockEnd;
    };
  };
}
