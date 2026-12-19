// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The one view of the pages of a PDF (PdfView.svelte): how wide it has a page
// drawn, how large it shows the pages, what its toolbar holds and its keys do,
// and where it scrolls to.

import ChevronDown from '@lucide/svelte/icons/chevron-down';
import ChevronUp from '@lucide/svelte/icons/chevron-up';
import Hand from '@lucide/svelte/icons/hand';
import Search from '@lucide/svelte/icons/search';
import ZoomIn from '@lucide/svelte/icons/zoom-in';
import ZoomOut from '@lucide/svelte/icons/zoom-out';

import { LETTERS } from '#lib/i18n/format.ts';
import type { PageText } from '#lib/ipc/bindings/PageText.ts';

import { type ActionDefinition, actionOfKey, type KeyPress, type Say } from './actions.ts';
import { KEY } from './keys.ts';

/** The pixels a drawn width is rounded up to, so that a small change draws nothing anew. */
export const WIDTH_STEP = 64;

/**
 * The width, in pixels of the screen, a page shown `shownWidth` CSS pixels
 * wide is drawn at on a screen of the given pixel density: every pixel of the
 * screen gets one of the page, so it is sharp.
 *
 * | Shown   | Density | Drawn |
 * | ------- | ------- | ----- |
 * | 600     | 1       | 640   |
 * | 600     | 2       | 1216  |
 * | 640     | 1       | 640   |
 * | 641     | 1       | 704   |
 * | 600     | 1.25    | 768   |
 * | 0       | any     | 0: nothing is drawn |
 */
export function drawnWidth(shownWidth: number, density: number): number {
  return Math.ceil((shownWidth * density) / WIDTH_STEP) * WIDTH_STEP;
}

/** CSS pixels a point of the page takes at the natural size: 96 per inch, a point is 1/72 inch. */
export const POINT_IN_CSS = 96 / 72;

/** The sizes a page can be shown at, as factors of the natural size, smallest first. */
export const ZOOM_STEPS = [0.5, 0.75, 1, 1.25, 1.5, 2, 3, 4] as const;

/** A size of `ZOOM_STEPS`. */
export type ZoomStep = (typeof ZOOM_STEPS)[number];

/** How large the pages are shown: fitted to the view, or a factor of the natural size. */
export type Zoom = 'width' | 'page' | ZoomStep;

/** The smallest and the largest step. */
const SMALLEST_STEP = Math.min(...ZOOM_STEPS) as ZoomStep;
const LARGEST_STEP = Math.max(...ZOOM_STEPS) as ZoomStep;

/** The zoom a view starts with. */
export const FIRST_ZOOM: Zoom = 'width';

/** The choices of the zoom, in the order they are listed. */
export const ZOOM_CHOICES: readonly Zoom[] = ['width', 'page', ...ZOOM_STEPS];

/** The size of a page, in points. */
export interface PageSize {
  readonly width: number;
  readonly height: number;
}

/**
 * The CSS pixels a point of every page takes. One scale holds for all pages,
 * so pages keep their sizes against each other. The room is what the view
 * has for the pages, in CSS pixels.
 *
 * | Zoom    | Pages                  | Room        | Scale                          |
 * | ------- | ---------------------- | ----------- | ------------------------------ |
 * | width   | A4 (595 × 842)         | 595 × 400   | 1: the page fills the width    |
 * | width   | A4 and A4 landscape    | 842 × 400   | 1: the widest fills the width  |
 * | page    | A4                     | 595 × 421   | 0.5: the height decides        |
 * | page    | A4                     | 297.5 × 842 | 0.5: the width decides         |
 * | 1       | any                    | any         | 96 / 72                        |
 * | 2       | any                    | any         | 2 × 96 / 72                    |
 * | width   | none                   | any         | 0: nothing is shown            |
 * | width   | A4                     | 0 × 0       | 0: nothing is shown            |
 * | page    | A4                     | 595 × 0     | 0: nothing is shown            |
 */
