// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import type { XmlLineView } from '#lib/ipc/bindings/XmlLineView.ts';

import { KEY } from './keys.ts';
import {
  drawnRows,
  foldedAround,
  GAP,
  isUnfolded,
  moveOf,
  parentOf,
  PART_LENGTH,
  partsOf,
  piecesOf,
  rowAt,
  rowKey,
  rowsOf,
  tagPieces,
  widestOf,
  withHits,
} from './xml-view.ts';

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

// <a><b><c>1</c></b><d>xyz…</d></a>
const LINES: readonly XmlLineView[] = [
  line('open', 0, 5, '<a>'),
  line('open', 1, 3, '<b>'),
  line('whole', 2, 2, '<c>', '1', '</c>'),
  line('close', 1, 3, '', '', '</b>'),
  line('whole', 1, 4, '<d>', 'xyz', '</d>', 300),
  line('close', 0, 5, '', '', '</a>'),
];
const NONE: ReadonlySet<number> = new Set();
const SHORT: ReadonlyMap<number, string> = new Map();
const LONG = 'xyz'.repeat(100);

const text = (pieces: readonly { readonly text: string }[]): string =>
  pieces.map((piece) => piece.text).join('');

describe('partsOf', () => {
  it.each([
    ['ab', [{ from: 0, text: 'ab' }]],
    ['', [{ from: 0, text: '' }]],
    [
      'a\r\n\nb',
      [
        { from: 0, text: 'a' },
        { from: 3, text: '' },
        { from: 4, text: 'b' },
      ],
    ],
  ])('cuts %j', (value, parts) => {
    expect(partsOf(value)).toEqual(parts);
  });

  it('cuts a long line into rows, never within a letter', () => {
    const value = `${'x'.repeat(PART_LENGTH - 1)}😀y`;
    expect(partsOf(value)).toEqual([
      { from: 0, text: 'x'.repeat(PART_LENGTH - 1) },
      { from: PART_LENGTH - 1, text: '😀y' },
    ]);
  });
});

describe('rowsOf', () => {
  const linesOf = (folded: ReadonlySet<number>): string[] =>
    rowsOf(LINES, folded, SHORT).map(rowKey);

  it('gives each line a row, and a folded element one for all of it', () => {
    expect(linesOf(NONE)).toEqual(['0', '1', '2', '3', '4', '5']);
    expect(linesOf(new Set([1]))).toEqual(['0', '1', '4', '5']);
    expect(linesOf(new Set([0, 1]))).toEqual(['0']);
  });

  it('gives a value shown whole its own rows', () => {
    const rows = rowsOf(LINES, NONE, new Map([[4, LONG]]));
    expect(rows.map(rowKey)).toEqual(['0', '1', '2', '3', '4', '4:0', '4:120', '4:240', '4/', '5']);
    expect(new Set(rows.map(rowKey)).size).toBe(rows.length);
  });
});

describe('tagPieces', () => {
  it.each([
    ['<a>', ['sign <', 'name a', 'sign >']],
    ['</cbc:ID>', ['sign </', 'name cbc:ID', 'sign >']],
    [
      '<a b="1 2" c=\'>\'/>',
      [
        'sign <',
        'name a',
        'sign  ',
        'attribute b',
        'sign =',
        'quoted "1 2"',
        'sign  ',
        'attribute c',
        'sign =',
        "quoted '>'",
        'sign />',
      ],
    ],
    [
      '<?xml v="1"?>',
      ['sign <?', 'name xml', 'sign  ', 'attribute v', 'sign =', 'quoted "1"', 'sign ?>'],
    ],
    ['<a b="cut', ['sign <', 'name a', 'sign  ', 'attribute b', 'sign =', 'quoted "cut']],
  ])('tells the parts of %s', (tag, expected) => {
    const pieces = tagPieces(tag);
    expect(pieces.map((piece) => `${piece.tone} ${piece.text}`)).toEqual(expected);
    // Nothing of a tag is lost.
    expect(text(pieces)).toBe(tag);
  });
});

describe('piecesOf', () => {
  it('tells of every piece where it stands in its line', () => {
    const pieces = piecesOf(LINES, { kind: 'line', line: 2 }, NONE, SHORT);
    expect(text(pieces)).toBe('<c>1</c>');
    let from = 0;
    for (const piece of pieces) {
      expect(piece).toMatchObject({ line: 2, from });
      from += piece.text.length;
    }
  });

  it('shows a long value by its beginning, and what follows at its true place', () => {
    const pieces = piecesOf(LINES, { kind: 'line', line: 4 }, NONE, SHORT);
    expect(text(pieces)).toBe(`<d>xyz${GAP}</d>`);
    expect(pieces.find((piece) => piece.gap === 'long')?.from).toBe(303);
    expect(pieces.at(-1)).toMatchObject({ from: 306, text: '>' });
  });

  it('shows a folded element on one row, its end tag that of its last line', () => {
    const pieces = piecesOf(LINES, { kind: 'line', line: 1 }, new Set([1]), SHORT);
    expect(text(pieces)).toBe(`<b>${GAP}</b>`);
    expect(pieces.at(-1)).toMatchObject({ line: 3 });
  });

  it('shows the parts of a value shown whole at their places', () => {
    const values = new Map([[4, LONG]]);
    const rows = rowsOf(LINES, NONE, values).filter((row) => row.line === 4);
    expect(rows.map((row) => text(piecesOf(LINES, row, NONE, values))).join('')).toBe(
      `<d>${LONG}</d>`,
    );
    expect(piecesOf(LINES, rows[2] ?? { kind: 'line', line: 0 }, NONE, values)[0]).toMatchObject({
      from: 123,
    });
  });
});

