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

import { SEARCH_PAUSE_MS } from './xml-view.ts';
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
/** How the searches are answered, where not at once with `hits`. */
let answer: ((asked: string) => Promise<XmlHits>) | undefined;
/** What the search was asked for, in order. */
let searched: string[];
let copies: boolean;
/** The tag shown whole, where one is cut. */
let wholeTag: string | null;
/** The value given where one is asked for whole. */
let whole: string;
/** Settles when the value asked for is given. */
let given: Promise<unknown>;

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
/** Waits until the typing paused and what was searched for is answered. */
async function searchedFor(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, SEARCH_PAUSE_MS));
  await settled();
}
const copyNow = (): boolean =>
  tree().dispatchEvent(new ClipboardEvent('copy', { bubbles: true, cancelable: true }));
const command = (key: string): Promise<void> => userEvent.keyboard(`{Control>}${key}{/Control}`);

async function show(lines: readonly XmlLineView[]): Promise<void> {
  component = mount(XmlView, {
    target,
    props: {
      lines,
      value: () => given.then(() => whole),
      tag: () => Promise.resolve(wholeTag),
      search: (asked: string) => {
        searched.push(asked);
        return answer?.(asked) ?? Promise.resolve(hits);
      },
      copy: (from: XmlPosition, to: XmlPosition) => {
        copied.push([from, to]);
        return Promise.resolve(copies);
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
  answer = undefined;
  searched = [];
  copies = true;
  wholeTag = null;
  whole = LONG;
  given = Promise.resolve();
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
    // Nothing is said before it was searched.
    expect(target.textContent).not.toContain(i18n.t('draft.pdf.foundNone'));
    await searchedFor();
    // The document is searched once the typing pauses, not for each letter.
    expect(searched).toEqual(['9000']);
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
    await searchedFor();
    const mark = target.querySelector('[data-found="now"]');
    expect(mark?.textContent).toBe('fghij');
    const box = mark?.getBoundingClientRect();
    expect(box?.right).toBeLessThanOrEqual(tree().getBoundingClientRect().right);
    expect(box?.left).toBeGreaterThanOrEqual(tree().getBoundingClientRect().left);
  });
});

describe('a search', () => {
  const at = (group: number): XmlHits['hits'][number] => ({
    line: 1 + group * 3 + 1,
    from: 4,
    to: 5,
  });

  it('says that there are more places than it leads to', async () => {
    hits = { count: 9000, hits: [at(1), at(2)] };
    await show(LINES);
    await component?.openSearch();
    await userEvent.keyboard('1');
    await searchedFor();
    expect(target.textContent).toContain(i18n.t('draft.pdf.foundAt', { at: 1, count: '2+' }));
  });

  it('keeps what a newer search found when an older one fails', async () => {
    let fail: (reason: Error) => void = () => undefined;
    answer = (asked) =>
      asked === '1'
        ? new Promise((_, reject) => {
            fail = reject;
          })
        : Promise.resolve({ count: 1, hits: [at(12)] });
    await show(LINES);
    await component?.openSearch();
    await userEvent.keyboard('1');
    await searchedFor();
    await userEvent.keyboard('2');
    await searchedFor();
    fail(new Error('late'));
    await settled();
    expect(target.textContent).toContain(i18n.t('draft.pdf.foundAt', { at: 1, count: 1 }));
  });

  it('says that it failed, not that nothing was found', async () => {
    answer = () => Promise.reject(new Error('gone'));
    await show(LINES);
    await component?.openSearch();
    await userEvent.keyboard('1');
    await searchedFor();
    expect(target.textContent).toContain(i18n.t('xml.searchFailed'));
    expect(target.textContent).not.toContain(i18n.t('draft.pdf.foundNone'));
  });

  it('stays at the hit stepped to last, though one before it opens later', async () => {
    const long = [
      line('open', 0, 2, '<a>'),
      line('whole', 1, 1, '<File>', LONG.slice(0, 200), '</File>', LONG.length),
      line('close', 0, 2, '', '', '</a>'),
    ];
    let give: (value: unknown) => void = () => undefined;
    given = new Promise((resolve) => {
      give = resolve;
    });
    hits = {
      count: 2,
      hits: [
        { line: 1, from: 700, to: 705 },
        { line: 2, from: 2, to: 3 },
      ],
    };
    await show(long);
    await component?.openSearch();
    await userEvent.keyboard('a');
    await searchedFor();
    await userEvent.keyboard('{Enter}');
    await settled();
    give(undefined);
    await settled();
    expect(rowOf('</a>').getAttribute('aria-selected')).toBe('true');
  });

  it('opens a tag that is cut for a hit in it, and by a press on "…"', async () => {
    const full = `<a ${Array.from({ length: 30 }, (_, part) => `name${String(part)}="value"`).join(' ')}>`;
    wholeTag = full;
    const cut = [
      { ...line('open', 0, 2, full.slice(0, 200)), headLength: full.length },
      line('whole', 1, 1, '<b>', '1', '</b>'),
      line('close', 0, 2, '', '', '</a>'),
    ];
    const from = full.indexOf('name29');
    hits = { count: 1, hits: [{ line: 0, from, to: from + 6 }] };
    await show(cut);
    expect(rows()).toHaveLength(3);
    target.querySelector<HTMLButtonElement>('[data-gap="cut"]')?.click();
    await settled();
    expect(rows().length).toBeGreaterThan(3);
    expect(document.activeElement).toBe(tree());
    // Folded, the tag is cut again; the search opens it by itself.
    await userEvent.keyboard('{ArrowLeft}');
    await settled();
    expect(rows()).toHaveLength(1);
    await component?.openSearch();
    await userEvent.keyboard('name29');
    await searchedFor();
    const mark = target.querySelector('[data-found="now"]');
    expect(mark?.textContent).toBe('name29');
  });
});

describe('the focus', () => {
  it('is on the view after a press on a mark, also once that mark is far away', async () => {
    await show(LINES);
    rowOf('<Line>').querySelector<HTMLButtonElement>('.control-xml-fold')?.click();
    await settled();
    expect(document.activeElement).toBe(tree());
    await userEvent.keyboard('{End}');
    await settled();
    expect(document.activeElement).toBe(tree());
    expect(rowOf('</Invoice>').getAttribute('aria-selected')).toBe('true');
  });

  it('is on the view after "…", which goes with the press', async () => {
    await show(LINES);
    tree().focus();
    await userEvent.keyboard('{ArrowDown}{ArrowLeft}');
    await settled();
    target.querySelector<HTMLButtonElement>('[data-gap="folded"]')?.click();
    await settled();
    expect(document.activeElement).toBe(tree());
  });
});

it('keeps the row a selection ends on, at the very end of a part of a value', async () => {
  const lines = [
    ...LINES.slice(0, 1),
    line('whole', 1, 1, '<File>', LONG.slice(0, 200), '</File>', LONG.length),
    ...Array.from({ length: 2000 }, (_, at) => line('whole', 1, at + 2, '<Part/>')),
    line('close', 0, 2002, '', '', '</Invoice>'),
  ];
  await show(lines);
  target.querySelector<HTMLButtonElement>('[data-gap="long"]')?.click();
  await settled();
  const part = rows()[2]?.querySelector('[data-from]')?.firstChild;
  if (part === null || part === undefined) {
    throw new Error('no part');
  }
  const length = part.textContent?.length ?? 0;
  window.getSelection()?.setBaseAndExtent(part, 0, part, length);
  await settled();
  tree().scrollTop = tree().scrollHeight;
  await settled();
  expect(part.isConnected).toBe(true);
  expect(window.getSelection()?.toString()).toHaveLength(length);
});

describe('what is copied', () => {
  it('is all of it after Select All, also a second time with all folded', async () => {
    await show(LINES);
    tree().focus();
    await userEvent.keyboard('{ArrowLeft}');
    await settled();
    for (let time = 0; time < 2; time += 1) {
      await command('a');
      await settled();
      copyNow();
      await settled();
    }
    expect(copied.map(([from, to]) => [from.line, to.line])).toEqual([
      [0, LAST],
      [0, LAST],
    ]);
  });

  it.each(['before', 'after'] as const)(
    'reaches to the edge where the selection ends %s the view',
    async (side) => {
      const beside = document.createElement('p');
      beside.textContent = 'the result';
      target[side](beside);
      await show(LINES);
      const from = rowOf('<ID>0</ID>').querySelectorAll('[data-from]')[3]?.firstChild;
      if (from === null || from === undefined || beside.firstChild === null) {
        throw new Error('nothing to select');
      }
      window.getSelection()?.setBaseAndExtent(from, 1, beside.firstChild, 3);
      await settled();
      // The engine tells the part of the page the selection begins in.
      document.body.dispatchEvent(new ClipboardEvent('copy', { bubbles: true, cancelable: true }));
      beside.remove();
      expect(copied.map(([one, other]) => [one, other.line])).toEqual([
        [{ line: 2, offset: 5 }, side === 'before' ? 0 : LAST],
      ]);
    },
  );
});

it('leaves a line clicked at hand while a hit is still read', async () => {
  let give: (value: unknown) => void = () => undefined;
  given = new Promise((resolve) => {
    give = resolve;
  });
  hits = { count: 1, hits: [{ line: 1, from: 503, to: 505 }] };
  await show([
    line('open', 0, 3, '<a>'),
    line('whole', 1, 1, '<b>', LONG.slice(0, 200), '</b>', LONG.length),
    line('whole', 1, 2, '<c>', 'x', '</c>'),
    line('close', 0, 3, '', '', '</a>'),
  ]);
  await component?.openSearch();
  await userEvent.keyboard('ab');
  await searchedFor();
  await userEvent.click(rowOf('<c>x</c>'));
  give(undefined);
  await settled();
  expect(rowOf('<c>x</c>').getAttribute('aria-selected')).toBe('true');
});

it('keeps the line at hand in sight when a key folds it', async () => {
  // Shown whole, the value fills far more rows than are in sight.
  given = Promise.resolve();
  const parts = Array.from({ length: 200 }, (_, at) => `${String(at)}\n`).join('');
  whole = parts;
  await show([
    line('open', 0, 61, '<a>'),
    line('whole', 1, 1, '<b>', '0', '</b>', parts.length),
    ...Array.from({ length: 59 }, (_, at) => line('whole', 1, at + 2, '<c>', String(at), '</c>')),
    line('close', 0, 61, '', '', '</a>'),
  ]);
  tree().focus();
  await userEvent.keyboard('{ArrowDown}{Enter}');
  await settled();
  tree().scrollTop = 3000;
  await settled();
  await userEvent.keyboard('{Enter}');
  await settled();
  const row = target.querySelector<HTMLElement>('[aria-selected="true"]');
  expect(row !== null && inSight(row)).toBe(true);
});

it('says that a text could not be copied, until the selection is gone', async () => {
  copies = false;
  await show(LINES);
  tree().focus();
  await command('a');
  await settled();
  copyNow();
  await settled();
  expect(target.querySelector('[role="alert"]')?.textContent).toContain(i18n.t('xml.copyFailed'));
  window.getSelection()?.removeAllRanges();
  await settled();
  expect(target.querySelector('[role="alert"]')).toBeNull();
});

it('shows a line whole that lay under the bar across, and moves nothing around the view', async () => {
  const wide = [
    line('open', 0, 101, '<a>'),
    ...Array.from({ length: 100 }, (_, at) => line('whole', 1, at + 1, `<b${'x'.repeat(180)}/>`)),
    line('close', 0, 101, '', '', '</a>'),
  ];
  const outer = document.createElement('div');
  outer.style.cssText = 'height: 200px; overflow: auto';
  target.before(outer);
  outer.append(target);
  await show(wide);
  const bar = target.querySelector('.scroll-bar--x');
  for (let at = 0; at < 40; at += 1) {
    await component?.reveal(at);
    const row = target.querySelector(`[data-row="${String(at)}"]`)?.getBoundingClientRect();
    expect(row?.bottom).toBeLessThanOrEqual((bar?.getBoundingClientRect().top ?? 0) + 1);
  }
  expect(outer.scrollTop).toBe(0);
  document.body.append(target);
  outer.remove();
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