export function scaleOf(
  zoom: Zoom,
  pages: readonly PageSize[],
  room: { readonly width: number; readonly height: number },
): number {
  if (typeof zoom === 'number') {
    return zoom * POINT_IN_CSS;
  }
  if (pages.length === 0 || room.width <= 0) {
    return 0;
  }
  const widest = Math.max(...pages.map((page) => page.width));
  const fitted = room.width / widest;
  if (zoom === 'width') {
    return fitted;
  }
  const highest = Math.max(...pages.map((page) => page.height));
  return Math.max(0, Math.min(fitted, room.height / highest));
}

/** Two scales closer than this are the same step: a fitted scale may fall on one. */
const SAME_STEP = 1e-6;

/**
 * The step one larger or one smaller than the pages are shown at now, from
 * any scale, also a fitted one between two steps. At either end of the steps
 * the end stays.
 *
 * | Shown at (factor) | Larger | Smaller |
 * | ----------------- | ------ | ------- |
 * | 1                 | 1.25   | 0.75    |
 * | 0.9 (fitted)      | 1      | 0.75    |
 * | 4                 | 4      | 3       |
 * | 0.5               | 0.75   | 0.5     |
 * | 0.3               | 0.5    | 0.5     |
 * | 5                 | 4      | 4       |
 */
export function nextStep(scale: number, larger: boolean): ZoomStep {
  const factor = scale / POINT_IN_CSS;
  if (larger) {
    return ZOOM_STEPS.find((step) => step > factor + SAME_STEP) ?? LARGEST_STEP;
  }
  return ZOOM_STEPS.findLast((step) => step < factor - SAME_STEP) ?? SMALLEST_STEP;
}

/**
 * The page a number typed into the page field names, counted from 0, or
 * nothing if it names none of the `count` pages.
 *
 * | Typed   | Count | Page |
 * | ------- | ----- | ---- |
 * | 1       | 3     | 0    |
 * | " 3 "   | 3     | 2    |
 * | 03      | 3     | 2    |
 * | 0       | 3     | none |
 * | 4       | 3     | none |
 * | -1      | 3     | none |
 * | 1.5     | 3     | none |
 * | 1e0     | 3     | none |
 * | abc     | 3     | none |
 * | (empty) | 3     | none |
 */
export function pageOfTyped(typed: string, count: number): number | undefined {
  const digits = typed.trim();
  if (!/^\d+$/u.test(digits)) {
    return undefined;
  }
  const page = Number(digits);
  return page >= 1 && page <= count ? page - 1 : undefined;
}

/**
 * A place on a page where a search found what it looked for: one box a
 * word, or a part of one; and the same as the words of the page, counted in
 * the order of reading, with the letters found in each, so that the hit can
 * be selected as text.
 */
export interface FoundHit {
  readonly page: number;
  readonly boxes: readonly PageMark[];
  readonly parts: readonly { readonly word: number; readonly from: number; readonly to: number }[];
}

/**
 * Where the words of the pages hold a text searched for, page by page in
 * the order of reading. The words of a page are read as one text, a space
 * between two words and between two lines, so that a search for two words
 * finds them across a line break as well. Case does not count; spaces in
 * the query count as one.
 *
 * | Query, pages                              | Found                               |
 * | ----------------------------------------- | ----------------------------------- |
 * | empty, or spaces only                     | nothing                             |
 * | a word that stands twice on one page      | both, in their order                |
 * | in another case than printed              | the same                            |
 * | the middle of a word                      | that part of the box of the word    |
 * | two words, the space between them         | one hit, a box in each word         |
 * | two words, one ends a line, one begins    | the same                            |
 * | a page without words, or not loaded yet   | nothing there                       |
 * | overlapping, as "aa" in "aaa"             | the first, then on after its end    |
 */
export function findInPages(
  pages: readonly (PageText | null | undefined)[],
  query: string,
): FoundHit[] {
  const wanted = query.trim().replaceAll(/\s+/gu, ' ').toLowerCase();
  if (wanted === '') {
    return [];
  }
  return pages.flatMap((text, page) =>
    text === null || text === undefined ? [] : hitsOnPage(text, page, wanted),
  );
}

