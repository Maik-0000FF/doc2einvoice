// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What the tests in a real browser ask the browser to do that the events of
// the page cannot: here, drawing a selection with the mouse, which the drag
// of the test library does not, as it drags elements and selects nothing.

import type { BrowserCommand } from 'vitest/node';

/** A point within an element, in pixels from its top left corner. */
export interface ElementPoint {
  readonly x: number;
  readonly y: number;
}

/** How many moves the pointer makes on its way, as a hand moving it does. */
const DRAG_MOVES = 10;

/** The button pressed once before a selection is drawn: an ordinary drag. */
const SINGLE_PRESS = 1;

/**
 * Presses the left button at `from` within the first element `selector`
 * finds in the page of the test, moves on through each point of `path`
 * within it, button held, and lets go at the last. With `presses` above
 * one, the button is clicked there before, so that the press held counts
 * as the last of a double or triple click.
 */
export const pointerDrag: BrowserCommand<
  [selector: string, from: ElementPoint, path: readonly ElementPoint[], presses?: number]
> = async (context, selector, from, path, presses = SINGLE_PRESS) => {
  const box = await context.iframe.locator(selector).first().boundingBox();
  if (box === null) {
    throw new Error(`nothing to drag over: ${selector}`);
  }
  const { mouse } = context.page;
  await mouse.move(box.x + from.x, box.y + from.y);
  for (let press = SINGLE_PRESS; press < presses; press += 1) {
    await mouse.down({ clickCount: press });
    await mouse.up({ clickCount: press });
  }
  await mouse.down({ clickCount: presses });
  for (const to of path) {
    await mouse.move(box.x + to.x, box.y + to.y, { steps: DRAG_MOVES });
  }
  await mouse.up({ clickCount: presses });
};

declare module 'vitest/browser' {
  interface BrowserCommands {
    pointerDrag: (
      selector: string,
      from: ElementPoint,
      path: readonly ElementPoint[],
      presses?: number,
    ) => Promise<void>;
  }
}
