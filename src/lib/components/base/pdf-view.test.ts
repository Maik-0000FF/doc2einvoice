// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import {
  anchorAt,
  boxAround,
  draggedPieces,
  drawnWidth,
  markBox,
  nextStep,
  pageAt,
  partWithin,
  pageOfTyped,
  POINT_IN_CSS,
  scaleOf,
  scrollFor,
  scrollToShow,
  TOOLBAR,
  findInPages,
  nextHit,
  panned,
  viewActionOfKey,
  VIEW_ACTIONS,
  ZOOM_CHOICES,
  zoomText,
} from './pdf-view.ts';

describe('drawnWidth', () => {
  it.each([
    [600, 1, 640],
    [600, 2, 1216],
    [640, 1, 640],
    [641, 1, 704],
    [600, 1.25, 768],
    [0, 2, 0],
  ])('draws a page shown %d wide at density %d as %d pixels', (shown, density, drawn) => {
    expect(drawnWidth(shown, density)).toBe(drawn);
  });
});

describe('scaleOf', () => {
  const a4 = { width: 595, height: 842 };
  const landscape = { width: 842, height: 595 };
  it.each([
    ['width', [a4], 595, 400, 1],
    ['width', [a4, landscape], 842, 400, 1],
    ['page', [a4], 595, 421, 0.5],
    ['page', [a4], 297.5, 842, 0.5],
    [1, [a4], 10, 10, POINT_IN_CSS],
    [2, [], 0, 0, 2 * POINT_IN_CSS],
    ['width', [], 595, 400, 0],
    ['width', [a4], 0, 0, 0],
    ['page', [a4], 595, 0, 0],
  ] as const)('%s of %j in %d × %d is %d', (zoom, pages, width, height, scale) => {
    expect(scaleOf(zoom, pages, { width, height })).toBeCloseTo(scale);
  });
});

describe('nextStep', () => {
  it.each([
    [1, 1.25, 0.75],
    [0.9, 1, 0.75],
    [4, 4, 3],
    [0.5, 0.75, 0.5],
    [0.3, 0.5, 0.5],
    [5, 4, 4],
  ])('from %d goes larger to %d and smaller to %d', (factor, larger, smaller) => {
    expect(nextStep(factor * POINT_IN_CSS, true)).toBe(larger);
    expect(nextStep(factor * POINT_IN_CSS, false)).toBe(smaller);
  });
});

describe('pageOfTyped', () => {
  it.each([
    ['1', 0],
    [' 3 ', 2],
    ['03', 2],
    ['0', undefined],
    ['4', undefined],
    ['-1', undefined],
    ['1.5', undefined],
    ['1e0', undefined],
    ['abc', undefined],
    ['', undefined],
  ])('reads %j of 3 pages as %s', (typed, page) => {
    expect(pageOfTyped(typed, 3)).toBe(page);
  });
});

// The tables of partWithin and boxAround, row by row.
describe('partWithin', () => {
  const box = (left: number, top: number, width: number, height: number) => ({
    left,
    top,
    width,
    height,
  });
  const WITHIN = box(0, 0, 100, 100);
  it.each([
    [box(10, 10, 20, 20), box(10, 10, 20, 20)],
    [box(90, 10, 20, 20), box(90, 10, 10, 20)],
    [box(-5, -5, 20, 20), box(0, 0, 15, 15)],
    [box(100, 10, 20, 20), undefined],
    [box(200, 10, 20, 20), undefined],
    [box(10, 10, 0, 20), undefined],
  ])('of %j is %j', (given, part) => {
    expect(partWithin(given, WITHIN)).toEqual(part);
  });
});

describe('boxAround', () => {
  it('finds none around no boxes', () => {
    expect(boxAround([])).toBeUndefined();
  });

  it('finds a box alone as it is', () => {
    const alone = { left: 10, top: 10, width: 20, height: 20 };
    expect(boxAround([alone])).toEqual(alone);
  });

  it('finds the smallest box that holds two', () => {
    expect(
      boxAround([
        { left: 10, top: 10, width: 20, height: 20 },
        { left: 50, top: 40, width: 10, height: 10 },
      ]),
    ).toEqual({ left: 10, top: 10, width: 50, height: 40 });
  });
});

