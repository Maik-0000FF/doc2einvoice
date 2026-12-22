// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The ribbon of the window in a real browser, where it is laid out, from a
// wide window to one of 300 pixels (RibbonRow.svelte, ribbon-fit.ts):
//
// | What happens                              | Expected                          |
// | ----------------------------------------- | --------------------------------- |
// | at every width, on both tabs              | one height, nothing past the row, |
// |                                           | every item in reach: as a button, |
// |                                           | in the list of its group, or in   |
// |                                           | the menu at the end               |
// | narrowed                                  | the buttons keep their width, the |
// |                                           | group with the most gives way     |
// |                                           | first                             |
// | widened again                             | as before                         |
// | an item not shown, chosen in its list     | reported; a menu opens at the     |
// |                                           | name of its group                 |
// | Insert, "Add" in the menu at the end      | its list opens, seen, with the    |
// |                                           | focus in it, above the content    |
// | the button with the focus gives way       | the focus on the name of its      |
// |                                           | group                             |
// | the name of a group with the focus, the   | the focus on the one button of    |
// | group becoming one button, or going into  | the group, or on the menu at the  |
// | the menu at the end                       | end                               |
// | the same with the list at the name open   | likewise                          |
// | the menu at the end with the focus, the   | the focus on the first group that |
// | window widened                            | came back                         |
// | the list open at the one button of a      | it closes, the focus on the name  |
// | group, or at the menu at the end, the     | of the group, or of the first     |
// | window widened                            | that came back                    |
// | the same, the language changed            | the focus stays                   |
// | a list opened by its key, the button the  | after Escape the focus on the     |
// | focus came from giving way meanwhile      | button of that list               |
// | a name in a list wider than the list      | wraps                             |
// | the pointer along the buttons             | each shows its card at once after |
// |                                           | the first, in the window, none    |
// |                                           | narrower than a card is           |
// | a button described, its card unseen or    | by the text and the keys, without |
// | shown                                     | its name                          |
// | a group that became one button            | its arrow smaller than its icon   |
// | the pointer on a button that cannot be    | an arrow, on its card as well     |
// | used                                      |                                   |
// | the arrow keys                            | go over shown controls alone      |

