// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The field of a form, and the area it stands in.
//
// | What happens                            | Expected                          |
// | --------------------------------------- | --------------------------------- |
// | a field is drawn                        | its name labels its control; the  |
// |                                         | identifier and where it came from |
// |                                         | stand beside the name             |
// | the pointer comes to it                 | reported                          |
// | the focus comes into it                 | reported                          |
// | the pointer leaves the area             | reported                          |
// | the focus goes to another field         | not reported as leaving           |
// | the focus goes outside the area         | reported, with where it went      |

import { createRawSnippet, flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import Field from './Field.svelte';
import FieldArea from './FieldArea.svelte';

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let reports: string[];

const input = createRawSnippet((id: () => string) => ({
  render: () => `<input id="${id()}" />`,
}));

function inputs(): HTMLInputElement[] {
  return [...target.querySelectorAll('input')];
}

beforeEach(() => {
  reports = [];
  target = document.createElement('div');
  document.body.append(target);
  component = mount(FieldArea, {
    target,
    props: {
      onpointleft: () => reports.push('pointer left'),
      onfocusleft: (movedTo: Element | null) =>
        reports.push(`focus left to ${movedTo?.tagName ?? 'none'}`),
      children: createRawSnippet(() => ({
        render: () => '<div><div class="one"></div><div class="two"></div></div>',
        setup: (element: Element) => {
          const first = element.querySelector('.one');
          const second = element.querySelector('.two');
          if (first !== null && second !== null) {
            mount(Field, {
              target: first,
              props: {
                name: 'One',
                identifier: 'ID-One',
                meta: 'read · page 1',
                origin: 'rule',
                required: true,
                control: input,
                onpoint: () => reports.push('point One'),
                onfocus: () => reports.push('focus One'),
              },
            });
            mount(Field, {
              target: second,
              props: {
                name: 'Two',
                identifier: 'ID-Two',
                control: input,
                onfocus: () => reports.push('focus Two'),
              },
            });
          }
        },
      })),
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

describe('Field', () => {
  it('labels its control with its name, the identifier and origin beside it', () => {
    const label = target.querySelector('label');
    // The name; the asterisk after it is hidden from assistive technology.
    expect(label?.textContent.replace('*', '')).toBe('One');
    expect(document.getElementById(label?.htmlFor ?? '')).toBe(inputs()[0]);
    expect(target.querySelector('[role="group"]')?.textContent).toContain('ID-One');
    expect(target.querySelector('[role="group"]')?.textContent).toContain('read · page 1');
  });

  it('marks the origin of its value with an icon hidden from assistive technology', () => {
    const [first, second] = target.querySelectorAll('[role="group"]');
    const mark = first?.querySelector<HTMLElement>('.origin-mark');
    expect(mark?.style.color).toBe('var(--color-origin-read)');
    expect(mark?.querySelector('svg')?.getAttribute('aria-hidden')).toBe('true');
    expect(second?.querySelector('.origin-mark')).toBeNull();
  });

  it('marks a field that demands a value with an asterisk hidden from assistive technology', () => {
    const [first, second] = target.querySelectorAll('[role="group"]');
    const mark = first?.querySelector('label .field__required');
    expect(mark?.textContent).toBe('*');
    expect(mark?.getAttribute('aria-hidden')).toBe('true');
    expect(second?.querySelector('.field__required')).toBeNull();
  });

  it('reports the pointer and the focus coming to it', () => {
    target.querySelector('[role="group"]')?.dispatchEvent(new PointerEvent('pointerenter'));
    inputs()[0]?.dispatchEvent(new FocusEvent('focusin', { bubbles: true }));
    expect(reports).toEqual(['point One', 'focus One']);
  });
});

describe('FieldArea', () => {
  it('reports the pointer leaving the fields', () => {
    target.querySelector('.field-area')?.dispatchEvent(new PointerEvent('pointerleave'));
    expect(reports).toEqual(['pointer left']);
  });

  it('reports the focus leaving for an element outside, not for another field', () => {
    const outside = document.createElement('button');
    document.body.append(outside);
    const [first, second] = inputs();
    first?.dispatchEvent(
      new FocusEvent('focusout', { bubbles: true, relatedTarget: second ?? null }),
    );
    expect(reports).toEqual([]);
    first?.dispatchEvent(new FocusEvent('focusout', { bubbles: true, relatedTarget: outside }));
    expect(reports).toEqual(['focus left to BUTTON']);
    outside.remove();
  });
});
