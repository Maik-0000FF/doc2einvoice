// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The table of the slider (Slider.svelte), with the real pointer and keys.

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { userEvent } from 'vitest/browser';

import '#lib/styles/look.css';
import '#lib/styles/roles.css';
import '#lib/styles/states.css';

import Slider from './Slider.svelte';

const RANGE = { least: 0, most: 10, step: 1 };

let target: HTMLElement;
let component: ReturnType<typeof mount>;
let value = $state(5);
let disabled = $state(false);

beforeEach(() => {
  value = 5;
  disabled = false;
  target = document.createElement('div');
  target.style.width = '400px';
  document.body.append(target);
  component = mount(Slider, {
    target,
    props: {
      range: RANGE,
      text: (at: number) => `${String(at)} s`,
      get value() {
        return value;
      },
      set value(next: number) {
        value = next;
      },
      get disabled() {
        return disabled;
      },
    },
  });
  flushSync();
});

afterEach(() => {
  void unmount(component);
  target.remove();
});

function slider(): HTMLElement {
  const found = target.querySelector<HTMLElement>('[role="slider"]');
  if (found === null) {
    throw new Error('no slider');
  }
  return found;
}

/** A pointer event over the track, at a share of it. */
function point(type: string, share: number): void {
  const track = target.querySelector('.slider__track')?.getBoundingClientRect();
  slider().dispatchEvent(
    new PointerEvent(type, {
      clientX: (track?.left ?? 0) + (track?.width ?? 0) * share,
      button: 0,
      bubbles: true,
      cancelable: true,
    }),
  );
  flushSync();
}

describe('Slider', () => {
  it('says its value in words and stands there', () => {
    expect(slider().getAttribute('aria-valuetext')).toBe('5 s');
    const track = target.querySelector('.slider__track')?.getBoundingClientRect();
    const thumb = target.querySelector('.slider__thumb')?.getBoundingClientRect();
    const middle = (box: DOMRect | undefined): number => (box?.left ?? 0) + (box?.width ?? 0) / 2;
    expect(Math.abs(middle(track) - middle(thumb))).toBeLessThanOrEqual(1);
  });

  it('moves by its keys', async () => {
    // A press as a user makes one: the keys then go to this window, also while
    // other tests run beside it.
    await userEvent.click(slider());
    expect(value).toBe(5);
    await userEvent.keyboard('{ArrowRight}');
    expect(value).toBe(6);
    await userEvent.keyboard('{End}');
    expect(value).toBe(10);
  });

  it('goes to a press in the middle of it, and takes the focus', async () => {
    value = 0;
    flushSync();
    await userEvent.click(slider());
    expect(value).toBe(5);
    expect(document.activeElement).toBe(slider());
  });

  it('does nothing while disabled', () => {
    disabled = true;
    flushSync();
    point('pointerdown', 0.9);
    slider().dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true }));
    flushSync();
    expect(value).toBe(5);
  });
});