// The words of one page as one text in lower case, with where each word
// starts in it; then each place the text holds the query, as boxes.
function hitsOnPage(text: PageText, page: number, wanted: string): FoundHit[] {
  const words = text.lines.flatMap((line) => line.words);
  let joined = '';
  const starts: number[] = [];
  for (const word of words) {
    if (joined !== '') {
      joined += ' ';
    }
    starts.push(joined.length);
    joined += lowered(word.text);
  }
  const hits: FoundHit[] = [];
  for (let at = joined.indexOf(wanted); at >= 0; at = joined.indexOf(wanted, at + wanted.length)) {
    const end = at + wanted.length;
    const parts = words.flatMap((word, index) => {
      const start = starts[index] ?? 0;
      const length = lowered(word.text).length;
      const from = Math.max(at, start) - start;
      const to = Math.min(end, start + length) - start;
      return to <= from || length === 0 ? [] : [{ word: index, from, to }];
    });
    const boxes = parts.flatMap(({ word: index, from, to }) => {
      const word = words[index];
      if (word === undefined) {
        return [];
      }
      const length = lowered(word.text).length;
      return [
        {
          page,
          left: word.left + (word.width * from) / length,
          right: word.left + (word.width * to) / length,
          top: word.top,
          bottom: word.top + word.height,
        },
      ];
    });
    hits.push({ page, boxes, parts });
  }
  return hits;
}

// A text in lower case, as long as it was: a letter whose lower case is
// longer, as the dotted capital I, keeps its own, so that the places of the
// words stay where they are.
function lowered(text: string): string {
  return Array.from(LETTERS.segment(text), ({ segment }) => {
    const low = segment.toLowerCase();
    return low.length === segment.length ? low : segment;
  }).join('');
}

/** Which hit comes next from the one at hand, round at both ends; none of none. */
export function nextHit(at: number, count: number, back: boolean): number | undefined {
  if (count === 0) {
    return undefined;
  }
  return (at + (back ? -1 : 1) + count) % count;
}

/** What the view can do: from its toolbar, from a key, or both. */
export type ViewAction =
  | 'hand'
  | 'select'
  | 'smaller'
  | 'larger'
  | 'width'
  | 'previous'
  | 'next'
  | 'first'
  | 'last'
  | 'selectAll'
  | 'search'
  | 'nextHit'
  | 'previousHit';

/**
 * Every action of the view, once: the toolbar, the keys and the hints are all
 * taken from here. A new action is one entry here and, if it has a button,
 * one place in `TOOLBAR`.
 */
export const VIEW_ACTIONS: Readonly<Record<ViewAction, ActionDefinition>> = {
  // The two tools of the pointer, with the letters of a common PDF reader:
  // the hand moves the pages, selecting is the default. Each letter as it is
  // typed, and as the caps lock gives it.
  hand: {
    button: { icon: Hand, label: 'draft.pdf.hand', hint: 'draft.pdf.handHint' },
    keys: [{ key: 'h' }, { key: 'H' }],
  },
  select: { keys: [{ key: 'v' }, { key: 'V' }] },
  smaller: {
    button: { icon: ZoomOut, label: 'draft.pdf.smaller', hint: 'draft.pdf.smallerHint' },
    keys: [{ key: '-', command: true }],
  },
  larger: {
    button: { icon: ZoomIn, label: 'draft.pdf.larger', hint: 'draft.pdf.largerHint' },
    keys: [
      { key: '+', command: true, shift: true },
      { key: '=', command: true, shift: true },
    ],
  },
  width: { keys: [{ key: '0', command: true }] },
  previous: {
    button: { icon: ChevronUp, label: 'draft.pdf.previous', hint: 'draft.pdf.previousHint' },
    keys: [{ key: KEY.PageUp }],
  },
  next: {
    button: { icon: ChevronDown, label: 'draft.pdf.next', hint: 'draft.pdf.nextHint' },
    keys: [{ key: KEY.PageDown }],
  },
  first: { keys: [{ key: KEY.Home }] },
  last: { keys: [{ key: KEY.End }] },
  // The letter as it is typed, and as the caps lock gives it.
  selectAll: {
    keys: [
      { key: 'a', command: true },
      { key: 'A', command: true },
    ],
  },
  // The search, with the keys of common PDF readers: Ctrl and F opens it;
  // F3 and Ctrl and G go on, with Shift back (Enter in its field as well).
  search: {
    button: { icon: Search, label: 'draft.pdf.search', hint: 'draft.pdf.searchHint' },
    keys: [
      { key: 'f', command: true },
      { key: 'F', command: true },
    ],
  },
  nextHit: {
    button: { icon: ChevronDown, label: 'draft.pdf.nextHit', hint: 'draft.pdf.nextHitHint' },
    keys: [{ key: KEY.F3 }, { key: 'g', command: true }, { key: 'G', command: true }],
  },
  previousHit: {
    button: {
      icon: ChevronUp,
      label: 'draft.pdf.previousHit',
      hint: 'draft.pdf.previousHitHint',
    },
    keys: [
      { key: KEY.F3, withShift: true },
      { key: 'g', command: true, withShift: true },
      { key: 'G', command: true, withShift: true },
    ],
  },
};

