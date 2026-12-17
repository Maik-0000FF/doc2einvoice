// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The hint follows pointer, focus and keys around the control it explains.
// The table of what it does stands beside the component (Tooltip.svelte);
// each case below is one of its lines. Whether a hint is shown is read from
// its class. The pauses come from the style; the tests set them on the
// element around the control and let the time pass by hand.

import { createRawSnippet, flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { KEYBOARD_ATTRIBUTE } from './focus.ts';
import Button from './Button.svelte';
import { COVERING_ATTRIBUTE } from './overlay.ts';
import TextField from './TextField.svelte';
import Tooltip from './Tooltip.svelte';
import { millisecondsOf } from '#lib/styles/time.ts';

import {
  FOCUS_DELAY_TOKEN,
  GRACE_TOKEN,
  hintLeft,
  hintsForgotten,
  HOVER_DELAY_TOKEN,
  hoverPause,
} from './tooltip.ts';

const HINT = 'Sets exactly this value.';
const SHOWN = 'overlay--shown';
const HOVER_PAUSE = 500;
const FOCUS_PAUSE = 300;
const GRACE = 200;
const JUST_BEFORE = 1;

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;

interface Drawn {
  wrapper: HTMLElement;
  control: HTMLElement;
  hint: HTMLElement;
}

/** A snippet that draws a text, as the label of a button. */
function textSnippet(text: string): ReturnType<typeof createRawSnippet> {
  return createRawSnippet(() => ({ render: () => `<span>${text}</span>` }));
}

function parts(selector: string): Drawn {
  flushSync();
  const wrapper = target.querySelector<HTMLElement>('.tooltip');
  const control = target.querySelector<HTMLElement>(selector);
  const hint = target.querySelector<HTMLElement>('[role="tooltip"]');
  if (wrapper === null || control === null || hint === null) {
    throw new Error('the hint was not drawn');
  }
  wrapper.style.setProperty(HOVER_DELAY_TOKEN, `${String(HOVER_PAUSE)}ms`);
  wrapper.style.setProperty(FOCUS_DELAY_TOKEN, `${String(FOCUS_PAUSE)}ms`);
  wrapper.style.setProperty(GRACE_TOKEN, `${String(GRACE)}ms`);
  return { wrapper, control, hint };
}

// A button with a hint, the simplest control that carries one.
function button(disabled = false): Drawn {
  component = mount(Button, {
    target,
    props: { hint: HINT, disabled, children: textSnippet('Take over') },
  });
  return parts('button');
}

function shown({ hint }: Drawn): boolean {
  return hint.closest('.overlay')?.classList.contains(SHOWN) === true;
}

function wait(milliseconds: number): void {
  vi.advanceTimersByTime(milliseconds);
  flushSync();
}

function pointer(
  element: HTMLElement,
  type: 'pointerenter' | 'pointerleave' | 'pointerdown' | 'pointerup',
): void {
  const bubbles = type === 'pointerdown' || type === 'pointerup';
  element.dispatchEvent(new PointerEvent(type, { bubbles }));
  flushSync();
}

function focus(element: HTMLElement, type: 'focusin' | 'focusout', related?: Element): void {
  element.dispatchEvent(new FocusEvent(type, { bubbles: true, relatedTarget: related ?? null }));
  flushSync();
}

function key(element: HTMLElement, name: string): KeyboardEvent {
  const event = new KeyboardEvent('keydown', { key: name, bubbles: true, cancelable: true });
  element.dispatchEvent(event);
  flushSync();
  return event;
}

// Whether a key pressed in the control reaches what lies around the hint.
function reaches(drawn: Drawn, name: string): { reached: boolean; event: KeyboardEvent } {
  let reached = false;
  const listen = (): void => {
    reached = true;
  };
  target.addEventListener('keydown', listen);
  const event = key(drawn.control, name);
  target.removeEventListener('keydown', listen);
  return { reached, event };
}

beforeEach(() => {
  hintsForgotten();
  // The focus these tests give comes from the keyboard, as the window keeps
  // it (focus.ts); a test of the pointer says so itself.
  document.documentElement.setAttribute(KEYBOARD_ATTRIBUTE, '');
  vi.useFakeTimers();
  target = document.createElement('div');
  document.body.append(target);
});

afterEach(() => {
  document.documentElement.removeAttribute(KEYBOARD_ATTRIBUTE);
  if (component !== undefined) {
    void unmount(component);
    component = undefined;
  }
  target.remove();
  vi.useRealTimers();
});

describe('millisecondsOf', () => {
  it.each([
    ['500ms', 500],
    ['0.5s', 500],
    [' 500ms ', 500],
    ['0ms', 0],
    ['0s', 0],
    ['', 0],
    ['500', 0],
    ['-1s', 0],
    ['fast', 0],
    ['1e3ms', 0],
  ])('reads %j as %d milliseconds', (value, milliseconds) => {
    expect(millisecondsOf(value)).toBe(milliseconds);
  });
});

describe('Tooltip', () => {
  it('describes the control by the hint, whose text is always there', () => {
    const drawn = button();

    expect(drawn.control.getAttribute('aria-describedby')).toBe(drawn.hint.id);
    expect(drawn.hint.textContent.trim()).toBe(HINT);
    expect(shown(drawn)).toBe(false);
  });

  it('is gone at a click without a press, until the pointer has left', () => {
    const drawn = button();

    pointer(drawn.wrapper, 'pointerenter');
    wait(HOVER_PAUSE);
    expect(shown(drawn)).toBe(true);
    drawn.control.click();
    wait(HOVER_PAUSE);
    expect(shown(drawn)).toBe(false);

    pointer(drawn.wrapper, 'pointerleave');
    pointer(drawn.wrapper, 'pointerenter');
    wait(HOVER_PAUSE);
    expect(shown(drawn)).toBe(true);
  });

  it('is shown to the pointer after a click while nothing wanted it', () => {
    const drawn = button();

    drawn.control.click();
    pointer(drawn.wrapper, 'pointerenter');
    wait(HOVER_PAUSE);
    expect(shown(drawn)).toBe(true);
  });

  it('is shown once the pause for hovering is over, and gone when the pointer leaves', () => {
    const drawn = button();

    pointer(drawn.wrapper, 'pointerenter');
    wait(HOVER_PAUSE - JUST_BEFORE);
    expect(shown(drawn)).toBe(false);
    wait(JUST_BEFORE);
    expect(shown(drawn)).toBe(true);
    // The hint lies inside the element around the control: moving onto it
    // does not leave.
    pointer(drawn.wrapper, 'pointerleave');
    expect(shown(drawn)).toBe(false);
  });

  it('comes at once where one was just seen, and waits again later or after a press', () => {
    const drawn = button();
    const seen = (): void => {
      pointer(drawn.wrapper, 'pointerenter');
      wait(HOVER_PAUSE);
      expect(shown(drawn)).toBe(true);
    };
    seen();
    pointer(drawn.wrapper, 'pointerleave');
    wait(GRACE);
    pointer(drawn.wrapper, 'pointerenter');
    wait(0);
    expect(shown(drawn)).toBe(true);

    pointer(drawn.wrapper, 'pointerleave');
    wait(GRACE + JUST_BEFORE);
    pointer(drawn.wrapper, 'pointerenter');
    wait(0);
    expect(shown(drawn)).toBe(false);
    wait(HOVER_PAUSE);

    pointer(drawn.control, 'pointerdown');
    pointer(drawn.wrapper, 'pointerleave');
    pointer(drawn.wrapper, 'pointerenter');
    wait(0);
    expect(shown(drawn)).toBe(false);
  });

  // The table of hoverPause (tooltip.ts), row by row.
  it('waits the pause on a wide control, whatever was seen', () => {
    hintLeft(1000);
    expect(hoverPause(1000 + GRACE, HOVER_PAUSE, GRACE, false)).toBe(0);
    expect(hoverPause(1001 + GRACE, HOVER_PAUSE, GRACE, false)).toBe(HOVER_PAUSE);
    expect(hoverPause(1000, HOVER_PAUSE, GRACE, true)).toBe(HOVER_PAUSE);
    hintsForgotten();
    expect(hoverPause(1000, HOVER_PAUSE, GRACE, false)).toBe(HOVER_PAUSE);
  });

  it('draws its keys as a key after its text', () => {
    component = mount(Button, {
      target,
      props: { hint: { text: HINT, keys: 'Ctrl+S' }, children: textSnippet('Save') },
    });
    const { hint } = parts('button');
    expect(hint.textContent.trim()).toBe(`${HINT} Ctrl+S`);
    expect(hint.querySelector('kbd')?.textContent).toBe('Ctrl+S');
    expect(hint.querySelector('.hint-card')).toBeNull();
  });

  it('is not shown while a menu or the options of a list are open', () => {
    const drawn = button();
    const menu = document.createElement('div');
    menu.setAttribute(COVERING_ATTRIBUTE, '');
    document.body.append(menu);

    pointer(drawn.wrapper, 'pointerenter');
    wait(HOVER_PAUSE);
    expect(shown(drawn)).toBe(false);

    menu.remove();
    pointer(drawn.wrapper, 'pointerleave');
    pointer(drawn.wrapper, 'pointerenter');
    wait(HOVER_PAUSE);
    expect(shown(drawn)).toBe(true);
  });

  it('is not shown for a focus given back while the pointer was used last', () => {
    document.documentElement.removeAttribute(KEYBOARD_ATTRIBUTE);
    const drawn = button();

    focus(drawn.control, 'focusin');
    wait(FOCUS_PAUSE);

    expect(shown(drawn)).toBe(false);
  });

  it('is never shown when the pointer leaves before the pause is over', () => {
    const drawn = button();

    pointer(drawn.wrapper, 'pointerenter');
    wait(HOVER_PAUSE - JUST_BEFORE);
    pointer(drawn.wrapper, 'pointerleave');
    wait(HOVER_PAUSE);

    expect(shown(drawn)).toBe(false);
  });

  it('is shown after the pause for focus while the keyboard focus is inside', () => {
    const drawn = button();

    focus(drawn.control, 'focusin');
    wait(FOCUS_PAUSE);
    expect(shown(drawn)).toBe(true);
    // The pointer joining and leaving changes nothing while the focus stays.
    pointer(drawn.wrapper, 'pointerenter');
    pointer(drawn.wrapper, 'pointerleave');
    expect(shown(drawn)).toBe(true);
    focus(drawn.control, 'focusout', document.body);
    expect(shown(drawn)).toBe(false);
  });

  it('goes at once on a press of the pointer, and stays gone until the pointer comes again', () => {
    const drawn = button();

    pointer(drawn.wrapper, 'pointerenter');
    wait(HOVER_PAUSE);
    expect(shown(drawn)).toBe(true);
    pointer(drawn.control, 'pointerdown');
    expect(shown(drawn)).toBe(false);
    // Neither the focus of the click nor resting longer brings it back.
    focus(drawn.control, 'focusin');
    wait(HOVER_PAUSE);
    expect(shown(drawn)).toBe(false);

    focus(drawn.control, 'focusout', document.body);
    pointer(drawn.wrapper, 'pointerleave');
    pointer(drawn.wrapper, 'pointerenter');
    wait(HOVER_PAUSE);
    expect(shown(drawn)).toBe(true);
  });

  it('is shown for a later keyboard focus after a click that brought no focus', () => {
    const drawn = button();

    pointer(drawn.wrapper, 'pointerenter');
    pointer(drawn.hint, 'pointerdown');
    pointer(drawn.hint, 'pointerup');
    pointer(drawn.wrapper, 'pointerleave');
    focus(drawn.control, 'focusin');
    wait(FOCUS_PAUSE);

    expect(shown(drawn)).toBe(true);
  });

  it('is shown for a later keyboard focus after a press let go outside', () => {
    const drawn = button();

    pointer(drawn.wrapper, 'pointerenter');
    pointer(drawn.hint, 'pointerdown');
    pointer(drawn.wrapper, 'pointerleave');
    focus(drawn.control, 'focusin');
    wait(FOCUS_PAUSE);

    expect(shown(drawn)).toBe(true);
  });

  it('closes on Escape while shown and lets the key go no further', () => {
    const drawn = button();
    focus(drawn.control, 'focusin');
    wait(FOCUS_PAUSE);

    const { reached, event } = reaches(drawn, 'Escape');

    expect(shown(drawn)).toBe(false);
    expect(event.defaultPrevented).toBe(true);
    expect(reached).toBe(false);
  });

  it('lets Escape go on while the hint is not shown yet, and does not show it after', () => {
    const drawn = button();
    focus(drawn.control, 'focusin');

    const { reached, event } = reaches(drawn, 'Escape');
    wait(FOCUS_PAUSE);

    expect(reached).toBe(true);
    expect(event.defaultPrevented).toBe(false);
    expect(shown(drawn)).toBe(false);
  });

  it('lets Escape go on to the control while there is no hint at all', () => {
    const drawn = button();

    expect(reaches(drawn, 'Escape').reached).toBe(true);
  });

  it('closes on any other key and lets it go on to the control', () => {
    const drawn = button();
    focus(drawn.control, 'focusin');
    wait(FOCUS_PAUSE);

    const { reached } = reaches(drawn, 'a');

    expect(shown(drawn)).toBe(false);
    expect(reached).toBe(true);
  });

  it('is shown again once pointer and focus have left and come back', () => {
    const drawn = button();
    focus(drawn.control, 'focusin');
    wait(FOCUS_PAUSE);
    key(drawn.control, 'Escape');

    focus(drawn.control, 'focusout', document.body);
    focus(drawn.control, 'focusin');
    wait(FOCUS_PAUSE);

    expect(shown(drawn)).toBe(true);
  });

  it('is shown on the pointer at a disabled control', () => {
    const drawn = button(true);

    pointer(drawn.wrapper, 'pointerenter');
    wait(HOVER_PAUSE);

    expect((drawn.control as HTMLButtonElement).disabled).toBe(true);
    expect(shown(drawn)).toBe(true);
  });
});

describe('Tooltip at a text field', () => {
  // The first Escape closes the hint; only an Escape without a hint brings
  // the value of the owner back.
  it('closes the hint first, and only then brings the old value back', () => {
    component = mount(TextField, {
      target,
      props: {
        // The menu names its entries by their keys.
        say: String,
        value: 'RE-1',
        label: 'Invoice number',
        hint: HINT,
        oncommit: () => Promise.resolve(false),
      },
    });
    const drawn = parts('input');
    const field = drawn.control as HTMLInputElement;
    field.value = 'RE-2';
    field.dispatchEvent(new Event('input', { bubbles: true }));
    focus(field, 'focusin');
    wait(FOCUS_PAUSE);
    expect(shown(drawn)).toBe(true);

    key(field, 'Escape');
    expect(shown(drawn)).toBe(false);
    expect(field.value).toBe('RE-2');

    key(field, 'Escape');
    expect(field.value).toBe('RE-1');
  });

  it('is never shown while quiet, as on a mark whose help is open', () => {
    component = mount(Tooltip, {
      target,
      props: {
        text: HINT,
        quiet: true,
        children: createRawSnippet((id: () => string) => ({
          render: () => `<button aria-describedby="${id()}">Help</button>`,
        })),
      },
    });
    const drawn = parts('button');
    pointer(drawn.wrapper, 'pointerenter');
    focus(drawn.control, 'focusin');
    wait(HOVER_PAUSE + FOCUS_PAUSE);
    expect(shown(drawn)).toBe(false);
  });
});
