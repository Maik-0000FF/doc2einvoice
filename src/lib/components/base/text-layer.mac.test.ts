// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// @vitest-environment jsdom

// A selection over the text layer on macOS, where the main button with Ctrl
// held asks for a context menu.
//
// | Press on a word, nothing selected | The selection                    |
// | --------------------------------- | -------------------------------- |
// | the main button                   | begun in that word               |
// | the main button with Ctrl held    | none: left to the menu           |

import { afterEach, describe, expect, it, vi } from 'vitest';

import { MAIN_BUTTON, MAIN_BUTTON_HELD } from './pointer.ts';
import { keepSelectionToWords, type PlacedWord, WORD_CLASS } from './text-layer.ts';

vi.mock('./actions.ts', async (original) => ({
  ...(await original<typeof import('./actions.ts')>()),
  MAC_OS: true,
}));

/** A layer of one word in the document, and what stops keeping its selection. */
function layerOfOneWord(): { word: HTMLElement; stop: () => void } {
  const layer = document.createElement('div');
  const word = document.createElement('span');
  word.className = WORD_CLASS;
  word.textContent = 'Invoice';
  layer.append(word);
  document.body.append(layer);
  // This document lays nothing out: the word is told as lying everywhere.
  Object.defineProperty(document, 'elementFromPoint', { value: () => word, configurable: true });
  // One word, as wide as the page of the test is taken to be.
  const words: PlacedWord[] = [
    { kind: 'word', text: 'Invoice', line: 0, left: 0, top: 0, width: 60, height: 12 },
  ];
  const stop = keepSelectionToWords(layer, () => words);
  return {
    word,
    stop: () => {
      stop();
      layer.remove();
      Reflect.deleteProperty(document, 'elementFromPoint');
    },
  };
}

/** The ranges selected once the selection is put right, before the next frame. */
async function rangesSelected(): Promise<number> {
  await new Promise((frame) => requestAnimationFrame(frame));
  return document.getSelection()?.rangeCount ?? 0;
}

describe('a selection over the text layer on macOS', () => {
  let stop: (() => void) | undefined;

  afterEach(() => {
    stop?.();
    stop = undefined;
    document.getSelection()?.removeAllRanges();
  });

  const press = (ctrlKey: boolean): MouseEventInit => ({
    bubbles: true,
    button: MAIN_BUTTON,
    buttons: MAIN_BUTTON_HELD,
    ctrlKey,
  });

  it('begins in the word pressed with the main button', async () => {
    const made = layerOfOneWord();
    ({ stop } = made);
    made.word.dispatchEvent(new MouseEvent('mousedown', press(false)));
    expect(await rangesSelected()).toBe(1);
  });

  it('begins nothing from a press with Ctrl held, which asks for a menu', async () => {
    const made = layerOfOneWord();
    ({ stop } = made);
    made.word.dispatchEvent(new MouseEvent('mousedown', press(true)));
    expect(await rangesSelected()).toBe(0);
  });
});
