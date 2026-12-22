// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What the view of an XML shows (XmlView.svelte), worked out without the page.
// The core cuts the document into lines and shortens what is long; here they
// become the rows that are drawn, with what the user folds and unfolds, and
// the coloured pieces of each row. Every piece knows where it begins in the
// text of its line, so that a place on the screen is a place in the document,
// whatever is folded or shortened between.

import type { XmlHit } from '#lib/ipc/bindings/XmlHit.ts';
import type { XmlLineView } from '#lib/ipc/bindings/XmlLineView.ts';

import { KEY } from './keys.ts';

/** How many letters of a long value stand on a row, once it is shown whole. */
export const PART_LENGTH = 120;

/** How many letters a level of depth takes. */
export const INDENT = 2;

/** What stands for what is folded or left out. */
export const GAP = '…';

/** A row of the view. */
export type XmlRow =
  /** A line, as far as it is shown on one row. */
  | { readonly kind: 'line'; readonly line: number }
  /** A part of a long value shown whole: where it begins in the value. */
  | { readonly kind: 'part'; readonly line: number; readonly from: number; readonly text: string }
  /** The end tag below such a value. */
  | { readonly kind: 'tail'; readonly line: number };

/** What a piece of a row is, for its colour. */
export type XmlTone = 'sign' | 'name' | 'attribute' | 'quoted' | 'value' | 'comment';

/** A piece of a row, all in one colour. */
export interface XmlPiece {
  readonly text: string;
  readonly tone: XmlTone;
  /** The line its text stands in. */
  readonly line: number;
  /** Where its text begins in the text of that line. */
  readonly from: number;
  /** Set where it stands for what is left out: where the text goes on after it. */
  readonly gap?: 'folded' | 'long' | 'cut';
  /** Set where a search found it. */
  readonly found?: 'hit' | 'now';
}

/** What identifies a row while others come and go. */
export function rowKey(row: XmlRow): string {
  return row.kind === 'part'
    ? `${String(row.line)}:${String(row.from)}`
    : `${String(row.line)}${row.kind === 'tail' ? '/' : ''}`;
}

/** Whether a value is shown by its beginning only. */
export function isLong(line: XmlLineView): boolean {
  return line.value.length < line.valueLength;
}

/**
 * The rows of a value shown whole: a new one at each line break, which itself
 * is not drawn, and after `PART_LENGTH` letters. A letter of two units is
 * never cut in two.
 *
 * | Value                              | Rows                              |
 * | ---------------------------------- | --------------------------------- |
 * | `ab`                               | `ab`                              |
 * | two lines                          | one each, an empty one too        |
 * | longer than a row                  | as many as it takes               |
 */
export function partsOf(value: string): { readonly from: number; readonly text: string }[] {
  const parts: { from: number; text: string }[] = [];
  let from = 0;
  for (const text of value.split('\n')) {
    let at = 0;
    do {
      let end = Math.min(at + PART_LENGTH, text.length);
      const last = text.charCodeAt(end - 1);
      if (end < text.length && last >= 0xd800 && last <= 0xdbff) {
        end -= 1;
      }
      parts.push({ from: from + at, text: text.slice(at, end).replace(/\r$/u, '') });
      at = end;
    } while (at < text.length);
    from += text.length + 1;
  }
  return parts;
}

/**
 * The rows of a document.
 *
 * | Line                                   | Rows                             |
 * | -------------------------------------- | -------------------------------- |
 * | any                                    | one                              |
 * | an open element that is folded         | one, for all to its end tag      |
 * | one whose long value is shown whole    | its tag, the parts of the value, |
 * |                                        | its end tag                      |
 *
 * @param values the long values shown whole, by their line
 */
export function rowsOf(
  lines: readonly XmlLineView[],
  folded: ReadonlySet<number>,
  values: ReadonlyMap<number, string>,
): XmlRow[] {
  const rows: XmlRow[] = [];
  for (let line = 0; line < lines.length; line += 1) {
    rows.push({ kind: 'line', line });
    const value = values.get(line);
    if (folded.has(line)) {
      line = lines[line]?.end ?? line;
    } else if (value !== undefined) {
      for (const part of partsOf(value)) {
        rows.push({ kind: 'part', line, ...part });
      }
      rows.push({ kind: 'tail', line });
    }
  }
  return rows;
}

