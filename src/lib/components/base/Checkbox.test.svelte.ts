// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The checkbox, after the ARIA pattern "checkbox".
//
// | What happens              | Expected                                 |
// | ------------------------- | ---------------------------------------- |
// | it is drawn               | a checkbox named by its label, as given  |
// | the box clicked           | ticked, and back                         |
// | the label clicked         | ticked as well                           |
// | disabled, clicked         | unchanged                                |

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import Checkbox from './Checkbox.svelte';

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let checked = $state(false);
let disabled = $state(false);

const box = (): HTMLElement | null => target.querySelector('[role="checkbox"]');

beforeEach(() => {
  checked = false;
  disabled = false;
  target = document.createElement('div');
  document.body.append(target);
  component = mount(Checkbox, {
    target,
    props: {
      label: 'Show',
      get checked() {
        return checked;
      },
      set checked(next: boolean) {
        checked = next;
      },
      get disabled() {
        return disabled;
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

describe('Checkbox', () => {
  it('is a checkbox named by its label', () => {
    const label = target.querySelector('label');
    expect(label?.htmlFor).toBe(box()?.id);
    expect(label?.textContent).toBe('Show');
    expect(box()?.getAttribute('aria-checked')).toBe('false');
  });

  it('ticks on a click of the box or of the label', () => {
    box()?.click();
    flushSync();
    expect(checked).toBe(true);
    expect(box()?.getAttribute('aria-checked')).toBe('true');
    target.querySelector('label')?.click();
    flushSync();
    expect(checked).toBe(false);
  });

  it('stays as it is while disabled', () => {
    disabled = true;
    flushSync();
    box()?.click();
    flushSync();
    expect(checked).toBe(false);
  });
});
