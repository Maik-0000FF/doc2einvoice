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

/** The button a selection is drawn with, as a mouse counts it when pressed. */
const DRAWING_BUTTON = 0;

/** The same button among those a mouse holds as it moves. */
const DRAWING_BUTTON_HELD = 1;

/** How often the button is pressed in a row to select a word, or a line. */
const PRESSES_FOR_WORD = 2;

/** A point of the window, in pixels from its top left corner. */
interface WindowPoint {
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
function caretFrom(at: WindowPoint): Range | undefined {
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

/**
 * Keeps a selection drawn with the mouse from the text of `layer` to the
 * words of the pages: anywhere but over a word, where most engines would
 * let it jump to the end of a page, it stays with the word the pointer
 * reached last, and grows again once the pointer reaches a word, of this
 * page or another. Nothing is guessed from where the words lie on the
 * page: which word a point on empty paper belongs to has no one answer.
 * Only along the line of the word reached last, the words the pointer has
 * passed beside count as passed over, as a pointer moved fast is told of
 * at few places on its way. Where the selection begins and ends is held
 * here from the press on and the engine is not asked, as an engine forgets
 * where it began once the selection is changed for it. `words` gives the
 * words of the layer as they are placed now. Returns what stops it.
 *
 * | What happens                                  | The selection              |
 * | --------------------------------------------- | -------------------------- |
 * | the button pressed on a word                  | begins where the press     |
 * |                                               | falls in that word         |
 * | pressed on empty paper                        | nothing selected, until    |
 * |                                               | the pointer reaches a word |
 * |                                               | and it begins there        |
 * | pressed twice on a word                       | that word, and all up to   |
 * |                                               | the pointer                |
 * | pressed three times or more on a word         | its line, and all up to    |
 * |                                               | the pointer                |
 * | pressed with Shift held                       | from where it began before |
 * |                                               | to the pointer             |
 * | pressed with Shift held on empty paper        | as it was                  |
 * | pressed with Shift held, nothing begun in the | as the engine draws it     |
 * | layer before                                  |                            |
 * | pressed with Ctrl or Meta held                | as without: never several  |
 * |                                               | selections at once         |
 * | pressed once within selected text             | as the engine leaves it: a |
 * |                                               | click, or the text dragged |
 * | pressed once at the very edge of what is      | as the engine draws it:    |
 * | selected                                      | the engines differ on      |
 * |                                               | whether that is within     |
 * | pressed and let go on empty paper, once or    | nothing selected           |
 * | more                                          |                            |
 * | the pointer moved over a word, of this page   | ends where the pointer     |
 * | or another                                    | falls in that word         |
 * | moved onto empty paper beside the word        | ends with the last word of |
 * | reached last, on its height                   | its line beginning before  |
 * |                                               | the pointer, or the first  |
 * |                                               | ending after it            |
 * | the same beside a word of another page        | ends with that word alone, |
 * |                                               | on the side the pointer is |
 * | moved onto empty paper anywhere else, as      | ends where it ended in     |
 * | above or below that word, or aslant from it   | that word                  |
 * | moved on over empty paper, however far        | as it was: no word is      |
 * |                                               | guessed                    |
 * | moved off the pages, between two of them, or  | as it was                  |
 * | over what covers a page there                 |                            |
 * | pressed on empty paper, moved anywhere but    | nothing selected           |
 * | over a word                                   |                            |
 * | the view scrolled under a resting pointer     | nothing is put right until |
 * |                                               | the pointer moves          |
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
  // Where the selection ends: where the pointer fell last in a word, which
  // is the word reached last, of this page or another.
  let end: Range | undefined;
  let reached: Element | undefined;
  let frame: number | undefined;

  /** The text of each word of the layer, in the order the page is read. */
  const spans = (): Element[] => [...layer.querySelectorAll(wordClass)];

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
   * Where a selection ends on empty paper at `at`, beside `word` and on
   * its height: with the last word of its line that begins before `at`, or
   * with the first that ends after it, as if the pointer had passed over
   * every word between. Nothing anywhere else, and nothing beyond the line:
   * a word of another page has no line known here, and stands alone.
   */
  const besideOnLine = (word: Element, at: WindowPoint): Range | undefined => {
    const box = word.getBoundingClientRect();
    if (at.y < box.top || at.y > box.bottom || (at.x >= box.left && at.x <= box.right)) {
      return undefined;
    }
    const all = spans();
    const placed = words();
    const line = placed[all.indexOf(word)]?.line;
    const row = line === undefined ? [word] : all.filter((_, each) => placed[each]?.line === line);
    if (at.x > box.right) {
      const last = row.findLast((each) => each.getBoundingClientRect().left <= at.x);
      return last === undefined ? undefined : edgeOf(last, false);
    }
    const first = row.find((each) => each.getBoundingClientRect().right >= at.x);
    return first === undefined ? undefined : edgeOf(first, true);
  };

  /**
   * Where `at` falls in `word`, a word under it: as the engine tells it,
   * else the start or the end of the word, whichever `at` is nearer to.
   */
  const caretIn = (word: Element, at: WindowPoint): Range | undefined => {
    const told = caretFrom(at);
    if (told !== undefined && word.contains(told.startContainer)) {
      return told;
    }
    const box = word.getBoundingClientRect();
    return edgeOf(word, at.x < box.left + box.width / 2);
  };

  /** The word seen at `at`, of this page or another: none where one is covered. */
  const wordAt = (at: WindowPoint): Element | undefined =>
    document.elementFromPoint(at.x, at.y)?.closest(wordClass) ?? undefined;

  /**
   * Whether `range` still stands in the text of a page: where a word of
   * the layer it stood in is taken away, it moves out of the words, to the
   * layer itself.
   */
  const stands = (range: Range): boolean =>
    [range.startContainer, range.endContainer].every(
      (node) => node !== layer && document.contains(node),
    );

  /** Draws the selection from what is held to where it ends. */
  const putRight = (): void => {
    const selection = document.getSelection();
    if (selection === null) {
      return;
    }
    if (held === undefined) {
      if (begunOnPaper) {
        selection.removeAllRanges();
      }
      return;
    }
    if (!stands(held)) {
      return;
    }
    const to = end !== undefined && stands(end) ? end : undefined;
    const before = to !== undefined && to.compareBoundaryPoints(Range.START_TO_START, held) < 0;
    const after = to !== undefined && to.compareBoundaryPoints(Range.END_TO_END, held) > 0;
    const from = before ? held.endContainer : held.startContainer;
    const fromOffset = before ? held.endOffset : held.startOffset;
    if (to !== undefined && (before || after)) {
      selection.setBaseAndExtent(from, fromOffset, to.startContainer, to.startOffset);
    } else {
      selection.setBaseAndExtent(from, fromOffset, held.endContainer, held.endOffset);
    }
  };

  // The engine moves the selection after the button is pressed or the
  // pointer has moved: it is put right once the engine is done, before the
  // next frame is drawn, and once for however often the pointer moved
  // until then.
  const afterTheEngine = (): void => {
    frame ??= requestAnimationFrame(() => {
      frame = undefined;
      putRight();
    });
  };

  /** Takes where the selection ends from where the pointer stands, at `at`. */
  const follow = (at: WindowPoint): void => {
    const word = wordAt(at);
    if (word !== undefined) {
      end = caretIn(word, at) ?? end;
      reached = word;
      if (held === undefined && begunOnPaper) {
        held = end?.cloneRange();
      }
    } else if (reached !== undefined) {
      // Anywhere but beside the word reached last, it stays where it ended.
      end = besideOnLine(reached, at) ?? end;
    }
    afterTheEngine();
  };

  /**
   * Takes what a press of the button `presses` times in a row at `at`
   * selects as what the selection is drawn from; whether one is drawn.
   */
  const press = (at: WindowPoint, presses: number, shift: boolean): boolean => {
    const selection = document.getSelection();
    held = undefined;
    end = undefined;
    reached = undefined;
    begunOnPaper = false;
    if (shift) {
      const anchor = selection?.anchorNode ?? null;
      const focus = selection?.focusNode ?? null;
      if (selection === null || anchor === null || !layer.contains(anchor)) {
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
    if (presses < PRESSES_FOR_WORD) {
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
      presses === PRESSES_FOR_WORD
        ? rangeOver(pressed, pressed)
        : rangeOver(
            placed.findIndex((each) => each.line === line),
            placed.findLastIndex((each) => each.line === line),
          );
    return held !== undefined;
  };

  const endDrawing = (): void => {
    drawing = false;
  };

  layer.addEventListener(
    'mousedown',
    (event) => {
      if (event.button !== DRAWING_BUTTON) {
        return;
      }
      const at = { x: event.clientX, y: event.clientY };
      drawing = press(at, event.detail, event.shiftKey);
      if (drawing) {
        follow(at);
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
      if ((event.buttons & DRAWING_BUTTON_HELD) === 0) {
        endDrawing();
        return;
      }
      follow({ x: event.clientX, y: event.clientY });
    },
    { signal },
  );
  window.addEventListener(
    'mouseup',
    (event) => {
      if (event.button !== DRAWING_BUTTON) {
        return;
      }
      if (drawing) {
        follow({ x: event.clientX, y: event.clientY });
      }
      endDrawing();
    },
    { signal },
  );
  window.addEventListener('blur', endDrawing, { signal });
  return () => {
    stop.abort();
    if (frame !== undefined) {
      cancelAnimationFrame(frame);
    }
  };
}