/** What stands in the toolbar: a button of an action, the choice of the zoom, or the page field. */
export type ToolbarItem =
  | { readonly kind: 'action'; readonly action: ViewAction }
  | { readonly kind: 'zoom' }
  | { readonly kind: 'page' };

/** The toolbar, in groups from left to right. */
export const TOOLBAR: readonly (readonly ToolbarItem[])[] = [
  // The tool first, as common PDF readers set it left of the zoom.
  [{ kind: 'action', action: 'hand' }],
  [{ kind: 'action', action: 'smaller' }, { kind: 'zoom' }, { kind: 'action', action: 'larger' }],
  [{ kind: 'action', action: 'previous' }, { kind: 'page' }, { kind: 'action', action: 'next' }],
  // The search last, as common PDF readers set it at the end.
  [{ kind: 'action', action: 'search' }],
];

const PERCENT = 100;

/** Where the pages stood and the pointer was as a move by the hand began. */
export interface PanStart {
  readonly x: number;
  readonly y: number;
  readonly left: number;
  readonly top: number;
}

/**
 * How far the pages are scrolled while the hand moves them: they follow the
 * pointer, as paper pushed by a hand.
 *
 * | Began at (x, y, left, top) | The pointer now | Scrolled to (left, top) |
 * | -------------------------- | --------------- | ----------------------- |
 * | 100, 100, 50, 200          | 100, 100        | 50, 200                 |
 * | 100, 100, 50, 200          | 80, 60          | 70, 240                 |
 * | 100, 100, 50, 200          | 130, 150        | 20, 150                 |
 */
export function panned(start: PanStart, x: number, y: number): { left: number; top: number } {
  return { left: start.left - (x - start.x), top: start.top - (y - start.y) };
}

/** The text of a choice of the zoom. */
export function zoomText(zoom: Zoom, say: Say): string {
  if (zoom === 'width') {
    return say('draft.pdf.zoomWidth');
  }
  if (zoom === 'page') {
    return say('draft.pdf.zoomPage');
  }
  return say('draft.pdf.zoomPercent', { percent: Math.round(zoom * PERCENT) });
}

