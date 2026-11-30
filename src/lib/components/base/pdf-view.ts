// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// How wide the one view of the pages of a PDF (PdfView.svelte) has a page
// drawn.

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
