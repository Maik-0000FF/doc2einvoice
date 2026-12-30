// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The tables of fields.ts, row by row, on fields as Field.svelte marks them.

import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import {
  FIELD_VALUE_ATTRIBUTE,
  holdsLineBreak,
  isTextInput,
  keepsUndo,
  withLineBreaks,
  RETYPING_ATTRIBUTE,
  TYPING_ATTRIBUTE,
  fieldPosition,
  focusFieldAt,
  focusMarkedField,
  nextFieldOf,
} from './fields.ts';

let pane: HTMLElement;
// The fields brought into view, by their marks; and how the elements did so
// before the test, given back after it: the test environment draws nothing.
let scrolled: string[];
let scrollBefore: PropertyDescriptor | undefined;

/** A field with the mark, with a control unless told otherwise. */
function field(mark: string, control = true): void {
  const element = document.createElement('div');
  element.dataset['field'] = mark;
  if (control) {
    element.append(document.createElement('input'));
  }
  pane.append(element);
}

const focused = (): string | undefined =>
  document.activeElement?.closest<HTMLElement>('[data-field]')?.dataset['field'];

beforeEach(() => {
  scrolled = [];
  scrollBefore = Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'scrollIntoView');
  HTMLElement.prototype.scrollIntoView = function (this: HTMLElement): void {
    scrolled.push(this.dataset['field'] ?? this.tagName.toLowerCase());
  };
  pane = document.createElement('div');
  document.body.append(pane);
  field('1');
  field('27 4.0');
  field('153 25.1');
});

afterEach(() => {
  pane.remove();
  if (scrollBefore === undefined) {
    Reflect.deleteProperty(HTMLElement.prototype, 'scrollIntoView');
  } else {
    Object.defineProperty(HTMLElement.prototype, 'scrollIntoView', scrollBefore);
  }
});

describe('fieldPosition', () => {
  it('counts the fields from zero, and finds none by a mark no field has', () => {
    expect(fieldPosition(pane, '1')).toBe(0);
    expect(fieldPosition(pane, '153 25.1')).toBe(2);
    expect(fieldPosition(pane, '9')).toBe(-1);
    expect(fieldPosition(undefined, '1')).toBe(-1);
  });
});

describe('focusMarkedField', () => {
  it('focuses the control of the field with the mark, and brings the field and it into view', () => {
    expect(focusMarkedField(pane, '27 4.0')).toBe(true);
    expect(focused()).toBe('27 4.0');
    // The control after the field, so that a field higher than the form
    // still shows it.
    expect(scrolled).toEqual(['27 4.0', 'input']);
  });

  it('does nothing where no field has the mark, or there is no element', () => {
    expect(focusMarkedField(pane, '9')).toBe(false);
    expect(focusMarkedField(undefined, '1')).toBe(false);
    expect(focused()).toBeUndefined();
  });

  it('does nothing for a field without a control', () => {
    field('5', false);

    expect(focusMarkedField(pane, '5')).toBe(false);
  });
});

describe('focusFieldAt', () => {
  it('focuses the field at a position', () => {
    expect(focusFieldAt(pane, 1)).toBe(true);
    expect(focused()).toBe('27 4.0');
  });

  it('focuses the last field where the position lies beyond it', () => {
    expect(focusFieldAt(pane, 7)).toBe(true);
    expect(focused()).toBe('153 25.1');
  });

  it('does nothing for a negative position, or where there is no field', () => {
    expect(focusFieldAt(pane, -1)).toBe(false);
    pane.replaceChildren();
    expect(focusFieldAt(pane, 0)).toBe(false);
    expect(focusFieldAt(undefined, 0)).toBe(false);
  });
});

/** Where the focus goes on to from a field, the fields drawn being all there are. */
function nextOf(mark: string, within: Element | undefined): () => boolean {
  const marks = [...(within?.querySelectorAll<HTMLElement>('[data-field]') ?? [])];
  return nextFieldOf(
    within,
    marks.map((each) => each.dataset['field'] ?? ''),
    mark,
    () => undefined,
  );
}

