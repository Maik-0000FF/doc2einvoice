// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The tab order and the arrow keys of the toolbar, with real controls.
//
// | What happens                               | Expected                            |
// | ------------------------------------------ | ----------------------------------- |
// | the toolbar is drawn                       | only the first control in tab order |
// | right arrow on a button                    | focus on the next control           |
// | a control takes the focus                  | it alone is in the tab order        |
// | right arrow on a select                    | focus on the next control           |
// | right arrow in a field, caret inside       | focus stays in the field            |
// | right arrow in a field, caret at the end   | focus on the next control           |
// | a disabled control                         | skipped by the arrows               |
// | the control in the tab order is disabled   | the first control takes its place   |

import { createRawSnippet, flushSync, mount, tick, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import Toolbar from './Toolbar.svelte';

type Kind = 'button' | 'select' | 'text';

interface Item {
  readonly name: string;
  readonly kind: Kind;
}

const ITEMS: readonly (readonly Item[])[] = [
  [
    { name: 'one', kind: 'button' },
    { name: 'two', kind: 'select' },
  ],
  [
    { name: 'three', kind: 'text' },
    { name: 'four', kind: 'button' },
  ],
];

const control = createRawSnippet((entry: () => unknown) => ({
  render: () => {
    const { name, kind } = entry() as Item;
    if (kind === 'select') {
      return `<select aria-label="${name}"><option>a</option><option>b</option></select>`;
    }
    if (kind === 'text') {
      return `<input aria-label="${name}" value="12" />`;
    }
    return `<button type="button" aria-label="${name}">${name}</button>`;
  },
}));

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;

function named(name: string): HTMLElement {
  const found = target.querySelector<HTMLElement>(`[aria-label="${name}"]`);
  if (found === null) {
    throw new Error(`no control ${name}`);
  }
  return found;
}

function inTabOrder(): string[] {
  return [...target.querySelectorAll('[tabindex="0"]')].map(
    (element) => element.getAttribute('aria-label') ?? '',
  );
}

function press(key: string): void {
  document.activeElement?.dispatchEvent(
    new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }),
  );
  flushSync();
}

function focusOn(name: string): void {
  named(name).focus();
  flushSync();
}

beforeEach(() => {
  target = document.createElement('div');
  document.body.append(target);
  component = mount(Toolbar, {
    target,
    props: { label: 'Tools', groups: ITEMS, item: control },
  });
  flushSync();
});

afterEach(() => {
  if (component !== undefined) {
    void unmount(component);
  }
  target.remove();
});

describe('Toolbar', () => {
  it('is a toolbar with only its first control in the tab order', () => {
    expect(target.querySelector('[role="toolbar"]')?.getAttribute('aria-label')).toBe('Tools');
    expect(inTabOrder()).toEqual(['one']);
  });

  it('moves from button to select, and from select on', () => {
    focusOn('one');
    press('ArrowRight');
    expect(document.activeElement).toBe(named('two'));
    expect(inTabOrder()).toEqual(['two']);
    press('ArrowRight');
    expect(document.activeElement).toBe(named('three'));
  });

  it('leaves the arrows to a field until the caret stands at its end', () => {
    focusOn('three');
    const field = named('three') as HTMLInputElement;
    field.setSelectionRange(1, 1);
    press('ArrowRight');
    expect(document.activeElement).toBe(field);
    field.setSelectionRange(2, 2);
    press('ArrowRight');
    expect(document.activeElement).toBe(named('four'));
  });

  it('goes to the first and the last control', () => {
    focusOn('four');
    press('Home');
    expect(document.activeElement).toBe(named('one'));
    press('End');
    expect(document.activeElement).toBe(named('four'));
  });

  it('skips a disabled control, and gives its place in the tab order to the first', async () => {
    focusOn('one');
    named('two').setAttribute('disabled', '');
    press('ArrowRight');
    expect(document.activeElement).toBe(named('three'));
    expect(inTabOrder()).toEqual(['three']);
    named('three').setAttribute('disabled', '');
    // The observer reports after the change.
    await tick();
    expect(inTabOrder()).toEqual(['one']);
  });
});