/**
 * What a key pressed in the view does, or nothing: the view leaves it to the
 * window then (arrow keys scroll).
 *
 * | Key           | Ctrl | Shift | Alt | Action                 |
 * | ------------- | ---- | ----- | --- | ---------------------- |
 * | PageDown      | no   | no    | no  | next                   |
 * | PageUp        | no   | no    | no  | previous               |
 * | Home          | no   | no    | no  | first                  |
 * | End           | no   | no    | no  | last                   |
 * | +             | yes  | any   | no  | larger                 |
 * | = (US layout) | yes  | any   | no  | larger                 |
 * | -             | yes  | no    | no  | smaller                |
 * | 0             | yes  | no    | no  | width                  |
 * | 0             | yes  | no    | yes | none: AltGr writes `}` |
 * | h, H (caps)   | no   | no    | no  | hand                   |
 * | v, V (caps)   | no   | no    | no  | select                 |
 * | H             | no   | yes   | no  | none                   |
 * | h             | yes  | no    | no  | none                   |
 * | a             | yes  | no    | no  | selectAll              |
 * | f, F          | yes  | no    | no  | search                 |
 * | F3            | no   | no    | no  | nextHit                |
 * | g, G          | yes  | no    | no  | nextHit                |
 * | F3            | no   | yes   | no  | previousHit            |
 * | G             | yes  | yes   | no  | previousHit            |
 * | A (caps lock) | yes  | no    | no  | selectAll              |
 * | A             | yes  | yes   | no  | none                   |
 * | a             | no   | no    | no  | none                   |
 * | PageDown      | yes  | no    | no  | none: the window's own |
 * | Home          | no   | yes   | no  | none                   |
 * | +             | no   | no    | no  | none                   |
 * | ArrowDown     | no   | no    | no  | none: scrolls          |
 */
export function viewActionOfKey(pressed: KeyPress): ViewAction | undefined {
  return actionOfKey(VIEW_ACTIONS, pressed);
}

/**
 * The pixels of the wheel that make one step of the zoom with Ctrl held: a
 * notch of a mouse wheel is one step, a touchpad gathers its small moves.
 */
export const WHEEL_STEP = 50;

/** Where a page lies within the scrolled content of the view, in CSS pixels. */
export interface PageBox {
  readonly left: number;
  readonly top: number;
  readonly width: number;
  readonly height: number;
}

/**
 * The part of `box` that lies within `within`, both measured from the
 * same corner; none where they share no room.
 *
 * | `box` (left, top, width, height) | `within`           | The part            |
 * | -------------------------------- | ------------------ | ------------------- |
 * | 10, 10, 20, 20                   | 0, 0, 100, 100     | all of it           |
 * | 90, 10, 20, 20                   | 0, 0, 100, 100     | 90, 10, 10, 20      |
 * | -5, -5, 20, 20                   | 0, 0, 100, 100     | 0, 0, 15, 15        |
 * | 100, 10, 20, 20: edge to edge    | 0, 0, 100, 100     | none                |
 * | 200, 10, 20, 20                  | 0, 0, 100, 100     | none                |
 * | 10, 10, 0, 20: of no width       | 0, 0, 100, 100     | none                |
 */
export function partWithin(box: PageBox, within: PageBox): PageBox | undefined {
  const left = Math.max(box.left, within.left);
  const top = Math.max(box.top, within.top);
  const width = Math.min(box.left + box.width, within.left + within.width) - left;
  const height = Math.min(box.top + box.height, within.top + within.height) - top;
  return width > 0 && height > 0 ? { left, top, width, height } : undefined;
}

/**
 * The smallest box that holds all of `boxes`; none of none.
 *
 * | `boxes` (left, top, width, height)   | The box around them |
 * | ------------------------------------ | ------------------- |
 * | none                                 | none                |
 * | 10, 10, 20, 20                       | the same            |
 * | 10, 10, 20, 20 and 50, 40, 10, 10    | 10, 10, 50, 40      |
 */
export function boxAround(boxes: readonly PageBox[]): PageBox | undefined {
  const [first] = boxes;
  if (first === undefined) {
    return undefined;
  }
  const left = Math.min(...boxes.map((box) => box.left));
  const top = Math.min(...boxes.map((box) => box.top));
  return {
    left,
    top,
    width: Math.max(...boxes.map((box) => box.left + box.width)) - left,
    height: Math.max(...boxes.map((box) => box.top + box.height)) - top,
  };
}

/**
 * A piece of what is dragged, shown as it is printed: where the piece lies
 * in all that is shown, and where the picture of its page lies in the
 * piece, so that the piece shows the print under it.
 */
export interface DraggedPiece {
  readonly box: PageBox;
  readonly picture: PageBox;
}

