// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The view of an XML in a real engine, row by row of its table
// (XmlView.svelte): what is in the page, where it scrolls to, and what a
// selection means in the document.

import { createRawSnippet, flushSync, mount, tick, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { page, userEvent } from 'vitest/browser';

import { i18n } from '#lib/i18n/i18n.svelte.ts';
import type { XmlHits } from '#lib/ipc/bindings/XmlHits.ts';
import type { XmlLineView } from '#lib/ipc/bindings/XmlLineView.ts';
import type { XmlPosition } from '#lib/ipc/bindings/XmlPosition.ts';

import XmlView from './XmlView.svelte';

const GROUPS = 20_000;
/** The lines of an invoice of many lines: each an element with one in it. */
const LINES: readonly XmlLineView[] = [
  line('open', 0, GROUPS * 3 + 1, '<Invoice>'),
  ...Array.from({ length: GROUPS }, (_, group): XmlLineView[] => {
    const at = 1 + group * 3;
    return [
      line('open', 1, at + 2, '<Line>'),
      line('whole', 2, at + 1, '<ID>', String(group), '</ID>'),
      line('close', 1, at + 2, '', '', '</Line>'),
    ];
  }).flat(),
  line('close', 0, GROUPS * 3 + 1, '', '', '</Invoice>'),
];
const LAST = LINES.length - 1;
const LONG = 'abcdefghij'.repeat(100);
const WIDTH = 500;
const HEIGHT = 400;

function line(
  kind: XmlLineView['kind'],
  depth: number,
  end: number,
  head: string,
  value = '',
  tail = '',
  valueLength = value.length,
): XmlLineView {
  return { kind, depth, end, head, headLength: head.length, value, valueLength, tail };
}

let target: HTMLElement;
let component:
  { reveal: (line: number) => Promise<void>; openSearch: () => Promise<void> } | undefined;
let copied: [XmlPosition, XmlPosition][];
let left: number;
let hits: XmlHits;

const tree = (): HTMLElement => {
  const found = target.querySelector<HTMLElement>('[role="tree"]');
  if (found === null) {
    throw new Error('no view');
  }
  return found;
};
const rows = (): HTMLElement[] => [...target.querySelectorAll<HTMLElement>('[role="treeitem"]')];
const rowOf = (text: string): HTMLElement => {
  const found = rows().find((row) => row.textContent.trim() === text);
  if (found === undefined) {
    throw new Error(`no row ${text}`);
  }
  return found;
};
const inSight = (row: HTMLElement): boolean => {
  const box = row.getBoundingClientRect();
  const view = tree().getBoundingClientRect();
  return box.top >= view.top && box.bottom <= view.bottom;
};
async function settled(): Promise<void> {
  for (let frame = 0; frame < 3; frame += 1) {
    await new Promise((resolve) => requestAnimationFrame(resolve));
  }
  await tick();
  flushSync();
}
const command = (key: string): Promise<void> => userEvent.keyboard(`{Control>}${key}{/Control}`);

async function show(lines: readonly XmlLineView[]): Promise<void> {
  component = mount(XmlView, {
    target,
    props: {
      lines,
      value: () => Promise.resolve(LONG),
      search: () => Promise.resolve(hits),
      copy: (from: XmlPosition, to: XmlPosition) => {
        copied.push([from, to]);
        return Promise.resolve(true);
      },
      say: i18n.t.bind(i18n),
      head: createRawSnippet(() => ({ render: () => '<div>XML</div>' })),
      onback: () => {
        left += 1;
      },
    },
  });
  await settled();
}

beforeEach(async () => {
  await page.viewport(WIDTH, HEIGHT);
  target = document.createElement('div');
  target.style.height = `${String(HEIGHT)}px`;
  document.body.append(target);
  copied = [];
  left = 0;
  hits = { count: 0, hits: [] };
});

afterEach(() => {
  if (component !== undefined) {
    void unmount(component);
    component = undefined;
  }
  target.remove();
  window.getSelection()?.removeAllRanges();
});

describe('an XML of many lines', () => {
  it('has only the rows around those in sight in the page, wherever it is scrolled to', async () => {
    await show(LINES);
    expect(rows().length).toBeLessThan(100);
    expect(tree().scrollHeight).toBeGreaterThan(LINES.length * 15);
    tree().scrollTop = tree().scrollHeight;
    await settled();
    expect(rows().length).toBeLessThan(100);
    expect(inSight(rowOf('</Invoice>'))).toBe(true);
  });

  it('leads to a line far away, also into a folded element', async () => {
    await show(LINES);
    tree().focus();
    // The outermost element folded: one row is left.
    await userEvent.keyboard('{ArrowLeft}');
    await settled();
    expect(rows()).toHaveLength(1);
    await component?.reveal(1 + 15_000 * 3 + 1);
    await settled();
    const row = rowOf('<ID>15000</ID>');
    expect(inSight(row)).toBe(true);
    expect(row.getAttribute('aria-selected')).toBe('true');
    expect(tree().getAttribute('aria-activedescendant')).toBe(row.id);
    expect(document.activeElement).toBe(tree());
  });

  it('moves by the keys, folds and unfolds, and goes back by Escape', async () => {
    await show(LINES);
    tree().focus();
    await userEvent.keyboard('{ArrowDown}{Enter}');
    await settled();
    expect(rowOf('<Line>…</Line>').getAttribute('aria-expanded')).toBe('false');
    await userEvent.keyboard('{ArrowRight}{ArrowDown}');
    await settled();
    expect(rowOf('<ID>0</ID>').getAttribute('aria-selected')).toBe('true');
    await userEvent.keyboard('{End}');
    await settled();
    expect(inSight(rowOf('</Invoice>'))).toBe(true);
    await userEvent.keyboard('{Escape}');
    expect(left).toBe(1);
  });

  it('copies all of a selection whose beginning is scrolled far away', async () => {
    await show(LINES);
    const first = rowOf('<ID>0</ID>').querySelectorAll('[data-from]')[3]?.firstChild;
    const selection = window.getSelection();
    if (first === null || first === undefined || selection === null) {
      throw new Error('nothing to select');
    }
    selection.setBaseAndExtent(first, 0, first, 1);
    await settled();
    tree().scrollTop = 200_000;
    await settled();
    // The row it began on is still there, so the engine keeps the selection.
    expect(first.isConnected).toBe(true);
    const far = rows().at(-3);
    const end = far?.querySelector('[data-from]')?.firstChild;
    if (end === null || end === undefined) {
      throw new Error('no row to end on');
    }
    selection.extend(end, 0);
    await settled();
    tree().focus();
    tree().dispatchEvent(new ClipboardEvent('copy', { bubbles: true, cancelable: true }));
    expect(copied).toEqual([
      [
        { line: 2, offset: 4 },
        { line: Number(end.parentElement?.dataset['line']), offset: 0 },
      ],
    ]);
  });

  it('selects all of it, though most of it is not in the page', async () => {
    await show(LINES);
    tree().focus();
    await command('a');
    await settled();
    tree().dispatchEvent(new ClipboardEvent('copy', { bubbles: true, cancelable: true }));
    expect(copied).toEqual([
      [
        { line: 0, offset: 0 },
        { line: LAST, offset: '</Invoice>'.length },
      ],
    ]);
  });

  it('finds a text far away and marks it', async () => {
    const line = 1 + 9_000 * 3 + 1;
    hits = { count: 1, hits: [{ line, from: 4, to: 8 }] };
    await show(LINES);
    tree().focus();
    await command('f');
    await settled();
    await userEvent.keyboard('9000');
    await settled();
    expect(inSight(rowOf('<ID>9000</ID>'))).toBe(true);
    expect(target.querySelector('[data-found="now"]')?.textContent).toBe('9000');
    expect(target.textContent).toContain(i18n.t('draft.pdf.foundAt', { at: 1, count: 1 }));
    // The field keeps the focus: the text can be typed on.
    expect(document.activeElement?.tagName).toBe('INPUT');
  });
});

describe('a long value', () => {
  const SHORT = LONG.slice(0, 200);
  const lines = [
    line('open', 0, 2, '<a>'),
    line('whole', 1, 1, '<File>', SHORT, '</File>', LONG.length),
    line('close', 0, 2, '', '', '</a>'),
  ];

  it('is shown by its beginning, and whole in rows that fit once asked for', async () => {
    await show(lines);
    expect(rows()).toHaveLength(3);
    target.querySelector<HTMLButtonElement>('[data-gap="long"]')?.click();
    await settled();
    const shown = rows().map((row) => row.textContent.trim());
    expect(shown.slice(2, -2).join('')).toBe(LONG);
    expect(shown.at(-2)).toBe('</File>');
  });

  it('opens for a hit in the part left out, which comes into sight across as well', async () => {
    hits = { count: 1, hits: [{ line: 1, from: 6 + 705, to: 6 + 710 }] };
    await show(lines);
    await component?.openSearch();
    await userEvent.keyboard('fghij');
    await settled();
    const mark = target.querySelector('[data-found="now"]');
    expect(mark?.textContent).toBe('fghij');
    const box = mark?.getBoundingClientRect();
    expect(box?.right).toBeLessThanOrEqual(tree().getBoundingClientRect().right);
    expect(box?.left).toBeGreaterThanOrEqual(tree().getBoundingClientRect().left);
  });
});

it('draws every row at its place, no letters over those of the next', async () => {
  await show(LINES);
  const boxes = rows().map((row) => row.getBoundingClientRect());
  for (const [at, box] of boxes.entries()) {
    const next = boxes[at + 1];
    if (next !== undefined) {
      expect(next.top).toBeCloseTo(box.bottom, 1);
    }
  }
  for (const row of rows()) {
    const fold = row.querySelector('button')?.getBoundingClientRect();
    const text = row.querySelector('[data-from]')?.getBoundingClientRect();
    for (const button of row.querySelectorAll('button')) {
      const style = getComputedStyle(button);
      expect([style.borderTopWidth, style.backgroundColor]).toEqual(['0px', 'rgba(0, 0, 0, 0)']);
    }
    if (fold !== undefined && text !== undefined) {
      expect(fold.right).toBeLessThanOrEqual(text.left + 1);
      expect(fold.left).toBeGreaterThanOrEqual(tree().getBoundingClientRect().left);
    }
  }
});
