// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// An icon is a vector drawing of the size asked for, hidden from assistive
// technology, whose control carries the name.

import ZoomIn from '@lucide/svelte/icons/zoom-in';
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, describe, expect, it } from 'vitest';

import Icon from './Icon.svelte';

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;

afterEach(() => {
  if (component !== undefined) {
    void unmount(component);
    component = undefined;
  }
  target.remove();
});

function draw(size?: 'sm' | 'md'): SVGSVGElement {
  target = document.createElement('div');
  document.body.append(target);
  component = mount(Icon, {
    target,
    props: size === undefined ? { drawing: ZoomIn } : { drawing: ZoomIn, size },
  });
  flushSync();
  const drawn = target.querySelector('svg');
  if (drawn === null) {
    throw new Error('the icon was not drawn');
  }
  return drawn;
}

describe('Icon', () => {
  it.each([
    [undefined, 'app-icon--md'],
    ['sm', 'app-icon--sm'],
    ['md', 'app-icon--md'],
  ] as const)('draws a vector of size %s, hidden from assistive technology', (size, sized) => {
    const drawn = draw(size);
    expect(drawn.classList.contains('app-icon')).toBe(true);
    expect(drawn.classList.contains(sized)).toBe(true);
    expect(drawn.getAttribute('aria-hidden')).toBe('true');
  });
});
