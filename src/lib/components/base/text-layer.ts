// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The text laid over a drawn page (TextLayer.svelte), piece by piece: each
// word unseen over where it is printed, and between the words what copying
// a selection gives, a space within a line and a line break after it.
//
// | The text of the page             | Pieces                                |
// | -------------------------------- | ------------------------------------- |
// | no lines, as a scanned page      | none                                  |
// | the words of a line              | each word, a space between two        |
// | the end of a line                | a line break                          |
// | the end of a block               | a second line break: an empty line    |
// |                                  | between two blocks when copied        |
// | the page shown larger or smaller | every box scaled by the same factor   |

import { LETTERS } from '#lib/i18n/format.ts';
import type { PageText } from '#lib/ipc/bindings/PageText.ts';

import { MAC_OS } from './actions.ts';
import { mayBeHeldAlong } from './keys.ts';
import { asksForMenu, DOUBLE_CLICK, MAIN_BUTTON, MAIN_BUTTON_HELD } from './pointer.ts';

/** A word placed on the page as shown, in pixels from its top left corner. */
export interface PlacedWord {
  readonly kind: 'word';
  readonly text: string;
  /** The line it stands on, counted from 0 in the order the page is read. */
  readonly line: number;
  readonly left: number;
  readonly top: number;
  readonly width: number;
  readonly height: number;
}

/** One piece of the text laid over a page, in the order it is read. */
export type TextPiece = PlacedWord | { readonly kind: 'space' } | { readonly kind: 'break' };

const SPACE: TextPiece = { kind: 'space' };
const BREAK: TextPiece = { kind: 'break' };

/** The pieces of the text of a page shown `scale` pixels to a point. */
export function textPieces(text: PageText, scale: number): TextPiece[] {
  return text.lines.flatMap((line, lineIndex) => [
    ...line.words.flatMap((word, index): TextPiece[] => [
      ...(index > 0 ? [SPACE] : []),
      {
        kind: 'word',
        text: word.text,
        line: lineIndex,
        left: word.left * scale,
        top: word.top * scale,
        width: word.width * scale,
        height: word.height * scale,
      },
    ]),
    BREAK,
    ...(line.endsBlock ? [BREAK] : []),
  ]);
}

/**
 * How much a word written in the font of the layer is to be stretched along
 * its line to cover the printed word: its width on the page by the width the
 * layer gives it. One where the layer gives it no width, as an empty word:
 * nothing to stretch, and never a stretch without end.
 */
export function stretchOf(printed: number, written: number): number {
  return written > 0 && Number.isFinite(written) && Number.isFinite(printed)
    ? printed / written
    : 1;
}

/**
 * The size a word is measured at in the font of the layer: its width at any
 * other size is in proportion.
 */
export const MEASURED_SIZE = 100;

/**
 * How the words of the layer are written and measured where the canvas can
 * be told so: at the widths the font gives, not rounded to whole pixels, as
 * Chromium on Linux otherwise rounds each letter, which puts a small word
 * up to two pixels off its print.
 */
const PRECISE_TEXT = 'geometricPrecision';

/**
 * How the layer writes its words: as the canvas measures them. Where the
 * canvas cannot be told how to write, as in WebKit, both keep what the
 * engine does by itself, so that the two never part.
 */
export function layerTextRendering(): typeof PRECISE_TEXT | undefined {
  return typeof CanvasRenderingContext2D !== 'undefined' &&
    'textRendering' in CanvasRenderingContext2D.prototype
    ? PRECISE_TEXT
    : undefined;
}

/**
 * Measures how wide words are written in `font`, the family of the layer, at
 * [`MEASURED_SIZE`], each word once; none where nothing can measure, as
 * without a canvas to draw on. It writes as the layer does
 * ([`layerTextRendering`]).
 */
export function measurerOf(font: string): ((word: string) => number) | undefined {
  const pen = document.createElement('canvas').getContext('2d');
  if (pen === null) {
    return undefined;
  }
  pen.font = `${String(MEASURED_SIZE)}px ${font}`;
  const rendering = layerTextRendering();
  if (rendering !== undefined) {
    pen.textRendering = rendering;
  }
  const measured = new Map<string, number>();
  return (word: string): number => {
    let width = measured.get(word);
    if (width === undefined) {
      width = pen.measureText(word).width;
      measured.set(word, width);
    }
    return width;
  };
}

/** What stands between two words of a line when they are copied. */
export const WORD_SEPARATOR = ' ';

/**
 * A measurer of words in `font` ([`measurerOf`]) once that font is loaded:
 * measured before, the words would keep the widths of the font that stands
 * in for it for as long as the window is open. Where the page cannot tell
 * whether it is loaded, or loading fails, it measures what is there.
 */
export async function measurerWhenLoaded(
  font: string,
): Promise<((word: string) => number) | undefined> {
  if (typeof document.fonts === 'object' && typeof document.fonts.load === 'function') {
    await document.fonts.load(`${String(MEASURED_SIZE)}px ${font}`).catch(() => []);
  }
  return measurerOf(font);
}

/** The kind of data a drag of selected text carries: plain text. */
export const DRAGGED_KIND = 'text/plain';

/** What a drag of selected text does where it is dropped: the text is copied there. */
const DRAG_EFFECT = 'copy';

/** What marks the layer of the text of a page, by which it is found. */
export const LAYER_CLASS = 'text-layer';

/** What marks a word of a layer, from which its text is read. */
export const WORD_CLASS = 'text-layer__word';

/**
 * How fast the view scrolls under a pointer held beyond its edge while a
 * selection is drawn: by this many times the distance of the pointer from
 * the edge in a second. A pointer ten pixels beyond the edge scrolls the
 * view two hundred pixels a second.
 */
export const EDGE_SCROLL_PER_SECOND = 20;

/**
 * How far beyond the edge the pointer scrolls the view fastest, in pixels:
 * further out it scrolls no faster, so that a pointer far outside the
 * window does not let the pages fly past.
 */
export const EDGE_SCROLL_FULL_AT = 150;

/**
 * The longest time between two frames the view is scrolled for, in
 * milliseconds: after a frame drawn late, as in a window that was hidden,
 * the view does not jump by all the time that passed.
 */
export const EDGE_SCROLL_FRAME_MS = 100;

/** The milliseconds of a second. */
const MS_PER_SECOND = 1000;

/**
 * How far `at` lies beyond the span from `low` to `high`, and to which
 * side: below zero before it, above zero after it, zero within it and at
 * its ends.
 */
export function beyondSpan(at: number, low: number, high: number): number {
  return Math.min(at - low, 0) + Math.max(at - high, 0);
}

