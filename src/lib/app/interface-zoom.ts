// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The size of the whole interface, as the zoom of a browser: its steps, and
// showing it. The web view makes everything larger itself, so that letters,
// icons and pages are drawn anew and stay sharp.

import ranges from '#lib/ipc/bindings/settings-ranges.json';
import { noteZoom, whenRatioChanges } from '#lib/components/base/screen.ts';
import { zoomInterface } from '#lib/ipc/interface-zoom.ts';

/** The size that makes nothing larger or smaller, in percent. */
export const ZOOM_WHOLE: number = ranges.zoomWhole;

/** The sizes the interface can have, in percent, from the smallest on. */
export const ZOOM_STEPS: readonly number[] = ranges.zoomSteps;

/** The sizes a list offers: near the whole every step, further away fewer. */
const ZOOM_LIST: readonly number[] = [50, 70, 80, 90, 100, 110, 120, 130, 150, 170, 200, 240];

/**
 * The sizes a list offers, the one now among them, also one only the keys
 * lead to.
 *
 * | Size now | The list                 |
 * | -------- | ------------------------ |
 * | 110 %    | as it is                 |
 * | 140 %    | 140 % after 130 % as well |
 */
export function zoomChoices(zoom: number): readonly number[] {
  return ZOOM_STEPS.filter((step) => step === zoom || ZOOM_LIST.includes(step));
}

/**
 * The next larger or smaller size, or none at the end of the steps.
 *
 * | Size  | Larger | Smaller |
 * | ----- | ------ | ------- |
 * | 100 % | 110 %  | 90 %    |
 * | 200 % | 220 %  | 190 %   |
 * | 240 % | none   | 220 %   |
 * | 50 %  | 60 %   | none    |
 */
export function nextZoom(zoom: number, larger: boolean): number | undefined {
  return larger
    ? ZOOM_STEPS.find((step) => step > zoom)
    : ZOOM_STEPS.findLast((step) => step < zoom);
}

/**
 * Shows the interface in a size. Where the core cannot, the size before
 * stays, and what is drawn for the screen stays as sharp as it was.
 */
export async function showZoom(zoom: number): Promise<void> {
  try {
    noteZoom({ scale: await zoomInterface(zoom), zoom: zoom / ZOOM_WHOLE });
  } catch {
    // Nothing was made larger or smaller: there is nothing to follow.
  }
}

/**
 * Shows the interface in a size, and asks for the scale of the screen again
 * as the window moves to another one. Returns what stops following it.
 */
export function followZoom(zoom: number): () => void {
  void showZoom(zoom);
  return whenRatioChanges(() => void showZoom(zoom));
}
