// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The choice list shows the value its owner holds. What the owner does with a
// choice, and what the list shows afterwards:
//
// | Owner, after the choice                        | Shown while waiting | Shown at the end |
// | ---------------------------------------------- | ------------------- | ---------------- |
// | takes it over                                  | -                   | the choice       |
// | does nothing (refuses it)                      | -                   | the old value    |
// | disables the list, enables it again unchanged  | the choice          | the old value    |
// | disables the list, takes it over, enables it   | the choice          | the choice       |
// | changes the value without a choice being made  | -                   | the new value    |
// | the value shown chosen again                   | -                   | not reported,    |
// |                                                |                     | the old value    |
//
// How it is operated, after the ARIA pattern "select-only combobox" (the
// keys themselves are tested in select.test.ts):
//
// | What happens                         | The list                                |
// | ------------------------------------ | --------------------------------------- |
// | click on the list                    | opens, the option chosen marked         |
// | click on it again                    | closes                                  |
// | ArrowDown, then ArrowDown and Enter  | opens, chooses the next, focus back     |
// | Escape while open                    | closes, nothing chosen, the key goes no |
// |                                      | further                                 |
// | disabled while open                  | closes                                  |
// | disabled, a click                    | stays closed                            |

import { flushSync, mount, tick, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import Select from './Select.svelte';
import { chooseIn, optionsOf, selectIn } from './select-testing.ts';

// `mount` does not carry the type parameter of a component, so its values are
// plain strings here.
type Fruit = string;

const OPTIONS: readonly { value: Fruit; label: string }[] = [
  { value: 'apple', label: 'Apple' },
  { value: 'pear', label: 'Pear' },
];

const OLD: Fruit = 'apple';
const CHOICE: Fruit = 'pear';

interface Owner {
  value: Fruit;
  disabled: boolean;
  /** Its answer to a choice, set by each case before the choice is made. */
  answer: (choice: Fruit) => void;
}

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let reported: Fruit[];

// Draws the list for an owner whose value and state each case changes.
function setup(): { control: HTMLButtonElement; owner: Owner } {
  const owner: Owner = $state({ value: OLD, disabled: false, answer: () => undefined });
  component = mount(Select, {
    target,
    props: {
      id: 'fruit',
      options: OPTIONS,
      get value() {
        return owner.value;
      },
      get disabled() {
        return owner.disabled;
      },
      onchange: (choice: Fruit) => {
        reported.push(choice);
        owner.answer(choice);
      },
    },
  });
  flushSync();
  return { control: selectIn(target), owner };
}

function press(control: HTMLElement, key: string): KeyboardEvent {
  const event = new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true });
  control.dispatchEvent(event);
  flushSync();
  return event;
}

const isOpen = (control: HTMLElement): boolean => control.getAttribute('aria-expanded') === 'true';

beforeEach(() => {
  target = document.createElement('div');
  document.body.append(target);
  reported = [];
});

afterEach(() => {
  if (component !== undefined) {
    void unmount(component);
    component = undefined;
  }
  target.remove();
});

describe('Select and its owner', () => {
  it('shows a choice the owner takes over', async () => {
    const { control, owner } = setup();
    owner.answer = (choice) => {
      owner.value = choice;
    };
    await chooseIn(control, CHOICE);
    expect(reported).toEqual([CHOICE]);
    expect(control.value).toBe(CHOICE);
  });

  it('withdraws a choice the owner refuses', async () => {
    const { control } = setup();
    await chooseIn(control, CHOICE);
    expect(reported).toEqual([CHOICE]);
    expect(control.value).toBe(OLD);
  });

  it('keeps a choice while the owner acts on it, then withdraws it if not taken over', async () => {
    const { control, owner } = setup();
    owner.answer = () => {
      owner.disabled = true;
    };
    await chooseIn(control, CHOICE);
    expect(control.disabled).toBe(true);
    expect(control.value).toBe(CHOICE);

    owner.disabled = false;
    flushSync();
    expect(control.value).toBe(OLD);
  });

  it('keeps a choice the owner takes over after acting on it', async () => {
    const { control, owner } = setup();
    owner.answer = () => {
      owner.disabled = true;
    };
    await chooseIn(control, CHOICE);

    owner.value = CHOICE;
    owner.disabled = false;
    flushSync();
    expect(control.value).toBe(CHOICE);
  });

  it('shows a value the owner sets without a choice', () => {
    const { control, owner } = setup();
    owner.value = CHOICE;
    flushSync();
    expect(control.value).toBe(CHOICE);
  });

  it('does not report the value shown chosen again', async () => {
    const { control } = setup();
    await chooseIn(control, OLD);
    expect(reported).toEqual([]);
    expect(control.value).toBe(OLD);
  });
});

