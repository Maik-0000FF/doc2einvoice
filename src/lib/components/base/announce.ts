// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The one place the interface says something to assistive technology that
// shows nowhere as text of its own, such as a value a field took: a single
// region of the page that is read politely, once the reader is idle. One
// region for all, not one in each control, which hundreds of fields would
// otherwise bring and readers announce unreliably.
//
// | What happens                           | The region                         |
// | -------------------------------------- | ---------------------------------- |
// | the first text is said                 | made once, at the end of the page, |
// |                                        | unseen, and given the text         |
// | a text is said                         | emptied, then given it on the next |
// |                                        | frame, so that the same text twice |
// |                                        | is read twice                      |
// | the page has no document (tests        | nothing                            |
// | without one)                           |                                    |

/** The class that keeps the region unseen but read (base.css). */
export const ANNOUNCER_CLASS = 'announcer';

let region: HTMLElement | undefined;

function regionOf(document: Document): HTMLElement {
  if (region?.isConnected !== true) {
    region = document.createElement('div');
    region.className = ANNOUNCER_CLASS;
    region.setAttribute('role', 'status');
    region.setAttribute('aria-live', 'polite');
    document.body.append(region);
  }
  return region;
}

/** Says a text to assistive technology, politely. */
export function announce(text: string): void {
  if (typeof document === 'undefined') {
    return;
  }
  const place = regionOf(document);
  place.textContent = '';
  requestAnimationFrame(() => {
    place.textContent = text;
  });
}
