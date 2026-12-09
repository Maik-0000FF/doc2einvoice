// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// @vitest-environment jsdom

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type * as Announce from './announce.ts';

/** The texts of the tests. */
const FIRST = 'Value taken';
const SECOND = 'All drafts saved';
const THIRD = 'One draft left unsaved';

let module: typeof Announce;

// What the region holds after each step, and its steps from now on: one
// entry each time its text changes.
let seen: string[];
let watch: MutationObserver;

function region(): Element | null {
  return document.querySelector(`.${module.ANNOUNCER_CLASS}`);
}

/** Lets `steps` gaps of the region pass, and the changes be seen. */
async function pass(steps: number): Promise<void> {
  for (let each = 0; each < steps; each += 1) {
    await vi.advanceTimersByTimeAsync(module.ANNOUNCE_GAP_MS);
  }
  await Promise.resolve();
}

/** Starts watching the region, from what it holds now. */
async function watching(): Promise<void> {
  await Promise.resolve();
  const place = region();
  if (place === null) {
    throw new Error('no region');
  }
  seen = [place.textContent];
  watch = new MutationObserver(() => {
    seen.push(place.textContent);
  });
  watch.observe(place, { childList: true, characterData: true, subtree: true });
}

beforeEach(async () => {
  vi.useFakeTimers();
  vi.resetModules();
  document.body.replaceChildren();
  module = await import('./announce.ts');
});

afterEach(() => {
  watch.disconnect();
  vi.useRealTimers();
});

describe('the region things are said in', () => {
  it('is made once as the window starts, empty and read politely', async () => {
    module.prepareAnnouncer();
    module.prepareAnnouncer();
    await watching();
    expect(document.querySelectorAll(`.${module.ANNOUNCER_CLASS}`)).toHaveLength(1);
    expect(region()?.getAttribute('role')).toBe('status');
    expect(region()?.getAttribute('aria-live')).toBe('polite');
    expect(region()?.textContent).toBe('');
  });

  it('writes a text at once where it is known and idle, and empties it after a gap', async () => {
    module.prepareAnnouncer();
    await watching();
    module.announce(FIRST);
    await Promise.resolve();
    expect(region()?.textContent).toBe(FIRST);
    await pass(1);
    expect(region()?.textContent).toBe('');
    await pass(3);
    expect(seen).toEqual(['', FIRST, '']);
  });

  it('writes the first text into a region made for it only after a gap', async () => {
    module.announce(FIRST);
    await watching();
    expect(region()?.textContent).toBe('');
    await pass(1);
    expect(region()?.textContent).toBe(FIRST);
  });

  it('says texts in a row each alone, in order, none lost and none twice', async () => {
    module.prepareAnnouncer();
    await watching();
    module.announce(FIRST);
    module.announce(SECOND);
    module.announce(THIRD);
    await pass(10);
    expect(seen).toEqual(['', FIRST, '', SECOND, '', THIRD, '']);
  });

  it('says the same text twice as two, emptied between', async () => {
    module.prepareAnnouncer();
    await watching();
    module.announce(FIRST);
    module.announce(FIRST);
    await pass(10);
    expect(seen).toEqual(['', FIRST, '', FIRST, '']);
  });

  it('says a text once that is said again while it waits', async () => {
    module.prepareAnnouncer();
    await watching();
    module.announce(FIRST);
    module.announce(SECOND);
    module.announce(SECOND);
    module.announce(THIRD);
    module.announce(SECOND);
    await pass(12);
    expect(seen).toEqual(['', FIRST, '', SECOND, '', THIRD, '']);
  });

  it('tells when everything said is written and the region empty', async () => {
    module.prepareAnnouncer();
    await watching();
    let done = false;
    void module.announced().then(() => {
      done = true;
    });
    await Promise.resolve();
    expect(done).toBe(true);
    done = false;
    module.announce(FIRST);
    module.announce(SECOND);
    void module.announced().then(() => {
      done = true;
    });
    await pass(3);
    expect(done).toBe(false);
    await pass(2);
    expect(done).toBe(true);
    expect(region()?.textContent).toBe('');
  });

  it('queues a text said while another stands behind it', async () => {
    module.prepareAnnouncer();
    await watching();
    module.announce(FIRST);
    await pass(1);
    module.announce(SECOND);
    await Promise.resolve();
    expect(region()?.textContent).toBe('');
    await pass(1);
    expect(region()?.textContent).toBe(SECOND);
    await pass(10);
    expect(seen).toEqual(['', FIRST, '', SECOND, '']);
  });

  it('makes the region anew where it was taken from the page, and says what waits', async () => {
    module.prepareAnnouncer();
    module.announce(FIRST);
    module.announce(SECOND);
    region()?.remove();
    await pass(1);
    await watching();
    expect(region()?.textContent).toBe('');
    await pass(1);
    expect(region()?.textContent).toBe(SECOND);
  });
});
