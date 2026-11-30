// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The hint follows pointer, focus and keys around the control it explains.
// The table of what it does stands beside the component (Tooltip.svelte);
// each case below is one of its lines. Whether a hint is shown is read from
// its class: the pause before it appears is a matter of style, not of state.

import { createRawSnippet, flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import Button from './Button.svelte';
import TextField from './TextField.svelte';

/** A snippet that draws a text, as the label of a button. */
function textSnippet(text: string): ReturnType<typeof createRawSnippet> {
  return createRawSnippet(() => ({ render: () => `<span>${text}</span>` }));
}

const HINT = 'Sets exactly this value.';
const SHOWN = 'tooltip__hint--shown';

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;

interface Drawn {
  wrapper: HTMLElement;
  control: HTMLElement;
  hint: HTMLElement;
}

function parts(selector: string): Drawn {
  flushSync();
  const wrapper = target.querySelector<HTMLElement>('.tooltip');
  const control = target.querySelector<HTMLElement>(selector);
  const hint = target.querySelector<HTMLElement>('[role="tooltip"]');
  if (wrapper === null || control === null || hint === null) {
    throw new Error('the hint was not drawn');
  }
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
  return hint.classList.contains(SHOWN);
}

function pointer(element: HTMLElement, type: 'pointerenter' | 'pointerleave'): void {
  element.dispatchEvent(new PointerEvent(type));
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

describe('Tooltip', () => {
  it('describes the control by the hint', () => {
    const drawn = button();

    expect(drawn.control.getAttribute('aria-describedby')).toBe(drawn.hint.id);
    expect(drawn.hint.textContent.trim()).toBe(HINT);
    expect(shown(drawn)).toBe(false);
  });

  it('is shown while the pointer is on the control or the hint, and gone after', () => {
    const drawn = button();

    pointer(drawn.wrapper, 'pointerenter');
    expect(shown(drawn)).toBe(true);
    // The hint lies inside the element around the control: moving onto it
    // does not leave.
    pointer(drawn.wrapper, 'pointerleave');
    expect(shown(drawn)).toBe(false);
  });

  it('is shown while the focus is inside, and stays while the pointer is on it', () => {
    const drawn = button();

    focus(drawn.control, 'focusin');
    expect(shown(drawn)).toBe(true);
    pointer(drawn.wrapper, 'pointerenter');
    focus(drawn.control, 'focusout', document.body);
    expect(shown(drawn)).toBe(true);
    pointer(drawn.wrapper, 'pointerleave');
    expect(shown(drawn)).toBe(false);
  });

  it('closes on Escape and lets the key go no further', () => {
    const drawn = button();
    let reached = false;
    target.addEventListener('keydown', () => {
      reached = true;
    });
    focus(drawn.control, 'focusin');

    const escape = key(drawn.control, 'Escape');

    expect(shown(drawn)).toBe(false);
    expect(escape.defaultPrevented).toBe(true);
    expect(reached).toBe(false);
  });

  it('lets Escape go on to the control while it is not shown', () => {
    const drawn = button();
    let reached = false;
    target.addEventListener('keydown', () => {
      reached = true;
    });

    key(drawn.control, 'Escape');

    expect(reached).toBe(true);
  });

  it('closes on any other key and lets it go on to the control', () => {
    const drawn = button();
    let reached = false;
    target.addEventListener('keydown', () => {
      reached = true;
    });
    focus(drawn.control, 'focusin');

    key(drawn.control, 'a');

    expect(shown(drawn)).toBe(false);
    expect(reached).toBe(true);
  });

  it('is shown again once pointer and focus have left and come back', () => {
    const drawn = button();
    focus(drawn.control, 'focusin');
    key(drawn.control, 'Escape');

    focus(drawn.control, 'focusout', document.body);
    focus(drawn.control, 'focusin');

    expect(shown(drawn)).toBe(true);
  });

  it('is shown on the pointer at a disabled control', () => {
    const drawn = button(true);

    pointer(drawn.wrapper, 'pointerenter');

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
        value: 'RE-1',
        label: 'Invoice number',
        hint: HINT,
        oncommit: () => Promise.resolve(),
      },
    });
    const drawn = parts('input');
    const field = drawn.control as HTMLInputElement;
    field.value = 'RE-2';
    field.dispatchEvent(new Event('input', { bubbles: true }));
    focus(field, 'focusin');
    expect(shown(drawn)).toBe(true);

    key(field, 'Escape');
    expect(shown(drawn)).toBe(false);
    expect(field.value).toBe('RE-2');

    key(field, 'Escape');
    expect(field.value).toBe('RE-1');
  });
});