import { flushSync, mount, tick, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { page } from 'vitest/browser';

import {
  APP_ACTIONS,
  type AppAction,
  type AppActionStates,
  RIBBON,
  type RibbonChoice,
} from '#lib/app/actions.ts';
import { ZOOM_STEPS, ZOOM_WHOLE } from '#lib/app/interface-zoom.ts';
import { settings } from '#lib/app/settings.svelte.ts';

import AppBar from './AppBar.svelte';
import { SUBPIXEL } from './base/layout-testing.ts';
import { noteZoom } from './base/screen.ts';

/** Widths from wide to narrower than any window of the program. */
const WIDTHS = [1600, 1400, 1200, 1100, 1000, 900, 800, 700, 600, 500, 400, 300];
const [WIDE] = WIDTHS;
const NARROW = 300;
/** Narrower than any window: where also a group of several buttons goes into the menu. */
const LEAST = 100;
const HEIGHT = 700;

const READY = { available: true, running: false };
// Every action ready but Redo, with nothing to do again: one button that
// cannot be used.
const STATES = {
  ...Object.fromEntries(Object.keys(APP_ACTIONS).map((action) => [action, READY])),
  redo: { available: false, running: false },
} as AppActionStates;

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let reported: AppAction[];

/** Lets the row be measured at a width of the window, and drawn after it. */
async function widen(width: number): Promise<void> {
  await page.viewport(width, HEIGHT);
  for (let frame = 0; frame < 3; frame += 1) {
    await new Promise((resolve) => requestAnimationFrame(resolve));
  }
  await tick();
}

function all(selector: string): HTMLElement[] {
  return [...target.querySelectorAll<HTMLElement>(selector)];
}

const seen = (element: Element): boolean => getComputedStyle(element).visibility === 'visible';
const row = (): HTMLElement | undefined => all('.ribbon-row')[0];
const textOf = (element: Element): string => element.textContent.trim();

/** The buttons of each group that are shown. */
function shownButtons(): HTMLElement[][] {
  return all('[data-ribbon-group]').map((group) =>
    [...group.querySelectorAll<HTMLElement>('[data-ribbon-part] button')].filter(
      (button) => seen(button) && button.closest('.ribbon-row__opener') === null,
    ),
  );
}

/** How many buttons the first group of the first tab holds. */
const FILE_BUTTONS = RIBBON[0]?.groups[0]?.items.length ?? 0;

/** The button "Add", which opens a list, where its group stands in the row. */
function addButton(): HTMLElement | undefined {
  const at = RIBBON[0]?.groups.findIndex((group) => group.items.includes('add')) ?? -1;
  return shownButtons()[at]?.[0];
}

/** Opens a list by its button, gives its rows, and closes it again. */
function rowsOf(button: HTMLElement): number {
  button.click();
  flushSync();
  const count = all('[role="menu"] [data-menu-level="0"]').length;
  button.click();
  flushSync();
  return count;
}

/** The one button of a group that gave way, and the menu at the end of the row. */
const ONE_BUTTON = '[data-ribbon-buttons] .ribbon-row__opener button';
const MENU_AT_END = '.ribbon-row > .ribbon-row__part button';

/**
 * The widest window, in steps of 20 pixels, in which a group has given way so
 * far that `gone` holds for it, and the place of the first such group. The
 * width depends on the letters of the engine and the measures of the buttons.
 */
async function widthWhere(gone: (group: HTMLElement) => boolean): Promise<[number, number]> {
  for (let width = WIDE ?? HEIGHT; width >= LEAST; width -= 20) {
    await widen(width);
    const at = all('[data-ribbon-group]').findIndex(gone);
    if (at >= 0) {
      return [width, at];
    }
  }
  throw new Error('no group gives way so far');
}

const isOneButton = (group: HTMLElement): boolean =>
  [...group.querySelectorAll<HTMLElement>(ONE_BUTTON)].some(seen);
/** A group of several buttons, whose name opens their list, gone into the menu. */
const isInMenu = (group: HTMLElement): boolean =>
  group.classList.contains('ribbon-row__group--away') &&
  group.querySelectorAll('[data-ribbon-part]').length > 1;

function press(key: string): void {
  (document.activeElement ?? document.body).dispatchEvent(
    new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }),
  );
  flushSync();
}

beforeEach(async () => {
  reported = [];
  settings.show({ language: 'german' });
  target = document.createElement('div');
  document.body.append(target);
  const menu = { kind: 'item', label: 'Verkäufer', disabled: false } as const;
  component = mount(AppBar, {
    target,
    props: {
      states: STATES,
      onaction: (action: AppAction) => {
        reported.push(action);
      },
      recent: [],
      onrecent: () => undefined,
      menus: {
        add: { entries: [{ ...menu, id: { menu: 'add', places: [] } satisfies RibbonChoice }] },
        taxLaw: {
          entries: [
            {
              ...menu,
              id: { menu: 'taxLaw', choice: { kind: 'automatic' } } satisfies RibbonChoice,
            },
          ],
        },
        zoom: {
          label: '100 %',
          entries: [{ ...menu, id: { menu: 'zoom', zoom: 100 } satisfies RibbonChoice }],
        },
      },
      onmenu: () => undefined,
      history: { undo: [{ id: 1, name: 'Name', value: undefined }], redo: [] },
    },
  });
  flushSync();
  await widen(WIDE ?? HEIGHT);
});

afterEach(() => {
  if (component !== undefined) {
    void unmount(component);
    component = undefined;
  }
  target.remove();
  settings.cancel();
});

