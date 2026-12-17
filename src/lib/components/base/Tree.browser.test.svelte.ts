// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The menu of a row of the tree in a real browser, where the engine moves the
// focus itself: a right click and the keys are sent as the user sends them.
//
// | What happens                              | Expected                          |
// | ----------------------------------------- | --------------------------------- |
// | a right click on a row                    | its menu opens, the focus on its  |
// |                                           | first entry                       |
// | Shift+F10 on a row                        | as a right click                  |
// | Escape in the open menu                   | closed, the focus on the row      |
// | an entry chosen                           | reported with the row, closed,    |
// |                                           | the focus on the row              |
// | a value changes: the rows drawn anew, the | stays open, the focus on the same |
// | revision the same                         | entry                             |
// | the rows drawn anew                       | the entry with the focus sees no  |
// |                                           | focus event: nothing is read out  |
// |                                           | anew                              |
// | the structure changes: the revision       | closed, the focus on the row that |
// | differs, the row still there              | has the key                       |
// | its entries become unavailable, named and | stays open, the focus on the same |
// | ordered as before                         | entry                             |
// | an entry comes before the one with the    | closed, the focus on the row: no  |
// | focus                                     | other entry comes under it        |
// | the entry with the focus goes             | closed, the focus on the row      |
// | an entry named the same comes to do       | closed, nothing chosen            |
// | another thing                             |                                   |
// | the row of the menu goes while it is open | closed, the focus on the row now  |
// |                                           | at its place                      |
// | closed                                    | nothing of it left in the page    |
// | the focus goes to an element beside it    | closed, the focus stays there     |
// | the focus goes to nothing and on to an    | closed, the focus stays there     |
// | element beside it                         |                                   |
//
// The tree itself, beside its menu:
//
// | What happens                              | Expected                          |
// | ----------------------------------------- | --------------------------------- |
// | a press on a row while a field elsewhere  | the focus stays in the field, the |
// | has the focus, and the field leaving the  | rows stand still: the click       |
// | focus would change the rows               | chooses the row pressed           |
// | the owner names a row out of view in an   | that area alone scrolls; what is  |
// | area that scrolls within another          | around it stays where it is       |
// | the rows drawn anew, the same row named   | nothing scrolls again             |
// | the row with the focus goes               | the focus on the row now at its   |
// |                                           | place                             |
// | the row with the focus goes, the focus    | the focus stays where it went     |
// | went elsewhere before                     |                                   |
// | the last row with the focus goes, none    | the owner is told                 |
// | left                                      |                                   |
// | the focus left a row for nothing, and the | the focus stays on nothing, the   |
// | row goes later                            | owner is not told                 |
// | a click on the arrow of a row             | the row takes the focus           |
// | a right click on a row offering nothing   | the row takes the focus as the    |
// |                                           | browser gives it                  |
// | a row with a hint                         | the hint is the program's, no     |
// |                                           | `title`; the row names it as its  |
// |                                           | description                       |
// | the pointer resting on its name           | the hint shows                    |
// | the row narrow                            | the name cut short, its mark      |
// |                                           | still within the row              |
//
// The window losing the focus cannot be brought about here: a headless
// browser has no window of its own to lose it. The event of the window is
// sent in the tests of the components (Tree.test.svelte.ts).

import '#lib/styles/look.css';
import '#lib/styles/roles.css';
import '#lib/styles/base.css';
import '#lib/styles/states.css';

import { flushSync, mount, unmount } from 'svelte';
import { afterAll, afterEach, beforeEach, describe, expect, it } from 'vitest';
import { userEvent } from 'vitest/browser';

import type { MenuEntry } from './menu.ts';
import { SCROLL_AREA_ATTRIBUTE } from './scroll-area.ts';
import type { TreeRow } from './tree.ts';
import Tree from './Tree.svelte';
import { HOVER_DELAY_TOKEN } from './tooltip.ts';
import { followKeyboard } from './focus.ts';
import { drawnFocused, pointAt, SUBPIXEL } from './layout-testing.ts';

// The styles draw the focus of the keyboard by what was used last, as in the
// window (+layout.svelte).
afterAll(followKeyboard());

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let rows = $state<TreeRow<string>[]>([]);
// The entries every row offers, and whether they are unavailable; what was
// chosen, with its row.
let offered = $state<string[]>([]);
let unavailable = $state(false);
// What tells what the entries do apart from what they did before.
let doing = $state('');
let chosen: [string, string][];
// What the rows stand for; another value says that a key may name another row.
let revision = $state(0);
// The row the owner names to show; the rows chosen; whether the owner was told
// that no row is left to take the focus.
let shown = $state<string>();
let picked: string[];
let left: number;

function row(label: string, aside?: string): TreeRow<string> {
  return { id: label, key: label, label, depth: 0, expandable: false, open: false, aside };
}