// The table of nextFieldOf (fields.ts), row by row.
describe('nextFieldOf', () => {
  const remove = (mark: string): void => {
    pane.querySelector(`[data-field="${mark}"]`)?.remove();
  };

  it('moves to the field after the one named', () => {
    expect(nextOf('1', pane)()).toBe(true);
    expect(focused()).toBe('27 4.0');
  });

  it('passes over a field named after it that went or is disabled', () => {
    const moveOn = nextOf('1', pane);
    remove('27 4.0');
    expect(moveOn()).toBe(true);
    expect(focused()).toBe('153 25.1');

    field('9');
    const disabled = pane.querySelector<HTMLInputElement>('[data-field="9"] input');
    if (disabled !== null) {
      disabled.disabled = true;
    }
    field('10');
    expect(nextOf('153 25.1', pane)()).toBe(true);
    expect(focused()).toBe('10');
  });

  it('has a field drawn that is not, and passes over one that stays undrawn', () => {
    const asked: string[] = [];
    const moveOn = nextFieldOf(pane, ['1', 'gone', 'closed', '153 25.1'], '1', (mark) => {
      asked.push(mark);
      if (mark === 'closed') {
        field(mark);
      }
    });
    expect(moveOn()).toBe(true);
    expect(focused()).toBe('closed');
    expect(asked).toEqual(['gone', 'closed']);
  });

  it('moves nowhere from the last field, nor where none named is left', () => {
    expect(nextOf('153 25.1', pane)()).toBe(false);
    const moveOn = nextOf('27 4.0', pane);
    remove('153 25.1');
    expect(moveOn()).toBe(false);
  });

  it('moves nowhere from a field not in the form', () => {
    expect(nextOf('9', pane)()).toBe(false);
    expect(nextOf('1', undefined)()).toBe(false);
  });
});

// The table of keepsUndo (fields.ts), row by row.
describe('keepsUndo', () => {
  function element(tag: string, attributes: Readonly<Record<string, string>> = {}): HTMLElement {
    const made = document.createElement(tag);
    for (const [name, value] of Object.entries(attributes)) {
      made.setAttribute(name, value);
    }
    return made;
  }
  const value = { type: 'text', [FIELD_VALUE_ATTRIBUTE]: '' };

  it.each([
    ['a value typed in', element('input', { ...value, [TYPING_ATTRIBUTE]: '' }), true, true],
    [
      'typing all taken back',
      element('input', { ...value, [RETYPING_ATTRIBUTE]: '' }),
      false,
      true,
    ],
    ['a value as it is shown', element('input', value), false, false],
    ['a search', element('input', { type: 'search' }), true, true],
    ['another text field', element('input', { type: 'text' }), true, true],
    ['a button', element('button'), false, false],
    ['nothing', null, false, false],
  ] as const)('%s', (_case, focused, undoes, redoes) => {
    expect(keepsUndo(focused, 'undo')).toBe(undoes);
    expect(keepsUndo(focused, 'redo')).toBe(redoes);
  });
});

describe('isTextInput', () => {
  it.each([
    ['a field of one line', 'input', { type: 'text' }, true],
    ['a search', 'input', { type: 'search' }, true],
    ['a field of several lines', 'textarea', {}, true],
    ['a checkbox', 'input', { type: 'checkbox' }, false],
    ['a button', 'button', {}, false],
  ])('%s', (_case, name, attributes, typed) => {
    const element = document.createElement(name);
    for (const [attribute, value] of Object.entries(attributes)) {
      element.setAttribute(attribute, value);
    }
    expect(isTextInput(element)).toBe(typed);
  });

  it('nothing, or the document', () => {
    expect(isTextInput(null)).toBe(false);
    expect(isTextInput(document)).toBe(false);
  });
});

describe('the line breaks of a text', () => {
  it.each([
    ['a\nb', true, 'a|b'],
    ['a\r\nb', true, 'a|b'],
    ['a\rb', true, 'a|b'],
    ['a\n\r\n\rb', true, 'a|||b'],
    ['a b', false, 'a b'],
    ['', false, ''],
  ])('%j', (text, holds, written) => {
    expect(holdsLineBreak(text)).toBe(holds);
    expect(withLineBreaks(text, '|')).toBe(written);
  });
});

// A field with another control before that of its value, as the choice of
// a scheme stands before an identifier.
describe('a field with a control before its value', () => {
  function schemed(mark: string): { choice: HTMLSelectElement; value: HTMLInputElement } {
    const element = document.createElement('div');
    element.dataset['field'] = mark;
    const choice = document.createElement('select');
    const value = document.createElement('input');
    value.setAttribute(FIELD_VALUE_ATTRIBUTE, '');
    element.append(choice, value);
    pane.append(element);
    return { choice, value };
  }

  it('takes the focus in its value, not in the control before it', () => {
    const { value } = schemed('49');
    expect(focusMarkedField(pane, '49')).toBe(true);
    expect(document.activeElement).toBe(value);
  });

  it('is moved to by its value, and passed over where its value is disabled', () => {
    const { choice, value } = schemed('49');
    field('50');
    expect(nextOf('153 25.1', pane)()).toBe(true);
    expect(document.activeElement).toBe(value);

    value.disabled = true;
    choice.disabled = false;
    expect(nextOf('153 25.1', pane)()).toBe(true);
    expect(focused()).toBe('50');
  });
});
