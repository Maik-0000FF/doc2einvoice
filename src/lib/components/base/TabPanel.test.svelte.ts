// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The content of a tab, row by row of its table (TabPanel.svelte).

import { createRawSnippet, flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import TabPanel from './TabPanel.svelte';

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let shown = $state(true);

const panel = (): HTMLElement | null => target.querySelector<HTMLElement>('[role="tabpanel"]');

beforeEach(() => {
  shown = true;
  target = document.createElement('div');
  document.body.append(target);
  component = mount(TabPanel, {
    target,
    props: {
      label: 'invoice.pdf',
      get shown() {
        return shown;
      },
      children: createRawSnippet(() => ({ render: () => '<button>inside</button>' })),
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

describe('TabPanel', () => {
  it('names its content after its tab, and lets it be reached while its tab is on', () => {
    expect(panel()?.getAttribute('aria-label')).toBe('invoice.pdf');
    expect(panel()?.inert).toBe(false);
    expect(panel()?.classList.contains('tab-panel--hidden')).toBe(false);
  });

  it('keeps its content, unseen and out of reach, while another tab is on', () => {
    shown = false;
    flushSync();
    expect(panel()?.inert).toBe(true);
    expect(panel()?.classList.contains('tab-panel--hidden')).toBe(true);
    expect(target.querySelector('button')).not.toBeNull();
  });
});