describe('Select as it is operated', () => {
  it('opens on a click with the option chosen marked, and closes on another', () => {
    const { control } = setup();
    control.click();
    flushSync();
    expect(isOpen(control)).toBe(true);
    expect(optionsOf(control).map((option) => option.getAttribute('aria-selected'))).toEqual([
      'true',
      'false',
    ]);
    control.click();
    flushSync();
    expect(isOpen(control)).toBe(false);
  });

  it('opens with ArrowDown, goes on with it and chooses with Enter, the focus back', async () => {
    const { control, owner } = setup();
    owner.answer = (choice) => {
      owner.value = choice;
    };
    control.focus();
    press(control, 'ArrowDown');
    expect(isOpen(control)).toBe(true);
    expect(document.activeElement).toBe(optionsOf(control)[0]);
    press(optionsOf(control)[0] ?? control, 'ArrowDown');
    expect(document.activeElement).toBe(optionsOf(control)[1]);
    press(optionsOf(control)[1] ?? control, 'Enter');
    await tick();
    flushSync();
    expect(isOpen(control)).toBe(false);
    expect(reported).toEqual([CHOICE]);
    expect(document.activeElement).toBe(control);
  });

  it('closes on Escape, chooses nothing, and lets the key go no further', () => {
    const { control } = setup();
    let reachedAround = false;
    const around = (): void => {
      reachedAround = true;
    };
    document.body.addEventListener('keydown', around);
    control.click();
    flushSync();
    const event = press(optionsOf(control)[1] ?? control, 'Escape');
    document.body.removeEventListener('keydown', around);
    expect(isOpen(control)).toBe(false);
    expect(event.defaultPrevented).toBe(true);
    expect(reachedAround).toBe(false);
    expect(reported).toEqual([]);
    expect(document.activeElement).toBe(control);
  });

  it('closes once it is disabled, and does not open while disabled', () => {
    const { control, owner } = setup();
    control.click();
    flushSync();
    owner.disabled = true;
    flushSync();
    expect(isOpen(control)).toBe(false);
    control.click();
    press(control, 'ArrowDown');
    expect(isOpen(control)).toBe(false);
  });

  it('is named as a combobox with a list box', () => {
    const { control } = setup();
    expect(control.getAttribute('role')).toBe('combobox');
    expect(control.getAttribute('aria-haspopup')).toBe('listbox');
    control.click();
    flushSync();
    const list = document.getElementById(control.getAttribute('aria-controls') ?? '');
    expect(list?.getAttribute('role')).toBe('listbox');
  });
});

describe('Select with short texts', () => {
  const SHORT_OPTIONS = [
    { value: 'apple', label: 'Apple, a fruit of the rose family', short: 'Apple' },
    { value: 'pear', label: 'Pear' },
  ];

  function drawShort(value: string): HTMLButtonElement {
    component = mount(Select, {
      target,
      props: { id: 'short', options: SHORT_OPTIONS, value, onchange: () => undefined },
    });
    flushSync();
    return selectIn(target);
  }

  const text = (control: HTMLElement): string | null | undefined =>
    control.querySelector('.select__text')?.textContent;

  it('shows the short text of the value while closed, and every full text open', () => {
    const control = drawShort('apple');
    expect(text(control)).toBe('Apple');
    control.click();
    flushSync();
    expect(optionsOf(control).map((option) => option.textContent.trim())).toEqual([
      'Apple, a fruit of the rose family',
      'Pear',
    ]);
  });

  it('shows the text of a value without a short one in full', () => {
    expect(text(drawShort('pear'))).toBe('Pear');
  });

  it('takes the room it stands in, where options have short texts', () => {
    drawShort('apple');
    expect(target.querySelector('.select--fill')).not.toBeNull();
    expect(target.querySelectorAll('.select__sizer')).toHaveLength(0);
  });

  it('is as wide as its widest option, where none has a short text', () => {
    setup();
    expect(target.querySelector('.select--fill')).toBeNull();
    expect([...target.querySelectorAll('.select__sizer')].map((each) => each.textContent)).toEqual([
      'Apple',
      'Pear',
    ]);
  });
});
