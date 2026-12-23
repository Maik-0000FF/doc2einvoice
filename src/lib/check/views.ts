// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What the document beside the result of a check shows, where the invoice is
// embedded in a PDF: its XML, the pages of the PDF, or both
// (CheckDocument.svelte).

import type { SplitAxis } from '#lib/components/base/split.ts';
import { paneFits } from '#lib/components/base/split.ts';
import type { CheckView } from '#lib/ipc/bindings/CheckView.ts';

/** One of the two alone. */
export type SingleView = Exclude<CheckView, 'both'>;

/** The least room the two views take along a way they are split, in pixels. */
export interface SplitLeast {
  readonly xml: number;
  readonly pdf: number;
}

/**
 * How much wider than high the room is before both stand side by side. In a
 * window as large as at first it is about as wide as high: a few pixels would
 * turn them over, and moving the gutter would do so again and again.
 */
const WIDE_FROM = 1.2;

/**
 * How both views stand in the room there is: along its longer side, so that
 * neither becomes a narrow strip, and the other way where only that one fits.
 *
 * | Room                                  | Both stand                        |
 * | ------------------------------------- | --------------------------------- |
 * | `WIDE_FROM` times as wide as high, or | side by side                      |
 * | wider, room for both across           |                                   |
 * | wider than high, but less so          | as they stood before; at first    |
 * |                                       | one below the other               |
 * | wide, room only down                  | one below the other               |
 * | as high as wide, or higher            | one below the other               |
 * | the same, room only across            | side by side                      |
 * | room for neither way                  | not: only one of them is shown    |
 * | nothing laid out yet                  | one below the other: nothing      |
 * |                                       | gives way before there is a size  |
 *
 * @param before how both stood until now
 */
export function splitOf(
  width: number,
  height: number,
  least: Readonly<Record<SplitAxis, SplitLeast>>,
  gutter: number,
  before?: SplitAxis,
): SplitAxis | undefined {
  const wide = before === 'across' ? width > height : width >= height * WIDE_FROM && width > 0;
  const ways: readonly SplitAxis[] = wide ? ['across', 'down'] : ['down', 'across'];
  const length = { across: width, down: height };
  return ways.find((way) => paneFits(length[way], least[way].xml, gutter, least[way].pdf));
}

/**
 * What is shown of what was chosen: both only where they fit, else the one
 * that was last shown by itself. The choice stays, so both come back with the
 * room.
 */
export function shownView(
  chosen: CheckView,
  single: SingleView,
  split: SplitAxis | undefined,
): CheckView {
  return chosen === 'both' && split === undefined ? single : chosen;
}
