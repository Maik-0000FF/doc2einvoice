// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The tree with real elements, its rows given from outside.
//
// | What happens                              | Expected                          |
// | ----------------------------------------- | --------------------------------- |
// | the owner names a row to show             | it is scrolled into view          |
// | the rows are drawn anew, the same row     | nothing is scrolled               |
// | named                                     |                                   |
// | the row the keys are on is gone           | the Tab stop on the row now at    |
// |                                           | its place                         |
// | the row is gone and the tree is shorter   | the Tab stop on the last row      |
// | a right click on a row                    | its menu opens; an entry chosen   |
// |                                           | is reported with the row          |
// | the key of the context menu on a row      | its menu opens                    |
// | a key in the open menu                    | the menu's, the tree stays        |
// | the rows drawn, no menu opened            | no entry made                     |
// | a right click in the open menu, or the    | the menu stays open               |
// | one sent after the key that opened it     |                                   |
// | the menu closed after a right click       | the focus on the row              |
// | a row with a menu                         | no button for it, the menu opens  |
// |                                           | from the row alone; the row says  |
// |                                           | it has one                        |
// | the owner gives the focus, rows or none   | on the row: true; none: false     |
// | a row with a menu                         | named by its own name alone       |
// | the menu closed                           | taken from the page, no entry     |
// |                                           | made after                        |
// | the rows drawn anew while the menu is     | stays open, the focus on its      |
// | open, its row still there                 | entry                             |
// | what its entries do made anew as objects  | stays open                        |
// | of the same form                          |                                   |
// | the row goes while the menu is open       | closed, the focus on the row now  |
// |                                           | at its place                      |
// | no row is left to take the focus          | the owner told                    |
// | the entry chosen takes the row of the     | closed, the focus on the row now  |
// | menu                                      | at its place                      |
// | its entries none by the time it is drawn  | not taken as open and taken from  |
// |                                           | the page, the click left to the   |
// |                                           | window, no entry made after       |
// | the menu closed and opened again before   | stays drawn and open              |
// | it was taken from the page                |                                   |
// | the revision of the rows changes while    | closed, the focus on its row      |
// | the menu is open                          |                                   |
// | the tree loses its menu while it is open  | closed, the focus on the row      |
// | another right click on the row of the     | closed and opened anew, the focus |
// | open menu                                 | on its first entry                |
// | the window loses the focus                | closed, the focus on the row      |
// | a click beside the open menu              | closed, the focus where it went   |
// | a right click or Shift+F10 on a row       | left to the window, no menu, the  |
// | offering nothing                          | focus stays                       |

import { flushSync, mount, tick, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { MenuEntry } from './menu.ts';
import { asksForMenu, MAIN_BUTTON, SECONDARY_BUTTON } from './pointer.ts';
import type { TreeRow } from './tree.ts';
import Tree from './Tree.svelte';

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let rows = $state<TreeRow<string>[]>([]);
let shown = $state<string>();
// The rows scrolled into view, by their names.
let scrolled: string[];
// The menu of the rows, none at first; and what was chosen from it.
let menu = $state<
  | {
      label: (row: TreeRow<unknown>) => string;
      entries: (id: unknown) => readonly MenuEntry<unknown>[];
      onchoose: (id: unknown, choice: unknown) => void;
      revision: string | number | undefined;
    }
  | undefined
>();
let chosen: [string, string][];
// The rows whose entries were made.
let made: string[];

function row(label: string): TreeRow<string> {
  return { id: label, key: label, label, depth: 0, expandable: false, open: false };
}

/** The rows as drawn. */
function drawn(): HTMLElement[] {
  return [...target.querySelectorAll<HTMLElement>('[role="treeitem"]')];
}

/** The name of the row Tab stops at. */
function tabStop(): string | undefined {
  return drawn()
    .find((each) => each.tabIndex === 0)
    ?.querySelector('.tree__label')
    ?.textContent.trim();
}

// What the elements bring into view with before the test, given back after
// it: the test environment draws nothing and has none of its own.
let scrollBefore: PropertyDescriptor | undefined;

beforeEach(() => {
  scrolled = [];
  scrollBefore = Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'scrollIntoView');
  HTMLElement.prototype.scrollIntoView = function (this: HTMLElement): void {
    scrolled.push(this.textContent.trim());
  };
  target = document.createElement('div');
  document.body.append(target);
  rows = ['Invoice', 'Seller', 'Buyer', 'Lines'].map(row);
  shown = undefined;
  menu = undefined;
  chosen = [];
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
      get menu() {
        return menu;
      },
      ontoggle: vi.fn(),
      onchoose: vi.fn(),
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
  if (scrollBefore === undefined) {
    Reflect.deleteProperty(HTMLElement.prototype, 'scrollIntoView');
  } else {
    Object.defineProperty(HTMLElement.prototype, 'scrollIntoView', scrollBefore);
  }
});