/** The row of the given name as drawn. */
function rowNamed(name: string): HTMLElement {
  const found = [...target.querySelectorAll<HTMLElement>('[role="treeitem"]')].find(
    (each) => each.querySelector('.tree__label')?.textContent.trim() === name,
  );
  if (found === undefined) {
    throw new Error(`No row ${name}`);
  }
  return found;
}

/** The open menu, if one is. */
function openMenu(): HTMLElement | null {
  return document.querySelector<HTMLElement>('.overlay--open [role="menu"]');
}

/** The name of the element that holds the focus, as a row or an entry says it. */
function focused(): string | undefined {
  const active = document.activeElement;
  if (!(active instanceof HTMLElement) || active === document.body) {
    return undefined;
  }
  return (active.querySelector('.tree__label, .menu__label') ?? active).textContent.trim();
}

/** Waits for the turn the browser draws in, and for what Svelte does after it. */
async function settled(): Promise<void> {
  await new Promise((done) => requestAnimationFrame(done));
  flushSync();
}

beforeEach(() => {
  target = document.createElement('div');
  document.body.append(target);
  rows = ['Invoice', 'Seller', 'Buyer'].map((label) => row(label));
  offered = ['Add', 'Delete'];
  unavailable = false;
  doing = '';
  chosen = [];
  revision = 0;
  shown = undefined;
  picked = [];
  left = 0;
  component = mount(Tree, {
    target,
    props: {
      label: 'Outline',
      get rows() {
        return rows;
      },
      get shown() {
        return shown;
      },
      onleave: () => {
        left += 1;
      },
      menu: {
        label: (each: TreeRow<unknown>) => `Actions for ${each.label}`,
        entries: (): MenuEntry<unknown>[] =>
          offered.map((label) => ({
            kind: 'item',
            id: `${label}${doing}`,
            label,
            disabled: unavailable,
          })),
        onchoose: (id: unknown, choice: unknown) => {
          chosen.push([String(id), String(choice)]);
        },
        get revision() {
          return revision;
        },
      },
      ontoggle: () => undefined,
      onchoose: (id: unknown) => {
        picked.push(String(id));
      },
    },
  });
  flushSync();
});

afterEach(() => {
  if (component !== undefined) {
    void unmount(component);
    component = undefined;
  }
  target.remove();
});

/** A button beside the tree, to send the focus to. */
function besideButton(): HTMLButtonElement {
  const button = document.createElement('button');
  button.textContent = 'Beside';
  target.append(button);
  return button;
}

