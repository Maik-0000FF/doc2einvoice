// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The ribbon with real elements: its tabs, the toolbar of the tab chosen,
// and the names of its groups.
//
// | What happens                       | Expected                                 |
// | ---------------------------------- | ---------------------------------------- |
// | it is drawn                        | first tab chosen and in tab order, its   |
// |                                    | toolbar shown with named groups          |
// | click on the second tab            | it is chosen, its toolbar shown          |
// | right arrow on the last tab        | the first chosen and focused             |

import { createRawSnippet, flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import Ribbon from './Ribbon.svelte';

const TABS = [
  {
    label: 'Invoice',
    groups: [
      { label: 'File', items: ['open', 'check'] },
      { label: 'More', items: ['about'] },
    ],
  },
  { label: 'View', groups: [{ label: 'PDF', items: ['pdf'] }] },
];

const control = createRawSnippet((name: () => unknown) => ({
  render: () => `<button type="button">${String(name())}</button>`,
}));

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;

function tabs(): HTMLElement[] {
  return [...target.querySelectorAll<HTMLElement>('[role="tab"]')];
}

function shown(): string[] {
  return [...target.querySelectorAll('[role="tabpanel"] button')].map(
    (button) => button.textContent,
  );
}

beforeEach(() => {
  target = document.createElement('div');
  document.body.append(target);
  component = mount(Ribbon, { target, props: { label: 'Ribbon', tabs: TABS, item: control } });
  flushSync();
});

afterEach(() => {
  if (component !== undefined) {
    void unmount(component);
  }
  target.remove();
});

describe('Ribbon', () => {
  it('shows the first tab with its named groups', () => {
    expect(tabs().map((tab) => tab.getAttribute('aria-selected'))).toEqual(['true', 'false']);
    expect(tabs().map((tab) => tab.tabIndex)).toEqual([0, -1]);
    expect(shown()).toEqual(['open', 'check', 'about']);
    const groups = [...target.querySelectorAll('[role="tabpanel"] [role="group"]')];
    expect(groups.map((group) => group.getAttribute('aria-label'))).toEqual(['File', 'More']);
    const panel = target.querySelector('[role="tabpanel"]');
    expect(panel?.getAttribute('aria-labelledby')).toBe(tabs()[0]?.id);
  });

  it('shows the toolbar of a tab clicked', () => {
    tabs()[1]?.click();
    flushSync();
    expect(tabs()[1]?.getAttribute('aria-selected')).toBe('true');
    expect(shown()).toEqual(['pdf']);
  });

  it('chooses the next tab with the arrow keys, round from the last', () => {
    tabs()[1]?.click();
    tabs()[1]?.focus();
    flushSync();
    document.activeElement?.dispatchEvent(
      new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true, cancelable: true }),
    );
    flushSync();
    expect(document.activeElement).toBe(tabs()[0]);
    expect(shown()).toEqual(['open', 'check', 'about']);
  });
});
