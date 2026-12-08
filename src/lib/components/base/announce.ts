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
// | the window starts (`prepareAnnouncer`) | made once, at the end of the page, |
// |                                        | unseen and empty, so that readers  |
// |                                        | know it before its first text: a   |
// |                                        | region they meet with its text     |
// |                                        | already in it, they do not read    |
// | a text said before that                | the region made then               |
// | a text is said                         | given it as a line of its own in a |
// |                                        | task of its own: readers read what |
// |                                        | is added, so the same text twice   |
// |                                        | is read twice                      |
// | two texts said one right after the     | both lines: the first is not       |
// | other, as a value taken and then all   | written over before it is read     |
// | drafts saved                           |                                    |
// | a line said `ANNOUNCED_FOR_MS` before  | taken away: the region does not    |
// |                                        | grow                               |
// | the page has no document (tests        | nothing                            |
// | without one)                           |                                    |

/** The class that keeps the region unseen but read (base.css). */
export const ANNOUNCER_CLASS = 'announcer';

/**
 * How long a line said stays in the region: far longer than a reader takes
 * to come to it, so that none is lost, short enough that the region stays
 * small.
 */
export const ANNOUNCED_FOR_MS = 10_000;

let region: HTMLElement | undefined;

function regionOf(document: Document): HTMLElement {
  if (region?.isConnected !== true) {
    region = document.createElement('div');
    region.className = ANNOUNCER_CLASS;
    region.setAttribute('role', 'status');
    region.setAttribute('aria-live', 'polite');
    // Only the line added is read, not the region anew: a status is atomic
    // unless it says otherwise.
    region.setAttribute('aria-atomic', 'false');
    document.body.append(region);
  }
  return region;
}

/** Makes the region, as the window starts, before anything is said in it. */
export function prepareAnnouncer(): void {
  if (typeof document !== 'undefined') {
    regionOf(document);
  }
}

/** Says a text to assistive technology, politely, after what was said before. */
export function announce(text: string): void {
  if (typeof document === 'undefined') {
    return;
  }
  const line = document.createElement('p');
  // A task of its own, not a frame: frames stop while the window is hidden,
  // and what was said meanwhile would come all at once when it is shown.
  // The region is looked up then, in case it was made anew meanwhile.
  setTimeout(() => {
    line.textContent = text;
    regionOf(document).append(line);
    setTimeout(() => {
      line.remove();
    }, ANNOUNCED_FOR_MS);
  });
}