/**
 * The pieces of a tag: its signs, its name, its attributes and their values.
 *
 * | Tag                      | Pieces                                        |
 * | ------------------------ | --------------------------------------------- |
 * | `<a>`                    | `<`, name `a`, `>`                            |
 * | `<a b="1"/>`             | `<`, name `a`, a space, attribute `b`, `=`,   |
 * |                          | quoted `"1"`, `/>`                            |
 * | `</a>`                   | `</`, name `a`, `>`                           |
 * | `<?xml version="1.0"?>`  | `<?`, name `xml`, and so on                   |
 * | cut within a value       | what there is, quoted                         |
 */
export function tagPieces(tag: string): { readonly text: string; readonly tone: XmlTone }[] {
  const pieces: { text: string; tone: XmlTone }[] = [];
  const parts = /^(<[/?!]?)([^\s/?>]*)|("[^"]*"?|'[^']*'?)|([^\s=/?>"']+)|([\s=/?>]+)/gu;
  for (const [text, sign, name, quoted, attribute] of tag.matchAll(parts)) {
    if (sign !== undefined) {
      pieces.push({ text: sign, tone: 'sign' });
      if (name !== undefined && name !== '') {
        pieces.push({ text: name, tone: 'name' });
      }
    } else {
      const tone = quoted !== undefined ? 'quoted' : attribute !== undefined ? 'attribute' : 'sign';
      pieces.push({ text, tone });
    }
  }
  return pieces;
}

/** The pieces of a row, from left to right. */
export function piecesOf(
  lines: readonly XmlLineView[],
  row: XmlRow,
  folded: ReadonlySet<number>,
  values: ReadonlyMap<number, string>,
): XmlPiece[] {
  const at = row.line;
  const line = lines[at];
  if (line === undefined) {
    return [];
  }
  const pieces: XmlPiece[] = [];
  const tag = (text: string, owner: number, start: number): void => {
    let from = start;
    for (const piece of tagPieces(text)) {
      pieces.push({ ...piece, line: owner, from });
      from += piece.text.length;
    }
  };
  const afterValue = line.headLength + line.valueLength;
  const comment = line.kind === 'comment';
  if (row.kind === 'part') {
    return [
      {
        text: row.text,
        tone: comment ? 'comment' : 'value',
        line: at,
        from: line.headLength + row.from,
      },
    ];
  }
  if (comment) {
    if (row.kind === 'line') {
      pieces.push({ text: line.head, tone: 'comment', line: at, from: 0 });
    }
  } else if (row.kind === 'line') {
    tag(line.head, at, 0);
    if (line.head.length < line.headLength) {
      pieces.push({ text: GAP, tone: 'sign', line: at, from: line.headLength, gap: 'cut' });
    }
  }
  if (row.kind === 'line') {
    if (values.has(at)) {
      return pieces;
    }
    if (folded.has(at)) {
      pieces.push({ text: GAP, tone: 'sign', line: at, from: afterValue, gap: 'folded' });
      tag(lines[line.end]?.tail ?? '', line.end, 0);
      return pieces;
    }
    if (line.value !== '') {
      pieces.push({
        text: line.value,
        tone: comment ? 'comment' : 'value',
        line: at,
        from: line.headLength,
      });
    }
    if (isLong(line)) {
      pieces.push({ text: GAP, tone: 'sign', line: at, from: afterValue, gap: 'long' });
    }
  }
  if (comment) {
    pieces.push({ text: line.tail, tone: 'comment', line: at, from: afterValue });
  } else {
    tag(line.tail, at, afterValue);
  }
  return pieces;
}

/**
 * The pieces of a row with what a search found in them cut out as pieces of
 * their own; what stands for something left out is never one.
 *
 * @param hits what was found in the lines of the row, in their order
 */
