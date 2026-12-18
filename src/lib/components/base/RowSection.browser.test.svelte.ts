// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What opens from the row of a section (RowSection.svelte) in an area that
// scrolls, in a real browser, where it is laid out.
//
// | Scrolled out of the area                  | Expected                          |
// | ----------------------------------------- | --------------------------------- |
// | the mark of the help, the help open       | the help closes                   |
// | the same, the focus in the help           | the mark has it, the area stays   |
// |                                           | scrolled                          |
// | the mark, its hint shown                  | the hint is gone                  |

import '#lib/styles/look.css';
import '#lib/styles/roles.css';
import '#lib/styles/base.css';
import '#lib/styles/states.css';

import Receipt from '@lucide/svelte/icons/receipt';
import { createRawSnippet, flushSync, mount, unmount } from 'svelte';
import { afterEach, describe, expect, it } from 'vitest';
import { userEvent } from 'vitest/browser';

import { pointAt } from './layout-testing.ts';
import RowSection from './RowSection.svelte';
import { HOVER_DELAY_TOKEN } from './tooltip.ts';

const FIELDS = createRawSnippet(() => ({ render: () => '<p>fields</p>' }));

const HELP = {
  label: 'Help on Payment instructions',
  hint: 'Shows what this group demands.',
  identifier: 'BG-16',
  paragraphs: ['Required in XRechnung.'],
};

const WIDTH = 600;

/** The class of the box of a hint while it is shown (Overlay.svelte). */
const SHOWN = 'overlay--shown';

/** How many frames a hint is waited for. */
const FRAMES_FOR_A_HINT = 10;

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;

async function draw(): Promise<void> {
  target = document.createElement('div');
  target.style.width = `${String(WIDTH)}px`;
  document.body.append(target);
  component = mount(RowSection, {
    target,
    props: {
      key: 'payment',
      title: 'Payment instructions',
      icon: Receipt,
      open: true,
      ontoggle: () => undefined,
      help: HELP,
      children: FIELDS,
    },
  });
  flushSync();
  // The hint shows at once on hovering, for the test.
  for (const each of target.querySelectorAll<HTMLElement>('.tooltip')) {
    each.style.setProperty(HOVER_DELAY_TOKEN, '0ms');
  }
  await new Promise((resolve) => requestAnimationFrame(resolve));
  flushSync();
}

function part(selector: string): HTMLElement {
  const found = target.querySelector<HTMLElement>(selector);
  if (found === null) {
    throw new Error(`no ${selector}`);
  }
  return found;
}

/** The text of the hint shown, if one is. */
function shownHint(): string | undefined {
  return [...document.querySelectorAll<HTMLElement>('[role="tooltip"]')].find(
    (each) => each.closest('.overlay')?.classList.contains(SHOWN) === true,
  )?.textContent;
}

/** The hint of the mark, as the pointer rests on it; none where none shows. */
async function hintOnHover(): Promise<string | undefined> {
  await pointAt(part('.control-mark'));
  for (let frame = 0; frame < FRAMES_FOR_A_HINT; frame += 1) {
    await new Promise((resolve) => requestAnimationFrame(resolve));
    flushSync();
    const hint = shownHint();
    if (hint !== undefined) {
      return hint;
    }
  }
  return undefined;
}

afterEach(async () => {
  await userEvent.unhover(document.body);
  if (component !== undefined) {
    void unmount(component);
    component = undefined;
  }
  target.remove();
});

describe('what stands in the row of a section in an area that scrolls', () => {
  /** The height of the area, lower than what is in it. */
  const AREA_HEIGHT = 120;

  /** Draws the section in an area that scrolls, below room to scroll it away. */
  async function drawInArea(): Promise<HTMLElement> {
    await draw();
    const area = document.createElement('div');
    area.style.height = `${String(AREA_HEIGHT)}px`;
    area.style.overflowY = 'auto';
    const below = document.createElement('div');
    below.style.height = `${String(AREA_HEIGHT * 4)}px`;
    target.before(area);
    area.append(target, below);
    await new Promise((resolve) => requestAnimationFrame(resolve));
    return area;
  }

  async function scrolledAway(area: HTMLElement): Promise<void> {
    area.scrollTop = AREA_HEIGHT * 2;
    await new Promise((resolve) => requestAnimationFrame(resolve));
    await new Promise((resolve) => requestAnimationFrame(resolve));
    flushSync();
  }

  it('closes the help once its mark is scrolled out of the area', async () => {
    const area = await drawInArea();
    const mark = part('.control-mark');
    await userEvent.click(mark);
    flushSync();
    expect(mark.getAttribute('aria-expanded')).toBe('true');
    await scrolledAway(area);
    expect(mark.getAttribute('aria-expanded')).toBe('false');
    area.remove();
  });

  it('closes the help once its mark is out of the area, though its section is still seen', async () => {
    const area = await drawInArea();
    const mark = part('.control-mark');
    await userEvent.click(mark);
    flushSync();
    // Just past the mark.
    area.scrollTop = mark.getBoundingClientRect().bottom - area.getBoundingClientRect().top + 1;
    await new Promise((resolve) => requestAnimationFrame(resolve));
    await new Promise((resolve) => requestAnimationFrame(resolve));
    flushSync();
    expect(part('.row-section__content').getBoundingClientRect().bottom).toBeGreaterThan(
      area.getBoundingClientRect().top,
    );
    expect(mark.getAttribute('aria-expanded')).toBe('false');
    area.remove();
  });

  it('gives the focus in the help back to its mark, where the area stays scrolled', async () => {
    const area = await drawInArea();
    const mark = part('.control-mark');
    await userEvent.click(mark);
    flushSync();
    const help = document.querySelector<HTMLElement>('[role="dialog"]');
    help?.focus();
    expect(help?.contains(document.activeElement)).toBe(true);
    await scrolledAway(area);
    expect(document.activeElement).toBe(mark);
    expect(area.scrollTop).toBe(AREA_HEIGHT * 2);
    area.remove();
  });

  it('hides a hint once its control is scrolled out of the area', async () => {
    const area = await drawInArea();
    expect(await hintOnHover()).toBe(HELP.hint);
    await scrolledAway(area);
    expect(shownHint()).toBeUndefined();
    area.remove();
  });
});
