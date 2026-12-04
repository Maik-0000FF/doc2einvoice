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
// | a row whose menu has no entry             | no button                         |

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { MenuEntry } from './menu.ts';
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
    }
  | undefined
>();
let chosen: [string, string][];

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
    menu = {
      label: (each) => `Actions for ${each.label}`,
      // The invoice offers nothing.
      entries: (id) =>
        id === 'Invoice' ? [] : [{ kind: 'item', id: 'delete', label: 'Delete', disabled: false }],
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

  it('has no button where the menu of a row has no entry', () => {
    const buttons = drawn().map((each) => each.querySelector('button[aria-haspopup="menu"]'));

    expect(buttons.map((each) => each !== null)).toEqual([false, true, true, true]);
    expect(buttons[1]?.getAttribute('aria-label')).toBe('Actions for Seller');
    expect(buttons[1]?.getAttribute('tabindex')).toBe('-1');
  });
});
