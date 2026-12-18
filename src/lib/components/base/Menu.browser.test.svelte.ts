// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The submenus of the menu in a real browser, where they are laid out
// (Menu.svelte, placeBeside in overlay.ts):
//
// | The menu                                  | Its submenu                        |
// | ----------------------------------------- | ---------------------------------- |
// | at the left of the window                 | on the right of its entry, its top |
// |                                           | at the entry's                     |
// | at the right edge of the window           | on the left of its entry           |
// | at the bottom of the window, as in the    | moved up, its bottom in the window |
// | status bar                                |                                    |
// | with more entries than the window is high | cut to the window, scrolling       |
// | with submenus in its submenus, the keys   | the entry seen whole, below the    |
// | going up through a long one               | name on top                        |
//
// | A menu given a colour                     | Its button                         |
// | ----------------------------------------- | ---------------------------------- |
// | at rest                                   | in that colour                     |
// | on, as a setting in effect                | in the ink of that state           |

import '#lib/styles/look.css';
import '#lib/styles/roles.css';
import '#lib/styles/base.css';
import '#lib/styles/states.css';

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, describe, expect, it } from 'vitest';
import { page, userEvent } from 'vitest/browser';

import { SUBPIXEL } from './layout-testing.ts';
import Menu from './Menu.svelte';
import type { MenuEntry } from './menu.ts';

/** The window the tests lay the menu out in. */
const WINDOW = { width: 800, height: 600 };
/** Entries enough for a submenu higher than the window. */
const MANY = 60;

/** A menu of one entry that opens a submenu of `count` entries. */
function entriesOf(count: number): MenuEntry<number>[] {
  return [
    {
      kind: 'submenu',
      label: 'Seller',
      items: Array.from({ length: count }, (_, index) => ({
        kind: 'item' as const,
        id: index,
        label: `Field ${String(index)}`,
        disabled: false,
      })),
    },
  ];
}

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;

/** Draws the menu at a place of the window and opens its submenu by the keys. */
async function openAt(place: Readonly<Record<string, string>>, count = 3): Promise<void> {
  await page.viewport(WINDOW.width, WINDOW.height);
  target = document.createElement('div');
  target.style.position = 'fixed';
  Object.assign(target.style, place);
  document.body.append(target);
  component = mount(Menu, {
    target,
    props: { label: 'Fields', entries: entriesOf(count), onchoose: () => undefined },
  });
  flushSync();
  target.querySelector('button')?.click();
  flushSync();
  document.activeElement?.dispatchEvent(
    new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true, cancelable: true }),
  );
  flushSync();
  // The submenu is placed once it is laid out.
  await new Promise((resolve) => requestAnimationFrame(resolve));
}

function boxOf(selector: string): DOMRect {
  const found = document.querySelector(selector);
  if (found === null) {
    throw new Error(`no ${selector}`);
  }
  return found.getBoundingClientRect();
}

const entry = (): DOMRect => boxOf('[role="menuitem"][aria-haspopup="menu"]');
/** The frame of the submenu, which stands in the window. */
const submenu = (): DOMRect => boxOf('.overlay--beside');

afterEach(() => {
  if (component !== undefined) {
    void unmount(component);
    component = undefined;
  }
  target.remove();
});

describe('Menu with a submenu', () => {
  it('opens it on the right of its entry', async () => {
    await openAt({ left: '0', top: '0' });

    expect(Math.abs(submenu().left - entry().right)).toBeLessThanOrEqual(SUBPIXEL);
    expect(Math.abs(submenu().top - entry().top)).toBeLessThanOrEqual(SUBPIXEL);
  });

  it('opens it on the left of its entry at the right edge of the window', async () => {
    await openAt({ right: '0', top: '0' });

    expect(submenu().right).toBeLessThanOrEqual(entry().left + SUBPIXEL);
    expect(submenu().left).toBeGreaterThanOrEqual(0);
  });

  it('moves it up at the bottom of the window, as from the status bar', async () => {
    await openAt({ left: '0', bottom: '0' }, MANY / 4);

    expect(submenu().bottom).toBeLessThanOrEqual(window.innerHeight + SUBPIXEL);
    expect(submenu().top).toBeLessThan(entry().top);
  });

  it('cuts one higher than the window to it, and lets it scroll', async () => {
    await openAt({ left: '0', top: '0' }, MANY);
    const list = document.querySelector('.overlay--beside [role="menu"]');

    expect(submenu().height).toBeLessThanOrEqual(window.innerHeight + SUBPIXEL);
    expect((list?.scrollHeight ?? 0) > (list?.clientHeight ?? 0)).toBe(true);
  });
});

