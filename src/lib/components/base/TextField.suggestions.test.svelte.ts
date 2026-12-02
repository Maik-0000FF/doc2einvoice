// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// A text field with suggestions (TextField.svelte), row by row of the table
// of its list, with real elements.

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import TextField from './TextField.svelte';

const UNITS = [
  { code: 'H87', name: 'Piece' },
  { code: 'C62', name: 'Unit' },
  { code: 'KGM', name: 'Kilogram' },
];
const LABEL = 'Codes for Unit';
const MORE = 'Type on';

let target: HTMLElement;
let outside: HTMLButtonElement;
let component: ReturnType<typeof mount> | undefined;
let reported: string[];
let reverted: string[];

function setup(entries: readonly { code: string; name?: string }[] = UNITS): HTMLInputElement {
  component = mount(TextField, {
    target,
    props: {
      label: 'Unit',
      value: 'C62',
      suggestions: { entries, label: LABEL, more: MORE },
      oncommit: (text: string) => {
        reported.push(text);
        return Promise.resolve();
      },
      onrevert: (how: string) => {
        reverted.push(how);
      },
    },
  });
  flushSync();
  const field = target.querySelector('input');
  if (field === null) {
    throw new Error('no field');
  }
  field.focus();
  return field;
}

function type(field: HTMLInputElement, text: string): void {
  field.value = text;
  field.dispatchEvent(new Event('input', { bubbles: true }));
  flushSync();
}

function press(field: HTMLInputElement, key: string): KeyboardEvent {
  const event = new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true });
  field.dispatchEvent(event);
  flushSync();
  return event;
}

function options(): HTMLElement[] {
  return [...target.querySelectorAll<HTMLElement>('[role="option"]')];
}

function marked(): string | undefined {
  return options()
    .find((option) => option.getAttribute('aria-selected') === 'true')
    ?.textContent.trim();
}

beforeEach(() => {
  reported = [];
  reverted = [];
  target = document.createElement('div');
  outside = document.createElement('button');
  document.body.append(target, outside);
});

afterEach(() => {
  if (component !== undefined) {
    void unmount(component);
  }
  target.remove();
  outside.remove();
});

describe('TextField with suggestions', () => {
  it('is a combobox that names its list', () => {
    const field = setup();
    expect(field.getAttribute('role')).toBe('combobox');
    expect(field.getAttribute('aria-expanded')).toBe('false');
    type(field, 'k');
    expect(field.getAttribute('aria-expanded')).toBe('true');
    const list = target.querySelector('[role="listbox"]');
    expect(list?.getAttribute('aria-label')).toBe(LABEL);
    expect(field.getAttribute('aria-controls')).toBe(list?.id);
  });

  it('opens with what matches as the user types, none marked', () => {
    const field = setup();
    type(field, 'k');
    expect(options().map((option) => option.textContent.trim())).toEqual(['KGM Kilogram']);
    expect(marked()).toBeUndefined();
  });

  it('stays closed where nothing matches', () => {
    const field = setup();
    type(field, 'zz');
    expect(options()).toHaveLength(0);
    expect(field.getAttribute('aria-expanded')).toBe('false');
  });

  it('opens on the down arrow with the first marked, and moves within its ends', () => {
    const field = setup();
    expect(press(field, 'ArrowDown').defaultPrevented).toBe(true);
    expect(marked()).toBe('H87 Piece');
    press(field, 'ArrowDown');
    press(field, 'ArrowDown');
    press(field, 'ArrowDown');
    expect(marked()).toBe('KGM Kilogram');
    press(field, 'ArrowUp');
    press(field, 'ArrowUp');
    press(field, 'ArrowUp');
    expect(marked()).toBe('H87 Piece');
    expect(field.getAttribute('aria-activedescendant')).toBe(options()[0]?.id);
  });

  it('takes the marked one on Enter, as the list writes it, and closes', () => {
    const field = setup();
    type(field, 'kg');
    press(field, 'ArrowDown');
    press(field, 'Enter');
    expect(reported).toEqual(['KGM']);
    expect(options()).toHaveLength(0);
  });

  it('reports what is typed on Enter while none is marked, never changed', () => {
    const field = setup();
    type(field, 'kgm');
    press(field, 'Enter');
    expect(reported).toEqual(['kgm']);
  });

  it('takes one on a click, with the focus kept in the field', () => {
    const field = setup();
    type(field, 'h');
    const option = options()[0];
    const press = new PointerEvent('pointerdown', { bubbles: true, cancelable: true });
    option?.dispatchEvent(press);
    expect(press.defaultPrevented).toBe(true);
    option?.click();
    flushSync();
    expect(reported).toEqual(['H87']);
  });

  it('closes on the first Escape and brings the value back on the second', () => {
    const field = setup();
    type(field, 'k');
    press(field, 'Escape');
    expect(options()).toHaveLength(0);
    expect(field.value).toBe('k');
    expect(reverted).toEqual([]);
    press(field, 'Escape');
    expect(field.value).toBe('C62');
    expect(reverted).toEqual(['escape']);
  });

  it('closes when the field is left, and reports what is typed', () => {
    const field = setup();
    type(field, 'kg');
    outside.focus();
    flushSync();
    expect(options()).toHaveLength(0);
    expect(reported).toEqual(['kg']);
  });

  it('says on its last row that more match than are shown', () => {
    const many = Array.from({ length: 60 }, (_, index) => ({ code: `X${String(index)}` }));
    const field = setup(many);
    type(field, 'x');
    expect(options()).toHaveLength(50);
    expect(target.querySelector('[role="listbox"]')?.textContent).toContain(MORE);
  });
});
