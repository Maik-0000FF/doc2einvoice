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
// | narrower than the title alone, with or    | the title cut short with "…" as   |
// | without a summary                         | well, the hint saying the title,  |
// |                                           | and the summary where there is    |
// |                                           | one                               |
// | narrow                                    | the line ends before the mark of  |
// |                                           | the help and the button that      |
// |                                           | discards: neither is covered      |
// | any                                       | the button describes nothing      |
// |                                           | beyond its name: the hint is for  |
// |                                           | the eye alone                     |
// | in an area that scrolls, its help open,   | the help closes                   |
// | the mark scrolled out of the area         |                                   |
// | its hint shown, the line scrolled out of  | the hint is gone                  |
// | the area                                  |                                   |

import '#lib/styles/look.css';
import '#lib/styles/roles.css';
import '#lib/styles/base.css';
import '#lib/styles/states.css';

import { createRawSnippet, flushSync, mount, tick, unmount } from 'svelte';
import { afterEach, describe, expect, it } from 'vitest';
import { userEvent } from 'vitest/browser';

import { pointAt, SUBPIXEL } from './layout-testing.ts';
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
 * A form as wide as a desktop one; one as narrow as a column made small, where
 * the title still fits whole beside the mark of the help and the button that
 * discards, but the summary does not (narrower, the title itself would
 * yield); and one narrower than the title alone.
 */
const WIDE = 600;
const NARROW = 300;
const NARROWEST = 110;
/** A form with room for a short summary beside the title, not for a long one. */
const MIDDLE = 400;

/** The class of the box of a hint while it is shown (Overlay.svelte). */
const SHOWN = 'overlay--shown';

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
// The summary the section shows; a test makes it grow.
let aside = $state<string | undefined>(ASIDE);

/** A summary of a draft with many more values, too long for a narrow line. */
const LONGER = '12 with a value · 3 with a problem · 2 added by hand';
/** One short enough for any line. */
const SHORT = '1 with a value';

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
      get aside() {
        return aside;
      },
      help: HELP,
      discard: {
        label: 'Delete',
        hint: 'Delete the group',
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

/** How many frames a hint is waited for: the line is measured as it is drawn. */
const FRAMES_FOR_A_HINT = 10;

/** The text of the hint shown, if one is. */
function shownHint(): string | undefined {
  return [...document.querySelectorAll<HTMLElement>('[role="tooltip"]')].find(
    (each) => each.closest('.overlay')?.classList.contains(SHOWN) === true,
  )?.textContent;
}

/** The hint of the line, as the pointer rests on it; none where none shows. */
async function hintOnHover(): Promise<string | undefined> {
  await pointAt(part('.control-section-toggle'));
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

/** What a failure says of the line where no hint showed, to find out why. */
function whyNoHint(): string {
  const line = part('.control-section-toggle');
  const box = line.getBoundingClientRect();
  const under = document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2);
  return JSON.stringify({
    covering: document.querySelectorAll('[data-covering]').length,
    narrow: line.classList.contains('control-section-toggle--narrow'),
    titleCut: isCut(part('.section__title')),
    hints: [...document.querySelectorAll('.overlay--tooltip')].map((each) => each.className),
    under: under?.className,
    focus: document.activeElement?.className,
  });
}

afterEach(async () => {
  aside = ASIDE;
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
    expect(hint, whyNoHint()).toBeDefined();
    expect(hint).toContain(TITLE);
    expect(hint).toContain(ASIDE);
  });

  it('cuts the title short as well once the summary is gone, with the hint', async () => {
    await draw(NARROWEST);
    expect(part('.section__aside').getClientRects()).toHaveLength(0);
    expect(isCut(part('.section__title'))).toBe(true);
    expect(await hintOnHover(), whyNoHint()).toContain(TITLE);
  });

  it('gives the hint of a title cut short also where there is no summary', async () => {
    aside = undefined;
    await draw(NARROWEST);
    expect(isCut(part('.section__title'))).toBe(true);
    expect(await hintOnHover(), whyNoHint()).toBe(TITLE);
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

describe('the heading of a section whose summary changes', () => {
  it('measures again once the summary grows at the same width', async () => {
    aside = SHORT;
    await draw(MIDDLE);
    expect(isCut(part('.section__aside'))).toBe(false);
    expect(await hintOnHover()).toBeUndefined();
    await userEvent.unhover(document.body);

    aside = LONGER;
    flushSync();
    await tick();
    await new Promise((resolve) => requestAnimationFrame(resolve));
    flushSync();
    expect(isCut(part('.section__aside'))).toBe(true);
    expect(await hintOnHover(), whyNoHint()).toContain(LONGER);
  });
});

describe('what stands beside the heading of a section in an area that scrolls', () => {
  /** The height of the area, lower than what is in it. */
  const AREA_HEIGHT = 120;

  /** Draws the section in an area that scrolls, below room to scroll it away. */
  async function drawInArea(): Promise<HTMLElement> {
    await draw(WIDE);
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
    expect(part('.section__content').getBoundingClientRect().bottom).toBeGreaterThan(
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
    aside = LONGER;
    const area = await drawInArea();
    target.style.width = `${String(NARROW)}px`;
    expect(await hintOnHover(), whyNoHint()).toContain(TITLE);
    await scrolledAway(area);
    expect(shownHint()).toBeUndefined();
    area.remove();
  });
});

describe('the headings of sections with and without what can be added', () => {
  it('end their lines at the same place, the place of the menu kept free', async () => {
    target = document.createElement('div');
    target.style.width = `${String(MIDDLE)}px`;
    document.body.append(target);
    const kept = { keepsHelpPlace: true, keepsAddPlace: true, keepsDiscardPlace: true };
    const withAll = mount(Section, {
      target,
      props: {
        key: 'with-add',
        title: TITLE,
        help: HELP,
        add: {
          label: 'Add to it',
          hint: 'Adds to it',
          entries: [{ kind: 'item', id: 'one', label: 'One', disabled: false }],
          onchoose: () => undefined,
        },
        discard: { label: 'Delete', hint: 'Delete the group', onclick: () => undefined },
        children: ROWS,
        ...kept,
      },
    });
    const without = mount(Section, {
      target,
      props: { key: 'without-add', title: TITLE, children: ROWS, ...kept },
    });
    flushSync();
    await new Promise((resolve) => requestAnimationFrame(resolve));

    const [first, second] = [
      ...target.querySelectorAll<HTMLElement>('.control-section-toggle'),
    ].map((line) => line.getBoundingClientRect().right);
    expect(second).toBeCloseTo(first ?? 0, 0);
    void unmount(withAll);
    void unmount(without);
  });
});
