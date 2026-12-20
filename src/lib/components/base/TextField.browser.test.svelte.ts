// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What a text field shows of a value it reported, in a real browser, where
// the keys, the focus, the selection and the times of the style are real.
//
// | What happens                              | Expected                          |
// | ----------------------------------------- | --------------------------------- |
// | Enter, the owner not answered yet         | a turning circle                  |
// | Enter, the owner took it                  | a tick, the cursor at the end,    |
// |                                           | nothing selected, the text of     |
// |                                           | taken said                        |
// | the field left, the owner took it         | a tick, nothing selected          |
// | the owner did not take it                 | no mark                           |
// | Enter, the text as the value shows it     | nothing reported, no mark         |
// | typed on while it waits, the owner took   | no mark                           |
// | the first text                            |                                   |
// | typed on while it waits                   | the circle stays until the answer |
// | typed back to the text reported while it  | a tick, as after Escape           |
// | waits, the owner took it                  |                                   |
// | taken from the page while it waits        | the late answer throws nothing    |
// | Escape while it waits                     | the text sent shown again, the    |
// |                                           | circle stays; its answer ticks    |
// |                                           | and is said                       |
// | Escape while it waits, then Enter         | nothing reported again            |
// | Escape while it waits, nothing typed      | nothing reported as given up      |
// | since                                     |                                   |
// | Escape while it waits, typed since        | reported as given up once         |
// | the old value typed back while it waits,  | the field ends at the old value,  |
// | the first refused, the second taken       | ticked                            |
// | the same, the first taken, the second     | the field shows what the owner    |
// | refused                                   | holds, no tick                    |
// | the old value typed back while it waits   | reported as a new report; the     |
// | and confirmed                             | first answer ends no waiting, the |
// |                                           | field ends at the old value       |
// | the time of the tick over                 | no mark                           |
// | Enter twice on the text it waits for      | reported once                     |
// | typed back to the text sent, the owner    | the value shown: leaving reports  |
// | refused it                                | nothing again                     |

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { userEvent } from 'vitest/browser';

import '#lib/styles/look.css';
import '#lib/styles/roles.css';
// Keeps the region of announce.ts out of the flow, as in the window: else
// each text said there pushes the field down.
import '#lib/styles/base.css';

import { ANNOUNCER_CLASS, announced } from './announce.ts';
import { FIELD_MARK_ATTRIBUTE, TAKEN_TIME_TOKEN } from './field-mark.ts';
import TextField from './TextField.svelte';

const TAKEN = 'Value applied.';
const START = 'RE-1';
const NEW = 'RE-2';
/** How long the tick stays in these tests, set as the style sets it: long
 * enough for a slow runner to see it, and to wait out in the case that
 * waits for it to go. */
const TAKEN_TIME_MS = 400;
const TAKEN_TIME = `${String(TAKEN_TIME_MS)}ms`;

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let value = $state(START);
let reported: string[];
// How the typing was given up, as the field reports it.
let reverted: string[];
// The answers the owner gives, in the order of the reports, let arrive by
// the case; `arrive` lets the last one arrive.
let answers: ((took: boolean) => void)[];
function arrive(took: boolean): void {
  answers.at(-1)?.(took);
}
// Whether Enter moves on, and the control it moves on to; and whether what
// is typed can be read.
let movesOn = $state(false);
let next: HTMLButtonElement;
let readable = $state(true);

// What the region things are said in holds: a text said comes in turn.
const said = (): string | undefined =>
  document.querySelector(`.${ANNOUNCER_CLASS}`)?.textContent ?? undefined;