export function withHits(
  pieces: readonly XmlPiece[],
  hits: readonly XmlHit[],
  now: XmlHit | undefined,
): XmlPiece[] {
  if (hits.length === 0) {
    return [...pieces];
  }
  return pieces.flatMap((piece) => {
    if (piece.gap !== undefined) {
      return [piece];
    }
    const end = piece.from + piece.text.length;
    const cut: XmlPiece[] = [];
    let from = piece.from;
    const upTo = (to: number, found?: 'hit' | 'now'): void => {
      if (to > from) {
        const text = piece.text.slice(from - piece.from, to - piece.from);
        cut.push({ ...piece, text, from, ...(found === undefined ? {} : { found }) });
        from = to;
      }
    };
    for (const hit of hits) {
      if (hit.line === piece.line && hit.to > piece.from && hit.from < end) {
        upTo(Math.max(hit.from, from));
        upTo(Math.min(hit.to, end), hit === now ? 'now' : 'hit');
      }
    }
    upTo(end);
    return cut;
  });
}

/** How many letters the widest row takes, with what it is indented by. */
export function widestOf(
  lines: readonly XmlLineView[],
  rows: readonly XmlRow[],
  folded: ReadonlySet<number>,
): number {
  let widest = 0;
  for (const row of rows) {
    const line = lines[row.line];
    if (line === undefined) {
      continue;
    }
    const text =
      row.kind === 'part'
        ? INDENT + row.text.length
        : row.kind === 'tail'
          ? line.tail.length
          : line.head.length +
            line.value.length +
            GAP.length +
            (folded.has(row.line) ? (lines[line.end]?.tail.length ?? 0) : line.tail.length);
    widest = Math.max(widest, line.depth * INDENT + text);
  }
  return widest;
}

/**
 * Whether a line is unfolded: an element that holds others, or a long value
 * shown whole; undefined for a line that does not fold.
 */
export function isUnfolded(
  lines: readonly XmlLineView[],
  folded: ReadonlySet<number>,
  values: ReadonlyMap<number, string>,
  line: number,
): boolean | undefined {
  const at = lines[line];
  if (at?.kind === 'open') {
    return !folded.has(line);
  }
  return at !== undefined && isLong(at) ? values.has(line) : undefined;
}

/** The folded elements a line stands in: what opens so that it is seen. */
export function foldedAround(
  lines: readonly XmlLineView[],
  folded: ReadonlySet<number>,
  line: number,
): number[] {
  return [...folded].filter((open) => open < line && line <= (lines[open]?.end ?? open));
}

/** The element a line stands in; none for the outermost. */
export function parentOf(lines: readonly XmlLineView[], line: number): number | undefined {
  const depth = lines[line]?.depth ?? 0;
  for (let at = line - 1; at >= 0; at -= 1) {
    const other = lines[at];
    if (other?.kind === 'open' && other.depth < depth) {
      return at;
    }
  }
  return undefined;
}

/**
 * Where in the rows a place of the document is seen: the row that shows it,
 * by its number; none while it is folded.
 */
export function rowAt(
  lines: readonly XmlLineView[],
  rows: readonly XmlRow[],
  line: number,
  offset = 0,
): number | undefined {
  const first = rows.findIndex((row) => row.line === line);
  if (first < 0) {
    return undefined;
  }
  const within = offset - (lines[line]?.headLength ?? 0);
  let found = first;
  for (let at = first + 1; at < rows.length && rows[at]?.line === line; at += 1) {
    const row = rows[at];
    if (row?.kind === 'part' && row.from <= within) {
      found = at;
    } else if (row?.kind === 'tail' && within >= (lines[line]?.valueLength ?? 0)) {
      found = at;
    }
  }
  return found;
}

/** A row that is in the page, with its number among all rows. */
export interface DrawnRow {
  readonly index: number;
  readonly row: XmlRow;
  readonly key: string;
}

