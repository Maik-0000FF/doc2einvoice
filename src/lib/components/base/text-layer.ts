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

/** Where a selection is to end: at the start or the end of a word. */
export interface Caret {
  /** The word, counted from 0 among the words of the page. */
  readonly word: number;
  readonly atEnd: boolean;
}

/**
 * Where a selection drawn to `x`, `y` over empty paper is to end, in pixels
 * from the top left corner of the page: by the word before that point in
 * the order the page is read, as a selection drawn a little past a word
 * ends with that word.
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
 */
export function caretOver(words: readonly PlacedWord[], x: number, y: number): Caret | undefined {
  if (words.length === 0) {
    return undefined;
  }
  const lines = new Map<number, { top: number; bottom: number; first: number; last: number }>();
  words.forEach((word, index) => {
    const known = lines.get(word.line);
    lines.set(word.line, {
      top: Math.min(known?.top ?? word.top, word.top),
      bottom: Math.max(known?.bottom ?? word.top + word.height, word.top + word.height),
      first: known?.first ?? index,
      last: index,
    });
  });
  const ordered = [...lines.values()];
  const on = ordered.find((line) => line.top <= y && y <= line.bottom);
  if (on !== undefined) {
    const before = words
      .slice(on.first, on.last + 1)
      .reduce<number | undefined>(
        (found, word, offset) => (word.left <= x ? on.first + offset : found),
        undefined,
      );
    return before === undefined ? { word: on.first, atEnd: false } : { word: before, atEnd: true };
  }
  const above = ordered.filter((line) => line.top <= y).at(-1);
  return above === undefined ? { word: 0, atEnd: false } : { word: above.last, atEnd: true };
}

/** What marks a word of a layer, from which its text is read. */
export const WORD_CLASS = 'text-layer__word';

/**
 * Keeps a selection drawn with the mouse over the text of `layer` to its
 * words: wherever the pointer stands over empty paper of the layer, the
 * selection ends where [`caretOver`] says, also as it is drawn back, where
 * most engines would let it jump to the end of the page. Over a word, the
 * engine follows the pointer itself. `words` gives the words of the layer as
 * they are placed now. Returns what stops it.
 *
 * | What happens                                  | The selection              |
 * | --------------------------------------------- | -------------------------- |
 * | the button pressed over the layer, the        | ends by the word before    |
 * | pointer moved over its empty paper            | the pointer                |
 * | the pointer moved over a word                 | as the engine draws it     |
 * | the pointer moved off the layer               | as the engine draws it     |
 * | a selection begun elsewhere drawn over it     | as the engine draws it     |
 * | the button let go over empty paper            | ends by the word before    |
 * |                                               | the pointer                |
 */
export function keepSelectionToWords(
  layer: HTMLElement,
  words: () => readonly PlacedWord[],
): () => void {
  const stop = new AbortController();
  const { signal } = stop;
  let drawing = false;
  // The engine moves the selection after the pointer has moved: it is put
  // right once the engine is done, before the next frame is drawn.
  const putRight = (x: number, y: number): void => {
    requestAnimationFrame(() => {
      const selection = document.getSelection();
      const box = layer.getBoundingClientRect();
      const inside = x >= box.left && x <= box.right && y >= box.top && y <= box.bottom;
      const overWord = document.elementFromPoint(x, y)?.closest(`.${WORD_CLASS}`) ?? null;
      if (
        selection === null ||
        !inside ||
        overWord !== null ||
        selection.anchorNode === null ||
        !layer.contains(selection.anchorNode)
      ) {
        return;
      }
      const caret = caretOver(words(), x - box.left, y - box.top);
      const text = layer.querySelectorAll(`.${WORD_CLASS}`)[caret?.word ?? -1]?.firstChild;
      if (caret === undefined || text === null || text === undefined) {
        return;
      }
      selection.extend(text, caret.atEnd ? (text.textContent?.length ?? 0) : 0);
    });
  };
  layer.addEventListener(
    'pointerdown',
    (event) => {
      drawing = event.button === 0;
    },
    { signal },
  );
  window.addEventListener(
    'pointermove',
    (event) => {
      if (drawing) {
        putRight(event.clientX, event.clientY);
      }
    },
    { signal },
  );
  window.addEventListener(
    'pointerup',
    (event) => {
      if (drawing) {
        putRight(event.clientX, event.clientY);
      }
      drawing = false;
    },
    { signal },
  );
  return () => {
    stop.abort();
  };
}