/**
 * How far the view scrolls along one axis within `passed` milliseconds
 * under a pointer `beyond` pixels beyond its edge ([`beyondSpan`]), in
 * pixels and to the side the pointer lies on. Reckoned by the time, not by
 * the frame: a screen that draws twice as often scrolls as fast.
 *
 * | `beyond`                         | `passed`                | Scrolled      |
 * | -------------------------------- | ----------------------- | ------------- |
 * | 0: within the view               | any                     | 0             |
 * | 10                               | 50                      | 10            |
 * | -10: before the view             | 50                      | -10           |
 * | 1000: further than counts        | 50                      | as for 150    |
 * | 10                               | 0, or less              | 0             |
 * | 10                               | 5000: a frame drawn     | as for 100    |
 * |                                  | late                    |               |
 * | not a number, or without end     | any                     | 0             |
 * | any                              | not a number            | 0             |
 */
export function edgeScroll(beyond: number, passed: number): number {
  if (!Number.isFinite(beyond) || Number.isNaN(passed)) {
    return 0;
  }
  const counted = Math.max(-EDGE_SCROLL_FULL_AT, Math.min(beyond, EDGE_SCROLL_FULL_AT));
  const time = Math.max(0, Math.min(passed, EDGE_SCROLL_FRAME_MS));
  return (counted * EDGE_SCROLL_PER_SECOND * time) / MS_PER_SECOND;
}

/** A point in pixels, from the top left corner of the window or of a page. */
export interface Point {
  readonly x: number;
  readonly y: number;
}

/** Nothing selected, at `offset` in `node`. */
function caretRange(node: Node, offset: number): Range {
  const range = document.createRange();
  range.setStart(node, offset);
  return range;
}

/** A place in the text of a page: before a letter of a word, or after its last. */
export interface TextPlace {
  /** The word, counted from 0 among the words of the page. */
  readonly word: number;
  /** How far into its text, as a range counts: 0 before its first letter. */
  readonly offset: number;
}

/** The box around the words of a line, and which words those are. */
interface LineBox {
  readonly first: number;
  readonly last: number;
  readonly left: number;
  readonly right: number;
  readonly top: number;
  readonly bottom: number;
}

/**
 * The lines of `words`, each with the box around its words, as the page
 * is read: the words of a line follow one another in `words`.
 */
function lineBoxes(words: readonly PlacedWord[]): LineBox[] {
  const lines = new Map<number, LineBox>();
  words.forEach((word, index) => {
    const line = lines.get(word.line);
    lines.set(word.line, {
      first: line?.first ?? index,
      last: index,
      left: Math.min(line?.left ?? word.left, word.left),
      right: Math.max(line?.right ?? word.left + word.width, word.left + word.width),
      top: Math.min(line?.top ?? word.top, word.top),
      bottom: Math.max(line?.bottom ?? word.top + word.height, word.top + word.height),
    });
  });
  return [...lines.values()];
}

/** How far `value` lies outside the span from `low` to `high`: 0 within it. */
function outside(value: number, low: number, high: number): number {
  return Math.abs(beyondSpan(value, low, high));
}

/**
 * The first of `all` for which `far` is least, and of several equally
 * near the one for which `farThen` is least.
 */
function nearest<Item>(
  all: readonly Item[],
  far: (item: Item) => number,
  farThen: (item: Item) => number,
): Item | undefined {
  return all.reduce<Item | undefined>(
    (best, item) =>
      best === undefined ||
      far(item) < far(best) ||
      (far(item) === far(best) && farThen(item) < farThen(best))
        ? item
        : best,
    undefined,
  );
}

/**
 * How far into `text` the place lies that is nearest to `share` of the
 * way across it, as it is written: before the letter whose left edge is
 * nearest, or after the last. `widthOf` measures how wide a text is
 * written; without it, or where it measures nothing, the nearer end.
 */
function offsetAcross(
  text: string,
  share: number,
  widthOf: ((text: string) => number) | undefined,
): number {
  const whole = widthOf?.(text) ?? 0;
  if (!(whole > 0) || !Number.isFinite(whole)) {
    return share < 1 / 2 ? 0 : text.length;
  }
  // The places between its letters: never within one of several units.
  const offsets = [...Array.from(LETTERS.segment(text), (letter) => letter.index), text.length];
  const off = (offset: number): number =>
    Math.abs((widthOf?.(text.slice(0, offset)) ?? 0) - share * whole);
  return nearest(offsets, off, () => 0) ?? 0;
}

/**
 * The place in the text of a page nearest to `at`, a point in pixels from
 * its top left corner, wherever on the page it lies; none on a page
 * without words. The line nearest to the point is found first, how far it
 * lies to the side and how far above or below added. Text is read in rows
 * within a column: of the lines that share some of the width of the page
 * with that line, the one nearest above or below is taken, and only among
 * those equally near the one nearest to the side. A line of another
 * column, level with the point but further away, is so never taken before
 * the lines right above and below it. `widthOf` measures how wide a text
 * is written in the font of the layer ([`measurerOf`]): a word is
 * stretched evenly to its printed width, so its letters lie across it in
 * the proportion they are written in.
 *
 * | The point, and the lines by their boxes (across, down) | The place            |
 * | ------------------------------------------------------ | -------------------- |
 * | a page without words                                   | none                 |
 * | within a word                                          | before the letter    |
 * |                                                        | whose left edge is   |
 * |                                                        | nearest, or after    |
 * |                                                        | the last             |
 * | within a word, no means to measure, or nothing         | its start or its     |
 * | measured                                               | end, whichever is    |
 * |                                                        | nearer               |
 * | within a word with a letter of several units, as an    | never within that    |
 * | emoji or a letter with a mark set on it                | letter               |
 * | within a word written from right to left               | as any other, from   |
 * |                                                        | its left edge: such  |
 * |                                                        | text is not told     |
 * |                                                        | apart                |
 * | between two words of a line                            | the end of the one   |
 * |                                                        | before or the start  |
 * |                                                        | of the one after,    |
 * |                                                        | whichever is nearer; |
 * |                                                        | the end at the       |
 * |                                                        | middle               |
 * | left of a line, level with it                          | its start            |
 * | right of a line, level with it                         | its end              |
 * | (150, 46); a line 20..60, 40..52, and a longer one     | the end of the first |
 * | above it, 20..200, 20..32                              | line: of one column  |
 * |                                                        | with the longer, and |
 * |                                                        | level with the point |
 * | between two lines below each other                     | in the nearer one,   |
 * |                                                        | below the point; in  |
 * |                                                        | the upper at the     |
 * |                                                        | middle               |
 * | above all lines, or below all                          | in the first line,   |
 * |                                                        | or the last, there   |
 * | (50, 56); two lines 20..100, 40..52 and 60..72, and    | in the upper of the  |
 * | one of another column level with the point, 140..220,  | two, below the       |
 * | 50..62                                                 | point: 4 above, the  |
 * |                                                        | other 90 to the side |
 * | (130, 46); a line 20..100, 40..52, and two beside it,  | the start of the     |
 * | 140..220, 30..42 and 140..220, 50..62                  | upper of the two: 10 |
 * |                                                        | to the side and 4    |
 * |                                                        | above, not 30 to the |
 * |                                                        | side                 |
 * | (110, 46), the same lines                              | the end of the line  |
 * |                                                        | level with it: 10 to |
 * |                                                        | the side, not 30 and |
 * |                                                        | 4 above              |
 * | (130, 46); the line 20..100, 40..52, and one beside    | the end of the line  |
 * | it far above, 140..220, 10..22                         | level with it: 30 to |
 * |                                                        | the side, not 10 and |
 * |                                                        | 24 above             |
 * | outside the page                                       | as anywhere: the     |
 * |                                                        | nearest place        |
 */
