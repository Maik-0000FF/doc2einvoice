// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The heading of a section in a real browser, where the line is laid out:
// how it keeps to its room in a narrow form (Section.svelte).
//
// | Room of the section                       | Expected                          |
// | ----------------------------------------- | --------------------------------- |
// | wide                                      | title and summary whole; no hint  |
// |                                           | on hovering the line              |
// | narrow                                    | the title whole, the summary cut  |
// |                                           | short; the hint says both in full |
// | narrower than the title alone             | the title cut short with "…" as   |
// |                                           | well, the hint saying both        |
// | narrow                                    | the line ends before the mark of  |
// |                                           | the help and the button that      |
// |                                           | discards: neither is covered      |
// | any                                       | the button describes nothing      |
// |                                           | beyond its name: the hint is for  |
// |                                           | the eye alone                     |

import '#lib/styles/tokens.css';
import '#lib/styles/base.css';
import '#lib/styles/states.css';

import { createRawSnippet, flushSync, mount, tick, unmount } from 'svelte';
import { afterEach, describe, expect, it } from 'vitest';
import { userEvent } from 'vitest/browser';

import Section from './Section.svelte';
import { HOVER_DELAY_TOKEN } from './tooltip.ts';

const ROWS = createRawSnippet(() => ({ render: () => '<p>rows</p>' }));

const TITLE = 'Payment instructions';
const ASIDE = '1 with a value · 1 with a problem';

const HELP = {
  label: 'Help on Payment instructions',
  hint: 'Shows what this group demands.',
  identifier: 'BG-16',
  paragraphs: ['Required in XRechnung.'],
};

/**
 * A form as wide as a desktop one, one as narrow as a column made small, and
 * one narrower than the title of the section alone.
 */
const WIDE = 600;
const NARROW = 300;
const NARROWEST = 110;

/** What a layout may be off by: a part of a pixel, as edges are rounded. */
const SUBPIXEL = 0.5;

/** The class of the box of a hint while it is shown (Overlay.svelte). */
const SHOWN = 'overlay--shown';

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;

/** Draws a section with a summary, a help and a button that discards, `width` wide. */
async function draw(width: number): Promise<void> {
  target = document.createElement('div');
  target.style.width = `${String(width)}px`;
  document.body.append(target);
  component = mount(Section, {
    target,
    props: {
      key: `payment-${String(width)}`,
      title: TITLE,
      aside: ASIDE,
      help: HELP,
      discard: {
        label: 'Delete',
        hint: 'Delete the group',
        disabled: false,
        onclick: () => undefined,
      },
      children: ROWS,
    },
  });
  flushSync();
  // The hint of the line shows at once on hovering, for the test.
  for (const each of target.querySelectorAll<HTMLElement>('.tooltip')) {
    each.style.setProperty(HOVER_DELAY_TOKEN, '0ms');
  }
  // The line is measured once it is laid out.
  await tick();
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

const isCut = (element: HTMLElement): boolean => element.scrollWidth > element.clientWidth;

/** The hint of the line, as the pointer rests on it; none where none shows. */
async function hintOnHover(): Promise<string | undefined> {
  const line = part('.control-section-toggle');
  await userEvent.hover(line);
  await new Promise((resolve) => setTimeout(resolve, 0));
  flushSync();
  const hint = [...document.querySelectorAll<HTMLElement>('[role="tooltip"]')].find(
    (each) => each.closest('.overlay')?.classList.contains(SHOWN) === true,
  );
  return hint?.textContent;
}

afterEach(async () => {
  await userEvent.unhover(document.body);
  if (component !== undefined) {
    void unmount(component);
    component = undefined;
  }
  target.remove();
});

describe('the heading of a section', () => {
  it('shows title and summary whole where there is room, and no hint', async () => {
    await draw(WIDE);
    expect(isCut(part('.section__title'))).toBe(false);
    expect(isCut(part('.section__aside'))).toBe(false);
    expect(await hintOnHover()).toBeUndefined();
  });

  it('keeps the title whole and cuts the summary short in a narrow form, with its hint', async () => {
    await draw(NARROW);
    expect(isCut(part('.section__title'))).toBe(false);
    expect(isCut(part('.section__aside'))).toBe(true);
    const hint = await hintOnHover();
    expect(hint).toContain(TITLE);
    expect(hint).toContain(ASIDE);
  });

  it('cuts the title short as well once the summary is gone, with the hint', async () => {
    await draw(NARROWEST);
    expect(part('.section__aside').getClientRects()).toHaveLength(0);
    expect(isCut(part('.section__title'))).toBe(true);
    expect(await hintOnHover()).toContain(TITLE);
  });

  it('ends the line before the mark of the help and the button that discards', async () => {
    await draw(NARROW);
    // What is seen of the title and the summary, not only the box of the
    // line: a part outside the line is seen unless the line cuts it off.
    const line = part('.control-section-toggle');
    const cuts = getComputedStyle(line).overflowX !== 'visible';
    const edge = line.getBoundingClientRect().right;
    const drawn = [part('.section__title'), part('.section__aside')].map((each) => {
      const right = each.getBoundingClientRect().right;
      return cuts ? Math.min(right, edge) : right;
    });
    const head = part('.section__head');
    const after = [...head.children].slice(1).map((each) => each.getBoundingClientRect());
    expect(after.length).toBeGreaterThan(0);
    for (const each of after) {
      for (const right of drawn) {
        expect(right).toBeLessThanOrEqual(each.left + SUBPIXEL);
      }
    }
  });

  it('describes nothing beyond the name of its button', async () => {
    await draw(NARROW);
    expect(part('.control-section-toggle').hasAttribute('aria-describedby')).toBe(false);
  });
});
