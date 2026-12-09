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

/**
 * Presses the left button at `from` within the first element `selector`
 * finds in the page of the test, moves on through each point of `path`
 * within it, button held, and lets go at the last.
 */
export const pointerDrag: BrowserCommand<
  [selector: string, from: ElementPoint, path: readonly ElementPoint[]]
> = async (context, selector, from, path) => {
  const box = await context.iframe.locator(selector).first().boundingBox();
  if (box === null) {
    throw new Error(`nothing to drag over: ${selector}`);
  }
  const { mouse } = context.page;
  await mouse.move(box.x + from.x, box.y + from.y);
  await mouse.down();
  for (const to of path) {
    await mouse.move(box.x + to.x, box.y + to.y, { steps: DRAG_MOVES });
  }
  await mouse.up();
};

declare module 'vitest/browser' {
  interface BrowserCommands {
    pointerDrag: (
      selector: string,
      from: ElementPoint,
      path: readonly ElementPoint[],
    ) => Promise<void>;
  }
}
