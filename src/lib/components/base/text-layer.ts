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

import type { PageText } from '#lib/ipc/bindings/PageText.ts';

import { MAC_OS } from './actions.ts';
import {
  asksForMenu,
  DOUBLE_CLICK,
  MAIN_BUTTON,
  MAIN_BUTTON_HELD,
  mayBeHeldAlong,
} from './pointer.ts';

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
 * Measures how wide words are written in `font`, the family of the layer, at
 * [`MEASURED_SIZE`], each word once; none where nothing can measure, as
 * without a canvas to draw on.
 */
export function measurerOf(font: string): ((word: string) => number) | undefined {
  const pen = document.createElement('canvas').getContext('2d');
  if (pen === null) {
    return undefined;
  }
  pen.font = `${String(MEASURED_SIZE)}px ${font}`;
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

/** What marks a word of a layer, from which its text is read. */
export const WORD_CLASS = 'text-layer__word';

/**
 * How far through a word, as a share of the way across it, a place counts
 * as just within it: where the way of the pointer enters a word or leaves
 * it, the place is asked for a little inside, not on its very edge.
 */
const EDGE_INSET = 0.01;

/**
 * How long a selection that is drawn is still put right before every frame
 * with the pointer told of no more and nothing to put right, in
 * milliseconds. Measured in the engines of the program, one that draws a
 * selection on by itself under a resting pointer does so again within 53
 * milliseconds at most; some ten times that, so that frames drawn late do
 * not end it while the engine still draws.
 */
export const QUIET_MS = 500;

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

/**
 * Where `at` falls in the text of the document as the engine tells it,
 * nothing selected there; nothing where the engine cannot tell.
 */
function caretFrom(at: Point): Range | undefined {
  // Engines tell it one way or the other, and not all of them both.
  const told: {
    caretPositionFromPoint?: (x: number, y: number) => CaretPosition | null;
    caretRangeFromPoint?: (x: number, y: number) => Range | null;
  } = document;
  const position = told.caretPositionFromPoint?.(at.x, at.y);
  if (position !== undefined) {
    return position === null ? undefined : caretRange(position.offsetNode, position.offset);
  }
  return told.caretRangeFromPoint?.(at.x, at.y) ?? undefined;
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
  return Math.max(low - value, 0, value - high);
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
 * Tells the letters of a text apart as a reader sees them: one that is
 * made of several units, as an emoji or a letter with a mark set on it, is
 * one letter.
 */
const LETTERS = new Intl.Segmenter(undefined, { granularity: 'grapheme' });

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

/** A word the pointer passed over on a straight way, and where on that way. */
export interface PassedWord {
  /** The word, counted from 0 among the words of the page. */
  readonly word: number;
  /** Where the way enters the word and leaves it, just within it. */
  readonly enters: Point;
  readonly leaves: Point;
}

/**
 * The words a pointer passed over on the straight way from `from` to `to`,
 * both in pixels from the top left corner of the page, in the order it
 * passed them: a pointer moved fast is told of at few places, and what lies
 * on the way between two of them it has passed over all the same.
 *
 * | The way                                    | Passed over                 |
 * | ------------------------------------------ | --------------------------- |
 * | a page without words                       | nothing                     |
 * | beginning or ending within a word          | that word, from where the   |
 * |                                            | way begins or to its end    |
 * | through a word from side to side           | that word                   |
 * | through several words                      | each, the one entered first |
 * |                                            | first                       |
 * | past a word, not touching its box          | nothing                     |
 * | along the very edge of a word              | that word: its edge is of   |
 * |                                            | it                          |
 * | through the corner of a word alone         | nothing: no way within it   |
 * | no way at all: from a place to itself      | the word that place is in   |
 */
export function passedOver(words: readonly PlacedWord[], from: Point, to: Point): PassedWord[] {
  const along = (share: number): Point => ({
    x: from.x + (to.x - from.x) * share,
    y: from.y + (to.y - from.y) * share,
  });
  // The share of the way that lies between two edges of a box, along one
  // axis: all of it where the way runs along that axis within them, none
  // where it runs along it outside.
  const within = (start: number, end: number, low: number, high: number): [number, number] => {
    if (start === end) {
      return start >= low && start <= high ? [0, 1] : [1, 0];
    }
    const first = (low - start) / (end - start);
    const second = (high - start) / (end - start);
    return [Math.min(first, second), Math.max(first, second)];
  };
  const still = from.x === to.x && from.y === to.y;
  return words
    .flatMap((word, index) => {
      const across = within(from.x, to.x, word.left, word.left + word.width);
      const down = within(from.y, to.y, word.top, word.top + word.height);
      const enters = Math.max(across[0], down[0], 0);
      const leaves = Math.min(across[1], down[1], 1);
      if (still ? enters > leaves : enters >= leaves) {
        return [];
      }
      const inset = (leaves - enters) * EDGE_INSET;
      return [
        { word: index, at: enters, enters: along(enters + inset), leaves: along(leaves - inset) },
      ];
    })
    .sort((one, other) => one.at - other.at)
    .map(({ word, enters, leaves }) => ({ word, enters, leaves }));
}

/**
 * Keeps a selection drawn with the mouse from the text of `layer` to the
 * words of the pages: anywhere but over a word, where most engines would
 * let it jump to the end of a page, it stays with the word the pointer
 * reached last, and grows again once the pointer reaches a word, of this
 * page or another. Nothing is guessed from where the words lie on the
 * page: which word a point on empty paper belongs to has no one answer.
 * What lies on the straight way between two places the pointer is told of
 * it has passed over ([`passedOver`]), as a pointer moved fast is told of
 * at few places. Where the selection begins and ends is held here from the
 * press on and the engine is not asked, as an engine forgets where it
 * began once the selection is changed for it. As engines draw a selection
 * on by themselves under a resting pointer, it is put right before every
 * frame while the button is held, for as long as the pointer is told of
 * or there is something to put right, and [`QUIET_MS`] longer. Then it is
 * left alone: a button let go where no event tells looks the same as a
 * pointer that rests, and what a command selects since is to stay. The
 * next move of the pointer with the button held puts it right again, as
 * does the view scrolling or the page shown larger or smaller, after
 * which an engine draws on by itself anew. The pointer is followed where
 * it is told of: while the view scrolls on under a pointer that rests,
 * the selection waits. `words` gives the words of the layer as they are
 * placed now. Returns what stops it.
 *
 * | What happens                                  | The selection              |
 * | --------------------------------------------- | -------------------------- |
 * | the button pressed on a word                  | begins where the press     |
 * |                                               | falls in that word         |
 * | pressed on empty paper                        | nothing selected, until    |
 * |                                               | the pointer reaches a word |
 * |                                               | or passes over one, and it |
 * |                                               | begins where it entered    |
 * | pressed twice on a word                       | that word, and all up to   |
 * |                                               | the pointer                |
 * | pressed three times or more on a word         | its line, and all up to    |
 * |                                               | the pointer                |
 * | pressed with Shift held                       | from where it began before |
 * |                                               | to the pointer             |
 * | pressed with Shift held on empty paper        | as it was                  |
 * | pressed with Shift held, nothing begun in a   | as the engine draws it     |
 * | word of a page before                         |                            |
 * | pressed with Ctrl or Meta held                | as without: never several  |
 * |                                               | selections at once         |
 * | pressed as a context menu is asked for, as    | as the engine leaves it    |
 * | with Ctrl held on macOS                       |                            |
 * | pressed once within selected text             | as the engine leaves it: a |
 * |                                               | click, or the text dragged |
 * | pressed once at the very edge of what is      | as the engine draws it:    |
 * | selected                                      | the engines differ on      |
 * |                                               | whether that is within     |
 * | pressed and let go on empty paper, once or    | nothing selected           |
 * | more                                          |                            |
 * | the pointer moved over a word, of this page   | ends where the pointer     |
 * | or another                                    | falls in that word         |
 * | moved off a word onto empty paper             | ends where the way of the  |
 * |                                               | pointer left that word     |
 * | moved over words of this page between two     | ends where the way left    |
 * | places the pointer is told of, onto paper     | the last of them           |
 * | moved on over empty paper, however far, also  | as it was: no word is      |
 * | back to the height of a line                  | guessed                    |
 * | moved over words of another page between two  | as it was: only a word it  |
 * | places told of                                | is told of in counts there |
 * | the pointer resting, the button held          | as it was, whatever the    |
 * |                                               | engine draws meanwhile     |
 * | the pointer resting, nothing to put right for | put right no more, until   |
 * | the quiet time                                | the pointer moves with the |
 * |                                               | button held, the view      |
 * |                                               | scrolls or the page is     |
 * |                                               | shown larger or smaller    |
 * | a command selecting something else after the  | left as the command set    |
 * | quiet time                                    | it                         |
 * | a command selecting something else before     | put right over it: not     |
 * | the quiet time has passed                     | told apart from what the   |
 * |                                               | engine draws               |
 * | the page moved under a resting pointer after  | as the engine draws it,    |
 * | the quiet time, neither scrolled nor resized  | until the pointer moves:   |
 * |                                               | nothing tells of it        |
 * | the button let go after the quiet time, where | left as it is, also as a   |
 * | the pointer rested on the page                | command set it since       |
 * | the button let go after the quiet time,       | drawn on to there          |
 * | elsewhere                                     |                            |
 * | the button let go after the quiet time where  | drawn on as with the       |
 * | the pointer rested in the window, the view    | pointer told of again: it  |
 * | scrolled under it meanwhile                   | stands elsewhere on the    |
 * |                                               | page                       |
 * | the button let go after the quiet time where  | ends where the pointer     |
 * | the pointer rested, the page shown larger or  | stands then, as with the   |
 * | smaller meanwhile                             | pointer told of again      |
 * | the main button pressed anew, the one held    | no longer drawn: it was    |
 * | never told of as let go                       | let go untold; drawn anew  |
 * |                                               | where pressed on the layer |
 * | let go untold, pressed anew outside the       | drawn on as before: not    |
 * | window and moved in, the button held          | told apart from a pointer  |
 * |                                               | that rested                |
 * | moved off the pages, between two of them, or  | as it was                  |
 * | over what covers a page there                 |                            |
 * | pressed on empty paper, moved anywhere but    | nothing selected           |
 * | over a word                                   |                            |
 * | the view scrolled under a resting pointer,    | as it was, until the       |
 * | the button held                               | pointer is told of again   |
 * | the pointer told of again after the view      | drawn on over the words of |
 * | scrolled under it                             | this page that passed      |
 * |                                               | under it meanwhile and are |
 * |                                               | still seen; of another     |
 * |                                               | page only the one under it |
 * | the page shown larger or smaller while        | goes on from where the     |
 * | drawing                                       | pointer stands then: no    |
 * |                                               | way from where it stood    |
 * | the engine drawing the selection too while    | put right before every     |
 * | the button is held                            | frame: both set it, and it |
 * |                                               | is told of as changed more |
 * |                                               | often than it changes      |
 * | words passed over that something covers       | not taken                  |
 * | a key pressed that is no modifier, or a       | no longer drawn: the       |
 * | context menu opened, the button still held    | button may have been let   |
 * |                                               | go where no event tells    |
 * | a key pressed that the engine cannot tell     | drawn on as before: it may |
 * |                                               | be a modifier              |
 * | a key pressed that an input method takes      | drawn on where the engine  |
 * |                                               | cannot tell the key, no    |
 * |                                               | longer where it names it   |
 * |                                               | as taken so: the engines   |
 * |                                               | differ, and it is left so  |
 * | a selection begun elsewhere drawn over it     | as the engine draws it     |
 * | another button pressed or let go meanwhile    | drawn on as before         |
 * | the button let go where no event tells, as    | no longer drawn as the     |
 * | outside the window                            | pointer moves              |
 * | no means to tell where a point falls in a     | begins and ends with whole |
 * | word                                          | words, by the nearer side  |
 * | the words laid anew while drawing, the one    | as the engine draws it     |
 * | the selection began in taken away             |                            |
 * | the layer taken away while drawing            | left as it is              |
 */
export function keepSelectionToWords(
  layer: HTMLElement,
  words: () => readonly PlacedWord[],
): () => void {
  const stop = new AbortController();
  const { signal } = stop;
  const wordClass = `.${WORD_CLASS}`;
  let drawing = false;
  // What the press selected, from which the selection is drawn: nothing
  // while none is drawn from the layer, or until a selection begun on empty
  // paper reaches its first word.
  let held: Range | undefined;
  let begunOnPaper = false;
  // Where the selection ends: where the pointer fell last in a word, of
  // this page or another, or where its way left the word passed last.
  let end: Range | undefined;
  // Where the pointer was told of last, in the window; where on the page
  // it stood when it was followed last, from which its way goes on, as the
  // page may move under a pointer that rests; and where on the page it was
  // told of since, to be followed before the next frame.
  let pointer: Point | undefined;
  let told: Point | undefined;
  let way: Point[] = [];
  // The words of the layer as they were found in it last, for the words
  // they were found for: asked for anew only once those change.
  let found: { readonly of: readonly PlacedWord[]; readonly all: Element[] } | undefined;
  // The words and the size of the layer the pointer was followed over last:
  // once the page is shown larger or smaller, where it stood before is a
  // place of another page.
  let laid:
    | { readonly of: readonly PlacedWord[]; readonly width: number; readonly height: number }
    | undefined;
  let frame: number | undefined;
  // Whether the pointer was told of, or the page moved under it, since the
  // frame before; and when there was last that or something to put right,
  // as the frames tell the time.
  let stirred = false;
  let quietSince = 0;

  /** The text of each word of the layer, in the order the page is read. */
  const spans = (): Element[] => {
    const of = words();
    if (found?.of !== of) {
      found = { of, all: [...layer.querySelectorAll(wordClass)] };
    }
    return found.all;
  };

  /**
   * Whether the layer, of the size of `box`, is laid as when the pointer
   * was followed over it last: the same words, shown as large.
   */
  const laidAsFollowed = (box: DOMRect): boolean =>
    laid?.of === words() && laid.width === box.width && laid.height === box.height;

  /** From the start of the word `first` to the end of the word `last`. */
  const rangeOver = (first: number, last: number): Range | undefined => {
    const all = spans();
    const from = all[first]?.firstChild;
    const to = all[last]?.firstChild;
    if (from === null || from === undefined || to === null || to === undefined) {
      return undefined;
    }
    const range = caretRange(from, 0);
    range.setEnd(to, to.textContent?.length ?? 0);
    return range;
  };

  /** The start of `word`, a word of any page, or its end: nothing selected there. */
  const edgeOf = (word: Element, atStart: boolean): Range | undefined => {
    const text = word.firstChild;
    return text === null
      ? undefined
      : caretRange(text, atStart ? 0 : (text.textContent?.length ?? 0));
  };

  /**
   * Where `at` falls in `word`, a word under it: as the engine tells it,
   * else the start or the end of the word, whichever `at` is nearer to.
   */
  const caretIn = (word: Element, at: Point): Range | undefined => {
    const told = caretFrom(at);
    if (told !== undefined && word.contains(told.startContainer)) {
      return told;
    }
    const box = word.getBoundingClientRect();
    return edgeOf(word, at.x < box.left + box.width / 2);
  };

  /** The word seen at `at`, of this page or another: none where one is covered. */
  const wordAt = (at: Point): Element | undefined =>
    document.elementFromPoint(at.x, at.y)?.closest(wordClass) ?? undefined;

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

  /**
   * Draws the selection from what is held to where it ends; whether it
   * was drawn otherwise.
   */
  const putRight = (): boolean => {
    const selection = document.getSelection();
    if (selection === null) {
      return false;
    }
    if (held === undefined) {
      const drawn = begunOnPaper && selection.rangeCount > 0;
      if (drawn) {
        selection.removeAllRanges();
      }
      return drawn;
    }
    if (!stands(held)) {
      return false;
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
    // Left alone where it is right already: nothing changes, and nothing
    // is told of a change.
    const drawn =
      selection.anchorNode !== from ||
      selection.anchorOffset !== fromOffset ||
      selection.focusNode !== until ||
      selection.focusOffset !== untilOffset;
    if (drawn) {
      selection.setBaseAndExtent(from, fromOffset, until, untilOffset);
    }
    return drawn;
  };

  // The engine moves the selection after the button is pressed or the
  // pointer has moved, and by itself while the pointer rests: it is put
  // right before every frame that is drawn while the button is held, until
  // the quiet time has passed with nothing to put right and nothing that
  // stirs, and once more after the button is let go. Whether it was drawn
  // otherwise is seen from the selection itself, not from being told of a
  // change: putting it right changes it too.
  const afterTheEngine = (): void => {
    frame ??= requestAnimationFrame((now) => {
      frame = undefined;
      followWay();
      if (putRight() || stirred) {
        quietSince = now;
      }
      stirred = false;
      if (drawing && now - quietSince <= QUIET_MS) {
        afterTheEngine();
      }
    });
  };

  /**
   * Puts the selection right again before the frames to come: the pointer
   * is told of, or the page has moved under it, after which an engine
   * draws on by itself.
   */
  const stir = (): void => {
    stirred = true;
    afterTheEngine();
  };

  /**
   * The word under `at`, a point of the window that is `here` on the page,
   * and where `at` falls in it: none on empty paper or where the word is
   * covered. The engine is asked as seldom as can be, as it looks through
   * every word of every page each time: not at all over the empty paper of
   * this page, which the boxes of its words tell.
   */
  const placeAt = (
    at: Point,
    here: Point,
    box: DOMRect,
  ): { readonly word: Element; readonly caret: Range | undefined } | undefined => {
    const onThisPage = here.x >= 0 && here.y >= 0 && here.x <= box.width && here.y <= box.height;
    const [stands] = onThisPage ? passedOver(words(), here, here) : [];
    if (onThisPage && stands === undefined) {
      return undefined;
    }
    const meant = spans()[stands?.word ?? -1];
    const told = caretFrom(at);
    if (meant !== undefined && told !== undefined && meant.contains(told.startContainer)) {
      return { word: meant, caret: told };
    }
    // Another page, or a word the engine tells no place in: as it is seen.
    const word = wordAt(at);
    return word === undefined || (meant !== undefined && word !== meant)
      ? undefined
      : { word, caret: caretIn(word, at) };
  };

  /** Takes note of where the pointer is told of, at `at` in the window. */
  const tell = (at: Point): void => {
    pointer = at;
    const box = layer.getBoundingClientRect();
    way.push({ x: at.x - box.left, y: at.y - box.top });
    stir();
  };

  /**
   * Takes where the selection ends from where the pointer stands and from
   * the way it came since it was followed last: through the places it was
   * told of, and on to where it stands on the page now, which may have
   * moved under it since. Nothing is followed while it is told of nowhere,
   * as while it rests.
   */
  const followWay = (): void => {
    const at = pointer;
    if (at === undefined || way.length === 0) {
      return;
    }
    const box = layer.getBoundingClientRect();
    const here = { x: at.x - box.left, y: at.y - box.top };
    const inWindow = (point: Point): Point => ({
      x: point.x + box.left,
      y: point.y + box.top,
    });
    const placed = words();
    const anew = laid !== undefined && !laidAsFollowed(box);
    laid = { of: placed, width: box.width, height: box.height };
    if (anew) {
      told = undefined;
      way = [];
    }
    const places = [...(told === undefined ? [] : [told]), ...way, here];
    way = [];
    if (told !== undefined && places.every((each) => each.x === here.x && each.y === here.y)) {
      return;
    }
    told = here;
    const all = spans();
    const passed =
      places.length < 2
        ? passedOver(placed, here, here)
        : places.slice(1).flatMap((to, before) => passedOver(placed, places[before] ?? to, to));
    const seen = (each: PassedWord, where: Point): boolean =>
      wordAt(inWindow(where)) === all[each.word];
    const under = placeAt(at, here, box);
    if (held === undefined && begunOnPaper) {
      const first = passed.find((each) => seen(each, each.enters));
      const entered = all[first?.word ?? -1];
      held =
        first !== undefined && entered !== undefined
          ? caretIn(entered, inWindow(first.enters))
          : under?.caret?.cloneRange();
    }
    if (under !== undefined) {
      end = under.caret ?? end;
      return;
    }
    const last = passed.findLast((each) => seen(each, each.leaves));
    const left = all[last?.word ?? -1];
    if (last !== undefined && left !== undefined) {
      end = caretIn(left, inWindow(last.leaves)) ?? end;
    }
  };

  /**
   * Takes what a press of the button `presses` times in a row at `at`
   * selects as what the selection is drawn from; whether one is drawn.
   */
  const press = (at: Point, presses: number, shift: boolean): boolean => {
    const selection = document.getSelection();
    held = undefined;
    end = undefined;
    told = undefined;
    way = [];
    laid = undefined;
    begunOnPaper = false;
    if (shift) {
      const anchor = selection?.anchorNode ?? null;
      const focus = selection?.focusNode ?? null;
      if (selection === null || anchor === null || !inWord(anchor)) {
        return false;
      }
      held = caretRange(anchor, selection.anchorOffset);
      end = focus === null ? undefined : caretRange(focus, selection.focusOffset);
      return true;
    }
    const word = wordAt(at);
    if (word === undefined) {
      begunOnPaper = true;
      return true;
    }
    if (presses < DOUBLE_CLICK) {
      const caret = caretIn(word, at);
      const selected =
        selection === null || selection.isCollapsed || selection.rangeCount === 0
          ? undefined
          : selection.getRangeAt(0);
      if (
        caret === undefined ||
        selected?.isPointInRange(caret.startContainer, caret.startOffset) === true
      ) {
        return false;
      }
      held = caret;
      return true;
    }
    const pressed = spans().indexOf(word);
    const placed = words();
    const line = placed[pressed]?.line;
    held =
      presses === DOUBLE_CLICK
        ? rangeOver(pressed, pressed)
        : rangeOver(
            placed.findIndex((each) => each.line === line),
            placed.findLastIndex((each) => each.line === line),
          );
    return held !== undefined;
  };

  // Where the button may have been let go untold, the selection is left
  // to whatever changed it since: not put right once more.
  const endDrawing = (): void => {
    drawing = false;
    stirred = false;
    way = [];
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
  layer.addEventListener(
    'mousedown',
    (event) => {
      if (event.button !== MAIN_BUTTON || asksForMenu(event, MAC_OS)) {
        return;
      }
      const at = { x: event.clientX, y: event.clientY };
      drawing = press(at, event.detail, event.shiftKey);
      if (drawing) {
        tell(at);
      }
    },
    { signal },
  );
  window.addEventListener(
    'mousemove',
    (event) => {
      if (!drawing) {
        return;
      }
      if ((event.buttons & MAIN_BUTTON_HELD) === 0) {
        endDrawing();
        return;
      }
      tell({ x: event.clientX, y: event.clientY });
    },
    { signal },
  );
  window.addEventListener(
    'mouseup',
    (event) => {
      if (event.button !== MAIN_BUTTON) {
        return;
      }
      // Let go where the window is told of it, the selection is put right
      // once more, for where the button was let go: not where it is put
      // right no more and the pointer stands on the page where it was
      // followed last, which may have moved under it since or be shown
      // larger or smaller.
      const box = layer.getBoundingClientRect();
      const rested =
        told?.x === event.clientX - box.left &&
        told.y === event.clientY - box.top &&
        laidAsFollowed(box);
      if (drawing && (frame !== undefined || !rested)) {
        tell({ x: event.clientX, y: event.clientY });
      }
      drawing = false;
    },
    { signal },
  );
  // A scroll is told to what scrolls, and not on from there: heard on its
  // way down.
  const stirWhileDrawing = (): void => {
    if (drawing) {
      stir();
    }
  };
  window.addEventListener('scroll', stirWhileDrawing, { signal, capture: true });
  const sized =
    typeof ResizeObserver === 'undefined' ? undefined : new ResizeObserver(stirWhileDrawing);
  sized?.observe(layer);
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
    if (frame !== undefined) {
      cancelAnimationFrame(frame);
    }
  };
}