/**
 * What is shown of selected text that is dragged: the box around all of
 * it, in the window, and a piece for each of `boxes`, the selected runs of
 * text, with `picture`, the picture of their page, laid in it; none where
 * nothing is selected. All given boxes are measured from the same corner.
 *
 * | `boxes`, the picture at 0, 0, 300, 200  | Shown                          |
 * | --------------------------------------- | ------------------------------ |
 * | none                                    | none                           |
 * | 40, 20, 60, 12                          | around it; one piece at 0, 0,  |
 * |                                         | as large, the picture at -40,  |
 * |                                         | -20 in it, as large as it is   |
 * | 40, 20, 60, 12 and 40, 40, 30, 12       | around both, 60 by 32; the     |
 * |                                         | second piece at 0, 20, the     |
 * |                                         | picture at -40, -40 in it      |
 */
export function draggedPieces(
  boxes: readonly PageBox[],
  picture: PageBox,
): { frame: PageBox; pieces: DraggedPiece[] } | undefined {
  const frame = boxAround(boxes);
  if (frame === undefined) {
    return undefined;
  }
  return {
    frame,
    pieces: boxes.map((box) => ({
      box: {
        left: box.left - frame.left,
        top: box.top - frame.top,
        width: box.width,
        height: box.height,
      },
      picture: {
        left: picture.left - box.left,
        top: picture.top - box.top,
        width: picture.width,
        height: picture.height,
      },
    })),
  };
}

/**
 * The page at a height of the scrolled content: the first page whose lower
 * edge lies below it. A height in the gap between two pages belongs to the
 * page that follows; one below the last page to the last.
 *
 * | Height (pages at 0–100 and 110–210) | Page |
 * | ----------------------------------- | ---- |
 * | 0                                   | 0    |
 * | 99                                  | 0    |
 * | 100 (lower edge of the first)       | 1    |
 * | 105 (in the gap)                    | 1    |
 * | 300 (below the last)                | 1    |
 * | any, no pages                       | 0    |
 */
export function pageAt(boxes: readonly PageBox[], height: number): number {
  const index = boxes.findIndex((box) => box.top + box.height > height);
  return index >= 0 ? index : Math.max(0, boxes.length - 1);
}

/**
 * A point of a page held in place while the pages change size: the page, the
 * point as a share of its width and height, and where the point lies in the
 * view.
 */
export interface Anchor {
  readonly page: number;
  readonly across: number;
  readonly down: number;
  readonly inView: { readonly x: number; readonly y: number };
}

/**
 * How the view stands, for a view that is taken down to be put up again as it
 * was: its zoom, the point at its top, and the row it last scrolled to.
 */
export interface ViewStand {
  readonly zoom: Zoom;
  readonly held: Anchor | undefined;
  readonly key: string | undefined;
}

/**
 * The anchor for the point at `inView`, with the view scrolled to `scroll`;
 * nothing while no page has a size.
 *
 * | Scroll   | In view  | Boxes                         | Anchor                       |
 * | -------- | -------- | ----------------------------- | ---------------------------- |
 * | 0, 0     | 100, 50  | 0, 0, 200 × 100               | page 0, 0.5, 0.5             |
 * | 0, 100   | 0, 5     | 0–100 and 0, 110, 200 × 100   | page 1, 0, -0.05 (the gap)   |
 * | any      | any      | none                          | none                         |
 */
export function anchorAt(
  boxes: readonly PageBox[],
  scroll: { readonly left: number; readonly top: number },
  inView: { readonly x: number; readonly y: number },
): Anchor | undefined {
  const x = scroll.left + inView.x;
  const y = scroll.top + inView.y;
  const page = pageAt(boxes, y);
  const box = boxes[page];
  if (box === undefined || box.width <= 0 || box.height <= 0) {
    return undefined;
  }
  return { page, across: (x - box.left) / box.width, down: (y - box.top) / box.height, inView };
}

/**
 * Where the view is scrolled so that the point of the anchor lies where it
 * did, after the pages took the sizes of `boxes`. The window keeps the
 * scrolling within the content.
 *
 * | Anchor (page 0, across, down, in view) | Box of page 0 after | Scroll to |
 * | -------------------------------------- | ------------------- | --------- |
 * | 0.5, 0.5, at 100, 100                  | 0, 0, 400 × 600     | 100, 200  |
 * | 0, 0.25, at 0, 0                       | 10, 10, 200 × 400   | 10, 110   |
 * | page 3, of two pages                   | any                 | none      |
 */
