// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The list of pages, after the ARIA pattern "tabs" set upright.
//
// | What happens        | Expected                                        |
// | ------------------- | ----------------------------------------------- |
// | it is drawn         | an upright list of tabs, the page chosen        |
// |                     | selected and alone in the tab order             |
// | a page clicked      | chosen                                          |
// | ↓ / ↑               | the next, the previous page chosen, round       |
// | ← / →               | nothing: they belong to the page                |

import Info from '@lucide/svelte/icons/info';
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import PageList from './PageList.svelte';

type Id = 'general' | 'appearance';

const PAGES = [
  { id: 'general', label: 'General', icon: Info },
  { id: 'appearance', label: 'Appearance', icon: Info },
] as const;

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let chosen = $state<Id>('general');

const tabs = (): HTMLElement[] => [...target.querySelectorAll<HTMLElement>('[role="tab"]')];

function press(key: string): void {
  tabs()
    .find((tab) => tab.tabIndex === 0)
    ?.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true }));
  flushSync();
}

beforeEach(() => {
  chosen = 'general';
  target = document.createElement('div');
  document.body.append(target);
  component = mount(PageList<Id>, {
    target,
    props: {
      label: 'Pages',
      pages: PAGES,
      panel: 'panel',
      get chosen() {
        return chosen;
      },
      set chosen(next: Id) {
        chosen = next;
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

describe('PageList', () => {
  it('is an upright list of tabs, the page chosen alone in the tab order', () => {
    expect(target.querySelector('[role="tablist"]')?.getAttribute('aria-orientation')).toBe(
      'vertical',
    );
    expect(tabs().map((tab) => tab.getAttribute('aria-selected'))).toEqual(['true', 'false']);
    expect(tabs().map((tab) => tab.tabIndex)).toEqual([0, -1]);
    expect(tabs()[0]?.getAttribute('aria-controls')).toBe('panel');
  });

  it('chooses a page clicked', () => {
    tabs()[1]?.click();
    flushSync();
    expect(chosen).toBe('appearance');
  });

  it.each([
    ['ArrowDown', 'appearance'],
    ['ArrowUp', 'appearance'],
    ['ArrowRight', 'general'],
  ])('with %s chooses %s', (key, to) => {
    press(key);
    expect(chosen).toBe(to);
  });
});
