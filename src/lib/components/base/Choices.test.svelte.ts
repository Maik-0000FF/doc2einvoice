// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The list of ways to go on, row by row of its table (Choices.svelte).

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, it } from 'vitest';

import Choices from './Choices.svelte';
import { KEY } from './keys.ts';

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let chosen: string[];

const WAYS = [
  { value: 'a', title: 'First', text: 'Does the first.', unavailable: 'Not today.' },
  { value: 'b', title: 'Second', text: 'Does the second.', main: true },
  { value: 'c', title: 'Third', text: 'Does the third.' },
] as const;

const buttons = (): HTMLButtonElement[] => [...target.querySelectorAll('button')];

function show(busy?: string): { focus: () => void } {
  const shown = mount(Choices, {
    target,
    props: {
      label: 'Ways',
      choices: WAYS,
      busy,
      onchoose: (value: string) => {
        chosen.push(value);
      },
    },
  });
  component = shown;
  flushSync();
  return shown as unknown as { focus: () => void };
}

beforeEach(() => {
  chosen = [];
  target = document.createElement('div');
  document.body.append(target);
});

afterEach(() => {
  if (component !== undefined) {
    void unmount(component);
    component = undefined;
  }
  target.remove();
});

it('answers with the way pressed, and says why one cannot be gone', () => {
  show();
  const [first, second] = buttons();
  expect(first?.textContent).toContain('Not today.');
  expect(first?.textContent).not.toContain('Does the first.');
  expect(first?.getAttribute('aria-disabled')).toBe('true');
  first?.click();
  expect(chosen).toEqual([]);
  second?.click();
  expect(chosen).toEqual(['b']);
});

it('begins at the first way that can be gone, and leads round by the keys', () => {
  show().focus();
  const at = (): number => buttons().findIndex((each) => each === document.activeElement);
  expect(at()).toBe(1);
  for (const [key, to] of [
    [KEY.ArrowDown, 2],
    [KEY.ArrowDown, 0],
    [KEY.ArrowUp, 2],
    [KEY.Home, 0],
    [KEY.End, 2],
    ['x', 2],
  ] as const) {
    document.activeElement?.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true }));
    expect(at(), key).toBe(to);
  }
});

it('takes no other answer while a way runs, and none is taken off the focus', () => {
  show('b');
  const [, second, third] = buttons();
  third?.focus();
  third?.click();
  second?.click();
  expect(chosen).toEqual([]);
  expect(second?.getAttribute('aria-busy')).toBe('true');
  expect(document.activeElement).toBe(third);
});