describe('Menu with submenus in its submenus', () => {
  it('keeps the entry the keys are on clear of the name on top', async () => {
    const LOW_WINDOW = 420;
    const FIELDS = 40;
    target = document.createElement('div');
    document.body.append(target);
    await page.viewport(WINDOW.width, LOW_WINDOW);
    component = mount(Menu<number>, {
      target,
      props: {
        label: 'Add',
        entries: [
          {
            kind: 'submenu',
            label: 'Lines',
            items: [
              {
                kind: 'submenu',
                // Long enough to wrap: the room follows its height.
                label: 'Line 1 with a name of many words that takes more than one line of the list',
                items: Array.from({ length: FIELDS }, (_, index) => ({
                  kind: 'item' as const,
                  id: index,
                  label: `Field ${String(index)}`,
                  disabled: false,
                })),
              },
            ],
          },
        ],
        onchoose: () => undefined,
      },
    });
    flushSync();
    target.querySelector('button')?.click();
    flushSync();
    const frame = (): Promise<void> =>
      new Promise((resolve) => {
        requestAnimationFrame(() => {
          resolve();
        });
      });
    await userEvent.keyboard('{ArrowRight}');
    await frame();
    await userEvent.keyboard('{ArrowRight}');
    await frame();
    await frame();
    const title = [...document.querySelectorAll<HTMLElement>('.menu__title')].at(-1);
    const list = title?.parentElement;
    if (title === undefined || list == null) {
      throw new Error('no name on top');
    }
    // Down to the last field, then up again: each is seen whole.
    await userEvent.keyboard('{End}');
    for (let step = 1; step < FIELDS; step += 1) {
      await userEvent.keyboard('{ArrowUp}');
      // WebKit scrolls to what takes the focus a moment after it.
      await expect
        .poll(() => document.activeElement?.getBoundingClientRect().top)
        .toBeGreaterThanOrEqual(title.getBoundingClientRect().bottom - SUBPIXEL);
      expect(document.activeElement?.getBoundingClientRect().bottom).toBeLessThanOrEqual(
        list.getBoundingClientRect().bottom + SUBPIXEL,
      );
    }
    expect(document.activeElement?.textContent).toContain('Field 0');
  });
});

describe('Menu with a colour of its own', () => {
  /** The colour a token stands for in this window, as the browser computes it. */
  function colorOf(token: string): string {
    const probe = document.createElement('span');
    probe.style.color = token;
    document.body.append(probe);
    const color = getComputedStyle(probe).color;
    probe.remove();
    return color;
  }

  /** The button of a menu drawn in the colour of an origin, on or not. */
  async function buttonOf(on: boolean): Promise<HTMLButtonElement> {
    await page.viewport(WINDOW.width, WINDOW.height);
    target = document.createElement('div');
    document.body.append(target);
    component = mount(Menu, {
      target,
      props: {
        label: 'Read',
        color: 'var(--color-origin-read)',
        on,
        entries: entriesOf(1),
        onchoose: () => undefined,
      },
    });
    flushSync();
    const button = target.querySelector('button');
    if (button === null) {
      throw new Error('no button');
    }
    return button;
  }

  it('draws its button in it at rest', async () => {
    const button = await buttonOf(false);

    expect(getComputedStyle(button).color).toBe(colorOf('var(--color-origin-read)'));
  });

  it('draws its button in the ink of the state where it is on', async () => {
    const button = await buttonOf(true);

    expect(getComputedStyle(button).color).toBe(colorOf('var(--color-text)'));
  });
});