export function scrollFor(
  anchor: Anchor,
  boxes: readonly PageBox[],
): { left: number; top: number } | undefined {
  const box = boxes[anchor.page];
  if (box === undefined) {
    return undefined;
  }
  return {
    left: box.left + anchor.across * box.width - anchor.inView.x,
    top: box.top + anchor.down * box.height - anchor.inView.y,
  };
}

/** A place on a page to mark, in points of the page as it is shown, from its top left. */
export interface PageMark {
  readonly page: number;
  readonly left: number;
  readonly top: number;
  readonly right: number;
  readonly bottom: number;
}

/**
 * The share of the height of a mark added below it: a place reaches from the
 * height of the font down to the baseline, and the descenders of g, p, y and
 * the comma hang below that.
 */
export const DESCENT_SHARE = 0.25;

/**
 * The points a mark reaches beyond the place on every side, so that it does
 * not cut into the text.
 */
export const MARK_MARGIN = 2;

/**
 * The box of a mark in CSS pixels, from `origin`: the top left of its page
 * within the content to scroll to it, or 0, 0 to draw it within the page.
 *
 * | Place (left, top, right, bottom) | Scale | Origin   | Box (left, top, width × height) |
 * | -------------------------------- | ----- | -------- | ------------------------------- |
 * | 10, 20, 50, 30                   | 1     | 0, 0     | 8, 18, 44 × 16.5                |
 * | 10, 20, 50, 30                   | 2     | 0, 0     | 16, 36, 88 × 33                 |
 * | 10, 20, 50, 30                   | 1     | 100, 200 | 108, 218, 44 × 16.5             |
 * | 10, 20, 10, 20 (no size)         | 1     | 0, 0     | 8, 18, 4 × 4                    |
 */
export function markBox(
  mark: PageMark,
  scale: number,
  origin: { readonly left: number; readonly top: number },
): PageBox {
  const height = Math.max(0, mark.bottom - mark.top);
  const width = Math.max(0, mark.right - mark.left);
  return {
    left: origin.left + (mark.left - MARK_MARGIN) * scale,
    top: origin.top + (mark.top - MARK_MARGIN) * scale,
    width: (width + 2 * MARK_MARGIN) * scale,
    height: (height * (1 + DESCENT_SHARE) + 2 * MARK_MARGIN) * scale,
  };
}

/**
 * Where to scroll so that a box is in sight, or nothing if it is already:
 * across and down each on their own, the box set in the middle of the view.
 *
 * | Box (left, top, w × h) | View (left, top, w × h) | Scroll to              |
 * | ---------------------- | ----------------------- | ---------------------- |
 * | 10, 10, 20 × 20        | 0, 0, 100 × 100         | nothing: in sight      |
 * | 10, 150, 20 × 20       | 0, 0, 100 × 100         | left stays 0, top 110  |
 * | 10, 95, 20 × 20        | 0, 0, 100 × 100         | top 55: partly in sight|
 * | 150, 10, 20 × 20       | 0, 0, 100 × 100         | left 110, top stays 0  |
 * | 10, 0, 20 × 300        | 0, 0, 100 × 100         | top 100: larger than the view, its middle |
 */
export function scrollToShow(
  box: PageBox,
  view: PageBox,
): { left: number; top: number } | undefined {
  const inSight = (start: number, size: number, viewStart: number, viewSize: number): boolean =>
    start >= viewStart && start + size <= viewStart + viewSize;
  const middle = (start: number, size: number, viewSize: number): number =>
    start + size / 2 - viewSize / 2;
  const across = inSight(box.left, box.width, view.left, view.width);
  const down = inSight(box.top, box.height, view.top, view.height);
  if (across && down) {
    return undefined;
  }
  return {
    left: across ? view.left : middle(box.left, box.width, view.width),
    top: down ? view.top : middle(box.top, box.height, view.height),
  };
}
