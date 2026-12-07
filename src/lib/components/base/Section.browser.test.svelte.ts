// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The heading of a section in a real browser, where the line is laid out:
// how it keeps to its room in a narrow form (Section.svelte).
//
// | Room of the section                       | Expected                          |
// | ----------------------------------------- | --------------------------------- |
// | wide                                      | title and summary whole; the      |
// |                                           | summary has no hint of its own    |
// | narrow                                    | the title whole, the summary cut  |
// |                                           | short, its hint saying it in full |
// | narrow                                    | the line ends before the mark of  |
// |                                           | the help and the button that      |
// |                                           | discards: neither is covered      |

import '#lib/styles/tokens.css';
import '#lib/styles/base.css';
import '#lib/styles/states.css';

import { createRawSnippet, flushSync, mount, tick, unmount } from 'svelte';
import { afterEach, describe, expect, it } from 'vitest';

import Section from './Section.svelte';

const ROWS = createRawSnippet(() => ({ render: () => '<p>rows</p>' }));

const TITLE = 'Payment instructions';
const ASIDE = '1 with a value · 1 with a problem';

const HELP = {
  label: 'Help on Payment instructions',
  hint: 'Shows what this group demands.',
  identifier: 'BG-16',
  paragraphs: ['Required in XRechnung.'],
};

/** A form as wide as a desktop one, and one as narrow as a column made small. */
const WIDE = 600;
const NARROW = 220;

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
  // The summary is measured once it is laid out.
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

/** Whether the summary has a hint of its own that says it. */
function summaryHinted(): boolean {
  const toggle = part('.control-section-toggle');
  const described = toggle.getAttribute('aria-describedby');
  return described !== null && document.getElementById(described)?.textContent === ASIDE;
}

afterEach(() => {
  if (component !== undefined) {
    void unmount(component);
    component = undefined;
  }
  target.remove();
});

describe('the heading of a section', () => {
  it('shows title and summary whole where there is room', async () => {
    await draw(WIDE);
    const aside = part('.section__aside');
    expect(aside.scrollWidth).toBeLessThanOrEqual(aside.clientWidth);
    const title = part('.section__title');
    expect(title.scrollWidth).toBeLessThanOrEqual(title.clientWidth);
  });

  it('keeps the title whole and cuts the summary short in a narrow form, with its hint', async () => {
    await draw(NARROW);
    const title = part('.section__title');
    expect(title.scrollWidth).toBeLessThanOrEqual(title.clientWidth);
    const aside = part('.section__aside');
    expect(aside.scrollWidth).toBeGreaterThan(aside.clientWidth);
    expect(summaryHinted()).toBe(true);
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
        expect(right).toBeLessThanOrEqual(each.left + 0.5);
      }
    }
  });
});
