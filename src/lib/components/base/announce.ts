// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The one place the interface says something to assistive technology that
// shows nowhere as text of its own, such as a value a field took: a single
// region of the page that is read politely, once the reader is idle. One
// region for all, not one in each control, which hundreds of fields would
// otherwise bring and readers announce unreliably.
//
// What is said waits in one queue and is written into the region one text at
// a time, each alone, so that a status region, read whole, reads only it. A
// reader takes a text up as it is written and keeps it in a queue of its
// own; what it may miss is a text written over before it saw it, a text
// written into a region it does not know yet, and the same text again too
// soon, which it drops as said twice. So the region is emptied between two
// texts, and every step waits ANNOUNCE_GAP_MS. The steps go by timers, not
// by frames, which stop while the window is hidden.
//
// | What happens                           | The region                         |
// | -------------------------------------- | ---------------------------------- |
// | the window starts (`prepareAnnouncer`) | made once, at the end of the page, |
// |                                        | unseen and empty, so that readers  |
// |                                        | know it before its first text      |
// | a text said, the region idle and known | written at once                    |
// | a text said before the region was made | the region made, the text written  |
// |                                        | after a gap                        |
// | a text said while others wait or one   | queued behind them; each written   |
// | stands                                 | in turn, in the order said         |
// | a text stands                          | emptied after a gap, the next one  |
// |                                        | written after another              |
// | the same text said twice, the first    | written twice, emptied between     |
// | written already                        |                                    |
// | a text said that waits already, not    | dropped: a row of the same answer, |
// | written yet                            | as fields taken one after another, |
// |                                        | is said once and does not keep     |
// |                                        | what comes after waiting           |
// | said while the window is hidden        | written in turn all the same       |
// | the region taken from the page         | made anew; what waits is written   |
// |                                        | into it after a gap                |
// | the page has no document (tests        | nothing                            |
// | without one)                           |                                    |

/** The class that keeps the region unseen but read (base.css). */
export const ANNOUNCER_CLASS = 'announcer';

/**
 * How long each step of the region waits, in milliseconds: a new region
 * before its first text, a text before it is emptied, an empty region before
 * the next text. No standard names it; libraries that say things to readers
 * wait between a tenth of a second and a second. Half a second is longer
 * than the quarter of a second within which Orca, the screen reader of the
 * Linux desktops, drops the same text as said twice, and short enough that
 * a few texts in a row follow closely.
 */
export const ANNOUNCE_GAP_MS = 500;

/** The texts said and not written yet, in the order said. */
const waiting: string[] = [];

let region: HTMLElement | undefined;

/** Whether a step of the region is due: the queue is being worked off. */
let stepping = false;

/** Those waiting for the queue to be worked off ([`announced`]). */
const idle: (() => void)[] = [];

// The region, made where it is not on the page; whether it was made now.
function regionOf(document: Document): { place: HTMLElement; made: boolean } {
  if (region?.isConnected === true) {
    return { place: region, made: false };
  }
  region = document.createElement('div');
  region.className = ANNOUNCER_CLASS;
  region.setAttribute('role', 'status');
  region.setAttribute('aria-live', 'polite');
  document.body.append(region);
  return { place: region, made: true };
}

// One step: a text that stands is emptied, else the next text written; then
// the next step after a gap, until nothing stands and nothing waits.
function step(document: Document): void {
  const { place, made } = regionOf(document);
  if (made) {
    later(document);
    return;
  }
  if (place.textContent !== '') {
    place.textContent = '';
    later(document);
    return;
  }
  const text = waiting.shift();
  if (text === undefined) {
    stepping = false;
    for (const resolve of idle.splice(0)) {
      resolve();
    }
    return;
  }
  place.textContent = text;
  later(document);
}

function later(document: Document): void {
  stepping = true;
  setTimeout(() => {
    step(document);
  }, ANNOUNCE_GAP_MS);
}

/** Makes the region, as the window starts, before anything is said in it. */
export function prepareAnnouncer(): void {
  if (typeof document !== 'undefined') {
    regionOf(document);
  }
}

/**
 * Says a text to assistive technology, politely, after those said before;
 * not a second time while it waits already.
 */
export function announce(text: string): void {
  if (typeof document === 'undefined') {
    return;
  }
  if (!waiting.includes(text)) {
    waiting.push(text);
  }
  if (!stepping) {
    step(document);
  }
}

/**
 * Resolves once everything said is written and the region is empty again,
 * so that a test can begin where nothing an earlier one said comes after.
 */
export function announced(): Promise<void> {
  if (!stepping) {
    return Promise.resolve();
  }
  return new Promise((resolve) => {
    idle.push(resolve);
  });
}