describe('the menu of a row', () => {
  it('opens at a right click with the focus on its first entry', async () => {
    await userEvent.click(rowNamed('Seller'), { button: 'right' });
    await settled();
    expect(openMenu()?.getAttribute('aria-label')).toBe('Actions for Seller');
    expect(focused()).toBe('Add');
  });

  it('opens at Shift+F10 on the row with the focus', async () => {
    rowNamed('Buyer').focus();
    await userEvent.keyboard('{Shift>}{F10}{/Shift}');
    await settled();
    expect(openMenu()?.getAttribute('aria-label')).toBe('Actions for Buyer');
    expect(focused()).toBe('Add');
  });

  it('gives the focus back to its row at Escape', async () => {
    await userEvent.click(rowNamed('Seller'), { button: 'right' });
    await settled();
    await userEvent.keyboard('{Escape}');
    await settled();
    expect(openMenu()).toBeNull();
    expect(focused()).toBe('Seller');
  });

  it('reports an entry chosen with its row and gives the focus back', async () => {
    await userEvent.click(rowNamed('Seller'), { button: 'right' });
    await settled();
    await userEvent.keyboard('{ArrowDown}{Enter}');
    await settled();
    expect(chosen).toEqual([['Seller', 'Delete']]);
    expect(openMenu()).toBeNull();
    expect(focused()).toBe('Seller');
  });

  it('stays open while the rows are drawn anew and its row is still there', async () => {
    await userEvent.click(rowNamed('Seller'), { button: 'right' });
    await settled();
    await userEvent.keyboard('{ArrowDown}');
    rows = [row('Invoice', '2'), row('Seller', '1'), row('Buyer')];
    await settled();
    expect(openMenu()?.getAttribute('aria-label')).toBe('Actions for Seller');
    expect(focused()).toBe('Delete');
  });

  it('moves no focus while the rows are drawn anew', async () => {
    await userEvent.click(rowNamed('Seller'), { button: 'right' });
    await settled();
    let moves = 0;
    const count = (): void => {
      moves += 1;
    };
    document.addEventListener('focusin', count);
    rows = [row('Invoice', '2'), row('Seller', '1'), row('Buyer')];
    await settled();
    rows = [row('Invoice', '3'), row('Seller', '1'), row('Buyer')];
    await settled();
    document.removeEventListener('focusin', count);
    expect(moves).toBe(0);
    expect(focused()).toBe('Add');
  });

  it('closes when the structure changes, the focus on the row with its key', async () => {
    await userEvent.click(rowNamed('Seller'), { button: 'right' });
    await settled();
    revision = 1;
    await settled();
    await settled();
    expect(openMenu()).toBeNull();
    expect(chosen).toEqual([]);
    expect(focused()).toBe('Seller');
  });

  it('stays open while its entries only become unavailable', async () => {
    await userEvent.click(rowNamed('Seller'), { button: 'right' });
    await settled();
    await userEvent.keyboard('{ArrowDown}');
    unavailable = true;
    await settled();
    expect(openMenu()?.getAttribute('aria-label')).toBe('Actions for Seller');
    expect(focused()).toBe('Delete');
  });

  it('closes when an entry comes before the one with the focus', async () => {
    await userEvent.click(rowNamed('Seller'), { button: 'right' });
    await settled();
    await userEvent.keyboard('{ArrowDown}');
    offered = ['Add', 'Restore', 'Delete'];
    await settled();
    await settled();
    expect(openMenu()).toBeNull();
    expect(chosen).toEqual([]);
    expect(focused()).toBe('Seller');
  });

  it('closes when an entry named the same comes to do another thing', async () => {
    await userEvent.click(rowNamed('Seller'), { button: 'right' });
    await settled();
    await userEvent.keyboard('{ArrowDown}');
    doing = ' anew';
    await settled();
    await settled();
    await userEvent.keyboard('{Enter}');
    expect(openMenu()).toBeNull();
    expect(chosen).toEqual([]);
    expect(focused()).toBe('Seller');
  });

  it('closes when the entry with the focus goes', async () => {
    await userEvent.click(rowNamed('Seller'), { button: 'right' });
    await settled();
    await userEvent.keyboard('{ArrowDown}');
    offered = ['Add'];
    await settled();
    await settled();
    expect(openMenu()).toBeNull();
    expect(focused()).toBe('Seller');
  });

  it('leaves nothing of itself in the page once closed', async () => {
    await userEvent.click(rowNamed('Seller'), { button: 'right' });
    await settled();
    await userEvent.keyboard('{Escape}');
    await settled();
    await settled();
    expect(document.querySelector('.menu')).toBeNull();
  });

  it('closes when its row goes, the focus on the row now at its place', async () => {
    await userEvent.click(rowNamed('Seller'), { button: 'right' });
    await settled();
    rows = [row('Invoice'), row('Buyer')];
    await settled();
    await settled();
    expect(openMenu()).toBeNull();
    expect(focused()).toBe('Buyer');
  });

  it('leaves the focus on an element beside it that took it', async () => {
    const beside = besideButton();
    await userEvent.click(rowNamed('Seller'), { button: 'right' });
    await settled();
    beside.focus();
    await settled();
    expect(openMenu()).toBeNull();
    expect(document.activeElement).toBe(beside);
  });

  it('leaves the focus on an element beside it that took it after nothing had it', async () => {
    const beside = besideButton();
    await userEvent.click(rowNamed('Seller'), { button: 'right' });
    await settled();
    (document.activeElement as HTMLElement).blur();
    beside.focus();
    await settled();
    expect(openMenu()).toBeNull();
    expect(document.activeElement).toBe(beside);
  });
});