describe('withHits', () => {
  const pieces = piecesOf(LINES, { kind: 'line', line: 2 }, NONE, SHORT);

  it('cuts out what was found, also over several pieces', () => {
    const hit = { line: 2, from: 1, to: 4 };
    const marked = withHits(pieces, [hit], hit);
    expect(text(marked)).toBe('<c>1</c>');
    expect(marked.filter((piece) => piece.found === 'now').map((piece) => piece.text)).toEqual([
      'c',
      '>',
      '1',
    ]);
  });

  it('leaves the hits of other lines, and what stands for something left out', () => {
    expect(withHits(pieces, [{ line: 3, from: 0, to: 9 }], undefined)).toEqual(pieces);
    const long = piecesOf(LINES, { kind: 'line', line: 4 }, NONE, SHORT);
    const marked = withHits(long, [{ line: 4, from: 200, to: 304 }], undefined);
    expect(marked.filter((piece) => piece.found !== undefined).map((piece) => piece.text)).toEqual([
      '<',
    ]);
  });
});

describe('drawnRows', () => {
  const rows = rowsOf(LINES, NONE, SHORT);
  const numbers = (...asked: [number, number, number, (number | undefined)[]]): number[] =>
    drawnRows(rows, ...asked).map((each) => each.index);

  it('draws those in sight, some around, and those to keep', () => {
    expect(numbers(2, 1, 1, [])).toEqual([1, 2, 3]);
    expect(numbers(0, 1, 1, [5, 0, undefined])).toEqual([0, 1, 5]);
    expect(numbers(5, 10, 0, [])).toEqual([5]);
    expect(numbers(0, 0, 0, [99])).toEqual([]);
  });
});

describe('finding a place', () => {
  it('names what is folded around a line, and the element around it', () => {
    expect(foldedAround(LINES, new Set([0, 1]), 2)).toEqual([0, 1]);
    expect(foldedAround(LINES, new Set([1]), 4)).toEqual([]);
    expect(foldedAround(LINES, new Set([1]), 1)).toEqual([]);
    expect(parentOf(LINES, 2)).toBe(1);
    expect(parentOf(LINES, 4)).toBe(0);
    expect(parentOf(LINES, 0)).toBeUndefined();
  });

  it('tells the row that shows a place', () => {
    const values = new Map([[4, LONG]]);
    const rows = rowsOf(LINES, NONE, values);
    expect(rowAt(LINES, rows, 4)).toBe(4);
    expect(rowAt(LINES, rows, 4, 3 + 121)).toBe(6);
    expect(rowAt(LINES, rows, 4, 303)).toBe(8);
    expect(rowAt(LINES, rowsOf(LINES, new Set([0]), SHORT), 4)).toBeUndefined();
  });

  it('measures the widest row', () => {
    expect(widestOf(LINES, rowsOf(LINES, NONE, SHORT), NONE)).toBe(2 + 3 + 3 + 1 + 4);
  });
});

// The table of moveOf, row by row.
describe('moveOf', () => {
  it.each([
    [KEY.ArrowDown, NONE, 1, { kind: 'go', line: 2 }],
    [KEY.ArrowDown, new Set([1]), 1, { kind: 'go', line: 4 }],
    [KEY.ArrowDown, NONE, 5, undefined],
    [KEY.ArrowUp, NONE, 1, { kind: 'go', line: 0 }],
    [KEY.ArrowUp, NONE, 0, undefined],
    [KEY.ArrowRight, new Set([1]), 1, { kind: 'unfold', line: 1 }],
    [KEY.ArrowRight, NONE, 1, { kind: 'go', line: 2 }],
    [KEY.ArrowRight, NONE, 2, undefined],
    [KEY.ArrowLeft, NONE, 1, { kind: 'fold', line: 1 }],
    [KEY.ArrowLeft, new Set([1]), 1, { kind: 'go', line: 0 }],
    [KEY.ArrowLeft, NONE, 2, { kind: 'go', line: 1 }],
    [KEY.ArrowLeft, new Set([0]), 0, undefined],
    [KEY.Home, NONE, 3, { kind: 'go', line: 0 }],
    [KEY.End, NONE, 3, { kind: 'go', line: 5 }],
    [KEY.Enter, NONE, 1, { kind: 'fold', line: 1 }],
    [KEY.Space, new Set([1]), 1, { kind: 'unfold', line: 1 }],
    [KEY.Enter, NONE, 2, undefined],
    ['x', NONE, 1, undefined],
  ] as const)('%s with %o folded at %i', (key, folded, at, expected) => {
    const shown = rowsOf(LINES, folded, SHORT).map((row) => row.line);
    expect(moveOf(key, LINES, shown, isUnfolded(LINES, folded, SHORT, at), at)).toEqual(expected);
  });

  it('folds a long value and unfolds it', () => {
    const shown = [0, 1, 2, 3, 4, 5];
    const whole = new Map([[4, LONG]]);
    expect(isUnfolded(LINES, NONE, SHORT, 4)).toBe(false);
    expect(isUnfolded(LINES, NONE, whole, 4)).toBe(true);
    expect(isUnfolded(LINES, NONE, whole, 2)).toBeUndefined();
    expect(moveOf(KEY.ArrowRight, LINES, shown, false, 4)).toEqual({ kind: 'unfold', line: 4 });
    expect(moveOf(KEY.ArrowRight, LINES, shown, true, 4)).toBeUndefined();
    expect(moveOf(KEY.ArrowLeft, LINES, shown, true, 4)).toEqual({ kind: 'fold', line: 4 });
  });
});