export function nearestPlace(
  words: readonly PlacedWord[],
  at: Point,
  widthOf?: (text: string) => number,
): TextPlace | undefined {
  const lines = lineBoxes(words);
  const above = (line: LineBox): number => outside(at.y, line.top, line.bottom);
  const beside = (line: LineBox): number => outside(at.x, line.left, line.right);
  const near = nearest(lines, (line) => above(line) + beside(line), above);
  if (near === undefined) {
    return undefined;
  }
  const line =
    nearest(
      lines.filter((other) => other.left < near.right && near.left < other.right),
      above,
      beside,
    ) ?? near;
  const inLine = words
    .slice(line.first, line.last + 1)
    .map((word, index) => ({ word, index: line.first + index }));
  const found = nearest(
    inLine,
    ({ word }) => outside(at.x, word.left, word.left + word.width),
    () => 0,
  );
  if (found === undefined) {
    return undefined;
  }
  const share =
    found.word.width > 0
      ? Math.min(Math.max((at.x - found.word.left) / found.word.width, 0), 1)
      : 0;
  return { word: found.index, offset: offsetAcross(found.word.text, share, widthOf) };
}

/** The layer of text over a page, as what keeps a selection knows it. */
interface LaidLayer {
  readonly element: HTMLElement;
  /** Its words as they are placed now. */
  readonly words: () => readonly PlacedWord[];
  /** What measures how wide a text is written in its font, once there is that. */
  readonly widthOf: () => ((text: string) => number) | undefined;
  /**
   * Its words as they were found in it last, for the words they were found
   * for: asked for anew only once those change.
   */
  found?: { readonly of: readonly PlacedWord[]; readonly all: Element[] };
  /**
   * Takes a press of the mouse as one on the layer, wherever it fell: from
   * when its selection is kept.
   */
  pressed?: (event: MouseEvent) => void;
}

/**
 * The layers of the pages there are, each from when its selection is kept
 * until that stops: a selection drawn from one of them follows the pointer
 * over them all.
 */
const LAYERS = new Set<LaidLayer>();

/**
 * The layers of the pages that lie in `around`: those of one view, where
 * that is what scrolls them. The layers of another view are none of them,
 * as those of a document shown in a tab that is not seen: its pages stay
 * laid where the pages seen lie.
 */
function layersIn(around: Element): LaidLayer[] {
  return [...LAYERS].filter((layer) => around.contains(layer.element));
}

/** The text of each word of `layer`, in the order the page is read. */
function spansOf(layer: LaidLayer): Element[] {
  const of = layer.words();
  if (layer.found?.of !== of) {
    layer.found = { of, all: [...layer.element.querySelectorAll(`.${WORD_CLASS}`)] };
  }
  return layer.found.all;
}

/**
 * The place in the text of `layer` nearest to `at`, a point of the window,
 * nothing selected there: none in a page without words.
 */
function placeIn(layer: LaidLayer, at: Point): Range | undefined {
  const box = layer.element.getBoundingClientRect();
  const place = nearestPlace(
    layer.words(),
    { x: at.x - box.left, y: at.y - box.top },
    layer.widthOf(),
  );
  const text = place === undefined ? undefined : spansOf(layer)[place.word]?.firstChild;
  return place === undefined || text === null || text === undefined
    ? undefined
    : caretRange(text, Math.min(place.offset, text.textContent?.length ?? 0));
}

/**
 * The one of `layers` whose page lies nearest to `at`, a point of the
 * window, how far it lies to the side and how far above or below added;
 * of several as near the uppermost. None of none.
 */
function nearestLayer(layers: readonly LaidLayer[], at: Point): LaidLayer | undefined {
  return nearest(
    layers.map((layer) => ({ layer, box: layer.element.getBoundingClientRect() })),
    ({ box }) => outside(at.y, box.top, box.bottom) + outside(at.x, box.left, box.right),
    ({ box }) => box.top,
  )?.layer;
}

/** What an element scrolls its content with, as its style names it. */
const SCROLLING: ReadonlySet<string> = new Set(['auto', 'scroll', 'overlay']);

/** The view some pages are seen in: what scrolls them, and its box in the window. */
interface View {
  readonly scroller: Element;
  readonly box: DOMRect;
}

/**
 * The view `element` is seen in: the nearest element around it that
 * scrolls its content, else the window, with what scrolls the document.
 */
function viewOf(element: Element): View {
  for (let around = element.parentElement; around !== null; around = around.parentElement) {
    const style = getComputedStyle(around);
    if (
      around !== document.documentElement &&
      around !== document.body &&
      (SCROLLING.has(style.overflowY) || SCROLLING.has(style.overflowX))
    ) {
      return { scroller: around, box: around.getBoundingClientRect() };
    }
  }
  return {
    scroller: document.scrollingElement ?? document.documentElement,
    box: new DOMRect(0, 0, window.innerWidth, window.innerHeight),
  };
}

/**
 * Gives the focus to what a press on `element` gives it to where an engine
 * acts on the press, the view not scrolled for it: the keys that copy or
 * select then go where they go after any other press there.
 *
 * | Around `element`                           | The focus                    |
 * | ------------------------------------------ | ---------------------------- |
 * | an element that takes the focus            | on the nearest such          |
 * | that element has the focus already         | stays                        |
 * | none, another element has the focus        | taken from that one          |
 * | none, nothing has the focus                | stays with the document      |
 * | an element that takes it, further out      | on that one: an element is   |
 * | than one that does not                     | asked, not guessed at        |
 */
function focusAround(element: Element): void {
  for (let around: Element | null = element; around !== null; around = around.parentElement) {
    if (around instanceof HTMLElement) {
      around.focus({ preventScroll: true });
      if (document.activeElement === around) {
        return;
      }
    }
  }
  if (document.activeElement instanceof HTMLElement) {
    document.activeElement.blur();
  }
}

