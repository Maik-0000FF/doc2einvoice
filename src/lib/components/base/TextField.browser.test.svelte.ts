// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What a text field shows of a value it reported, in a real browser, where
// the keys, the focus, the selection and the times of the style are real.
//
// | What happens                              | Expected                          |
// | ----------------------------------------- | --------------------------------- |
// | Enter, the owner not answered yet         | a turning circle, the field said  |
// |                                           | busy                              |
// | Enter, the owner took it                  | a tick, the text selected, the    |
// |                                           | text of taken said                |
// | the field left, the owner took it         | a tick, nothing selected          |
// | the owner did not take it                 | no mark                           |
// | Enter, the text as the value shows it     | nothing reported, no mark         |
// | typed on while it waits, the owner took   | no mark                           |
// | the first text                            |                                   |
// | typed on while it waits                   | the circle stays until the answer |
// | typed back to the text reported while it  | no tick, nothing selected         |
// | waits, the owner took it                  |                                   |
// | taken from the page while it waits        | the late answer throws nothing    |
// | the time of the tick over                 | no mark                           |

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { userEvent } from 'vitest/browser';

import { ANNOUNCER_CLASS } from './announce.ts';
import TextField from './TextField.svelte';

const TAKEN = 'Value applied.';
const START = 'RE-1';
const NEW = 'RE-2';
/** How long the tick stays in these tests, set as the style sets it. */
const TAKEN_TIME = '60ms';

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let value = $state(START);
let reported: string[];
// The answer the owner gives, let arrive by the case.
let arrive: (took: boolean) => void;

beforeEach(() => {
  target = document.createElement('div');
  target.style.setProperty('--field-taken-time', TAKEN_TIME);
  document.body.append(target);
  value = START;
  reported = [];
  component = mount(TextField, {
    target,
    props: {
      get value() {
        return value;
      },
      label: 'Invoice number',
      taken: TAKEN,
      oncommit: (text: string) => {
        reported.push(text);
        return new Promise<boolean>((resolve) => {
          arrive = (took) => {
            if (took) {
              value = text;
            }
            resolve(took);
          };
        });
      },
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

function field(): HTMLInputElement {
  const found = target.querySelector('input');
  if (found === null) {
    throw new Error('No field');
  }
  return found;
}

function mark(): string | undefined {
  const shown = target.querySelector('.text-field__mark');
  return shown?.className.match(/text-field__mark--(\w+)/)?.[1];
}

/** Waits for the turn the browser draws in, and for what Svelte does after it. */
async function settled(): Promise<void> {
  await new Promise((done) => requestAnimationFrame(done));
  flushSync();
}

async function typeNew(): Promise<void> {
  await userEvent.click(field());
  await userEvent.clear(field());
  await userEvent.keyboard(NEW);
}

describe('TextField and what became of a value', () => {
  it('turns while the owner has not answered, and says the field busy', async () => {
    await typeNew();
    await userEvent.keyboard('{Enter}');
    await settled();
    expect(mark()).toBe('sending');
    expect(target.querySelector('.text-field')?.getAttribute('aria-busy')).toBe('true');
    arrive(true);
  });

  it('ticks, selects the text and says it where Enter reported a value taken', async () => {
    await typeNew();
    await userEvent.keyboard('{Enter}');
    arrive(true);
    await settled();
    await settled();
    expect(mark()).toBe('taken');
    expect(target.querySelector('.text-field')?.getAttribute('aria-busy')).toBeNull();
    expect([field().selectionStart, field().selectionEnd]).toEqual([0, NEW.length]);
    expect(document.querySelector(`.${ANNOUNCER_CLASS}`)?.textContent).toBe(TAKEN);
  });

  it('ticks without selecting where leaving the field reported a value taken', async () => {
    await typeNew();
    field().blur();
    arrive(true);
    await settled();
    await settled();
    expect(mark()).toBe('taken');
    expect(document.activeElement).not.toBe(field());
  });

  it('shows no mark where the owner did not take the value', async () => {
    await typeNew();
    await userEvent.keyboard('{Enter}');
    arrive(false);
    await settled();
    await settled();
    expect(mark()).toBeUndefined();
  });

  it('reports nothing and shows no mark at Enter on the value as shown', async () => {
    await userEvent.click(field());
    await userEvent.keyboard('{End}x{Backspace}{Enter}');
    await settled();
    expect(reported).toEqual([]);
    expect(mark()).toBeUndefined();
  });

  it('shows no tick for a text typed on while the owner had not answered', async () => {
    await typeNew();
    await userEvent.keyboard('{Enter}');
    await userEvent.keyboard('3');
    arrive(true);
    await settled();
    await settled();
    expect(mark()).toBeUndefined();
  });

  it('keeps turning while typed on until the answer is in', async () => {
    await typeNew();
    await userEvent.keyboard('{Enter}');
    await userEvent.keyboard('3');
    await settled();
    expect(mark()).toBe('sending');
    arrive(true);
  });

  it('shows no tick where the text was typed back to what was reported', async () => {
    await typeNew();
    await userEvent.keyboard('{Enter}');
    await userEvent.keyboard('3{Backspace}');
    arrive(true);
    await settled();
    await settled();
    expect(mark()).toBeUndefined();
    expect(field().selectionStart).toBe(field().selectionEnd);
  });

  it('lets a late answer leave a field taken from the page alone', async () => {
    await typeNew();
    await userEvent.keyboard('{Enter}');
    if (component !== undefined) {
      void unmount(component);
      component = undefined;
    }
    arrive(true);
    await settled();
    await settled();
    expect(target.querySelector('input')).toBeNull();
  });

  it('takes the tick away once its time is over', async () => {
    await typeNew();
    await userEvent.keyboard('{Enter}');
    arrive(true);
    await settled();
    await settled();
    expect(mark()).toBe('taken');
    await new Promise((done) => setTimeout(done, 2 * Number.parseInt(TAKEN_TIME, 10)));
    flushSync();
    expect(mark()).toBeUndefined();
  });
});