describe('the tree', () => {
  it('chooses the row pressed although the field that had the focus changes the rows', async () => {
    const field = document.createElement('input');
    document.body.append(field);
    // Leaving the field takes the first row away, as the filter for problems
    // does with a field fixed.
    field.addEventListener('blur', () => {
      rows = rows.slice(1);
      flushSync();
    });
    field.focus();
    await userEvent.click(rowNamed('Buyer'));
    await settled();
    field.remove();
    expect(picked).toEqual(['Buyer']);
  });

  it('scrolls only its own area to bring the row named into view', async () => {
    const outer = document.createElement('div');
    outer.style.cssText = 'height: 120px; overflow: auto;';
    const spacer = document.createElement('div');
    spacer.style.height = '400px';
    const area = document.createElement('div');
    area.style.cssText = 'height: 60px; overflow: auto;';
    area.setAttribute(SCROLL_AREA_ATTRIBUTE, 'y');
    outer.append(spacer, area);
    document.body.append(outer);
    area.append(target);
    rows = Array.from({ length: 30 }, (_, index) => row(`Row ${String(index)}`));
    await settled();

    shown = 'Row 25';
    await settled();
    const named = rowNamed('Row 25').getBoundingClientRect();
    const box = area.getBoundingClientRect();
    expect(outer.scrollTop).toBe(0);
    expect(area.scrollTop).toBeGreaterThan(0);
    expect(named.top).toBeGreaterThanOrEqual(box.top);
    expect(named.bottom).toBeLessThanOrEqual(box.bottom + 1);

    area.scrollTop = 0;
    rows = rows.map((each) => ({ ...each }));
    await settled();
    expect(area.scrollTop).toBe(0);
    outer.remove();
  });

  it('hands the focus to the row now at the place of the one with the focus that went', async () => {
    rowNamed('Seller').focus();
    rows = [row('Invoice'), row('Buyer')];
    await settled();
    expect(focused()).toBe('Buyer');
  });

  it('leaves the focus where it went before the row it had left goes', async () => {
    const beside = besideButton();
    rowNamed('Seller').focus();
    beside.focus();
    rows = [row('Invoice'), row('Buyer')];
    await settled();
    expect(document.activeElement).toBe(beside);
  });

  it('takes no focus back where it left a row for nothing before the row went', async () => {
    rowNamed('Seller').focus();
    (document.activeElement as HTMLElement).blur();
    rows = [row('Invoice'), row('Buyer')];
    await settled();
    expect(document.activeElement).toBe(document.body);
    expect(left).toBe(0);
  });

  it('lets a right click give the focus to a row that offers nothing', async () => {
    offered = [];
    await settled();
    await userEvent.click(rowNamed('Seller'), { button: 'right' });
    await settled();
    expect(openMenu()).toBeNull();
    expect(document.activeElement).toBe(rowNamed('Seller'));
  });

  it('gives the focus to the row whose arrow is clicked', async () => {
    rows = [{ ...row('Invoice'), expandable: true }, row('Seller')];
    await settled();
    const arrow = rowNamed('Invoice').querySelector<HTMLElement>('.tree__arrow');
    if (arrow === null) {
      throw new Error('No arrow');
    }
    await userEvent.click(arrow);
    await settled();
    expect(document.activeElement).toBe(rowNamed('Invoice'));
  });

  it('tells the owner where the last row with the focus went', async () => {
    rowNamed('Seller').focus();
    rows = [];
    await settled();
    expect(left).toBe(1);
  });
});

describe('the hint of a row', () => {
  const LONG = 'Electronic address of the buyer, as the scheme names it';
  const HINT = `${LONG} (BT-49)`;
  /** A tree as narrow as an outline made small. */
  const NARROW = 160;

  beforeEach(() => {
    rows = [{ ...row(LONG, '!'), hint: HINT }];
    target.style.width = `${String(NARROW)}px`;
    flushSync();
    for (const each of target.querySelectorAll<HTMLElement>('.tooltip')) {
      each.style.setProperty(HOVER_DELAY_TOKEN, '0ms');
    }
  });

  it('is drawn by the program, and the row names it as its description', () => {
    const drawn = rowNamed(LONG);
    expect(drawn.hasAttribute('title')).toBe(false);
    const described = document.getElementById(drawn.getAttribute('aria-describedby') ?? '');
    expect(described?.getAttribute('role')).toBe('tooltip');
    expect(described?.textContent.trim()).toBe(HINT);
  });

  it('shows while the pointer rests on the name', async () => {
    await pointAt(rowNamed(LONG).querySelector<HTMLElement>('.tree__label') ?? target);
    await new Promise((resolve) => setTimeout(resolve, 0));
    await settled();
    expect(document.querySelector('.overlay--tooltip.overlay--shown')?.textContent.trim()).toBe(
      HINT,
    );
    await userEvent.unhover(document.body);
  });

  it('leaves the name cut short in a narrow row, its mark beside it', async () => {
    await settled();
    const drawn = rowNamed(LONG);
    const label = drawn.querySelector<HTMLElement>('.tree__label');
    const aside = drawn.querySelector<HTMLElement>('.tree__aside');
    expect(label === null ? false : label.scrollWidth > label.clientWidth).toBe(true);
    expect(aside?.getBoundingClientRect().right ?? Infinity).toBeLessThanOrEqual(
      drawn.getBoundingClientRect().right + SUBPIXEL,
    );
  });
});

describe('the row the keys are on', () => {
  it('is drawn as the focus of the keyboard after a row was clicked', async () => {
    await userEvent.click(rowNamed('Invoice'));
    await settled();
    await userEvent.keyboard('{ArrowDown}');
    await settled();
    expect(focused()).toBe('Seller');
    const on = document.activeElement;
    expect(on === null ? false : drawnFocused(on)).toBe(true);
  });

  it('is drawn in the menu of a row opened with a right click', async () => {
    await userEvent.click(rowNamed('Invoice'), { button: 'right' });
    await settled();
    await userEvent.keyboard('{ArrowDown}');
    await settled();
    expect(focused()).toBe('Delete');
    const on = document.activeElement;
    expect(on === null ? false : drawnFocused(on)).toBe(true);
  });
});
