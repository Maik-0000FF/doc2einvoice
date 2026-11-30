// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What the table reports of the row pointed at and the row holding the focus.
//
// | What the user does                         | Reported                       |
// | ------------------------------------------ | ------------------------------ |
// | points at a row                            | that row                       |
// | leaves the rows                            | no row                         |
// | moves the focus into a row                 | that row                       |
// | moves the focus between fields of one row  | nothing                        |
// | moves the focus into another row           | that row, nothing between      |
// | moves the focus out of the rows            | no row, and where it went      |
// | clicks where nothing takes the focus       | no row, once the focus settled |
// | switches to another window and back        | nothing                        |

import { createRawSnippet, flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import Table from './Table.svelte';

// The table holds any rows; these name themselves.
const ROWS: readonly object[] = [{ name: 'first' }, { name: 'second' }];

// Each cell holds a field, so that the focus can move within a row.
const field = createRawSnippet((row: () => object) => ({
  render: () => `<input aria-label="${nameOf(row())}" />`,
}));

let target: HTMLElement;
let outside: HTMLButtonElement;
let component: ReturnType<typeof mount> | undefined;
let reported: string[];
// Where the focus went, each time no row was reported.
let movedTo: (Element | null)[];

function nameOf(row: object | undefined): string {
  return row !== undefined && 'name' in row ? String(row.name) : 'none';
}

beforeEach(() => {
  reported = [];
  movedTo = [];
  target = document.createElement('div');
  outside = document.createElement('button');
  document.body.append(target, outside);
  component = mount(Table, {
    target,
    props: {
      columns: [
        { heading: 'Name', cell: field },
        { heading: 'Value', cell: field },
      ],
      rows: ROWS,
      key: (row: object) => nameOf(row),
      onpoint: (row: object | undefined) => {
        reported.push(`point ${nameOf(row)}`);
      },
      onfocusrow: (row: object | undefined, to: Element | null) => {
        reported.push(`focus ${nameOf(row)}`);
        if (row === undefined) {
          movedTo.push(to);
        }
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
  outside.remove();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

function fields(): HTMLInputElement[] {
  return [...target.querySelectorAll('input')];
}

function rows(): HTMLElement[] {
  return [...target.querySelectorAll<HTMLElement>('tbody tr')];
}

function body(): HTMLElement {
  const found = target.querySelector('tbody');
  if (found === null) {
    throw new Error('the rows were not drawn');
  }
  return found;
}

describe('Table', () => {
  it('reports the row pointed at, and none once the pointer leaves the rows', () => {
    rows()[1]?.dispatchEvent(new PointerEvent('pointerenter'));
    body().dispatchEvent(new PointerEvent('pointerleave'));
    expect(reported).toEqual(['point second', 'point none']);
  });

  it('reports the row the focus moves into, and nothing while it stays within it', () => {
    const [first, besideFirst, second] = fields();
    first?.focus();
    besideFirst?.focus();
    second?.focus();
    outside.focus();
    expect(reported).toEqual(['focus first', 'focus second', 'focus none']);
  });

  it('names where the focus went when it leaves the rows', () => {
    fields()[0]?.focus();
    outside.focus();
    expect(movedTo).toEqual([outside]);
  });

  it('leaves the rows on a click where nothing takes the focus, once it settled', () => {
    vi.useFakeTimers();
    vi.spyOn(document, 'hasFocus').mockReturnValue(true);
    fields()[0]?.focus();
    fields()[0]?.blur();
    expect(reported).toEqual(['focus first']);
    vi.runAllTimers();
    expect(reported).toEqual(['focus first', 'focus none']);
    expect(movedTo).toEqual([null]);
  });

  it('keeps the row through a switch to another window and back', () => {
    vi.useFakeTimers();
    const windowFocused = vi.spyOn(document, 'hasFocus').mockReturnValue(false);
    const [first] = fields();
    first?.focus();
    first?.blur();
    vi.runAllTimers();
    windowFocused.mockReturnValue(true);
    first?.focus();
    expect(reported).toEqual(['focus first']);
  });
});
