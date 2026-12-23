// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The row of segments, after the ARIA pattern "radio group".
//
// | What happens              | Expected                                     |
// | ------------------------- | -------------------------------------------- |
// | it is drawn               | a group of radios, the value checked, only   |
// |                           | it in the tab order                          |
// | a segment clicked         | its value chosen                             |
// | ← / → / Home / End        | the next, previous, first, last chosen, the  |
// |                           | focus with it                                |
// | a key with Ctrl           | nothing                                      |
// | one that is unavailable   | says why, is not chosen by a click, and is   |
// |                           | passed over by the keys                      |

import { type ComponentProps, flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import Segments from './Segments.svelte';

const OPTIONS = [
  { value: 'system', label: 'System' },
  { value: 'light', label: 'Light' },
  { value: 'dark', label: 'Dark' },
] as const;
const WAITING = [OPTIONS[0], { ...OPTIONS[1], unavailable: 'Not at night.' }, OPTIONS[2]] as const;

type Value = (typeof OPTIONS)[number]['value'];

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let value = $state<Value>('system');
let options = $state.raw<ComponentProps<typeof Segments<Value>>['options']>(OPTIONS);

const radios = (): HTMLElement[] => [...target.querySelectorAll<HTMLElement>('[role="radio"]')];
const checked = (): string[] =>
  radios()
    .filter((radio) => radio.getAttribute('aria-checked') === 'true')
    .map((radio) => radio.textContent.trim());

function press(key: string, ctrlKey = false): void {
  const focused = radios().find((radio) => radio.tabIndex === 0);
  focused?.dispatchEvent(new KeyboardEvent('keydown', { key, ctrlKey, bubbles: true }));
  flushSync();
}

beforeEach(() => {
  value = 'system';
  options = OPTIONS;
  target = document.createElement('div');
  document.body.append(target);
  component = mount(Segments<Value>, {
    target,
    props: {
      get options() {
        return options;
      },
      get value() {
        return value;
      },
      set value(next: Value) {
        value = next;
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

describe('Segments', () => {
  it('is a group of radios, the value checked and alone in the tab order', () => {
    expect(target.querySelector('[role="radiogroup"]')).not.toBeNull();
    expect(checked()).toEqual(['System']);
    expect(radios().map((radio) => radio.tabIndex)).toEqual([0, -1, -1]);
  });

  it('chooses a segment clicked', () => {
    radios()[2]?.click();
    flushSync();
    expect(value).toBe('dark');
    expect(checked()).toEqual(['Dark']);
  });

  it.each([
    ['ArrowRight', 'light'],
    ['ArrowLeft', 'dark'],
    ['End', 'dark'],
    ['Home', 'system'],
  ])('moves with %s to %s, the focus with it', (key, to) => {
    press(key);
    expect(value).toBe(to);
    expect(document.activeElement?.getAttribute('aria-checked')).toBe('true');
  });

  it('leaves a key with Ctrl to the window', () => {
    press('ArrowRight', true);
    expect(value).toBe('system');
  });
});

it('does not choose a segment that is unavailable, and says why', () => {
  options = WAITING;
  flushSync();
  const light = radios()[1];
  expect(light?.getAttribute('aria-disabled')).toBe('true');
  expect(target.textContent).toContain('Not at night.');
  light?.click();
  flushSync();
  expect(checked()).toEqual(['System']);
  press('ArrowRight');
  expect(checked()).toEqual(['Dark']);
  expect(document.activeElement).toBe(radios()[2]);
});

it('keeps the focus on a segment that becomes unavailable, and can be left by the keys', () => {
  value = 'light';
  flushSync();
  const light = radios()[1];
  light?.focus();
  options = WAITING;
  value = 'system';
  flushSync();
  expect(radios()[1]).toBe(light);
  expect(document.activeElement).toBe(light);
  light?.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true }));
  flushSync();
  expect(document.activeElement).toBe(radios()[2]);
});
