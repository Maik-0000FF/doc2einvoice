// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// A text field with suggestions (TextField.svelte), row by row of the table
// of its list, with real elements.

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import { KEYBOARD_ATTRIBUTE } from './focus.ts';
import TextField from './TextField.svelte';
import { FOCUS_DELAY_TOKEN } from './tooltip.ts';

const UNITS = [
  { code: 'H87', name: 'Piece' },
  { code: 'C62', name: 'Unit' },
  { code: 'KGM', name: 'Kilogram' },
];
const LABEL = 'Codes for Unit';
const MORE = 'Type on';
const HINT = 'The unit of measure';
/** The class of a box over the content while it is shown (Overlay.svelte). */
const SHOWN = 'overlay--shown';

let target: HTMLElement;
let outside: HTMLButtonElement;
let component: ReturnType<typeof mount> | undefined;
let reported: string[];
let reverted: string[];

/** The owner that takes every value at once. */
function takesAtOnce(text: string): Promise<boolean> {
  reported.push(text);
  return Promise.resolve(true);
}

function setup(
  entries: readonly { code: string; name?: string }[] = UNITS,
  hint?: string,
  oncommit: (text: string) => Promise<boolean> = takesAtOnce,
): HTMLInputElement {
  component = mount(TextField, {
    target,
    props: {
      // The menu names its entries by their keys.
      say: String,
      label: 'Unit',
      value: 'C62',
      hint,
      suggestions: { entries, label: LABEL, more: MORE },
      oncommit,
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
  // The focus these tests give comes from the keyboard, as the window keeps
  // it (focus.ts); a test of the pointer says so itself.
  document.documentElement.setAttribute(KEYBOARD_ATTRIBUTE, '');
  reported = [];
  reverted = [];
  target = document.createElement('div');
  outside = document.createElement('button');
  document.body.append(target, outside);
});

afterEach(() => {
  document.documentElement.removeAttribute(KEYBOARD_ATTRIBUTE);
  if (component !== undefined) {
    void unmount(component);
  }
  target.remove();
  outside.remove();
});

describe('TextField with suggestions and Escape', () => {
  it('keeps the list closed when Escape brings the value back', () => {
    const field = setup();
    type(field, 'zzz');
    press(field, 'Escape');
    expect(field.value).toBe('C62');
    expect(field.getAttribute('aria-expanded')).toBe('false');
  });

  it('keeps the list closed when Escape brings the text sent back while it waits', () => {
    const field = setup(UNITS, undefined, (text) => {
      reported.push(text);
      return new Promise<boolean>(() => undefined);
    });
    type(field, 'KGM');
    press(field, 'Enter');
    type(field, 'zzz');
    press(field, 'Escape');
    expect(reported).toEqual(['KGM']);
    expect(field.value).toBe('KGM');
    expect(field.getAttribute('aria-expanded')).toBe('false');
  });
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

  it('keeps the focus on a press on the row that says to type on, and on the edge of the list', () => {
    const many = Array.from({ length: 60 }, (_, index) => ({ code: `X${String(index)}` }));
    const field = setup(many);
    type(field, 'x');
    const list = target.querySelector<HTMLElement>('[role="listbox"]');
    const more = list?.querySelector<HTMLElement>('[role="presentation"]');
    for (const pressed of [more, list]) {
      const press = new PointerEvent('pointerdown', { bubbles: true, cancelable: true });
      pressed?.dispatchEvent(press);
      expect(press.defaultPrevented).toBe(true);
      pressed?.click();
      flushSync();
    }
    expect(document.activeElement).toBe(field);
    expect(field.value).toBe('x');
    expect(reported).toEqual([]);
    expect(options()).toHaveLength(50);
  });

  it('does not show the hint of the field over the open list', async () => {
    const pause = (): Promise<void> =>
      new Promise((resolve) => {
        setTimeout(resolve, 0);
      });
    // A hint stays in the document while it is unseen; its box says whether
    // it is shown.
    const shownHint = (): boolean =>
      [...target.querySelectorAll('[role="tooltip"]')].some(
        (hint) =>
          hint.textContent.includes(HINT) &&
          hint.closest('.overlay')?.classList.contains(SHOWN) === true,
      );
    const field = setup(UNITS, HINT);
    // The pause before a hint shows is read from the style; the document of
    // the tests has none.
    target.querySelector<HTMLElement>('.tooltip')?.style.setProperty(FOCUS_DELAY_TOKEN, '0ms');
    field.dispatchEvent(new FocusEvent('focusin', { bubbles: true }));
    flushSync();
    await pause();
    await pause();
    flushSync();
    expect(shownHint()).toBe(true);

    type(field, 'h');
    await pause();
    flushSync();
    expect(options()).toHaveLength(1);
    expect(shownHint()).toBe(false);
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
