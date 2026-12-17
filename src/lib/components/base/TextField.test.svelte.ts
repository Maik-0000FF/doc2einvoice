// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The text field shows the value its owner holds. What the user does, what is
// reported and what the field shows afterwards:
//
// | User, then owner                                 | Reported             | Shown at the end          |
// | ------------------------------------------------ | -------------------- | ------------------------- |
// | types, Enter, owner takes it over                | the text, once       | the new value             |
// | types, leaves the field, owner takes it over     | the text, once       | the new value             |
// | types, Enter, leaves the field                   | the text, once       | the new value             |
// | types, Escape                                    | nothing              | the old value             |
// | types, Escape while a hint is shown              | nothing              | the typed text; the hint  |
// |                                                  |                      | closes (Tooltip.test)     |
// | leaves the field without typing                  | nothing              | the old value             |
// | types the old value again, Enter                 | nothing              | the old value             |
// | empties the field, Enter                         | the empty text       | the new value             |
// | types, Enter, owner refuses (keeps its value)    | the text             | the old value             |
// | types, Enter, the report fails                   | the text             | the old value             |
// | owner changes its value, nothing typed           | nothing              | the new value             |
// | owner changes its value while the user types     | nothing              | the typed text            |
// | types, Enter, types on, the owner answers        | the first text       | the text typed on         |
// | types, Enter, types on, Enter                    | both, in turn        | the value of the owner    |
// | disabled                                         | nothing can be typed | the value                 |

import { flushSync, mount, tick, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import { NO_SYSTEM_TEXT_HELP, RETYPING_ATTRIBUTE, TYPING_ATTRIBUTE } from './fields.ts';
import TextField from './TextField.svelte';

const OLD = 'RE-1';
const NEW = 'RE-2';
const ON = 'RE-23';

interface Owner {
  value: string;
  disabled: boolean;
  /** A value is demanded: said to assistive technology. */
  required: boolean;
  /** Its answer to a report, set by each case before the user acts. */
  answer: (text: string) => Promise<boolean>;
}

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let reported: string[];

// Draws the field for an owner whose value and state each case changes.
function setup(): { field: HTMLInputElement; owner: Owner } {
  const owner: Owner = $state({
    value: OLD,
    disabled: false,
    required: false,
    answer: () => Promise.resolve(false),
  });
  component = mount(TextField, {
    target,
    props: {
      // The menu names its entries by their keys.
      say: String,
      label: 'Invoice number',
      get value() {
        return owner.value;
      },
      get disabled() {
        return owner.disabled;
      },
      get required() {
        return owner.required;
      },
      oncommit: (text: string) => {
        reported.push(text);
        return owner.answer(text);
      },
    },
  });
  flushSync();
  const field = target.querySelector('input');
  if (field === null) {
    throw new Error('the field was not drawn');
  }
  return { field, owner };
}

// Types as the user would: the field holds the text afterwards.
function type(field: HTMLInputElement, text: string): void {
  field.value = text;
  // As in a browser, the event rises to the document, where Svelte listens.
  field.dispatchEvent(new Event('input', { bubbles: true }));
  flushSync();
}

function press(field: HTMLInputElement, key: string): void {
  field.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true }));
  flushSync();
}

function leave(field: HTMLInputElement): void {
  field.dispatchEvent(new FocusEvent('blur'));
  flushSync();
}

// Lets the answers that are due arrive and the field settle.
async function settle(): Promise<void> {
  for (let round = 0; round < SETTLE_ROUNDS; round += 1) {
    await tick();
    flushSync();
  }
}

// Rounds of waiting that let a report, its answer and the redraw finish.
const SETTLE_ROUNDS = 3;

// An owner that takes every text over.
function takesOver(owner: Owner): (text: string) => Promise<boolean> {
  return (text) => {
    owner.value = text;
    return Promise.resolve(true);
  };
}

// An answer the case lets arrive when it wants to.
function held(): { answer: () => Promise<boolean>; arrive: (took?: boolean) => void } {
  let arrive: (took: boolean) => void = () => undefined;
  const answer = (): Promise<boolean> =>
    new Promise((resolve) => {
      arrive = resolve;
    });
  return {
    answer,
    arrive: (took = false) => {
      arrive(took);
    },
  };
}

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

