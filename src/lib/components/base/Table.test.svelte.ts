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
// | moves the focus out of the rows            | no row                         |

import { createRawSnippet, flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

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

function nameOf(row: object | undefined): string {
  return row !== undefined && 'name' in row ? String(row.name) : 'none';
}

beforeEach(() => {
  reported = [];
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
      onfocusrow: (row: object | undefined) => {
        reported.push(`focus ${nameOf(row)}`);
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
});