describe('the ribbon in a narrow window', () => {
  it.each(RIBBON.map((tab, at) => [tab.label, at] as const))(
    'keeps its height and loses nothing on %s',
    async (_, at) => {
      all('[role="tab"]')[at]?.click();
      await widen(WIDE ?? HEIGHT);
      const height = target.getBoundingClientRect().height;
      const groups = RIBBON[at]?.groups ?? [];
      const full = shownButtons();
      expect(full.map((group) => group.length)).toEqual(groups.map((group) => group.items.length));
      const widths = full.map((group) => group.map((each) => each.getBoundingClientRect().width));

      for (const width of WIDTHS) {
        await widen(width);
        const where = `at ${String(width)}`;
        expect(target.getBoundingClientRect().height, where).toBeCloseTo(height, 0);
        expect(row()?.scrollWidth, where).toBeLessThanOrEqual(row()?.clientWidth ?? 0);
        const edge = row()?.getBoundingClientRect().right ?? 0;
        for (const button of all('.ribbon-row button').filter(seen)) {
          expect(button.getBoundingClientRect().right, where).toBeLessThanOrEqual(edge + SUBPIXEL);
        }

        // Each group: its buttons as wide as ever, and all it holds in a list.
        let inMenu = 0;
        for (const [index, buttons] of shownButtons().entries()) {
          expect(
            buttons.map((each) => each.getBoundingClientRect().width),
            where,
          ).toEqual(widths[index]?.slice(0, buttons.length));
          const count = groups[index]?.items.length ?? 0;
          const group = all('[data-ribbon-group]')[index];
          const opener = [
            ...(group?.querySelectorAll<HTMLElement>('.ribbon-row__opener button') ?? []),
          ].filter(seen);
          if (opener[0] === undefined) {
            inMenu += buttons.length === count ? 0 : 1;
          } else {
            expect(opener, where).toHaveLength(1);
            expect(rowsOf(opener[0]), where).toBe(count);
          }
        }
        const end = all('.ribbon-row > .ribbon-row__part button').filter(seen);
        expect(end, where).toHaveLength(inMenu === 0 ? 0 : 1);
        if (end[0] !== undefined) {
          expect(rowsOf(end[0]), where).toBe(inMenu);
        }
      }

      await widen(WIDE ?? HEIGHT);
      expect(shownButtons().map((group) => group.length)).toEqual(full.map((each) => each.length));
    },
  );

  it.each(RIBBON.map((tab, at) => [tab.label, at] as const))(
    'draws the buttons of a group alike in width, their names within them, on %s',
    async (_, at) => {
      for (const language of ['german', 'english'] as const) {
        settings.show({ language });
        flushSync();
        all('[role="tab"]')[at]?.click();
        await widen(WIDE ?? HEIGHT);
        for (const buttons of shownButtons()) {
          const boxes = buttons.map((button) => button.getBoundingClientRect());
          for (const [index, box] of boxes.entries()) {
            const button = buttons[index];
            const name = button === undefined ? '' : textOf(button);
            expect(Math.abs(box.width - (boxes[0]?.width ?? 0)), name).toBeLessThanOrEqual(
              SUBPIXEL,
            );
            const text = button?.querySelector('.room-text > *')?.getBoundingClientRect();
            expect(text?.bottom, name).toBeLessThanOrEqual(box.bottom);
            expect(text?.left, name).toBeGreaterThanOrEqual(box.left);
            expect(text?.right, name).toBeLessThanOrEqual(box.right);
          }
        }
      }
    },
  );

  it.each(RIBBON.map((tab, at) => [tab.label, at] as const))(
    'draws every gap between the buttons of a group alike at every size, on %s',
    async (_, at) => {
      all('[role="tab"]')[at]?.click();
      await widen(WIDE ?? HEIGHT);
      try {
        for (const step of ZOOM_STEPS) {
          // As an engine draws it at that size: every edge on a whole pixel.
          const zoom = step / ZOOM_WHOLE;
          noteZoom({ scale: window.devicePixelRatio, zoom });
          flushSync();
          await tick();
          flushSync();
          const drawn = (edge: number): number => Math.round(edge * zoom * window.devicePixelRatio);
          for (const buttons of shownButtons()) {
            const boxes = buttons.map((button) => button.getBoundingClientRect());
            const gaps = boxes
              .slice(1)
              .map((box, index) => drawn(box.left) - drawn(boxes[index]?.right ?? 0));
            expect(new Set(gaps).size, `${String(step)}: ${gaps.join(', ')}`).toBeLessThanOrEqual(
              1,
            );
          }
        }
      } finally {
        noteZoom({ scale: window.devicePixelRatio, zoom: 1 });
        flushSync();
      }
    },
  );

  it('moves each group as far when it is told of a size twice in a row as once', async () => {
    await widen(WIDE ?? HEIGHT);
    const movedAt = async (step: number, times: number): Promise<string[]> => {
      for (let told = 0; told < times; told += 1) {
        noteZoom({ scale: window.devicePixelRatio, zoom: step / ZOOM_WHOLE });
      }
      flushSync();
      await tick();
      flushSync();
      return all('[data-ribbon-buttons]').map((buttons) => getComputedStyle(buttons).marginLeft);
    };
    try {
      for (const step of ZOOM_STEPS) {
        await movedAt(ZOOM_WHOLE, 1);
        const once = await movedAt(step, 1);
        await movedAt(ZOOM_WHOLE, 1);
        expect(await movedAt(step, 2), String(step)).toEqual(once);
      }
    } finally {
      await movedAt(ZOOM_WHOLE, 1);
    }
  });

  it('takes the last button of the fullest group first', async () => {
    let width = WIDE ?? HEIGHT;
    while (shownButtons()[0]?.length === FILE_BUTTONS && width > NARROW) {
      width -= 20;
      await widen(width);
    }
    expect(shownButtons().map((group) => group.length)).toEqual([FILE_BUTTONS - 1, 2, 2, 1, 1]);

    const name = all('.ribbon-row__name button')[0];
    name?.click();
    flushSync();
    all('[role="menuitem"]').at(-1)?.click();
    flushSync();
    expect(reported).toEqual(['check']);
  });

  it('opens a list that its group holds where the group stands', () => {
    const name = all('.ribbon-row__name button')[1];
    name?.click();
    flushSync();
    all('[role="menuitem"]')[0]?.click();
    flushSync();
    const entries = all('[role="menuitem"]');
    expect(entries.map(textOf).some((text) => text.includes('Name'))).toBe(true);
    expect(document.activeElement).toBe(entries[0]);
    press('Escape');
    expect(document.activeElement).toBe(name);
  });

  it('opens "Add" by its key while its button is not shown', async () => {
    await widen(NARROW);
    const end = all('.ribbon-row > .ribbon-row__part button')[0];
    expect(end === undefined ? undefined : seen(end)).toBe(true);
    press('Insert');
    await widen(NARROW);
    const [entry] = all('[role="menuitem"]');
    expect(entry === undefined ? undefined : seen(entry)).toBe(true);
    expect(document.activeElement).toBe(entry);
    const list = entry?.getBoundingClientRect();
    const opener = end?.getBoundingClientRect();
    expect(list?.top).toBeGreaterThanOrEqual(opener?.bottom ?? Infinity);
    press('Escape');
    expect(document.activeElement).toBe(end);
  });

  it('hands the focus of a button that gives way to the name of its group', async () => {
    shownButtons()[0]?.at(-1)?.focus();
    let width = WIDE ?? HEIGHT;
    while (shownButtons()[0]?.length === FILE_BUTTONS && width > NARROW) {
      width -= 20;
      await widen(width);
    }
    expect(document.activeElement).toBe(all('.ribbon-row__name button')[0]);
  });

  it.each([
    ['its one button', isOneButton, ONE_BUTTON],
    ['the menu at the end', isInMenu, MENU_AT_END],
  ] as const)('hands the focus of the name of a group to %s', async (_, gone, selector) => {
    const [width, at] = await widthWhere(gone);
    const opener = (): HTMLElement | undefined => all(selector).find(seen);
    for (const open of [false, true]) {
      await widen(WIDE ?? HEIGHT);
      const name = all('[data-ribbon-group]')[at]?.querySelector<HTMLElement>(
        '.ribbon-row__name button',
      );
      name?.focus();
      if (open) {
        name?.click();
        flushSync();
        expect(document.activeElement?.getAttribute('role')).toBe('menuitem');
      }
      await widen(width);
      expect(opener()).toBeDefined();
      expect(document.activeElement).toBe(opener());
    }
  });

  it('hands the focus of the menu at the end to the first group that comes back', async () => {
    await widen(NARROW);
    const gone = all('.ribbon-row__group--away')[0]?.getAttribute('aria-label');
    all('.ribbon-row > .ribbon-row__part button')[0]?.focus();
    await widen(WIDE ?? HEIGHT);
    const focused = document.activeElement;
    expect(gone).toBeDefined();
    expect(focused?.closest('[data-ribbon-group]')?.getAttribute('aria-label')).toBe(gone);
    expect(focused === null ? undefined : seen(focused)).toBe(true);
  });

  it.each([
    ['the one button of a group', isOneButton, ONE_BUTTON],
    ['the menu at the end', isInMenu, MENU_AT_END],
  ] as const)('closes the list open at %s as that goes', async (_, gone, selector) => {
    await widthWhere(gone);
    const opener = all(selector).find(seen);
    const group =
      opener?.closest('[data-ribbon-group]') ?? all('.ribbon-row__group--away')[0] ?? null;
    opener?.click();
    flushSync();
    expect(document.activeElement?.getAttribute('data-menu-level')).toBe('0');
    await widen(WIDE ?? HEIGHT);
    expect(all('[data-menu-level]')).toHaveLength(0);
    const focused = document.activeElement;
    expect(focused?.closest('[data-ribbon-group]')).toBe(group);
    expect(focused === null ? undefined : seen(focused)).toBe(true);
    press('Escape');
    expect(document.activeElement).toBe(focused);
  });

  it('keeps the focus on the menu at the end as the language changes', async () => {
    await widen(NARROW);
    const end = all('.ribbon-row > .ribbon-row__part button')[0];
    end?.focus();
    for (const language of ['english', 'german'] as const) {
      settings.show({ language });
      flushSync();
      await widen(NARROW);
      expect(document.activeElement).toBe(end);
    }
  });

  it('gives the focus to the button of a list where it came from one not shown', async () => {
    const from = shownButtons()[0]?.at(-1);
    let width = WIDE ?? HEIGHT;
    from?.focus();
    press('Insert');
    await tick();
    flushSync();
    while (shownButtons()[0]?.length === FILE_BUTTONS && width > NARROW) {
      width -= 10;
      await widen(width);
      // Until the row gives way, its end may leave the window and close the
      // list: it is opened again, the focus still coming from that button.
      if (all('[role="menuitem"]').length === 0 && from !== undefined && seen(from)) {
        from.focus();
        press('Insert');
        await tick();
        flushSync();
      }
    }
    expect(from === undefined ? undefined : seen(from)).toBe(false);
    expect(all('[role="menuitem"]')).toHaveLength(1);
    press('Escape');
    expect(document.activeElement).toBe(addButton());
  });

  it('wraps the names in a list that stands in the row', () => {
    addButton()?.click();
    flushSync();
    const name = all('.menu__label')[0];
    expect(name === undefined ? undefined : getComputedStyle(name).whiteSpace).toBe('normal');
  });

  it('shows a card at each button, at once after the first', async () => {
    const cardWidth = 280;
    const pause = 300;
    const shownCards = (): HTMLElement[] => all('.overlay--tooltip.overlay--shown');
    for (const width of [WIDE ?? HEIGHT, NARROW]) {
      await widen(width);
      const buttons = all('[data-ribbon-part] button').filter(seen);
      for (const [at, button] of buttons.entries()) {
        // Told to the hint itself: a disabled button lets the pointer through
        // to it, which a move of the browser takes for something in its way.
        button.closest('.tooltip')?.dispatchEvent(new PointerEvent('pointerenter'));
        const asked = performance.now();
        await expect.poll(() => shownCards().length, { interval: 10 }).toBe(1);
        if (at > 0) {
          expect(performance.now() - asked).toBeLessThan(pause);
        }
        const box = shownCards()[0]?.getBoundingClientRect();
        expect(box?.left).toBeGreaterThanOrEqual(0);
        expect(box?.right).toBeLessThanOrEqual(width + SUBPIXEL);
        if (shownCards()[0]?.querySelector('.hint-card') !== null) {
          expect(box?.width).toBeGreaterThanOrEqual(cardWidth - SUBPIXEL);
          const of = (selector: string) =>
            shownCards()[0]?.querySelector(selector)?.getBoundingClientRect();
          expect(of('.hint-card__text')?.top).toBeGreaterThanOrEqual(
            (of('.hint-card__name')?.bottom ?? Infinity) - SUBPIXEL,
          );
        }
        button.closest('.tooltip')?.dispatchEvent(new PointerEvent('pointerleave'));
        flushSync();
      }
      // The pointer far from any button, and the hint seen last forgotten.
      await new Promise((resolve) => setTimeout(resolve, 2 * pause));
    }
  });

  it('describes a button without its name, the card unseen or shown', async () => {
    await widen(WIDE ?? HEIGHT);
    const button = all('[data-ribbon-part] button').find(
      (each) => (each.closest('.tooltip')?.querySelector('.hint-card kbd') ?? null) !== null,
    );
    const card = button?.closest('.tooltip')?.querySelector('.hint-card');
    const [name, text, keys] = ['strong', '.hint-card__text', 'kbd'].map(
      (part) => card?.querySelector(part)?.textContent ?? '',
    );
    if (button === undefined) {
      throw new Error('no button with a card');
    }
    expect(name).not.toBe('');
    expect(keys).not.toBe('');
    // Computed by the rules of the browsers: of a card unseen, as it is when
    // the focus comes, parts marked as hidden count as well.
    const described = expect.element(page.elementLocator(button));
    await described.toHaveAccessibleDescription(`${text ?? ''} ${keys ?? ''}`);
    button.closest('.tooltip')?.dispatchEvent(new PointerEvent('pointerenter'));
    await expect.poll(() => all('.overlay--tooltip.overlay--shown').length).toBe(1);
    await described.toHaveAccessibleDescription(`${text ?? ''} ${keys ?? ''}`);
  });

  it('keeps the arrow of a group that became one button small, below its icon', async () => {
    await widthWhere(isOneButton);
    const opener = all(ONE_BUTTON).find(seen);
    const icons = [...(opener?.querySelectorAll('.app-icon') ?? [])].map(
      (icon) => icon.getBoundingClientRect().width,
    );
    const sizeOf = (role: string): number =>
      Number.parseFloat(getComputedStyle(document.documentElement).getPropertyValue(role));
    expect(icons).toEqual([sizeOf('--button-stacked-icon-size'), sizeOf('--icon-size-xs')]);
  });

  it('keeps the pointer an arrow on a button that cannot be used, and on its card', async () => {
    const button = all('[data-ribbon-part] button:disabled').find(seen);
    const around = button?.closest('.tooltip');
    around?.dispatchEvent(new PointerEvent('pointerenter'));
    await expect.poll(() => all('.overlay--tooltip.overlay--shown').length).toBe(1);
    const text = around?.querySelector('.hint-card__text');
    const cursorAt = (element: Element | null | undefined): string | undefined => {
      const box = element?.getBoundingClientRect();
      const under = box && document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2);
      return under ? getComputedStyle(under).cursor : undefined;
    };
    expect(cursorAt(button)).toBe('default');
    expect(cursorAt(text)).toBe('default');
  });

  it('goes over the shown controls alone with the arrow keys', async () => {
    await widen(700);
    const shown = all('.ribbon-row button').filter(
      (button) => seen(button) && !button.matches(':disabled'),
    );
    shown[0]?.focus();
    const passed = [document.activeElement];
    for (let step = 1; step < shown.length; step += 1) {
      press('ArrowRight');
      passed.push(document.activeElement);
    }
    expect(passed).toEqual(shown);
  });
});