describe('TextField', () => {
  it('says a value is demanded to assistive technology alone, never to the browser', () => {
    const { field, owner } = setup();
    expect(field.getAttribute('aria-required')).toBeNull();
    owner.required = true;
    flushSync();
    expect(field.getAttribute('aria-required')).toBe('true');
    expect(field.hasAttribute('required')).toBe(false);
  });

  it('checks and corrects no spelling, and offers no earlier entries of the system', () => {
    const { field } = setup();
    for (const [name, value] of Object.entries(NO_SYSTEM_TEXT_HELP)) {
      expect(field.getAttribute(name)).toBe(value);
    }
  });

  it('says that it holds typing until that is sent, given up or typed back', async () => {
    const { field, owner } = setup();
    owner.answer = takesOver(owner);
    const holds = (): boolean => field.hasAttribute(TYPING_ATTRIBUTE);
    expect(holds()).toBe(false);
    type(field, NEW);
    expect(holds()).toBe(true);
    type(field, OLD);
    expect(holds()).toBe(false);
    type(field, NEW);
    press(field, 'Escape');
    expect(holds()).toBe(false);
    type(field, NEW);
    press(field, 'Enter');
    expect(holds()).toBe(false);
    await settle();
    expect(holds()).toBe(false);
  });

  // | What happens                                | Can be typed again |
  // | ------------------------------------------- | ------------------ |
  // | typed                                       | no                 |
  // | all of it taken back by the web view        | yes                |
  // | typed again by the web view                 | yes                |
  // | taken back, then something else typed       | no                 |
  // | taken back, then Escape or the field left   | no                 |
  it('says while typing taken back can be done again', () => {
    const { field } = setup();
    const again = (): boolean => field.hasAttribute(RETYPING_ATTRIBUTE);
    const input = (text: string, inputType: string): void => {
      field.value = text;
      field.dispatchEvent(new InputEvent('input', { inputType, bubbles: true }));
      flushSync();
    };
    input(NEW, 'insertText');
    expect(again()).toBe(false);
    input(OLD, 'historyUndo');
    expect(again()).toBe(true);
    expect(field.hasAttribute(TYPING_ATTRIBUTE)).toBe(false);
    input(NEW, 'historyRedo');
    expect(again()).toBe(true);
    input(OLD, 'historyUndo');
    input(ON, 'insertText');
    expect(again()).toBe(false);
    input(OLD, 'historyUndo');
    press(field, 'Escape');
    expect(again()).toBe(false);
    input(NEW, 'insertText');
    input(OLD, 'historyUndo');
    leave(field);
    flushSync();
    expect(again()).toBe(false);
  });

  it('reports a text on Enter and shows what the owner takes over', async () => {
    const { field, owner } = setup();
    owner.answer = takesOver(owner);
    type(field, NEW);
    press(field, 'Enter');
    await settle();
    expect(reported).toEqual([NEW]);
    expect(field.value).toBe(NEW);
  });

  it('reports a text when the field is left', async () => {
    const { field, owner } = setup();
    owner.answer = takesOver(owner);
    type(field, NEW);
    leave(field);
    await settle();
    expect(reported).toEqual([NEW]);
    expect(field.value).toBe(NEW);
  });

  it('reports a text once when Enter is followed by leaving the field', async () => {
    const { field, owner } = setup();
    owner.answer = takesOver(owner);
    type(field, NEW);
    press(field, 'Enter');
    leave(field);
    await settle();
    leave(field);
    await settle();
    expect(reported).toEqual([NEW]);
  });

  it('brings the value back on Escape without reporting', async () => {
    const { field } = setup();
    type(field, NEW);
    press(field, 'Escape');
    leave(field);
    await settle();
    expect(reported).toEqual([]);
    expect(field.value).toBe(OLD);
  });

  it('reports nothing when nothing was changed', async () => {
    const { field } = setup();
    leave(field);
    type(field, OLD);
    press(field, 'Enter');
    await settle();
    expect(reported).toEqual([]);
    expect(field.value).toBe(OLD);
  });

  it('reports an empty field as an empty text', async () => {
    const { field, owner } = setup();
    owner.answer = takesOver(owner);
    type(field, '');
    press(field, 'Enter');
    await settle();
    expect(reported).toEqual(['']);
    expect(field.value).toBe('');
  });

  it('shows the old value when the owner refuses the text', async () => {
    const { field } = setup();
    type(field, NEW);
    press(field, 'Enter');
    await settle();
    expect(reported).toEqual([NEW]);
    expect(field.value).toBe(OLD);
  });

  it('shows the old value when the report fails', async () => {
    const { field, owner } = setup();
    owner.answer = () => Promise.reject(new Error('the core could not be asked'));
    type(field, NEW);
    press(field, 'Enter');
    await settle();
    expect(field.value).toBe(OLD);
  });

  it('shows a value the owner sets while nothing is typed', () => {
    const { field, owner } = setup();
    owner.value = NEW;
    flushSync();
    expect(field.value).toBe(NEW);
  });

  it('keeps what is typed when the owner sets a value meanwhile', () => {
    const { field, owner } = setup();
    type(field, ON);
    owner.value = NEW;
    flushSync();
    expect(field.value).toBe(ON);
  });

  it('keeps what is typed on while a report is answered', async () => {
    const { field, owner } = setup();
    const answer = held();
    owner.answer = () => {
      owner.value = NEW;
      return answer.answer();
    };
    type(field, NEW);
    press(field, 'Enter');
    type(field, ON);
    answer.arrive();
    await settle();
    expect(reported).toEqual([NEW]);
    expect(field.value).toBe(ON);
  });

  it('reports a text typed on after Enter as well', async () => {
    const { field, owner } = setup();
    const first = held();
    owner.answer = (text) => {
      owner.value = text;
      return text === NEW ? first.answer() : Promise.resolve(true);
    };
    type(field, NEW);
    press(field, 'Enter');
    type(field, ON);
    press(field, 'Enter');
    first.arrive();
    await settle();
    expect(reported).toEqual([NEW, ON]);
    expect(field.value).toBe(ON);
  });

  it('takes no input while disabled', () => {
    const { field, owner } = setup();
    owner.disabled = true;
    flushSync();
    expect(field.disabled).toBe(true);
    expect(field.value).toBe(OLD);
  });
});