/**
 * A place the pointer is told of: where in the window, and what lies
 * under it there as the event of the mouse names it. An event names what
 * the engine found under the pointer for it; one that names no element,
 * as one a script makes for the window, leaves that to be asked.
 */
interface ToldPlace {
  readonly at: Point;
  readonly under: EventTarget | null;
}

/**
 * Where a selection drawn from the layer `from` ends with the pointer at
 * `told`: the place in the text nearest to it, of the page it stands over,
 * or of the page nearest to it where it stands between the pages, beside
 * them, over a page without words or beyond the view they are seen in.
 * None where something covers the pages there: the selection stays as it
 * was. Which page the pointer stands over is told by the boxes of the
 * layers, and what covers the pages by what the event names under the
 * pointer: the engine is asked for neither. What it takes to tell what
 * lies at a point grows with the pages laid, as does what it asks itself
 * for each move of the mouse: each layer is cut off at its page, so the
 * words of a page the point does not fall on are passed by, but every
 * page is still looked at.
 *
 * | The pointer                                  | The place                 |
 * | -------------------------------------------- | ------------------------- |
 * | over a page, on a word or on empty paper     | the nearest in that page  |
 * | over what lies over a page and lets the      | as without it: the event  |
 * | pointer through                              | names what lies below it  |
 * | between two pages or beside them, over what  | the nearest in the page   |
 * | the pages lie in                             | with words nearest to it; |
 * |                                              | of two as near the upper  |
 * | over a page without words, as a scanned one  | the same: as between the  |
 * | with a layer of no text laid over it         | pages                     |
 * | beyond the view the pages are seen in, as    | the same, wherever the    |
 * | over a toolbar or outside the window         | pages lie beyond the view |
 * | within the view, over what covers the pages  | none                      |
 * | over a page no layer of text is laid over,   | none: not told apart from |
 * | as one whose text is not there yet           | what covers the pages     |
 * | told of by an event that names no element    | as the engine tells what  |
 * |                                              | lies there, asked once    |
 * | a page of another view lying as near, or     | not counted: the place is |
 * | nearer, as one of a tab that is not seen     | in a page of the view of  |
 * |                                              | `from`                    |
 * | no page with words in the view               | none                      |
 */
function placeOver(from: HTMLElement, told: ToldPlace): Range | undefined {
  const { at } = told;
  const { scroller, box: view } = viewOf(from);
  const layers = layersIn(scroller);
  if (at.x >= view.left && at.x <= view.right && at.y >= view.top && at.y <= view.bottom) {
    const under =
      told.under instanceof Element ? told.under : document.elementFromPoint(at.x, at.y);
    // Over a page, or over what the pages lie in: not over what covers them.
    const onThePages =
      under === null ||
      layers.some((each) => each.element.contains(under) || under.contains(each.element));
    if (!onThePages) {
      return undefined;
    }
  }
  const near = nearestLayer(
    layers.filter((layer) => layer.words().length > 0),
    at,
  );
  return near === undefined ? undefined : placeIn(near, at);
}

/**
 * Hears the presses beside the pages ([`pressedBeside`]) for as long as
 * there are layers; what stops it.
 */
let besideHeard: AbortController | undefined;

/**
 * Takes a press of the mouse between the pages or beside them, on what
 * they lie in, as one on the paper of the page nearest to it: the engine
 * would draw a selection of its own from there, and scroll the view by
 * itself. Heard at the window, after the layers: a press on a layer is
 * that layer's.
 *
 * | The press                                    | Taken                     |
 * | -------------------------------------------- | ------------------------- |
 * | on a layer, a word or empty paper            | not here: by that layer   |
 * | between the pages or beside them, on what    | as one on the page with   |
 * | they lie in within the view                  | words nearest to it; of   |
 * |                                              | two as near the upper     |
 * | the same, no page with words                 | as one on the page        |
 * |                                              | nearest to it: nothing    |
 * |                                              | selected                  |
 * | on what the view itself lies in, around it   | as the engine leaves it   |
 * | on a page no layer of text is laid over, or  | as the engine leaves it:  |
 * | on anything else that holds no page          | not told apart from what  |
 * |                                              | covers the pages          |
 * | with another button, or as a context menu is | as the engine leaves it:  |
 * | asked for                                    | the layer leaves it so    |
 * | named by its event as on no element          | as the engine leaves it   |
 * | kept from the engine already, by whatever    | not taken: it is that     |
 * | heard it before                              | one's                     |
 * | within a view, the pages of another view     | as one on the nearest     |
 * | lying as near, as those of a tab not seen    | page of the view pressed  |
 */
function pressedBeside(event: MouseEvent): void {
  const { target } = event;
  if (
    event.defaultPrevented ||
    !(target instanceof Element) ||
    [...LAYERS].some((layer) => layer.element.contains(target))
  ) {
    return;
  }
  // The pages of the view pressed in: what is pressed holds them.
  const layers = layersIn(target);
  const at = { x: event.clientX, y: event.clientY };
  const withWords = layers.filter((layer) => layer.words().length > 0);
  const near = nearestLayer(withWords.length > 0 ? withWords : layers, at);
  if (near !== undefined && viewOf(near.element).scroller.contains(target)) {
    near.pressed?.(event);
  }
}

/**
 * Selects the text of all the pages in `around`, from the first word to
 * the last as the pages are read, the view not scrolled for it; whether
 * there was a word to select.
 *
 * | The pages in `around`                  | Selected                     |
 * | -------------------------------------- | ---------------------------- |
 * | pages with words                       | from the start of the first  |
 * |                                        | word to the end of the last  |
 * | pages without words between them       | passed over: they hold no    |
 * |                                        | text                         |
 * | no word at all, or no page             | nothing changes              |
 * | pages of another view, not in `around` | not selected                 |
 */
export function selectAllWords(around: Element): boolean {
  const words = around.querySelectorAll(`.${WORD_CLASS}`);
  const first = words[0]?.firstChild ?? null;
  const last = words[words.length - 1]?.firstChild ?? null;
  const selection = document.getSelection();
  if (first === null || last === null || selection === null) {
    return false;
  }
  selection.setBaseAndExtent(first, 0, last, last.textContent?.length ?? 0);
  return true;
}

/** What is selected, as a selection names it: from where to where. */
interface Selected {
  readonly from: Node;
  readonly fromOffset: number;
  readonly until: Node;
  readonly untilOffset: number;
}