describe('Tree and the row it shows', () => {
  it('scrolls the row named into view, and not again when the rows are drawn anew', () => {
    shown = 'Buyer';
    flushSync();
    expect(scrolled).toEqual(['Buyer']);

    rows = rows.map((each) => ({ ...each }));
    flushSync();
    expect(scrolled).toEqual(['Buyer']);
  });
});

describe('Tree and the row the keys are on', () => {
  it('keeps the place of the Tab key at the row now where a row went', () => {
    drawn()[2]?.focus();
    flushSync();
    expect(tabStop()).toBe('Buyer');

    rows = rows.filter((each) => each.key !== 'Buyer');
    flushSync();
    expect(tabStop()).toBe('Lines');
  });

  it('keeps it at the row it moved to when the row that went comes back', () => {
    const before = rows;
    drawn()[2]?.focus();
    flushSync();

    rows = rows.filter((each) => each.key !== 'Buyer');
    flushSync();
    rows = before;
    flushSync();
    expect(tabStop()).toBe('Lines');
  });

  it('keeps it at the last row where the tree got shorter', () => {
    drawn()[3]?.focus();
    flushSync();

    rows = rows.slice(0, 2);
    flushSync();
    expect(tabStop()).toBe('Seller');
  });
});

describe('Tree and the menu of a row', () => {
  beforeEach(() => {
    made = [];
    menu = {
      revision: undefined,
      label: (each) => `Actions for ${each.label}`,
      entries: (id) => {
        made.push(String(id));
        return [{ kind: 'item', id: 'delete', label: 'Delete', disabled: false }];
      },
      onchoose: (id, choice) => {
        chosen.push([String(id), String(choice)]);
      },
    };
    flushSync();
  });

  /** The entries of the open menu. */
  function entries(): HTMLElement[] {
    return [...target.querySelectorAll<HTMLElement>('[role="menuitem"]')];
  }

  it('opens the menu of a row on a right click, and reports the entry with the row', () => {
    const event = new MouseEvent('contextmenu', { bubbles: true, cancelable: true });
    drawn()[1]?.dispatchEvent(event);
    flushSync();

    expect(event.defaultPrevented).toBe(true);
    expect(entries().map((each) => each.textContent.trim())).toEqual(['Delete']);
    entries()[0]?.click();
    flushSync();
    expect(chosen).toEqual([['Seller', 'delete']]);
  });

  it('opens it with the key of the context menu, and leaves the keys in it to the menu', () => {
    const buyer = drawn()[2];
    buyer?.focus();
    buyer?.dispatchEvent(new KeyboardEvent('keydown', { key: 'ContextMenu', bubbles: true }));
    flushSync();
    expect(entries()).toHaveLength(1);

    entries()[0]?.dispatchEvent(new KeyboardEvent('keydown', { key: 'End', bubbles: true }));
    flushSync();
    expect(tabStop()).toBe('Buyer');
  });

  it('gives a row no button for its menu, and makes no entry before it opens', () => {
    expect(target.querySelectorAll('button')).toHaveLength(0);
    expect(made).toEqual([]);
  });

  it('names a row by its own name, and says that it has a menu', () => {
    expect(drawn()[1]?.getAttribute('aria-label')).toBe('Seller');
    expect(drawn()[1]?.getAttribute('aria-haspopup')).toBe('menu');
  });

  it('stays open on a right click in it, as the one sent after the key', () => {
    const buyer = drawn()[2];
    buyer?.focus();
    buyer?.dispatchEvent(new KeyboardEvent('keydown', { key: 'ContextMenu', bubbles: true }));
    flushSync();
    const entry = entries()[0];
    entry?.focus();
    // The focus does not leave the menu for the row, not even for a moment.
    let left = false;
    buyer?.addEventListener('focus', () => {
      left = true;
    });

    const event = new MouseEvent('contextmenu', { bubbles: true, cancelable: true });
    entry?.dispatchEvent(event);
    flushSync();
    expect(event.defaultPrevented).toBe(true);
    expect(entries()).toHaveLength(1);
    expect(document.activeElement).toBe(entry);
    expect(left).toBe(false);
  });

  it('gives the focus back to the row once a menu a right click opened closes', () => {
    drawn()[1]?.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }));
    flushSync();
    expect(entries()).toHaveLength(1);
    expect(target.querySelector('[role="menu"]')?.getAttribute('aria-label')).toBe(
      'Actions for Seller',
    );

    entries()[0]?.dispatchEvent(
      new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }),
    );
    flushSync();
    expect(entries()).toHaveLength(0);
    expect(document.activeElement).toBe(drawn()[1]);
  });
});

