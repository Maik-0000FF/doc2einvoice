// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// A button that is only an icon: it shows the icon, is square, and carries
// its name for assistive technology in its label.
//
// A button that cannot be pressed, row by row of its table (Button.svelte).

import ZoomIn from '@lucide/svelte/icons/zoom-in';
import { createRawSnippet, flushSync, mount, unmount } from 'svelte';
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
    expect(button?.classList.contains('control-button--small')).toBe(false);
  });

  it('is small and flat where it stands in the bar of the window', () => {
    component = mount(Button, { target, props: { icon: ZoomIn, label: 'Larger', size: 'small' } });
    flushSync();
    const button = target.querySelector('button');
    expect(button?.classList.contains('control-button--small')).toBe(true);
    expect(button?.classList.contains('control-button--small-icon')).toBe(true);
  });

  it('is small with its text as well, though not square', () => {
    component = mount(Button, {
      target,
      props: {
        size: 'small',
        children: createRawSnippet(() => ({ render: () => '<span>Problems: 3</span>' })),
      },
    });
    flushSync();
    const button = target.querySelector('button');
    expect(button?.classList.contains('control-button--small')).toBe(true);
    expect(button?.classList.contains('control-button--small-icon')).toBe(false);
  });
});

describe('Button that cannot be pressed', () => {
  const TEXT = createRawSnippet(() => ({ render: () => '<span>Apply</span>' }));
  let disabled = $state(false);
  let busy = $state(false);
  let pressed: number;
  let outside: HTMLButtonElement;

  /** Draws the button, as it can be pressed or not, and gives it. */
  function draw(type: 'button' | 'submit' = 'button'): HTMLButtonElement {
    pressed = 0;
    target = document.createElement('form');
    outside = document.createElement('button');
    document.body.append(target, outside);
    component = mount(Button, {
      target,
      props: {
        type,
        children: TEXT,
        get disabled() {
          return disabled;
        },
        get busy() {
          return busy;
        },
        onclick: () => {
          pressed += 1;
        },
      },
    });
    flushSync();
    const button = target.querySelector('button');
    if (button === null) {
      throw new Error('no button');
    }
    return button;
  }

  afterEach(() => {
    disabled = false;
    busy = false;
    outside.remove();
  });

  it('is enabled while it can be pressed, and does what it is for', () => {
    const button = draw();
    button.click();
    expect(button.disabled).toBe(false);
    expect(button.hasAttribute('aria-disabled')).toBe(false);
    expect(pressed).toBe(1);
  });

  it('is disabled where the focus is elsewhere', () => {
    disabled = true;
    const button = draw();
    expect(button.disabled).toBe(true);
    expect(button.hasAttribute('aria-disabled')).toBe(false);
  });

  it.each(['disabled', 'busy'] as const)(
    'keeps the focus where it becomes %s while it holds it, and takes no press',
    (how) => {
      const button = draw();
      button.focus();
      if (how === 'disabled') {
        disabled = true;
      } else {
        busy = true;
      }
      flushSync();
      expect(document.activeElement).toBe(button);
      expect(button.disabled).toBe(false);
      expect(button.getAttribute('aria-disabled')).toBe('true');
      button.click();
      expect(pressed).toBe(0);
    },
  );

  it('submits no form while it cannot be pressed', () => {
    const button = draw('submit');
    let submitted = 0;
    target.addEventListener('submit', (event) => {
      event.preventDefault();
      submitted += 1;
    });
    button.focus();
    disabled = true;
    flushSync();
    button.click();
    expect(submitted).toBe(0);
  });

  it('is disabled once the focus leaves it', () => {
    const button = draw();
    button.focus();
    disabled = true;
    flushSync();
    outside.focus();
    flushSync();
    expect(button.disabled).toBe(true);
    expect(button.hasAttribute('aria-disabled')).toBe(false);
  });

  it('keeps the focus through the window losing it', () => {
    const button = draw();
    button.focus();
    busy = true;
    flushSync();
    // The window lost the focus: the button reports a blur and is still the
    // element of the page that holds the focus.
    button.dispatchEvent(new FocusEvent('blur'));
    flushSync();
    expect(document.activeElement).toBe(button);
    expect(button.disabled).toBe(false);
    expect(button.getAttribute('aria-disabled')).toBe('true');
  });

  it('is enabled again with the focus where it was', () => {
    const button = draw();
    button.focus();
    busy = true;
    flushSync();
    busy = false;
    flushSync();
    expect(document.activeElement).toBe(button);
    expect(button.disabled).toBe(false);
    expect(button.hasAttribute('aria-disabled')).toBe(false);
    button.click();
    expect(pressed).toBe(1);
  });
});
