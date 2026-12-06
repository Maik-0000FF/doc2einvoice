// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The tree as on macOS, where Ctrl+click asks for the menu of a row. The
// platform is read once when the module loads, so it is set for this file.
//
// | What happens                       | Expected                          |
// | ---------------------------------- | --------------------------------- |
// | Ctrl+click on the arrow of a row   | the row neither opened nor closed |
// |                                    | nor chosen                        |
// | a click on the arrow of a row      | the row opened                    |
// | a press with Ctrl on a row         | left to the browser: the focus    |
// |                                    | moves as it moves it              |
// | a press without Ctrl on a row      | kept from moving the focus        |

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { MAIN_BUTTON } from './pointer.ts';
import type { TreeRow } from './tree.ts';
import Tree from './Tree.svelte';

vi.mock('./actions.ts', async (original) => ({
  ...(await original<typeof import('./actions.ts')>()),
  MAC_OS: true,
}));

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let toggled: [string, boolean][];
let chosen: string[];

const ROWS: TreeRow<string>[] = [
  { id: 'Seller', key: 'Seller', label: 'Seller', depth: 0, expandable: true, open: false },
];

beforeEach(() => {
  toggled = [];
  chosen = [];
  target = document.createElement('div');
  document.body.append(target);
  component = mount(Tree, {
    target,
    props: {
      label: 'Outline',
      rows: ROWS,
      ontoggle: (id: unknown, open: boolean) => {
        toggled.push([String(id), open]);
      },
      onchoose: (id: unknown) => {
        chosen.push(String(id));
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

function clickArrow(ctrlKey: boolean): void {
  target
    .querySelector('.tree__arrow')
    ?.dispatchEvent(new MouseEvent('click', { bubbles: true, button: MAIN_BUTTON, ctrlKey }));
  flushSync();
}

describe('Tree on macOS', () => {
  it('leaves the row as it is at Ctrl+click on its arrow', () => {
    clickArrow(true);
    expect(toggled).toEqual([]);
    expect(chosen).toEqual([]);
  });

  it('opens the row at a click on its arrow', () => {
    clickArrow(false);
    expect(toggled).toEqual([['Seller', true]]);
  });

  it.each([
    [true, false],
    [false, true],
  ])('with Ctrl %s, keeps a press on a row from moving the focus: %s', (ctrlKey, kept) => {
    const press = new MouseEvent('mousedown', {
      bubbles: true,
      cancelable: true,
      button: MAIN_BUTTON,
      ctrlKey,
    });
    target.querySelector('[role="treeitem"]')?.dispatchEvent(press);
    expect(press.defaultPrevented).toBe(kept);
  });
});
