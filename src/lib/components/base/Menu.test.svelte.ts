// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The menu with real elements: what opens it, where the focus goes, and what
// closes it.
//
// | What the user does                    | Expected                               |
// | ------------------------------------- | -------------------------------------- |
// | clicks the button                     | open, focus on the first entry         |
// | presses down twice, then Enter        | the third entry chosen, focus back     |
// | presses Escape                        | closed, focus back on the button       |
// | clicks a disabled entry               | nothing chosen, stays open             |
// | clicks beside the menu                | closed                                 |
// | moves the focus out of the menu       | closed                                 |

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import Menu from './Menu.svelte';
import type { MenuEntry } from './menu.ts';

type Id = 'open' | 'check' | 'about' | 'quit';

const ENTRIES: readonly MenuEntry<Id>[] = [
  { kind: 'item', id: 'open', label: 'Open', disabled: false, keys: 'Ctrl+O' },
  { kind: 'item', id: 'check', label: 'Check', disabled: false },
  { kind: 'separator' },
  { kind: 'item', id: 'about', label: 'About', disabled: true },
  { kind: 'item', id: 'quit', label: 'Quit', disabled: false },
];

let target: HTMLElement;
let outside: HTMLButtonElement;
let component: ReturnType<typeof mount> | undefined;
let chosen: string[];

function trigger(): HTMLButtonElement {
  const found = target.querySelector<HTMLButtonElement>('button[aria-haspopup="menu"]');
  if (found === null) {
    throw new Error('no menu button');
  }
  return found;
}

function entries(): HTMLElement[] {
  return [...target.querySelectorAll<HTMLElement>('[role="menuitem"]')];
}

function press(key: string): void {
  document.activeElement?.dispatchEvent(
    new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }),
  );
  flushSync();
}

beforeEach(() => {
  chosen = [];
  target = document.createElement('div');
  outside = document.createElement('button');
  document.body.append(target, outside);
  component = mount(Menu, {
    target,
    props: {
      label: 'File',
      entries: ENTRIES,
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
  }
  target.remove();
  outside.remove();
});

describe('Menu', () => {
  it('opens on a click with the focus on the first entry', () => {
    trigger().click();
    flushSync();
    expect(trigger().getAttribute('aria-expanded')).toBe('true');
    expect(target.querySelector('[role="menu"]')?.id).toBe(trigger().getAttribute('aria-controls'));
    expect(document.activeElement).toBe(entries()[0]);
    expect(target.querySelectorAll('[role="separator"]')).toHaveLength(1);
  });

  it('chooses the entry the keys are on, and gives the focus back', () => {
    trigger().focus();
    press('ArrowDown');
    press('ArrowDown');
    press('ArrowDown');
    expect(document.activeElement).toBe(entries()[2]);
    press('ArrowDown');
    press('Enter');
    expect(chosen).toEqual(['quit']);
    expect(entries()).toHaveLength(0);
    expect(document.activeElement).toBe(trigger());
  });

  it('closes on Escape, with the focus back on the button', () => {
    trigger().click();
    flushSync();
    press('Escape');
    expect(trigger().getAttribute('aria-expanded')).toBe('false');
    expect(document.activeElement).toBe(trigger());
  });

  it('does not choose a disabled entry', () => {
    trigger().click();
    flushSync();
    entries()[2]?.click();
    flushSync();
    expect(chosen).toEqual([]);
    expect(entries()).toHaveLength(4);
    expect(entries()[2]?.getAttribute('aria-disabled')).toBe('true');
  });

  it('closes on a click beside it', () => {
    trigger().click();
    flushSync();
    outside.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }));
    flushSync();
    expect(entries()).toHaveLength(0);
  });

  it('closes when the focus leaves it', () => {
    trigger().click();
    flushSync();
    outside.focus();
    flushSync();
    expect(entries()).toHaveLength(0);
  });

  it('shows the keys of an entry', () => {
    trigger().click();
    flushSync();
    expect(entries()[0]?.textContent).toContain('Ctrl+O');
  });
});