/** What is selected now, where it is more than a place in the text. */
function selectedNow(): Selected | undefined {
  const selection = document.getSelection();
  const from = selection?.anchorNode ?? null;
  const until = selection?.focusNode ?? null;
  return selection === null || selection.isCollapsed || from === null || until === null
    ? undefined
    : { from, fromOffset: selection.anchorOffset, until, untilOffset: selection.focusOffset };
}

/**
 * Selects `what` again, as it was selected, where it is not selected so
 * now and its text is still there.
 */
function selectAgain(what: Selected): void {
  const selection = document.getSelection();
  if (
    selection !== null &&
    what.from.isConnected &&
    what.until.isConnected &&
    (selection.anchorNode !== what.from ||
      selection.anchorOffset !== what.fromOffset ||
      selection.focusNode !== what.until ||
      selection.focusOffset !== what.untilOffset)
  ) {
    selection.setBaseAndExtent(what.from, what.fromOffset, what.until, what.untilOffset);
  }
}

/**
 * What a press of the main button on a layer begins: a selection drawn
 * from there, nothing, or what the engine makes of it.
 */
type Begun = 'drawn' | 'nothing' | 'engine';

/**
 * Draws a selection with the mouse from the text of `layer` over the words
 * of the pages, in place of the engine: a press on the layer is kept from
 * it, so that the layer alone sets the selection. Wherever the pointer
 * stands, on a word, on empty paper, between the pages or beyond the view,
 * the selection ends at the place in the text nearest to it
 * ([`placeOver`], [`nearestPlace`]), as it does in an editor; an engine
 * would let it jump to the end of a page over empty paper. That place is
 * reckoned from the boxes of the words and of the pages, and what lies
 * under the pointer is taken from the events of the mouse. Over what
 * covers the pages the selection stays as it was. Where it begins and ends
 * is held here from the press on. It is drawn before the next frame once
 * the pointer is told of elsewhere or the pages have moved under it, and
 * otherwise left alone: what a command selects meanwhile stays until then.
 * As the engine no longer scrolls the view under a pointer held beyond its
 * edge, that is done here ([`edgeScroll`]), along both axes, and the
 * selection grows with what comes into view. The pointer is not captured
 * for it: captured, its events would name the layer and no longer what
 * lies under the pointer. The engines the tests run in tell of the moves
 * and of the release of a button pressed in the window also outside it.
 * `words` gives the words of the layer as they are placed now, `widthOf`
 * what measures how wide a text is written in its font, once there is
 * that. Returns what stops it.
 *
 * | What happens                                  | The selection              |
 * | --------------------------------------------- | -------------------------- |
 * | the button pressed on a word                  | begins at the place in it  |
 * |                                               | nearest to the press       |
 * | pressed on empty paper of the page            | begins at the place in the |
 * |                                               | text nearest to the press, |
 * |                                               | nothing selected yet       |
 * | pressed on a page without words               | nothing selected, and none |
 * |                                               | drawn from there           |
 * | pressed between the pages or beside them, on  | as pressed on the paper of |
 * | what they lie in within the view              | the page with words        |
 * |                                               | nearest to the press       |
 * |                                               | ([`pressedBeside`])        |
 * | pressed twice on a word                       | that word, and all up to   |
 * |                                               | the pointer                |
 * | pressed three times or more on a word         | its line, and all up to    |
 * |                                               | the pointer                |
 * | pressed twice or more on empty paper          | as pressed once: no word   |
 * |                                               | or line beside it is taken |
 * | pressed with Shift held, on a word, on empty  | from where it began before |
 * | paper or on a page without words              | to the place nearest to    |
 * |                                               | the press                  |
 * | pressed with Shift held, nothing begun in a   | as pressed without Shift   |
 * | word of a page before                         |                            |
 * | pressed with Shift held, what is selected     | as pressed without Shift:  |
 * | begun in a word of another view, as of a tab  | never drawn from one view  |
 * | that is not seen                              | into another               |
 * | pressed with Ctrl or Meta held                | as without: never several  |
 * |                                               | selections at once         |
 * | pressed as a context menu is asked for, as    | as the engine leaves it    |
 * | with Ctrl held on macOS                       |                            |
 * | pressed once on a word within selected text   | gripped: left to the       |
 * |                                               | engine, which may drag the |
 * |                                               | layer from there           |
 * | the pointer moved on from such a grip, the    | dragged: the text selected |
 * | engine beginning to drag the layer            | at the grip carried as     |
 * |                                               | plain text, to be copied   |
 * |                                               | where it is dropped; left  |
 * |                                               | selected                   |
 * | the engine changing what is selected as the   | selected again as it was   |
 * | pointer moves after the grip, before the drag | at the grip, before the    |
 * | or through it                                 | next frame is drawn        |
 * | the drag ended, dropped or not                | gripped no more: left as   |
 * |                                               | it is, as in the field the |
 * |                                               | text was dropped into      |
 * | the button let go after a grip, no drag begun | nothing selected but the   |
 * |                                               | place let go at: a click   |
 * | the window left after a grip                  | gripped no more            |
 * | the pointer moved with no button held after a | gripped no more: let go    |
 * | grip, no drag begun                           | where no event told of it. |
 * |                                               | What is selected is left   |
 * |                                               | as it is                   |
 * | a drag of the layer begun without a grip, or  | refused: it would carry    |
 * | with no data to carry                         | nothing                    |
 * | any other press of the main button on the     | kept from the engine; the  |
 * | layer                                         | focus goes where the       |
 * |                                               | engine would give it, the  |
 * |                                               | view not scrolled for it   |
 * | pressed and let go on empty paper, once or    | nothing selected           |
 * | more                                          |                            |
 * | the pointer moved over a page, the one        | ends at the place in the   |
 * | pressed on or another, a word or empty paper  | text of that page nearest  |
 * |                                               | to it                      |
 * | moved between two pages, beside them, or      | ends at the place nearest  |
 * | beyond the view they are seen in              | to it in the page nearest  |
 * |                                               | to it                      |
 * | moved over what covers the pages within the   | as it was                  |
 * | view                                          |                            |
 * | told of over what covers the pages next after | ends at the place nearest  |
 * | other places, none of them followed yet       | to the last of them that   |
 * |                                               | nothing covers             |
 * | moved over what lies over a page and lets the | as without it              |
 * | pointer through, as a mark                    |                            |
 * | the pointer resting, the button held          | as it was                  |
 * | told of again where it was told of last, the  | as it was                  |
 * | page not moved under it since                 |                            |
 * | the view scrolled under a resting pointer, as | ends at the place nearest  |
 * | by the wheel, the button held, or the page    | to where the pointer       |
 * | shown larger or smaller                       | stands on the pages then   |
 * | the pointer held beyond an edge of the view,  | the view scrolls that way, |
 * | above, below or beside it                     | faster the further out,    |
 * |                                               | and the selection grows    |
 * |                                               | with what comes into view  |
 * | held beyond an edge, the view at its end that | as it was; nothing scrolls |
 * | way, or not scrolling that way at all         |                            |
 * | the view scrolled back from its end, as by    | scrolled on from then, by  |
 * | the wheel, the pointer still held beyond that | the time passed since: not |
 * | edge                                          | by the time it stood there |
 * | held beyond a corner of the view              | scrolled along both axes   |
 * | brought back within the view                  | scrolled no further        |
 * | a command selecting something else while the  | left as the command set    |
 * | button is held                                | it, until the pointer is   |
 * |                                               | told of elsewhere or the   |
 * |                                               | pages move under it        |
 * | the same, the view scrolling under a pointer  | drawn on over it with the  |
 * | held beyond its edge                          | next frame                 |
 * | the page moved under a resting pointer,       | as it was, until the       |
 * | neither scrolled nor resized                  | pointer is told of, also   |
 * |                                               | where it was told of last, |
 * |                                               | as by the button let go:   |
 * |                                               | nothing else tells of it   |
 * | the button let go where the pointer was told  | left as it is, also as a   |
 * | of last, the page not moved under it since    | command set it since       |
 * | the button let go elsewhere                   | ends at the place nearest  |
 * |                                               | to there                   |
 * | the engine taking the selection away with the | put back with the next     |
 * | release, as one does at times                 | frame, as it was at the    |
 * |                                               | release                    |
 * | something else selecting nothing between the  | put back too: not told     |
 * | release and the next frame                    | apart from the engine      |
 * | the button let go where no event tells, the   | scrolled on until the view |
 * | pointer beyond an edge of the view            | is at its end that way, or |
 * |                                               | until one of the next four |
 * |                                               | rows tells of it           |
 * | the pointer moved with no button held         | no longer drawn, nor       |
 * |                                               | scrolled                   |
 * | the main button pressed anew, the one held    | no longer drawn: it was    |
 * | never told of as let go                       | let go untold; drawn anew  |
 * |                                               | where pressed on the layer |
 * | a key pressed that is no modifier, or a       | no longer drawn: the       |
 * | context menu opened, the button still held    | button may have been let   |
 * |                                               | go where no event tells    |
 * | the window left for another                   | no longer drawn            |
 * | let go untold, pressed anew outside the       | drawn on as before: not    |
 * | window and moved in, the button held          | told apart from a pointer  |
 * |                                               | that never let go          |
 * | a key pressed that the engine cannot tell     | drawn on as before: it may |
 * |                                               | be a modifier              |
 * | a key pressed that an input method takes      | drawn on where the engine  |
 * |                                               | cannot tell the key, no    |
 * |                                               | longer where it names it   |
 * |                                               | as taken so: the engines   |
 * |                                               | differ, and it is left so  |
 * | a selection begun outside the view, or on a   | as the engine draws it     |
 * | page no layer is laid over, drawn over it     |                            |
 * | another button pressed or let go meanwhile    | drawn on as before         |
 * | no means to measure how wide a text is        | begins and ends with whole |
 * | written                                       | words, by the nearer end   |
 * | the words laid anew while drawing, the one    | left as it is              |
 * | the selection began in taken away             |                            |
 * | the page the selection ends in taken away     | from where it began alone, |
 * | while drawing                                 | until the pointer is       |
 * |                                               | followed again             |
 * | the layer taken away while drawing            | left as it is              |
 */