/** Moves the focus out of the tree. */
function outside(): void {
  (document.activeElement as HTMLElement | null)?.blur();
}

describe('Tree and how its menu opens and closes', () => {
  beforeEach(() => {
    made = [];
    menu = {
      revision: undefined,
      label: (each) => `Actions for ${each.label}`,
      // The invoice offers nothing.
      entries: (id) => {
        made.push(String(id));
        return id === 'Invoice'
          ? []
          : [{ kind: 'item', id: 'delete', label: 'Delete', disabled: false }];
      },
      onchoose: (id, choice) => {
        chosen.push([String(id), String(choice)]);
      },
    };
    flushSync();
  });

  const menuItems = (): HTMLElement[] => [
    ...target.querySelectorAll<HTMLElement>('[role="menuitem"]'),
  ];
  function rightClick(row: HTMLElement | undefined): MouseEvent {
    const event = new MouseEvent('contextmenu', { bubbles: true, cancelable: true });
    row?.dispatchEvent(event);
    flushSync();
    return event;
  }
  /** Lets the menu be taken down and the focus handed on. */
  async function settle(): Promise<void> {
    await tick();
    await tick();
    flushSync();
  }

  it('is taken from the page once closed, and makes no entry after', async () => {
    rightClick(drawn()[1]);
    menuItems()[0]?.dispatchEvent(
      new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }),
    );
    await settle();
    const before = made.length;

    rows = rows.map((each) => ({ ...each }));
    flushSync();
    expect(target.querySelector('.menu')).toBeNull();
    expect(made).toHaveLength(before);
    expect(document.activeElement).toBe(drawn()[1]);
  });

  it('stays open where what its entries do is made anew as objects of the same form', async () => {
    if (menu !== undefined) {
      menu = {
        ...menu,
        entries: () => [{ kind: 'item', id: { kind: 'delete' }, label: 'Delete', disabled: false }],
      };
    }
    flushSync();
    rightClick(drawn()[1]);
    rows = rows.map((each) => ({ ...each }));
    flushSync();
    await settle();

    expect(menuItems()).toHaveLength(1);
    expect(document.activeElement).toBe(menuItems()[0]);
  });

  it('stays open while the rows are drawn anew and its row is still there', async () => {
    rightClick(drawn()[1]);
    rows = rows.map((each) => ({ ...each }));
    flushSync();
    await settle();

    expect(menuItems()).toHaveLength(1);
    expect(chosen).toEqual([]);
    expect(document.activeElement).toBe(menuItems()[0]);
  });

  it('closes when its row goes, with the focus on the row now at its place', async () => {
    rightClick(drawn()[2]);
    expect(menuItems()).toHaveLength(1);

    rows = rows.filter((each) => each.key !== 'Buyer');
    flushSync();
    await settle();
    expect(menuItems()).toHaveLength(0);
    expect(document.activeElement?.getAttribute('aria-label')).toBe('Lines');
  });

  it('tells the owner where no row is left to take the focus', async () => {
    const left = vi.fn();
    if (component !== undefined) {
      void unmount(component);
    }
    component = mount(Tree, {
      target,
      props: {
        label: 'Outline',
        get rows() {
          return rows;
        },
        get menu() {
          return menu;
        },
        ontoggle: vi.fn(),
        onchoose: vi.fn(),
        onleave: left,
      },
    });
    flushSync();
    rightClick(drawn()[1]);

    rows = [];
    flushSync();
    await settle();
    expect(left).toHaveBeenCalledTimes(1);
  });

  it('closes when the revision of the rows changes, so that it acts on no other row', async () => {
    rightClick(drawn()[2]);
    expect(menuItems()).toHaveLength(1);
    if (menu !== undefined) {
      menu = { ...menu, revision: 1 };
    }
    flushSync();
    await settle();

    expect(menuItems()).toHaveLength(0);
    expect(chosen).toEqual([]);
    expect(document.activeElement).toBe(drawn()[2]);
  });

  it('closes when the tree loses its menu, with the focus on the row', async () => {
    rightClick(drawn()[2]);
    menu = undefined;
    flushSync();
    await settle();

    expect(target.querySelector('.menu')).toBeNull();
    expect(document.activeElement).toBe(drawn()[2]);
  });

  it('hands the focus to the row now at its place where the entry chosen took its row', async () => {
    if (menu !== undefined) {
      menu = {
        ...menu,
        onchoose: (id) => {
          rows = rows.filter((each) => each.id !== id);
        },
      };
    }
    flushSync();
    rightClick(drawn()[2]);
    menuItems()[0]?.click();
    flushSync();
    await settle();

    expect(menuItems()).toHaveLength(0);
    expect(document.activeElement?.getAttribute('aria-label')).toBe('Lines');
  });

  it('stays drawn and open where it opened again before it was taken from the page', async () => {
    rightClick(drawn()[1]);
    menuItems()[0]?.dispatchEvent(
      new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }),
    );
    flushSync();
    rightClick(drawn()[2]);
    await settle();

    expect(menuItems()).toHaveLength(1);
    expect(document.activeElement).toBe(menuItems()[0]);
  });

  it('is not taken as open where its entries are none by the time it is drawn', async () => {
    let asked = 0;
    if (menu !== undefined) {
      menu = {
        ...menu,
        entries: (id) => {
          made.push(String(id));
          asked += 1;
          return asked === 1
            ? [{ kind: 'item', id: 'delete', label: 'Delete', disabled: false }]
            : [];
        },
      };
    }
    flushSync();
    const event = rightClick(drawn()[1]);
    await settle();
    const before = made.length;

    rows = rows.map((each) => ({ ...each }));
    flushSync();
    expect(event.defaultPrevented).toBe(false);
    expect(menuItems()).toHaveLength(0);
    expect(target.querySelector('.menu')).toBeNull();
    expect(made).toHaveLength(before);
  });

  it('opens anew at its own row on another right click, the focus on its first entry', () => {
    const seller = drawn()[1];
    rightClick(seller);
    // A press for the menu is a press beside the open one: it closes.
    seller?.dispatchEvent(
      new PointerEvent('pointerdown', { button: SECONDARY_BUTTON, bubbles: true }),
    );
    flushSync();
    rightClick(seller);

    expect(menuItems()).toHaveLength(1);
    expect(document.activeElement).toBe(menuItems()[0]);
  });

  it('gives the focus back to the row when the window loses it', () => {
    rightClick(drawn()[1]);
    window.dispatchEvent(new FocusEvent('blur'));
    flushSync();

    expect(menuItems()).toHaveLength(0);
    expect(document.activeElement).toBe(drawn()[1]);
  });

  it('leaves the focus where a click beside the menu put it, also nowhere', async () => {
    rightClick(drawn()[1]);
    const beside = document.createElement('div');
    document.body.append(beside);

    // A press on what takes no focus leaves it nowhere, as in a window.
    beside.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }));
    (document.activeElement as HTMLElement | null)?.blur();
    flushSync();
    await settle();
    expect(menuItems()).toHaveLength(0);
    expect(document.activeElement).toBe(document.body);
    beside.remove();
  });

  it('leaves a right click or Shift+F10 on a row offering nothing to the window', () => {
    drawn()[2]?.focus();
    const event = rightClick(drawn()[0]);

    expect(event.defaultPrevented).toBe(false);
    expect(menuItems()).toHaveLength(0);
    expect(document.activeElement).toBe(drawn()[2]);

    const invoice = drawn()[0];
    invoice?.focus();
    const key = new KeyboardEvent('keydown', {
      key: 'F10',
      shiftKey: true,
      bubbles: true,
      cancelable: true,
    });
    invoice?.dispatchEvent(key);
    flushSync();
    expect(key.defaultPrevented).toBe(false);
    expect(menuItems()).toHaveLength(0);
  });
});

describe('Tree and the focus its owner gives', () => {
  it('puts it on the row the keys are on, and says where there is none', () => {
    const tree = component as unknown as { focus: () => boolean };
    drawn()[2]?.focus();
    outside();

    expect(tree.focus()).toBe(true);
    expect(document.activeElement).toBe(drawn()[2]);

    rows = [];
    flushSync();
    expect(tree.focus()).toBe(false);
  });
});

// The table of asksForMenu (pointer.ts), row by row.
describe('asksForMenu', () => {
  it.each<[string, number, boolean, boolean, boolean]>([
    ['the secondary button', SECONDARY_BUTTON, false, false, true],
    ['the main button with Ctrl on macOS', MAIN_BUTTON, true, true, true],
    ['the main button with Ctrl elsewhere', MAIN_BUTTON, true, false, false],
    ['the main button alone', MAIN_BUTTON, false, true, false],
    ['another button', 1, false, false, false],
  ])('%s', (_name, button, ctrlKey, mac, asks) => {
    expect(asksForMenu({ button, ctrlKey }, mac)).toBe(asks);
  });
});
