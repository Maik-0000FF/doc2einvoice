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
  /** The block that line belongs to, counted the same way. */
  readonly block: number;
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
  // The block of each line: as many as ended before it.
  let ended = 0;
  const blocks = text.lines.map((line) => {
    const block = ended;
    ended += line.endsBlock ? 1 : 0;
    return block;
  });
  return text.lines.flatMap((line, lineIndex) => [
    ...line.words.flatMap((word, index): TextPiece[] => [
      ...(index > 0 ? [SPACE] : []),
      {
        kind: 'word',
        text: word.text,
        line: lineIndex,
        block: blocks[lineIndex] ?? 0,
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

/** Where a selection is to end: at the start or the end of a word. */
export interface Caret {
  /** The word, counted from 0 among the words of the page. */
  readonly word: number;
  readonly atEnd: boolean;
}

/** A line of placed words: its box, and its first and last word. */
interface PlacedLine {
  readonly left: number;
  readonly top: number;
  readonly right: number;
  readonly bottom: number;
  /** Its first and last word, counted from 0 among the words of the page. */
  readonly first: number;
  readonly last: number;
}

/** A block of placed lines: its box, and its lines in the order read. */
interface PlacedBlock {
  readonly left: number;
  readonly top: number;
  readonly right: number;
  readonly bottom: number;
  readonly lines: readonly PlacedLine[];
}

/** The blocks `words` stand in, in the order the page is read. */
function placedBlocks(words: readonly PlacedWord[]): PlacedBlock[] {
  const lines = new Map<number, PlacedLine & { readonly block: number }>();
  words.forEach((word, index) => {
    const known = lines.get(word.line);
    const right = word.left + word.width;
    const bottom = word.top + word.height;
    lines.set(word.line, {
      block: word.block,
      left: Math.min(known?.left ?? word.left, word.left),
      top: Math.min(known?.top ?? word.top, word.top),
      right: Math.max(known?.right ?? right, right),
      bottom: Math.max(known?.bottom ?? bottom, bottom),
      first: known?.first ?? index,
      last: index,
    });
  });
  const blocks = new Map<number, PlacedBlock>();
  for (const line of lines.values()) {
    const known = blocks.get(line.block);
    blocks.set(line.block, {
      left: Math.min(known?.left ?? line.left, line.left),
      top: Math.min(known?.top ?? line.top, line.top),
      right: Math.max(known?.right ?? line.right, line.right),
      bottom: Math.max(known?.bottom ?? line.bottom, line.bottom),
      lines: [...(known?.lines ?? []), line],
    });
  }
  return [...blocks.values()];
}

/** How far `x`, `y` is from the box of `block`: nothing within it. */
function distanceTo(block: PlacedBlock, x: number, y: number): number {
  return Math.hypot(
    Math.max(block.left - x, 0, x - block.right),
    Math.max(block.top - y, 0, y - block.bottom),
  );
}

/**
 * Where a selection drawn to `x`, `y` over empty paper is to end, in pixels
 * from the top left corner of the page: by the word before that point in
 * the order its block is read, as a selection drawn a little past a word
 * ends with that word. The block is the one whose box is nearest to the
 * point, and only its lines count: beside or below a block, the point
 * belongs to it, whatever stands on the same height elsewhere on the page.
 *
 * | The point                                  | The selection ends          |
 * | ------------------------------------------ | --------------------------- |
 * | a page without words                       | nowhere: left to the engine |
 * | on the height of a line, right of a word   | at the end of the last word |
 * |                                            | of the line before it       |
 * | on the height of a line, before its first  | at the start of that word   |
 * | word                                       |                             |
 * | between two lines, or below the last       | at the end of the line      |
 * |                                            | above it                    |
 * | above the first line                       | at the start of the first   |
 * |                                            | word                        |
 * | beside, above or below one of several      | as above, by the lines of   |
 * | blocks                                     | the nearest block alone     |
 * | right of a block, between two of its       | at the end of its line      |
 * | lines, on the height of a line of another  | above, not in the other     |
 * | block                                      | block                       |
 * | left of a block standing further right     | at the start of its word on |
 * | than the others, nearest to it             | that height                 |
 * | as far from one block as from another      | by the one read first       |
 * | on the height of two lines of one block    | by the last of them that    |
 * |                                            | begins left of the point,   |
 * |                                            | else the first              |
 */
export function caretOver(words: readonly PlacedWord[], x: number, y: number): Caret | undefined {
  const block = placedBlocks(words).reduce<PlacedBlock | undefined>(
    (nearest, each) =>
      nearest === undefined || distanceTo(each, x, y) < distanceTo(nearest, x, y) ? each : nearest,
    undefined,
  );
  if (block === undefined) {
    return undefined;
  }
  const onHeight = block.lines.filter((line) => line.top <= y && y <= line.bottom);
  const on = onHeight.findLast((line) => line.left <= x) ?? onHeight[0];
  if (on !== undefined) {
    const before = words.slice(on.first, on.last + 1).findLastIndex((word) => word.left <= x);
    return before < 0 ? { word: on.first, atEnd: false } : { word: on.first + before, atEnd: true };
  }
  const above = block.lines.findLast((line) => line.top <= y);
  const first = block.lines[0];
  if (above !== undefined) {
    return { word: above.last, atEnd: true };
  }
  return first === undefined ? undefined : { word: first.first, atEnd: false };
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

/**
 * Keeps a selection drawn with the mouse from the text of `layer` to its
 * words: wherever the pointer stands over empty paper of the layer, the
 * selection begins and ends where [`caretOver`] says, also as it is drawn
 * back, where most engines would let it jump to the end of the page.
 * Anywhere else it ends where the engine ends it. Where it begins is held
 * here from the press on, as an engine forgets it once the selection is
 * changed for it: what the press selects stays selected whichever way the
 * selection is drawn from it. `words` gives the words of the layer as they
 * are placed now. Returns what stops it.
 *
 * | What happens                                  | The selection              |
 * | --------------------------------------------- | -------------------------- |
 * | the button pressed on a word                  | begins where the engine    |
 * |                                               | puts it in that word       |
 * | pressed on empty paper                        | begins by the word before  |
 * |                                               | the press                  |
 * | pressed twice on a word                       | that word, and all up to   |
 * |                                               | the pointer                |
 * | pressed three times or more on a word         | its line, and all up to    |
 * |                                               | the pointer                |
 * | pressed with Shift held                       | from where it began before |
 * |                                               | to the pointer             |
 * | pressed with Shift held, nothing begun in the | as the engine draws it     |
 * | layer before                                  |                            |
 * | pressed and let go on empty paper, once or    | nothing selected           |
 * | more                                          |                            |
 * | the pointer moved over empty paper, or the    | ends by the word before    |
 * | button let go there                           | the pointer                |
 * | the pointer moved over a word, off the layer, | ends where the engine ends |
 * | or over what covers the layer there           | it                         |
 * | a selection begun elsewhere drawn over it     | as the engine draws it     |
 * | the button let go without a move              | as the press left it, and  |
 * |                                               | as the engine then sets it |
 * | the button let go where no event tells, as    | no longer drawn as the     |
 * | outside the window                            | pointer moves              |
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
  let moved = false;
  // What the press selected, from which the selection is drawn: nothing
  // while no selection is drawn from the layer. After a single press on a
  // word it is where the engine begins, known once the engine is done.
  let held: Range | undefined;
  let heldByEngine = false;
  // Where the pointer stands, until the selection is put right for it.
  let pointer: WindowPoint | undefined;
  let frame: number | undefined;

  /** The text of each word of the layer, in the order the page is read. */
  const spans = (): Element[] => [...layer.querySelectorAll(wordClass)];

  /** Nothing selected, at `offset` in `node`. */
  const caretRange = (node: Node, offset: number): Range => {
    const range = document.createRange();
    range.setStart(node, offset);
    return range;
  };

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

  /** Where [`caretOver`] ends a selection at `at`, nothing selected there. */
  const caretAt = (at: WindowPoint): Range | undefined => {
    const box = layer.getBoundingClientRect();
    const caret = caretOver(words(), at.x - box.left, at.y - box.top);
    const range = caret === undefined ? undefined : rangeOver(caret.word, caret.word);
    range?.collapse(caret?.atEnd !== true);
    return range;
  };

  /** What of the layer is seen at `at`: nothing where it is covered there. */
  const under = (at: WindowPoint): Element | undefined => {
    const found = document.elementFromPoint(at.x, at.y);
    return found !== null && layer.contains(found) ? found : undefined;
  };

  /** What a press of the button `presses` times in a row at `at` selects. */
  const selectedBy = (at: WindowPoint, presses: number, shift: boolean): Range | undefined => {
    if (shift) {
      const selection = document.getSelection();
      const anchor = selection?.anchorNode ?? null;
      return anchor !== null && layer.contains(anchor)
        ? caretRange(anchor, selection?.anchorOffset ?? 0)
        : undefined;
    }
    const span = under(at)?.closest(wordClass) ?? null;
    if (span === null) {
      return caretAt(at);
    }
    if (presses < PRESSES_FOR_WORD) {
      heldByEngine = true;
      return undefined;
    }
    const pressed = spans().indexOf(span);
    if (presses === PRESSES_FOR_WORD) {
      return rangeOver(pressed, pressed);
    }
    const placed = words();
    const line = placed[pressed]?.line;
    return rangeOver(
      placed.findIndex((word) => word.line === line),
      placed.findLastIndex((word) => word.line === line),
    );
  };

  /**
   * Whether `range` still stands in the words of the layer: where a word it
   * stood in is taken away, it moves out of the words, to the layer itself.
   */
  const stands = (range: Range): boolean =>
    [range.startContainer, range.endContainer].every(
      (node) => node !== layer && layer.contains(node),
    );

  /** Draws the selection from what is held to where the pointer stands. */
  const putRight = (): void => {
    const selection = document.getSelection();
    const at = pointer;
    pointer = undefined;
    if (selection === null) {
      return;
    }
    if (heldByEngine) {
      heldByEngine = false;
      const anchor = selection.anchorNode;
      held =
        anchor !== null && layer.contains(anchor)
          ? caretRange(anchor, selection.anchorOffset)
          : undefined;
    }
    if (at === undefined || held === undefined || !stands(held)) {
      return;
    }
    const onPaper = under(at)?.closest(wordClass) === null;
    const end = onPaper
      ? caretAt(at)
      : selection.focusNode === null
        ? undefined
        : caretRange(selection.focusNode, selection.focusOffset);
    if (end === undefined) {
      return;
    }
    const before = end.compareBoundaryPoints(Range.START_TO_START, held) < 0;
    const after = end.compareBoundaryPoints(Range.END_TO_END, held) > 0;
    const from = before ? held.endContainer : held.startContainer;
    const fromOffset = before ? held.endOffset : held.startOffset;
    if (before || after) {
      selection.setBaseAndExtent(from, fromOffset, end.startContainer, end.startOffset);
    } else {
      selection.setBaseAndExtent(from, fromOffset, held.endContainer, held.endOffset);
    }
  };

  // The engine moves the selection after the button is pressed or the
  // pointer has moved: it is put right once the engine is done, before the
  // next frame is drawn, and once for however often the pointer moved
  // until then.
  const afterTheEngine = (at: WindowPoint): void => {
    pointer = at;
    frame ??= requestAnimationFrame(() => {
      frame = undefined;
      putRight();
    });
  };
  const endDrawing = (): void => {
    drawing = false;
  };

  layer.addEventListener(
    'mousedown',
    (event) => {
      drawing = event.button === DRAWING_BUTTON;
      if (!drawing) {
        return;
      }
      const at = { x: event.clientX, y: event.clientY };
      moved = false;
      heldByEngine = false;
      held = selectedBy(at, event.detail, event.shiftKey);
      afterTheEngine(at);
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
      moved = true;
      afterTheEngine({ x: event.clientX, y: event.clientY });
    },
    { signal },
  );
  window.addEventListener(
    'mouseup',
    (event) => {
      if (drawing && moved) {
        afterTheEngine({ x: event.clientX, y: event.clientY });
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