export function keepSelectionToWords(
  layer: HTMLElement,
  words: () => readonly PlacedWord[],
  widthOf: () => ((text: string) => number) | undefined = () => undefined,
): () => void {
  const stop = new AbortController();
  const { signal } = stop;
  const wordClass = `.${WORD_CLASS}`;
  const laid: LaidLayer = { element: layer, words, widthOf };
  LAYERS.add(laid);
  if (besideHeard === undefined) {
    besideHeard = new AbortController();
    window.addEventListener('mousedown', pressedBeside, { signal: besideHeard.signal });
  }
  let drawing = false;
  // What the press selected, from which the selection is drawn: nothing
  // while none is drawn from the layer.
  let held: Range | undefined;
  // Where the selection ends: at the place nearest to where the pointer
  // was followed last.
  let end: Range | undefined;
  // Where the pointer was told of last, and at which places since it was
  // followed last; and whether the pages have moved under it since.
  let pointer: ToldPlace | undefined;
  let way: ToldPlace[] = [];
  let moved = false;
  // Where on the page the pointer stood when it was followed last: the
  // page may move under a pointer that rests.
  let followedAt: Point | undefined;
  // What was selected as the button was let go, until the frame after: to
  // be put back where the engine takes it away with the release.
  let kept: Selected | undefined;
  // What was selected as a press within it gripped it, until the button
  // is let go or the drag from there ends: what such a drag carries. And
  // whether that drag has begun, and the frame it is selected again
  // before.
  let gripped: Selected | undefined;
  let dragging = false;
  let holding: number | undefined;
  let frame: number | undefined;
  // When the view was last scrolled under a pointer beyond its edge, as
  // the frames tell the time; and the parts of a pixel not scrolled yet,
  // as a view scrolls by whole pixels.
  let scrolledAt: number | undefined;
  let owed: Point = { x: 0, y: 0 };

  /** From the start of the word `first` to the end of the word `last`. */
  const rangeOver = (first: number, last: number): Range | undefined => {
    const all = spansOf(laid);
    const from = all[first]?.firstChild;
    const to = all[last]?.firstChild;
    if (from === null || from === undefined || to === null || to === undefined) {
      return undefined;
    }
    const range = caretRange(from, 0);
    range.setEnd(to, to.textContent?.length ?? 0);
    return range;
  };

  /** Where `at`, a point of the window, lies on the page. */
  const onPage = (at: Point): Point => {
    const box = layer.getBoundingClientRect();
    return { x: at.x - box.left, y: at.y - box.top };
  };

  /** Whether `node` is of a word of a page that is still there. */
  const inWord = (node: Node): boolean => {
    const within = node instanceof Element ? node : node.parentElement;
    return node.isConnected && (within?.closest(wordClass) ?? null) !== null;
  };

  /**
   * Whether `range` still stands in the words of the pages: where a word
   * it stood in is taken away, it moves out of the words, to their layer.
   */
  const stands = (range: Range): boolean =>
    inWord(range.startContainer) && inWord(range.endContainer);

  /** Draws the selection from what is held to where it ends. */
  const draw = (): void => {
    const selection = document.getSelection();
    if (selection === null || held === undefined || !stands(held)) {
      return;
    }
    // Where it ended before a press with Shift held may be outside the
    // words, as in a gap between them.
    const to = end?.startContainer.isConnected === true ? end : undefined;
    const before = to !== undefined && to.compareBoundaryPoints(Range.START_TO_START, held) < 0;
    const after = to !== undefined && to.compareBoundaryPoints(Range.END_TO_END, held) > 0;
    const from = before ? held.endContainer : held.startContainer;
    const fromOffset = before ? held.endOffset : held.startOffset;
    const until = to !== undefined && (before || after) ? to.startContainer : held.endContainer;
    const untilOffset = to !== undefined && (before || after) ? to.startOffset : held.endOffset;
    // Left alone where it is drawn so already: nothing is told of a change
    // that is none.
    if (
      selection.anchorNode !== from ||
      selection.anchorOffset !== fromOffset ||
      selection.focusNode !== until ||
      selection.focusOffset !== untilOffset
    ) {
      selection.setBaseAndExtent(from, fromOffset, until, untilOffset);
    }
  };

  /**
   * Puts back what was selected as the button was let go, where nothing
   * is selected any more. Measured in one engine, a selection drawn here
   * was at times taken away with the release: where an earlier press
   * within selected text had been left to the engine, and the button was
   * let go at the very place of that press.
   */
  const putBack = (): void => {
    if (kept !== undefined && document.getSelection()?.isCollapsed === true) {
      selectAgain(kept);
    }
  };

  /**
   * Takes where the selection ends from where the pointer stands, once it
   * was told of or the pages have moved under it since it was followed
   * last; whether there was that. A pointer moved fast is told of at
   * several places before a frame: where something covers the pages at the
   * last of them, the selection ends by the last before it that nothing
   * covers.
   */
  const follow = (): boolean => {
    const last = pointer;
    if (last === undefined || (way.length === 0 && !moved)) {
      return false;
    }
    // Where the pages have moved under a pointer that rests, what covered
    // them there before still does: it moves with the window, not with
    // them.
    const places = [...way, last];
    way = [];
    moved = false;
    followedAt = onPage(last.at);
    for (let before = places.length - 1; before >= 0; before -= 1) {
      const place = places[before];
      const found = place === undefined ? undefined : placeOver(layer, place);
      if (found !== undefined) {
        end = found;
        break;
      }
    }
    return true;
  };

  /** Scrolls the view no further under a pointer beyond its edge. */
  const rest = (): void => {
    scrolledAt = undefined;
    owed = { x: 0, y: 0 };
  };

  /**
   * Scrolls the view on under a pointer held beyond its edge, by the time
   * passed since it was scrolled last, `now` as the frames tell the time;
   * whether it is to be scrolled on with the next frame. Along an axis the
   * view does not scroll further, it is not: scrolled by a pixel or more,
   * the view stayed where it was.
   */
  const scrollOn = (now: number): boolean => {
    const at = pointer?.at;
    if (!drawing || at === undefined) {
      rest();
      return false;
    }
    const { scroller, box } = viewOf(layer);
    const beyond = {
      x: beyondSpan(at.x, box.left, box.right),
      y: beyondSpan(at.y, box.top, box.bottom),
    };
    if (beyond.x === 0 && beyond.y === 0) {
      rest();
      return false;
    }
    const passed = scrolledAt === undefined ? 0 : now - scrolledAt;
    scrolledAt = now;
    const due = {
      x: beyond.x === 0 ? 0 : owed.x + edgeScroll(beyond.x, passed),
      y: beyond.y === 0 ? 0 : owed.y + edgeScroll(beyond.y, passed),
    };
    const by = { x: Math.trunc(due.x), y: Math.trunc(due.y) };
    owed = { x: due.x - by.x, y: due.y - by.y };
    const from = { x: scroller.scrollLeft, y: scroller.scrollTop };
    if (by.x !== 0 || by.y !== 0) {
      scroller.scrollBy({ left: by.x, top: by.y, behavior: 'instant' });
    }
    const went = { x: scroller.scrollLeft !== from.x, y: scroller.scrollTop !== from.y };
    if (went.x || went.y) {
      moved = true;
    }
    const on =
      (beyond.x !== 0 && (by.x === 0 || went.x)) || (beyond.y !== 0 && (by.y === 0 || went.y));
    // Scrolled on later, as once the view is scrolled back from its end,
    // the time it stood meanwhile does not count.
    if (!on) {
      rest();
    }
    return on;
  };

  // The selection is drawn before the next frame, for all the places the
  // pointer was told of until then at once, and the view scrolled on with
  // every frame for as long as the pointer is held beyond its edge. After
  // the button is let go, what was selected then is seen to once more.
  const beforeNextFrame = (): void => {
    frame ??= requestAnimationFrame((now) => {
      frame = undefined;
      if (follow()) {
        draw();
      } else {
        putBack();
      }
      kept = undefined;
      if (scrollOn(now)) {
        beforeNextFrame();
      }
    });
  };

  /**
   * Whether the pointer at `at`, a point of the window, was told of there
   * last and nothing has changed since: it is to be followed there
   * already, or it stands on the page where it was followed last.
   */
  const toldAlready = (at: Point): boolean => {
    if (pointer?.at.x !== at.x || pointer.at.y !== at.y) {
      return false;
    }
    const here = way.length > 0 ? undefined : onPage(at);
    return here === undefined || (followedAt?.x === here.x && followedAt.y === here.y);
  };

  /**
   * Takes note of where the pointer is told of, by an event of the mouse:
   * not where that changes nothing ([`toldAlready`]).
   */
  const tell = (event: MouseEvent): void => {
    const at = { x: event.clientX, y: event.clientY };
    if (toldAlready(at)) {
      return;
    }
    pointer = { at, under: event.target };
    way.push(pointer);
    beforeNextFrame();
  };

  /**
   * Takes what a press of the button at `at`, `presses` times in a row
   * and on `pressed`, selects as what the selection is drawn from; what
   * the press begins.
   */
  const press = (
    at: Point,
    pressed: EventTarget | null,
    presses: number,
    shift: boolean,
  ): Begun => {
    const selection = document.getSelection();
    held = undefined;
    end = undefined;
    pointer = undefined;
    followedAt = undefined;
    kept = undefined;
    way = [];
    moved = false;
    const anchor = selection?.anchorNode ?? null;
    if (
      shift &&
      selection !== null &&
      anchor !== null &&
      inWord(anchor) &&
      viewOf(layer).scroller.contains(anchor)
    ) {
      const focus = selection.focusNode;
      held = caretRange(anchor, selection.anchorOffset);
      end = focus === null ? undefined : caretRange(focus, selection.focusOffset);
      return 'drawn';
    }
    const word = pressed instanceof Element ? (pressed.closest(wordClass) ?? undefined) : undefined;
    if (word !== undefined && presses >= DOUBLE_CLICK) {
      const index = spansOf(laid).indexOf(word);
      const placed = words();
      const line = placed[index]?.line;
      held =
        presses === DOUBLE_CLICK
          ? rangeOver(index, index)
          : rangeOver(
              placed.findIndex((each) => each.line === line),
              placed.findLastIndex((each) => each.line === line),
            );
      return held === undefined ? 'nothing' : 'drawn';
    }
    const caret = placeIn(laid, at);
    if (caret === undefined) {
      selection?.removeAllRanges();
      return 'nothing';
    }
    const selected =
      selection === null || selection.isCollapsed || selection.rangeCount === 0
        ? undefined
        : selection.getRangeAt(0);
    if (
      word !== undefined &&
      selected?.isPointInRange(caret.startContainer, caret.startOffset) === true
    ) {
      return 'engine';
    }
    held = caret;
    return 'drawn';
  };

  /** Grips selected text no more, dragged or not. */
  const letGo = (): void => {
    gripped = undefined;
    dragging = false;
    if (holding !== undefined) {
      cancelAnimationFrame(holding);
      holding = undefined;
    }
  };

  /**
   * Selects again what was gripped before the next frame is drawn: an
   * engine selects on as the pointer moves with the button held, between
   * the press and the drag and, in one engine, on through the drag. Put
   * right before the frame, nothing of that is seen.
   */
  const hold = (): void => {
    holding ??= requestAnimationFrame(() => {
      holding = undefined;
      if (gripped !== undefined) {
        selectAgain(gripped);
      }
    });
  };

  // Where the button may have been let go untold, the selection is left
  // to whatever changed it since: not drawn once more.
  const endDrawing = (): void => {
    drawing = false;
    kept = undefined;
    letGo();
    way = [];
    moved = false;
    rest();
    if (frame !== undefined) {
      cancelAnimationFrame(frame);
      frame = undefined;
    }
  };

  // Heard before anything else hears the press, the layer too, and also
  // where something keeps it from going further.
  window.addEventListener(
    'mousedown',
    (event) => {
      if (drawing && event.button === MAIN_BUTTON) {
        endDrawing();
      }
    },
    { signal, capture: true },
  );
  // A press on the layer, or one beside the pages taken as one on it
  // ([`pressedBeside`]).
  laid.pressed = (event) => {
    if (event.button !== MAIN_BUTTON || asksForMenu(event, MAC_OS)) {
      return;
    }
    const at = { x: event.clientX, y: event.clientY };
    const begun = press(at, event.target, event.detail, event.shiftKey);
    if (begun === 'engine') {
      gripped = selectedNow();
      return;
    }
    // Kept from the engine, which would draw a selection of its own
    // from the press, and with that also from giving the focus.
    event.preventDefault();
    focusAround(event.target instanceof Element ? event.target : layer);
    drawing = begun === 'drawn';
    if (drawing) {
      tell(event);
    }
  };
  layer.addEventListener('mousedown', laid.pressed, { signal });
  window.addEventListener(
    'mousemove',
    (event) => {
      if (gripped !== undefined) {
        // The button let go where no event told of it: gripped no more,
        // and what is selected is left to whatever changes it. A drag has
        // the button held by itself, whatever the event counts.
        if (!dragging && (event.buttons & MAIN_BUTTON_HELD) === 0) {
          letGo();
        } else {
          hold();
        }
      }
      if (!drawing) {
        return;
      }
      if ((event.buttons & MAIN_BUTTON_HELD) === 0) {
        endDrawing();
        return;
      }
      tell(event);
    },
    { signal },
  );
  window.addEventListener(
    'mouseup',
    (event) => {
      if (event.button !== MAIN_BUTTON) {
        return;
      }
      if (gripped !== undefined && !dragging) {
        // Let go without a drag: a click within what is selected, which
        // leaves nothing selected but the place clicked, as in an editor.
        const place = placeIn(laid, { x: event.clientX, y: event.clientY });
        if (place !== undefined) {
          document
            .getSelection()
            ?.setBaseAndExtent(
              place.startContainer,
              place.startOffset,
              place.startContainer,
              place.startOffset,
            );
        }
      }
      letGo();
      if (!drawing) {
        return;
      }
      // Drawn once more, for where the button was let go, with the frame
      // to come: the view is scrolled no further then.
      tell(event);
      drawing = false;
      kept = selectedNow();
      beforeNextFrame();
    },
    { signal },
  );
  // The pages have moved under the pointer, which then stands elsewhere
  // on them. A scroll is told to what scrolls, and not on from there:
  // heard on its way down.
  const movedWhileDrawing = (): void => {
    if (drawing) {
      moved = true;
      beforeNextFrame();
    }
  };
  window.addEventListener('scroll', movedWhileDrawing, { signal, capture: true });
  const sized =
    typeof ResizeObserver === 'undefined' ? undefined : new ResizeObserver(movedWhileDrawing);
  sized?.observe(layer);
  // The layer can be dragged (TextLayer.svelte): a grip of selected text
  // drags it as an element is dragged, not as a selection. An engine shows
  // at the pointer what the program gives it for an element
  // (PdfView.svelte); one of them takes nothing given for a selection, and
  // shows of the unseen text nothing. What is dragged is what was selected
  // at the grip, carried as plain text and copied where it is dropped. An
  // engine may change what is selected between the press and the drag, and
  // on through it: it is selected again as it was ([`hold`]). A drag of the
  // layer that begins without a grip carries nothing, and is refused.
  layer.addEventListener(
    'dragstart',
    (event) => {
      const data = event.dataTransfer;
      if (gripped === undefined || data === null) {
        event.preventDefault();
        return;
      }
      selectAgain(gripped);
      dragging = true;
      data.setData(DRAGGED_KIND, document.getSelection()?.toString() ?? '');
      data.effectAllowed = DRAG_EFFECT;
    },
    { signal },
  );
  // Told of to what is dragged, again and again while it is: and once it
  // ends, dropped or not. Dropped into a field, what is selected is then
  // the text in the field, and stays so.
  layer.addEventListener('drag', hold, { signal });
  layer.addEventListener('dragend', letGo, { signal });
  window.addEventListener('blur', endDrawing, { signal });
  window.addEventListener('contextmenu', endDrawing, { signal });
  window.addEventListener(
    'keydown',
    (event) => {
      if (!mayBeHeldAlong(event.key)) {
        endDrawing();
      }
    },
    { signal },
  );
  return () => {
    stop.abort();
    sized?.disconnect();
    LAYERS.delete(laid);
    if (LAYERS.size === 0) {
      besideHeard?.abort();
      besideHeard = undefined;
    }
    if (frame !== undefined) {
      cancelAnimationFrame(frame);
    }
  };
}