// The table of draggedPieces, row by row.
describe('draggedPieces', () => {
  const PICTURE = { left: 0, top: 0, width: 300, height: 200 };
  const UPPER = { left: 40, top: 20, width: 60, height: 12 };
  const LOWER = { left: 40, top: 40, width: 30, height: 12 };

  it('shows nothing of no selected text', () => {
    expect(draggedPieces([], PICTURE)).toBeUndefined();
  });

  it('shows one run as a piece of its size, the picture moved so that its print lies under it', () => {
    expect(draggedPieces([UPPER], PICTURE)).toEqual({
      frame: UPPER,
      pieces: [
        {
          box: { left: 0, top: 0, width: 60, height: 12 },
          picture: { left: -40, top: -20, width: 300, height: 200 },
        },
      ],
    });
  });

  it('lays two runs where they stand to one another, each with the picture under it', () => {
    const shown = draggedPieces([UPPER, LOWER], PICTURE);
    expect(shown?.frame).toEqual({ left: 40, top: 20, width: 60, height: 32 });
    expect(shown?.pieces[1]).toEqual({
      box: { left: 0, top: 20, width: 30, height: 12 },
      picture: { left: -40, top: -40, width: 300, height: 200 },
    });
  });

  it('lays the picture by where it stands in the window, not at its corner', () => {
    const moved = { left: 10, top: 5, width: 300, height: 200 };
    expect(draggedPieces([UPPER], moved)?.pieces[0]?.picture).toEqual({
      left: -30,
      top: -15,
      width: 300,
      height: 200,
    });
  });
});

describe('viewActionOfKey', () => {
  const press = (key: string, ctrl = false, shift = false, alt = false) => ({
    key,
    ctrlKey: ctrl,
    metaKey: false,
    shiftKey: shift,
    altKey: alt,
  });
  it.each([
    [press('PageDown'), 'next'],
    [press('PageUp'), 'previous'],
    [press('Home'), 'first'],
    [press('End'), 'last'],
    [press('+', true), 'larger'],
    [press('+', true, true), 'larger'],
    [press('=', true, true), 'larger'],
    [press('-', true), 'smaller'],
    [press('0', true), 'width'],
    [press('0', true, false, true), undefined],
    [press('h'), 'hand'],
    [press('H'), 'hand'],
    [press('H', false, true), undefined],
    [press('h', true), undefined],
    [press('v'), 'select'],
    [press('V'), 'select'],
    [press('a', true), 'selectAll'],
    [press('A', true), 'selectAll'],
    [press('A', true, true), undefined],
    [press('a'), undefined],
    [press('PageDown', true), undefined],
    [press('Home', false, true), undefined],
    [press('+'), undefined],
    [press('ArrowDown'), undefined],
  ])('%j does %s', (key, action) => {
    expect(viewActionOfKey(key)).toBe(action);
  });

  it('takes Command for Ctrl', () => {
    expect(viewActionOfKey({ ...press('-'), metaKey: true })).toBe('smaller');
  });

  it('gives every key to one action only', () => {
    const bindings = Object.values(VIEW_ACTIONS).flatMap((action) => action.keys);
    const names = bindings.map(
      (binding) => `${String(binding.command)}${String(binding.withShift)}${binding.key}`,
    );
    expect(new Set(names).size).toBe(names.length);
  });
});

describe('findInPages', () => {
  const word = (text: string, left: number, top = 0) => ({
    text,
    left,
    top,
    width: 10 * text.length,
    height: 10,
  });
  const page = (...lines: (readonly ReturnType<typeof word>[])[]) => ({
    lines: lines.map((words) => ({ words: [...words], endsBlock: false })),
  });
  const PAGES = [
    page([word('Invoice', 0), word('RE-1', 100)], [word('Total', 0, 20), word('invoice', 100, 20)]),
    null,
    undefined,
    page([word('aaa', 0)]),
  ];

  it('finds nothing for nothing', () => {
    expect(findInPages(PAGES, '  ')).toEqual([]);
  });

  it('finds a word wherever it stands, in any case, in the order of reading', () => {
    const hits = findInPages(PAGES, 'INVOICE');
    expect(hits.map((hit) => [hit.page, hit.boxes[0]?.left, hit.boxes[0]?.top])).toEqual([
      [0, 0, 0],
      [0, 100, 20],
    ]);
  });

  it('marks the part of a word it found', () => {
    expect(findInPages(PAGES, 'voi')[0]?.boxes).toEqual([
      { page: 0, left: 20, right: 50, top: 0, bottom: 10 },
    ]);
  });

  it('names the words and letters it found, to be selected', () => {
    expect(findInPages(PAGES, 'voice re')[0]?.parts).toEqual([
      { word: 0, from: 2, to: 7 },
      { word: 1, from: 0, to: 2 },
    ]);
  });

  it('finds two words across the space and the line between them', () => {
    expect(findInPages(PAGES, 'invoice   re').map((hit) => hit.boxes.length)).toEqual([2]);
    expect(findInPages(PAGES, 're-1 total')[0]?.boxes.map((box) => box.top)).toEqual([0, 20]);
  });

  it('goes on after the end of a hit', () => {
    expect(findInPages(PAGES, 'aa')).toHaveLength(1);
  });
});

