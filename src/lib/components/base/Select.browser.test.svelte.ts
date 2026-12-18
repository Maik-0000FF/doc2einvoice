// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The choice list in a real browser, where it is laid out and operated
// (Select.svelte).
//
// | What happens                          | Expected                              |
// | ------------------------------------- | ------------------------------------- |
// | the list beside a text field          | as high as the field                  |
// | a shorter option chosen               | the list keeps its width              |
// | the list opened, wider than its       | its options below it, at least as     |
// | options                               | wide as the list                      |
// | more options than the window holds    | the options cut to the room left in   |
// |                                       | the window, and they scroll within;   |
// |                                       | past their end nothing behind them    |
// |                                       | scrolls on                            |
// | the wheel turned behind the open      | the options close                     |
// | options                               |                                       |
// | the program scrolling behind them,    | they stay open and follow the list    |
// | the list still seen                   |                                       |
// | the program scrolling the list out of | they close                            |
// | the window                            |                                       |
// | Space or Enter on the closed list     | it opens and stays open, the focus on |
// |                                       | the option chosen                     |
// | the pointer on the list until its     | the hint gone once it opens, and over |
// | hint shows, then a click              | its options                           |

import '#lib/styles/fonts.css';
import '#lib/styles/look.css';
import '#lib/styles/roles.css';
import '#lib/styles/base.css';
import '#lib/styles/states.css';

import { flushSync, mount, tick, unmount } from 'svelte';
import { afterAll, afterEach, describe, expect, it } from 'vitest';
import { page, userEvent } from 'vitest/browser';

import { followKeyboard } from './focus.ts';
import { drawnFocused, pointAt, SUBPIXEL } from './layout-testing.ts';
import Select from './Select.svelte';
import { chooseIn, optionsOf, selectIn } from './select-testing.ts';
import TextField from './TextField.svelte';
import { HOVER_DELAY_TOKEN } from './tooltip.ts';

// The styles draw the focus of the keyboard by what was used last, as in the
// window (+layout.svelte).
afterAll(followKeyboard());

const OPTIONS = [
  { value: 'width', label: 'Page width' },
  { value: 'whole', label: 'Whole page' },
  { value: 'half', label: '50 %' },
];

/** More options than a window as low as `LOW_WINDOW` holds. */
const MANY = Array.from({ length: 40 }, (_, index) => ({
  value: String(index),
  label: `Scheme ${String(index)}`,
}));

/** Options with a short text: their list takes the room it stands in, wider than they are. */
const SHORTENED = OPTIONS.map((option) => ({ ...option, short: option.label.slice(0, 2) }));
/** The room such a list stands in. */
const ROOM = 400;

/** How far the program scrolls behind an open list that stays seen. */
const SCROLLED_A_LITTLE = 4;

/** A window too low for the many options. */
const LOW_WINDOW = { width: 800, height: 300 };

let target: HTMLElement;
const drawn: ReturnType<typeof mount>[] = [];

/** Draws a list of `options` showing `value`, whose owner takes each choice over. */
function draw(
  options: readonly { value: string; label: string; short?: string }[],
  value: string,
): HTMLButtonElement {
  let shown = $state(value);
  target = document.createElement('div');
  document.body.append(target);
  drawn.push(
    mount(Select, {
      target,
      props: {
        id: 'zoom',
        label: 'Zoom',
        options,
        get value() {
          return shown;
        },
        onchange: (chosen: string) => {
          shown = chosen;
        },
      },
    }),
  );
  flushSync();
  return selectIn(target);
}

async function laidOut(): Promise<void> {
  await tick();
  await new Promise((resolve) => requestAnimationFrame(resolve));
  flushSync();
}

/** The box of the open options. */
function optionsBox(control: HTMLButtonElement): DOMRect {
  const list = document.getElementById(control.getAttribute('aria-controls') ?? '');
  const box = list?.parentElement;
  if (box === null || box === undefined) {
    throw new Error('the options are not drawn');
  }
  return box.getBoundingClientRect();
}

/** Whether the hint of the list is shown (Overlay.svelte). */
const hintShown = (): boolean =>
  document.querySelector('.overlay--tooltip.overlay--shown') !== null;

afterEach(async () => {
  await userEvent.unhover(document.body);
  for (const each of drawn.splice(0)) {
    void unmount(each);
  }
  target.remove();
  await page.viewport(LOW_WINDOW.width * 2, LOW_WINDOW.height * 3);
});

describe('the choice list as it is laid out', () => {
  it('stands as high as a text field beside it', async () => {
    // With the typeface of the program, whose lines fit the height of a control.
    await document.fonts.load(
      `1em ${getComputedStyle(document.documentElement).getPropertyValue('--look-font-family-base')}`,
    );
    const control = draw(OPTIONS, 'width');
    drawn.push(
      mount(TextField, {
        target,
        props: {
          // The menu names its entries by their keys.
          say: String,
          value: '1',
          label: 'Page',
          oncommit: () => Promise.resolve(true),
        },
      }),
    );
    await laidOut();
    const field = target.querySelector('input');
    if (field === null) {
      throw new Error('no text field');
    }
    const height = control.getBoundingClientRect().height;
    expect(Math.abs(height - field.getBoundingClientRect().height)).toBeLessThanOrEqual(SUBPIXEL);
  });

  it('keeps its width when a shorter option is chosen', async () => {
    const control = draw(OPTIONS, 'width');
    await laidOut();
    const before = control.getBoundingClientRect().width;
    await chooseIn(control, 'half');
    await laidOut();
    expect(control.value).toBe('half');
    expect(Math.abs(control.getBoundingClientRect().width - before)).toBeLessThanOrEqual(SUBPIXEL);
  });

  it('opens its options below it, at least as wide as itself', async () => {
    const control = draw(SHORTENED, 'width');
    target.style.width = `${String(ROOM)}px`;
    await laidOut();
    control.click();
    await laidOut();
    const own = control.getBoundingClientRect();
    const box = optionsBox(control);
    expect(box.top).toBeGreaterThanOrEqual(own.bottom - SUBPIXEL);
    expect(box.width).toBeGreaterThanOrEqual(own.width - SUBPIXEL);
  });

  it('cuts many options to the room in the window, and lets them scroll', async () => {
    await page.viewport(LOW_WINDOW.width, LOW_WINDOW.height);
    const control = draw(MANY, '0');
    await laidOut();
    control.click();
    await laidOut();
    const box = optionsBox(control);
    expect(box.bottom).toBeLessThanOrEqual(window.innerHeight + SUBPIXEL);
    const list = optionsOf(control)[0]?.parentElement;
    expect(list?.scrollHeight ?? 0).toBeGreaterThan(list?.clientHeight ?? 0);
    // Scrolled past its end, nothing behind the options scrolls on.
    expect(
      list === null || list === undefined ? '' : getComputedStyle(list).overscrollBehaviorY,
    ).toBe('contain');
  });
});

