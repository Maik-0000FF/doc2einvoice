// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The field to search with, row by row of its table (SearchField.svelte).

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import { NO_SYSTEM_TEXT_HELP } from './fields.ts';
import SearchField from './SearchField.svelte';

const LABEL = 'Search outline';

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let value = $state('');
let aside = $state<string>();
let handed: string[];

function field(): HTMLInputElement {
  const found = target.querySelector('input');
  if (found === null) {
    throw new Error('no field');
  }
  return found;
}

function type(text: string): void {
  field().value = text;
  field().dispatchEvent(new Event('input', { bubbles: true }));
  flushSync();
}

/** Presses a key in the field; returns whether it went beyond the field. */
function press(key: string): boolean {
  let beyond = false;
  const listen = (): void => {
    beyond = true;
  };
  window.addEventListener('keydown', listen);
  field().dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }));
  window.removeEventListener('keydown', listen);
  flushSync();
  return beyond;
}

beforeEach(() => {
  value = '';
  aside = undefined;
  handed = [];
  target = document.createElement('div');
  document.body.append(target);
  component = mount(SearchField, {
    target,
    props: {
      // The menu names its entries by their keys.
      say: String,
      get value() {
        return value;
      },
      set value(next: string) {
        value = next;
      },
      label: LABEL,
      get aside() {
        return aside;
      },
      onkeydown: (event: KeyboardEvent) => {
        handed.push(event.key);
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

describe('SearchField', () => {
  it('takes nothing of the system for what is typed', () => {
    for (const [name, value] of Object.entries(NO_SYSTEM_TEXT_HELP)) {
      expect(field().getAttribute(name)).toBe(value);
    }
  });

  it('is a search box named by its label, which it shows while empty without another text', () => {
    expect(field().getAttribute('role')).toBe('searchbox');
    expect(field().getAttribute('aria-label')).toBe(LABEL);
    expect(field().placeholder).toBe(LABEL);
  });

  it('shows a shorter text while empty where one is given, and keeps its name', () => {
    const other = document.createElement('div');
    document.body.append(other);
    const shorter = mount(SearchField, {
      target: other,
      props: { label: LABEL, placeholder: 'Search', say: String },
    });
    flushSync();
    const input = other.querySelector('input');
    expect(input?.placeholder).toBe('Search');
    expect(input?.getAttribute('aria-label')).toBe(LABEL);
    void unmount(shorter);
    other.remove();
  });

  it('hands what is typed to its owner', () => {
    type('name');
    expect(value).toBe('name');
  });

  it('empties itself on Escape and keeps the key', () => {
    type('name');
    expect(press('Escape')).toBe(false);
    expect(value).toBe('');
    expect(field().value).toBe('');
    expect(handed).toEqual([]);
  });

  it('hands Escape on while it is empty', () => {
    expect(press('Escape')).toBe(true);
    expect(handed).toEqual(['Escape']);
  });

  it('hands another key to its owner', () => {
    press('ArrowDown');
    expect(handed).toEqual(['ArrowDown']);
  });

  it('says what was found at its end', () => {
    expect(target.textContent).not.toContain('3 found');
    aside = '3 found';
    flushSync();
    expect(target.textContent).toContain('3 found');
  });

  it('is described by what was found, so that a screen reader says it', () => {
    expect(field().hasAttribute('aria-describedby')).toBe(false);
    aside = '3 found';
    flushSync();
    const described = field().getAttribute('aria-describedby') ?? '';
    expect(document.getElementById(described)?.textContent).toBe('3 found');
  });
});
