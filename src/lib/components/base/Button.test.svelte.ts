// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// A button that is only an icon: it shows the icon, is square, and carries
// its name for assistive technology in its label.

import ZoomIn from '@lucide/svelte/icons/zoom-in';
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, describe, expect, it } from 'vitest';

import Button from './Button.svelte';

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;

afterEach(() => {
  if (component !== undefined) {
    void unmount(component);
    component = undefined;
  }
  target.remove();
});

describe('Button with an icon only', () => {
  it('shows the icon, is square and is named by its label', () => {
    target = document.createElement('div');
    document.body.append(target);
    component = mount(Button, { target, props: { icon: ZoomIn, label: 'Larger' } });
    flushSync();
    const button = target.querySelector('button');
    expect(button?.classList.contains('control-button--icon')).toBe(true);
    expect(button?.querySelector('svg.app-icon')).not.toBeNull();
    expect(button?.getAttribute('aria-label')).toBe('Larger');
    expect(button?.textContent.trim()).toBe('');
  });
});