/**
 * The rows that are in the page: those in sight with `around` more on either
 * side, and the ones to keep wherever they are, in their order, each once.
 *
 * @param first the number of the first row in sight
 * @param count how many are in sight
 * @param kept the numbers of the rows to keep; undefined for one not shown
 */
export function drawnRows(
  rows: readonly XmlRow[],
  first: number,
  count: number,
  around: number,
  kept: readonly (number | undefined)[],
): DrawnRow[] {
  const from = Math.max(0, first - around);
  const to = Math.min(rows.length, first + count + around);
  const numbers = new Set(kept.filter((row) => row !== undefined));
  for (let row = from; row < to; row += 1) {
    numbers.add(row);
  }
  return [...numbers]
    .sort((one, other) => one - other)
    .flatMap((index) => {
      const row = rows[index];
      return row === undefined ? [] : [{ index, row, key: rowKey(row) }];
    });
}

/** What is folded, with one more line. */
export function withFolded(folded: ReadonlySet<number>, line: number): ReadonlySet<number> {
  return new Set(folded).add(line);
}

/** What is folded, without the lines given. */
export function without(
  folded: ReadonlySet<number>,
  lines: readonly number[],
): ReadonlySet<number> {
  return new Set([...folded].filter((line) => !lines.includes(line)));
}

/** The long values shown whole, with one more. */
export function withValue(
  values: ReadonlyMap<number, string>,
  line: number,
  value: string,
): ReadonlyMap<number, string> {
  return new Map(values).set(line, value);
}

/** The hits in the lines a row shows: a folded element shows two. */
export function hitsOf(
  pieces: readonly XmlPiece[],
  hits: ReadonlyMap<number, readonly XmlHit[]>,
): XmlHit[] {
  return [...new Set(pieces.map((piece) => piece.line))].flatMap((line) => hits.get(line) ?? []);
}

/** What a key does in the view. */
export type XmlMove =
  | { readonly kind: 'go'; readonly line: number }
  | { readonly kind: 'fold'; readonly line: number }
  | { readonly kind: 'unfold'; readonly line: number };

/**
 * What a key does at the line at hand, after the ARIA pattern "tree".
 *
 * | Key            | The line at hand            | Does                      |
 * | -------------- | --------------------------- | ------------------------- |
 * | ↓, ↑           | any                         | the next, the one before  |
 * | →              | folded, or a long value     | unfolds it                |
 * |                | shown by its beginning      |                           |
 * | →              | an element, unfolded        | the first line in it      |
 * | →              | any other                   | nothing                   |
 * | ←              | unfolded                    | folds it                  |
 * | ←              | any other                   | the element around it     |
 * | Home, End      | any                         | the first, the last       |
 * | Enter, Space   | folded or unfolded          | the other of the two      |
 * | any other      | any                         | nothing                   |
 *
 * @param shown the lines that have a row, in their order
 * @param unfolded whether the line is unfolded; undefined where it does not fold
 */
export function moveOf(
  key: string,
  lines: readonly XmlLineView[],
  shown: readonly number[],
  unfolded: boolean | undefined,
  line: number,
): XmlMove | undefined {
  const go = (to: number | undefined): XmlMove | undefined =>
    to === undefined ? undefined : { kind: 'go', line: to };
  const at = shown.indexOf(line);
  switch (key) {
    case KEY.ArrowDown:
      return go(shown[at + 1]);
    case KEY.ArrowUp:
      return go(at > 0 ? shown[at - 1] : undefined);
    case KEY.Home:
      return go(shown[0]);
    case KEY.End:
      return go(shown.at(-1));
    case KEY.ArrowRight:
      return unfolded === false
        ? { kind: 'unfold', line }
        : lines[line]?.kind === 'open'
          ? go(line + 1)
          : undefined;
    case KEY.ArrowLeft:
      return unfolded === true ? { kind: 'fold', line } : go(parentOf(lines, line));
    case KEY.Enter:
    case KEY.Space:
      return unfolded === undefined ? undefined : { kind: unfolded ? 'fold' : 'unfold', line };
    default:
      return undefined;
  }
}