describe('nextHit', () => {
  it.each([
    [0, 3, false, 1],
    [2, 3, false, 0],
    [0, 3, true, 2],
    [1, 3, true, 0],
    [0, 0, false, undefined],
  ])('from %d of %d, back %s, goes to %s', (at, count, back, to) => {
    expect(nextHit(at, count, back)).toBe(to);
  });
});

describe('panned', () => {
  const start = { x: 100, y: 100, left: 50, top: 200 };
  it.each([
    [100, 100, 50, 200],
    [80, 60, 70, 240],
    [130, 150, 20, 150],
  ])('with the pointer at %d, %d scrolls to %d, %d', (x, y, left, top) => {
    expect(panned(start, x, y)).toEqual({ left, top });
  });
});

describe('the toolbar', () => {
  it('holds only actions that have a button', () => {
    const actions = TOOLBAR.flat().flatMap((item) => (item.kind === 'action' ? [item.action] : []));
    expect(actions.every((action) => VIEW_ACTIONS[action].button !== undefined)).toBe(true);
  });

  it('lists every step of the zoom once', () => {
    expect(new Set(ZOOM_CHOICES).size).toBe(ZOOM_CHOICES.length);
    expect(zoomText(1.25, (_key, values) => String(values?.['percent']))).toBe('125');
  });
});

describe('anchorAt and scrollFor', () => {
  const box = (left: number, top: number, width: number, height: number) => ({
    left,
    top,
    width,
    height,
  });
  const two = [box(0, 0, 200, 100), box(0, 110, 200, 100)];

  it.each([
    [0, 0],
    [99, 0],
    [100, 1],
    [105, 1],
    [300, 1],
  ])('finds the page at height %d: %d', (height, page) => {
    expect(pageAt(two, height)).toBe(page);
  });

  it('finds page 0 without pages', () => {
    expect(pageAt([], 50)).toBe(0);
  });

  it('holds the point under the pointer', () => {
    const anchor = anchorAt([box(0, 0, 200, 100)], { left: 0, top: 0 }, { x: 100, y: 50 });
    expect(anchor).toMatchObject({ page: 0, across: 0.5, down: 0.5 });
    expect(
      anchor && scrollFor({ ...anchor, inView: { x: 100, y: 100 } }, [box(0, 0, 400, 600)]),
    ).toEqual({
      left: 100,
      top: 200,
    });
  });

  it('takes a point in the gap for the page that follows', () => {
    const anchor = anchorAt(two, { left: 0, top: 100 }, { x: 0, y: 5 });
    expect(anchor?.page).toBe(1);
    expect(anchor?.down).toBeCloseTo(-0.05);
  });

  it('keeps the start of a page at the top', () => {
    const anchor = { page: 0, across: 0, down: 0.25, inView: { x: 0, y: 0 } };
    expect(scrollFor(anchor, [box(10, 10, 200, 400)])).toEqual({ left: 10, top: 110 });
    expect(scrollFor({ ...anchor, page: 3 }, two)).toBeUndefined();
  });

  it('holds nothing without pages', () => {
    expect(anchorAt([], { left: 0, top: 0 }, { x: 0, y: 0 })).toBeUndefined();
  });
});

describe('markBox', () => {
  const place = { page: 0, left: 10, top: 20, right: 50, bottom: 30 };
  it.each([
    [place, 1, 0, 0, { left: 8, top: 18, width: 44, height: 16.5 }],
    [place, 2, 0, 0, { left: 16, top: 36, width: 88, height: 33 }],
    [place, 1, 100, 200, { left: 108, top: 218, width: 44, height: 16.5 }],
    [{ ...place, right: 10, bottom: 20 }, 1, 0, 0, { left: 8, top: 18, width: 4, height: 4 }],
  ])('marks %j at scale %d from %d, %d as %j', (mark, scale, left, top, box) => {
    expect(markBox(mark, scale, { left, top })).toEqual(box);
  });
});

describe('scrollToShow', () => {
  const view = { left: 0, top: 0, width: 100, height: 100 };
  const box = (left: number, top: number, width: number, height: number) => ({
    left,
    top,
    width,
    height,
  });
  it.each([
    [box(10, 10, 20, 20), undefined],
    [box(10, 150, 20, 20), { left: 0, top: 110 }],
    [box(10, 95, 20, 20), { left: 0, top: 55 }],
    [box(150, 10, 20, 20), { left: 110, top: 0 }],
    [box(10, 0, 20, 300), { left: 0, top: 100 }],
  ])('shows %j by scrolling to %j', (shown, target) => {
    expect(scrollToShow(shown, view)).toEqual(target);
  });
});
