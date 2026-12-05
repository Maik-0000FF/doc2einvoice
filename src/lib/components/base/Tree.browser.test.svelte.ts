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
// | the structure changes: the revision       | closed, the focus on the row that |
// | differs, the row still there              | has the key                       |
// | the entries of its row grow while open    | the new ones shown, still open    |
// | the entries shrink, the entry with the    | still open, the focus on the last |
// | focus gone                                | entry                             |
// | the row of the menu goes while it is open | closed, the focus on the row now  |
// |                                           | at its place                      |
// | closed                                    | nothing of it left in the page    |
// | the focus goes to nothing while it is     | closed, the focus on the row      |
// | open                                      |                                   |
// | the focus goes to an element beside it    | closed, the focus stays there     |
// | the focus goes to nothing and on to an    | closed, the focus stays there     |
// | element beside it in the same turn        |                                   |
//
// The window losing the focus cannot be brought about here: a headless
// browser has no window of its own to lose it. What the menu sees of it is
// the focus leaving its entry for nothing, which an entry losing the focus
// by `blur()` shows in the same way; the event of the window itself is sent
// in the tests of the components (Tree.test.svelte.ts).

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { userEvent } from 'vitest/browser';

import type { MenuEntry } from './menu.ts';
import type { TreeRow } from './tree.ts';
import Tree from './Tree.svelte';

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let rows = $state<TreeRow<string>[]>([]);
// The entries every row offers; what was chosen, with its row.
let offered = $state<string[]>([]);
let chosen: [string, string][];
// What the rows stand for; another value says that a key may name another row.
let revision = $state(0);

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
  if (!(active instanceof HTMLElement)) {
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
  chosen = [];
  revision = 0;
  component = mount(Tree, {
    target,
    props: {
      label: 'Outline',
      get rows() {
        return rows;
      },
      menu: {
        label: (each: TreeRow<unknown>) => `Actions for ${each.label}`,
        entries: (): MenuEntry<unknown>[] =>
          offered.map((label) => ({ kind: 'item', id: label, label, disabled: false })),
        onchoose: (id: unknown, choice: unknown) => {
          chosen.push([String(id), String(choice)]);
        },
        get revision() {
          return revision;
        },
      },
      ontoggle: () => undefined,
      onchoose: () => undefined,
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

  it('stays open when the entry with the focus goes, the focus on the last', async () => {
    await userEvent.click(rowNamed('Seller'), { button: 'right' });
    await settled();
    await userEvent.keyboard('{ArrowDown}');
    expect(focused()).toBe('Delete');
    offered = ['Add'];
    await settled();
    await settled();
    expect(openMenu()?.getAttribute('aria-label')).toBe('Actions for Seller');
    expect(focused()).toBe('Add');
  });

  it('leaves nothing of itself in the page once closed', async () => {
    await userEvent.click(rowNamed('Seller'), { button: 'right' });
    await settled();
    await userEvent.keyboard('{Escape}');
    await settled();
    await settled();
    expect(document.querySelector('.menu')).toBeNull();
  });

  it('shows what its row offers now when that changes', async () => {
    await userEvent.click(rowNamed('Seller'), { button: 'right' });
    await settled();
    offered = ['Add', 'Restore', 'Delete'];
    await settled();
    const labels = [...(openMenu()?.querySelectorAll('.menu__label') ?? [])].map((each) =>
      each.textContent.trim(),
    );
    expect(labels).toEqual(['Add', 'Restore', 'Delete']);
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

  it('gives the focus back to its row when the focus goes to nothing', async () => {
    await userEvent.click(rowNamed('Seller'), { button: 'right' });
    await settled();
    const entry = document.activeElement;
    expect(entry).toBeInstanceOf(HTMLElement);
    (entry as HTMLElement).blur();
    await settled();
    expect(openMenu()).toBeNull();
    expect(focused()).toBe('Seller');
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