// A field that shows its value in another form than the owner holds it, and
// reads what is typed back into that form, as a field of an amount does:
//
// | User                                   | Reported           | Refused       | Shown at the end   |
// | -------------------------------------- | ------------------ | ------------- | ------------------ |
// | nothing                                | nothing            | nothing       | the shown form     |
// | types the shown form again, Enter      | nothing            | nothing       | the shown form     |
// | types a readable text, Enter           | the value read     | nothing       | what the owner holds, shown |
// | types an unreadable text, Enter        | nothing            | the reason    | the typed text, to be corrected |
// | Escape, or the shown value typed again | given up           | nothing       | the shown form     |
describe('TextField with a shown form', () => {
  const SHOWN_OLD = '1.234,50';
  const NEW_VALUE = '99.5';

  function setupShown(): { field: HTMLInputElement; refused: string[]; owner: Owner } {
    const refused: string[] = [];
    const owner: Owner = $state({
      value: '1234.50',
      disabled: false,
      required: false,
      answer: () => Promise.resolve(false),
    });
    component = mount(TextField, {
      target,
      props: {
        // The menu names its entries by their keys.
        say: String,
        label: 'Amount',
        get value() {
          return owner.value;
        },
        show: (value: string) => (value === '1234.50' ? SHOWN_OLD : value.replace('.', ',')),
        read: (typed: string) =>
          /^\d+,\d+$/.test(typed) ? { value: typed.replace(',', '.') } : { refused: 'unreadable' },
        // `mount` does not carry the type parameter of the reason.
        onrefuse: (reason: unknown) => {
          refused.push(String(reason));
        },
        oncommit: (value: string) => {
          reported.push(value);
          owner.value = value;
          return Promise.resolve(true);
        },
      },
    });
    flushSync();
    const field = target.querySelector('input');
    if (field === null) {
      throw new Error('the field was not drawn');
    }
    return { field, refused, owner };
  }

  it('shows the value in its shown form', () => {
    const { field } = setupShown();
    expect(field.value).toBe(SHOWN_OLD);
  });

  it('reports nothing when the shown form is typed again', async () => {
    const { field } = setupShown();
    type(field, SHOWN_OLD);
    press(field, 'Enter');
    await settle();
    expect(reported).toEqual([]);
  });

  it('reports the value it reads and shows what the owner holds', async () => {
    const { field } = setupShown();
    type(field, '99,5');
    press(field, 'Enter');
    await settle();
    expect(reported).toEqual([NEW_VALUE]);
    expect(field.value).toBe('99,5');
  });

  it('refuses what it cannot read and keeps the typed text', async () => {
    const { field, refused } = setupShown();
    type(field, '99.5x');
    press(field, 'Enter');
    await settle();
    expect(reported).toEqual([]);
    expect(refused).toEqual(['unreadable']);
    expect(field.value).toBe('99.5x');
  });
});

describe('TextField when what was typed is given up', () => {
  it('reports Escape, and the shown value typed again, as given up, and which of them', async () => {
    const reverted: string[] = [];
    component = mount(TextField, {
      target,
      props: {
        // The menu names its entries by their keys.
        say: String,
        label: 'Amount',
        value: OLD,
        onrevert: (how: string) => {
          reverted.push(how);
        },
        oncommit: () => Promise.resolve(false),
      },
    });
    flushSync();
    const field = target.querySelector('input');
    if (field === null) {
      throw new Error('the field was not drawn');
    }

    type(field, NEW);
    press(field, 'Escape');
    type(field, NEW);
    type(field, OLD);
    press(field, 'Enter');
    await settle();

    expect(reverted).toEqual(['escape', 'unchanged']);
  });
});
