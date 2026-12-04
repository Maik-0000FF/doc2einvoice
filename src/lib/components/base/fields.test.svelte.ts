// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The tables of fields.ts, row by row, on fields as Field.svelte marks them.

import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import { fieldPosition, focusFieldAt, focusMarkedField } from './fields.ts';

let pane: HTMLElement;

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
  pane = document.createElement('div');
  document.body.append(pane);
  field('1');
  field('27 4.0');
  field('153 25.1');
});

afterEach(() => {
  pane.remove();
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
  it('focuses the control of the field with the mark', () => {
    expect(focusMarkedField(pane, '27 4.0')).toBe(true);
    expect(focused()).toBe('27 4.0');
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