describe('the hint of the choice list', () => {
  it('is gone once the list is opened with the pointer, and stays gone over its options', async () => {
    target = document.createElement('div');
    document.body.append(target);
    drawn.push(
      mount(Select, {
        target,
        props: {
          id: 'hinted',
          label: 'Zoom',
          hint: 'How large the pages are shown',
          options: OPTIONS,
          value: 'width',
          onchange: () => undefined,
        },
      }),
    );
    flushSync();
    for (const each of target.querySelectorAll<HTMLElement>('.tooltip')) {
      each.style.setProperty(HOVER_DELAY_TOKEN, '0ms');
    }
    const control = selectIn(target);
    await pointAt(control);
    await new Promise((resolve) => setTimeout(resolve, 0));
    await laidOut();
    expect(hintShown()).toBe(true);
    await userEvent.click(control);
    await laidOut();
    expect(control.getAttribute('aria-expanded')).toBe('true');
    expect(hintShown()).toBe(false);
    const option = optionsOf(control)[1];
    if (option !== undefined) {
      await pointAt(option);
    }
    await new Promise((resolve) => setTimeout(resolve, 0));
    await laidOut();
    expect(hintShown()).toBe(false);
  });
});

describe('the choice list opened by a key', () => {
  it.each([' ', '{Enter}'])('stays open after %s on the closed list', async (key) => {
    const control = draw(OPTIONS, 'width');
    await laidOut();
    control.focus();
    await userEvent.keyboard(key);
    await laidOut();
    expect(control.getAttribute('aria-expanded')).toBe('true');
    expect(document.activeElement).toBe(optionsOf(control)[0]);
  });
});

describe('the open choice list and what is behind it', () => {
  /** Draws the list over a page taller than the window, and opens it. */
  async function openOverTallPage(): Promise<HTMLButtonElement> {
    const control = draw(OPTIONS, 'width');
    const tall = document.createElement('div');
    tall.style.height = `${String(window.innerHeight * 3)}px`;
    target.append(tall);
    await laidOut();
    control.click();
    await laidOut();
    expect(control.getAttribute('aria-expanded')).toBe('true');
    return control;
  }

  afterEach(() => {
    window.scrollTo(0, 0);
  });

  it('closes once the wheel is turned behind its options', async () => {
    const control = await openOverTallPage();
    document.body.dispatchEvent(new WheelEvent('wheel', { bubbles: true, deltaY: 1 }));
    await laidOut();
    expect(control.getAttribute('aria-expanded')).toBe('false');
  });

  it('stays open and follows the list where the program scrolls behind it', async () => {
    const control = await openOverTallPage();
    // A little, so that the list is still seen.
    window.scrollBy(0, SCROLLED_A_LITTLE);
    await new Promise((resolve) => requestAnimationFrame(resolve));
    await laidOut();
    expect(control.getAttribute('aria-expanded')).toBe('true');
    const box = optionsBox(control);
    expect(box.top).toBeGreaterThanOrEqual(control.getBoundingClientRect().bottom - SUBPIXEL);
  });

  it('closes where the program scrolls the list out of the window', async () => {
    const control = await openOverTallPage();
    window.scrollBy(0, window.innerHeight);
    await new Promise((resolve) => requestAnimationFrame(resolve));
    await laidOut();
    expect(control.getAttribute('aria-expanded')).toBe('false');
  });

  it('stays open where the wheel is turned over its options', async () => {
    const control = await openOverTallPage();
    optionsOf(control)[0]?.dispatchEvent(new WheelEvent('wheel', { bubbles: true, deltaY: 1 }));
    await laidOut();
    expect(control.getAttribute('aria-expanded')).toBe('true');
  });
});

describe('the option the keys are on', () => {
  it('is drawn as the focus of the keyboard after the list was opened with a click', async () => {
    const control = draw(OPTIONS, 'width');
    await laidOut();
    await userEvent.click(control);
    await laidOut();
    await userEvent.keyboard('{ArrowDown}');
    await laidOut();
    const on = document.activeElement;
    expect(on).toBe(optionsOf(control)[1]);
    expect(on === null ? false : drawnFocused(on)).toBe(true);
  });
});

describe('the option under the pointer', () => {
  it('is not drawn as the focus of the keyboard after the list was opened with a click', async () => {
    const control = draw(OPTIONS, 'width');
    await laidOut();
    await userEvent.keyboard('{Shift}');
    await userEvent.click(control);
    await laidOut();
    const on = document.activeElement;
    expect(on).toBe(optionsOf(control)[0]);
    expect(on === null ? true : drawnFocused(on)).toBe(false);
  });
});
