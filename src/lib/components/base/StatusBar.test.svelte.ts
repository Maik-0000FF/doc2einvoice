// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The status bar of the window (StatusBar.svelte).

import { createRawSnippet, flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import StatusBar from './StatusBar.svelte';

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;

beforeEach(() => {
  target = document.createElement('div');
  document.body.append(target);
});

afterEach(() => {
  if (component !== undefined) {
    void unmount(component);
    component = undefined;
  }
  target.remove();
});

describe('StatusBar', () => {
  it('is a footer named for assistive technology, and holds its items in their order', () => {
    component = mount(StatusBar, {
      target,
      props: {
        label: 'Status bar',
        children: createRawSnippet(() => ({
          render: () => '<span><span>Problems: 3</span><span>EN 16931</span></span>',
        })),
      },
    });
    flushSync();
    const bar = target.querySelector('footer');
    expect(bar?.getAttribute('aria-label')).toBe('Status bar');
    expect(bar?.querySelector('.status-bar__items--end')?.textContent).toBe('Problems: 3EN 16931');
  });

  it('holds what only informs at its left end, before what it says', () => {
    component = mount(StatusBar, {
      target,
      props: {
        label: 'Status bar',
        start: createRawSnippet(() => ({ render: () => '<span>12 read</span>' })),
        children: createRawSnippet(() => ({ render: () => '<span>Problems: 3</span>' })),
      },
    });
    flushSync();
    const parts = [...target.querySelectorAll('.status-bar__items')].map(
      (part) => part.textContent,
    );
    expect(parts).toEqual(['12 read', 'Problems: 3']);
  });

  it('takes the tone of what it says, neutral where none is given', () => {
    const draw = (tone?: 'success' | 'warning' | 'danger'): Element | null => {
      if (component !== undefined) {
        void unmount(component);
      }
      component = mount(StatusBar, {
        target,
        props: {
          label: 'Status bar',
          ...(tone === undefined ? {} : { tone }),
          children: createRawSnippet(() => ({ render: () => '<span>Errors: 1</span>' })),
        },
      });
      flushSync();
      return target.querySelector('footer');
    };
    expect(draw()?.classList.contains('status-bar--neutral')).toBe(true);
    expect(draw('danger')?.classList.contains('status-bar--danger')).toBe(true);
    expect(draw('warning')?.classList.contains('status-bar--warning')).toBe(true);
  });
});
