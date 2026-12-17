// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The ribbon with real elements: its tabs, the toolbar of the tab chosen,
// and the names of its groups.
//
// | What happens                       | Expected                                 |
// | ---------------------------------- | ---------------------------------------- |
// | it is drawn                        | first tab chosen and in tab order, its   |
// |                                    | toolbar shown with named groups          |
// | click on the name of a group of    | the list of all it holds; one chosen is  |
// | several buttons                    | reported                                 |
// | a group of a single button         | its name is no button                    |
// | click on the second tab            | it is chosen, its toolbar shown          |
// | right arrow on the last tab        | the first chosen and focused             |

import FileText from '@lucide/svelte/icons/file-text';
import { createRawSnippet, flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import Ribbon from './Ribbon.svelte';

const TABS = [
  {
    label: 'Invoice',
    groups: [
      { label: 'File', icon: FileText, items: ['open', 'check'] },
      { label: 'More', icon: FileText, items: ['about'] },
    ],
  },
  { label: 'View', groups: [{ label: 'PDF', icon: FileText, items: ['pdf'] }] },
];

const TEXTS = { listHint: (group: string) => `All of ${group}`, menu: 'More', menuHint: 'More' };

const control = createRawSnippet((name: () => unknown) => ({
  render: () => `<button type="button">${String(name())}</button>`,
}));

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let picked: unknown[];

function tabs(): HTMLElement[] {
  return [...target.querySelectorAll<HTMLElement>('[role="tab"]')];
}

function shown(): string[] {
  return [...target.querySelectorAll('[role="tabpanel"] button:not([aria-haspopup])')].map(
    (button) => button.textContent,
  );
}

beforeEach(() => {
  picked = [];
  target = document.createElement('div');
  document.body.append(target);
  component = mount(Ribbon, {
    target,
    props: {
      label: 'Ribbon',
      tabs: TABS,
      item: control,
      entryOf: (id: unknown) => ({
        kind: 'item' as const,
        id,
        label: String(id),
        disabled: false,
      }),
      onpick: (id: unknown) => {
        picked.push(id);
      },
      texts: TEXTS,
    },
  });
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

  it('lists a group of several buttons at its name, and reports the one chosen', () => {
    const names = [...target.querySelectorAll<HTMLButtonElement>('.ribbon-row__name button')];
    expect(names.map((name) => name.textContent.trim())).toEqual(['File']);
    names[0]?.click();
    flushSync();
    const entries = [...target.querySelectorAll<HTMLElement>('[role="menuitem"]')];
    expect(entries.map((entry) => entry.textContent.trim())).toEqual(['open', 'check']);
    entries[1]?.click();
    flushSync();
    expect(picked).toEqual(['check']);
    expect(document.activeElement).toBe(names[0]);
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
