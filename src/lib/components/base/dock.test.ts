// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import {
  asideFirst,
  axisOf,
  type DockEdge,
  type DockFold,
  type DockPane,
  dragStarted,
  dropBox,
  effectiveFold,
  edgeAcross,
  edgeAt,
  edgeOf,
  foldedAfter,
  placeFor,
} from './dock.ts';
import type { ScreenBox } from './overlay.ts';

const box = (left: number, top: number, width: number, height: number): ScreenBox => ({
  left,
  top,
  width,
  height,
});

describe('the edges', () => {
  it.each<[DockEdge, 'across' | 'down', DockEdge, boolean]>([
    ['left', 'across', 'right', true],
    ['right', 'across', 'left', false],
    ['top', 'down', 'bottom', true],
    ['bottom', 'down', 'top', false],
  ])('%s: axis %s, across %s, the aside first %s', (edge, axis, across, first) => {
    expect(axisOf(edge)).toBe(axis);
    expect(edgeAcross(edge)).toBe(across);
    expect(asideFirst(edge)).toBe(first);
  });

  // The tables of edgeOf and placeFor, row by row; and each undoes the other.
  it.each<[DockPane, DockEdge, DockEdge]>([
    ['aside', 'right', 'right'],
    ['main', 'right', 'left'],
    ['main', 'top', 'bottom'],
  ])('the %s stands at the edge of place %s: %s', (pane, place, edge) => {
    expect(edgeOf(pane, place)).toBe(edge);
    expect(placeFor(pane, edge)).toBe(place);
  });
});

// The table of foldedAfter, row by row.
describe('foldedAfter', () => {
  it.each<[DockFold, DockPane, boolean, boolean, DockFold]>([
    ['none', 'main', true, true, 'main'],
    ['aside', 'main', true, false, 'main'],
    ['main', 'main', false, true, 'none'],
    ['main', 'main', false, false, 'aside'],
    ['aside', 'main', false, true, 'aside'],
    ['none', 'aside', false, false, 'none'],
    ['none', 'aside', true, true, 'aside'],
    ['main', 'aside', true, true, 'aside'],
    ['aside', 'aside', false, true, 'none'],
    ['aside', 'aside', false, false, 'main'],
  ])('folded %s, %s folded %s, both fit %s: %s', (now, pane, folded, fits, after) => {
    expect(foldedAfter(now, pane, folded, fits)).toBe(after);
  });
});

// The table of dragStarted, row by row.
describe('dragStarted', () => {
  it.each<[number, number, boolean]>([
    [0, 0, false],
    [3, 4, false],
    [6, 0, true],
    [-6, 0, true],
    [Number.NaN, 10, false],
  ])('%d, %d: %s', (dx, dy, started) => {
    expect(dragStarted(dx, dy)).toBe(started);
  });
});

// The table of edgeAt, row by row.
describe('edgeAt', () => {
  const place = box(0, 0, 1000, 600);

  const title = box(0, 0, 500, 33);

  it.each<[number, number, ScreenBox, ScreenBox | undefined, DockEdge | undefined]>([
    [100, 300, place, undefined, 'left'],
    [900, 300, place, undefined, 'right'],
    [500, 50, place, undefined, 'top'],
    [500, 560, place, undefined, 'bottom'],
    [50, 30, place, undefined, 'left'],
    [250, 300, place, undefined, 'left'],
    [300, 300, place, undefined, undefined],
    [500, 300, place, undefined, undefined],
    [-20, 300, place, undefined, 'left'],
    [100, 20, place, title, undefined],
    [600, 20, place, title, 'top'],
    [500, 300, box(0, 0, 0, 0), undefined, undefined],
    [Number.NaN, 300, place, undefined, undefined],
  ])('%d, %d: %s', (x, y, within, start, edge) => {
    expect(edgeAt(x, y, within, start)).toBe(edge);
  });

  it('counts from where the box stands', () => {
    expect(edgeAt(1050, 300, box(1000, 200, 1000, 600))).toBe('left');
  });
});

// The table of dropBox, row by row.
describe('dropBox', () => {
  const wide = box(0, 0, 1007, 600);
  const high = box(0, 0, 1000, 607);

  it.each<[ScreenBox, DockEdge, number, ScreenBox]>([
    [wide, 'left', 0.5, box(0, 0, 500, 600)],
    [wide, 'right', 0.4, box(607, 0, 400, 600)],
    [high, 'top', 0.5, box(0, 0, 1000, 300)],
    [high, 'bottom', 0.2, box(0, 487, 1000, 120)],
    [wide, 'left', 1.5, box(0, 0, 1000, 600)],
    [wide, 'left', Number.NaN, box(0, 0, 500, 600)],
    [box(0, 0, 5, 600), 'right', 0.5, box(5, 0, 0, 600)],
  ])('%o at %s, share %d: %o', (within, edge, share, expected) => {
    expect(dropBox(within, edge, share, 7)).toEqual(expected);
  });
});

// The table of effectiveFold, row by row.
describe('effectiveFold', () => {
  it.each<[DockFold, boolean, boolean, DockFold, DockFold]>([
    ['main', false, true, 'none', 'none'],
    ['aside', false, false, 'main', 'none'],
    ['none', true, true, 'main', 'none'],
    ['main', true, true, 'none', 'main'],
    ['aside', true, true, 'none', 'aside'],
    ['none', true, false, 'main', 'main'],
    ['main', true, false, 'aside', 'aside'],
    ['none', true, false, 'none', 'aside'],
    ['main', true, false, 'none', 'main'],
    ['aside', true, false, 'none', 'aside'],
  ])(
    'kept %s, a pane beside %s, both fit %s, forced %s: %s',
    (saved, given, fits, forced, folded) => {
      expect(effectiveFold(saved, given, fits, forced)).toBe(folded);
    },
  );
});