beforeEach(async () => {
  // What an earlier case said is not read as said in this one: all of it is
  // written and gone before this one begins.
  await announced();
  target = document.createElement('div');
  target.style.setProperty(TAKEN_TIME_TOKEN, TAKEN_TIME);
  document.body.append(target);
  value = START;
  reported = [];
  reverted = [];
  answers = [];
  movesOn = false;
  readable = true;
  next = document.createElement('button');
  next.textContent = 'Next';
  component = mount(TextField, {
    target,
    props: {
      // The menu names its entries by their keys.
      say: String,
      get value() {
        return value;
      },
      label: 'Invoice number',
      taken: TAKEN,
      get nextField() {
        return movesOn
          ? () => () => {
              next.focus();
              return true;
            }
          : undefined;
      },
      read: (typed: string) => (readable ? { value: typed } : { refused: 'unreadable' }),
      onrevert: (how: string) => {
        reverted.push(how);
      },
      oncommit: (text: string) => {
        reported.push(text);
        return new Promise<boolean>((resolve) => {
          answers.push((took) => {
            if (took) {
              value = text;
            }
            resolve(took);
          });
        });
      },
    },
  });
  target.append(next);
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
  return (
    target.querySelector(`[${FIELD_MARK_ATTRIBUTE}]`)?.getAttribute(FIELD_MARK_ATTRIBUTE) ??
    undefined
  );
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
  it('turns while the owner has not answered', async () => {
    await typeNew();
    await userEvent.keyboard('{Enter}');
    await settled();
    expect(mark()).toBe('sending');
    arrive(true);
  });

  it('ticks, puts the cursor at the end and says it where Enter reported a value taken', async () => {
    await typeNew();
    await userEvent.keyboard('{Enter}');
    arrive(true);
    await settled();
    await settled();
    expect(mark()).toBe('taken');
    expect([field().selectionStart, field().selectionEnd]).toEqual([NEW.length, NEW.length]);
    await expect.poll(said).toBe(TAKEN);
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

  it('ticks where the text was typed back to what was reported, as after Escape', async () => {
    await typeNew();
    await userEvent.keyboard('{Enter}');
    await userEvent.keyboard('3{Backspace}');
    arrive(true);
    await settled();
    await settled();
    expect(mark()).toBe('taken');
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

  it('shows the text sent again at Escape while it waits, and ticks at its answer', async () => {
    await typeNew();
    await userEvent.keyboard('{Enter}');
    await userEvent.keyboard('3{Escape}');
    await settled();
    expect(field().value).toBe(NEW);
    expect(mark()).toBe('sending');
    arrive(true);
    await settled();
    await settled();
    expect(mark()).toBe('taken');
    await expect.poll(said).toBe(TAKEN);
  });

  it('reports nothing as given up at Escape while it waits and nothing was typed', async () => {
    await typeNew();
    await userEvent.keyboard('{Enter}{Escape}');
    await settled();
    expect(reverted).toEqual([]);
    await userEvent.keyboard('3{Escape}');
    await settled();
    expect(reverted).toEqual(['escape']);
    arrive(true);
  });

  it('reports nothing again at Enter after Escape while it waits', async () => {
    await typeNew();
    await userEvent.keyboard('{Enter}');
    await userEvent.keyboard('3{Escape}');
    await settled();
    expect(field().value).toBe(NEW);
    await userEvent.keyboard('{Enter}');
    await settled();
    expect(reported).toEqual([NEW]);
    arrive(true);
  });

  it('reports once at Enter twice on the text it waits for', async () => {
    await typeNew();
    await userEvent.keyboard('{Enter}{Enter}');
    await settled();
    expect(reported).toEqual([NEW]);
    arrive(true);
  });

  it('shows the value where typed back to the text sent and refused, and reports nothing on leaving', async () => {
    await typeNew();
    await userEvent.keyboard('{Enter}');
    await userEvent.keyboard('3{Backspace}');
    arrive(false);
    await settled();
    await settled();
    expect(field().value).toBe(START);
    field().blur();
    await settled();
    expect(reported).toEqual([NEW]);
  });

  it('reports the old value typed back while it waits as a new report, and ends at it', async () => {
    await typeNew();
    await userEvent.keyboard('{Enter}');
    await userEvent.clear(field());
    await userEvent.keyboard(`${START}{Enter}`);
    expect(reported).toEqual([NEW, START]);
    expect(answers).toHaveLength(2);
    answers[0]?.(true);
    await settled();
    await settled();
    expect(mark()).toBe('sending');
    answers[1]?.(true);
    await settled();
    await settled();
    expect(field().value).toBe(START);
    expect(mark()).toBe('taken');
  });

  it('ends at the old value typed back where the first was refused and it was taken', async () => {
    await typeNew();
    await userEvent.keyboard('{Enter}');
    await userEvent.clear(field());
    await userEvent.keyboard(`${START}{Enter}`);
    expect(answers).toHaveLength(2);
    answers[0]?.(false);
    answers[1]?.(true);
    await settled();
    await settled();
    expect(field().value).toBe(START);
    expect(mark()).toBe('taken');
  });

  it('shows what the owner holds where the first was taken and the old value refused', async () => {
    await typeNew();
    await userEvent.keyboard('{Enter}');
    await userEvent.clear(field());
    await userEvent.keyboard(`${START}{Enter}`);
    expect(answers).toHaveLength(2);
    answers[0]?.(true);
    answers[1]?.(false);
    await settled();
    await settled();
    expect(field().value).toBe(NEW);
    expect(mark()).toBeUndefined();
  });

  it('takes the tick away once its time is over', async () => {
    await typeNew();
    await userEvent.keyboard('{Enter}');
    arrive(true);
    await settled();
    await settled();
    expect(mark()).toBe('taken');
    await new Promise((done) => setTimeout(done, 2 * TAKEN_TIME_MS));
    flushSync();
    expect(mark()).toBeUndefined();
  });
});

// Enter moving on to the next field, where the owner asks for it.
//
// | What happens                              | Expected                          |
// | ----------------------------------------- | --------------------------------- |
// | Enter, the owner took the value           | the focus on the next field       |
// | Enter, the owner refused it               | the focus stays                   |
// | Enter on a field not typed in             | the focus on the next field at    |
// |                                           | once, nothing reported            |
// | Enter on the value as shown, typed back   | the same                          |
// | Enter on a text that cannot be read       | the focus stays                   |
// | Enter, the focus taken elsewhere before   | the focus stays where it went     |
// | the answer                                |                                   |
// | leaving the field                         | no move                           |
// | Escape after Enter while it waits         | no move once the answer is in     |
// | Enter twice on the text it waits for      | moved on once the answer is in    |
describe('TextField and Enter moving on', () => {
  beforeEach(() => {
    movesOn = true;
    flushSync();
  });

  it('moves on once the owner took the value', async () => {
    await typeNew();
    await userEvent.keyboard('{Enter}');
    expect(document.activeElement).toBe(field());
    arrive(true);
    await settled();
    await settled();
    expect(document.activeElement).toBe(next);
    expect(mark()).toBe('taken');
  });

  it('stays where the owner refused the value', async () => {
    await typeNew();
    await userEvent.keyboard('{Enter}');
    arrive(false);
    await settled();
    await settled();
    expect(document.activeElement).toBe(field());
  });

  it('moves on at once from a field not typed in, reporting nothing', async () => {
    await userEvent.click(field());
    await userEvent.keyboard('{Enter}');
    expect(document.activeElement).toBe(next);
    expect(reported).toEqual([]);
  });

  it('moves on at once from the value as shown, typed back', async () => {
    await userEvent.click(field());
    await userEvent.keyboard('{End}x{Backspace}{Enter}');
    expect(document.activeElement).toBe(next);
    expect(reported).toEqual([]);
  });

  it('stays at a text that cannot be read', async () => {
    readable = false;
    flushSync();
    await typeNew();
    await userEvent.keyboard('{Enter}');
    await settled();
    expect(document.activeElement).toBe(field());
    expect(reported).toEqual([]);
  });

  it('leaves the focus where it went before the answer', async () => {
    const beside = document.createElement('input');
    target.append(beside);
    await typeNew();
    await userEvent.keyboard('{Enter}');
    beside.focus();
    arrive(true);
    await settled();
    await settled();
    expect(document.activeElement).toBe(beside);
  });

  it('does not move on when the field is left', async () => {
    await typeNew();
    field().blur();
    arrive(true);
    await settled();
    await settled();
    expect(document.activeElement).not.toBe(next);
  });

  it('does not move on once Escape came after Enter', async () => {
    await typeNew();
    await userEvent.keyboard('{Enter}{Escape}');
    arrive(true);
    await settled();
    await settled();
    expect(document.activeElement).toBe(field());
  });

  it('moves on once the answer is in where Enter came twice on the text it waits for', async () => {
    await typeNew();
    await userEvent.keyboard('{Enter}{Enter}');
    expect(reported).toEqual([NEW]);
    expect(document.activeElement).toBe(field());
    arrive(true);
    await settled();
    await settled();
    expect(document.activeElement).toBe(next);
  });
});
