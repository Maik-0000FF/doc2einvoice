// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What the tests in a real browser ask the browser to do that the events of
// the page cannot: here, drawing a selection with the mouse, which the drag
// of the test library does not, as it drags elements and selects nothing.

import type { BrowserCommand, BrowserCommandContext } from 'vitest/node';

import { KEY } from '../src/lib/components/base/keys.ts';
import { SINGLE_CLICK } from '../src/lib/components/base/pointer.ts';

/** A point within an element, in pixels from its top left corner. */
export interface ElementPoint {
  readonly x: number;
  readonly y: number;
}

/** How many moves the pointer makes on its way, as a hand moving it does. */
const DRAG_MOVES = 10;

/**
 * Lets go of the left button and of the Shift key, held or not: of the key
 * also where letting go of the button fails.
 */
async function letGo(page: BrowserCommandContext['page']): Promise<void> {
  try {
    await page.mouse.up();
  } finally {
    await page.keyboard.up(KEY.Shift);
  }
}

/**
 * Presses the left button at `from` within the first element `selector`
 * finds in the page of the test, moves on through each point of `path`
 * within it, button held, and lets go at the last. With `presses` above
 * one, the button is clicked there before, so that the press held counts
 * as the last of a double or triple click. With `shift`, the Shift key is
 * held from before the press until the button is let go. With `held`, the
 * button and the key stay held at the last point, for [`pointerRelease`]
 * to let go.
 */
export const pointerDrag: BrowserCommand<
  [
    selector: string,
    from: ElementPoint,
    path: readonly ElementPoint[],
    presses?: number,
    shift?: boolean,
    held?: boolean,
  ]
> = async (context, selector, from, path, presses = SINGLE_CLICK, shift = false, held = false) => {
  const box = await context.iframe.locator(selector).first().boundingBox();
  if (box === null) {
    throw new Error(`nothing to drag over: ${selector}`);
  }
  const { mouse, keyboard } = context.page;
  await mouse.move(box.x + from.x, box.y + from.y);
  // Whatever fails on the way, neither the key nor the button stays held
  // for the tests that follow.
  let arrived = false;
  try {
    if (shift) {
      await keyboard.down(KEY.Shift);
    }
    for (let press = SINGLE_CLICK; press < presses; press += 1) {
      await mouse.down({ clickCount: press });
      await mouse.up({ clickCount: press });
    }
    await mouse.down({ clickCount: presses });
    for (const to of path) {
      await mouse.move(box.x + to.x, box.y + to.y, { steps: DRAG_MOVES });
    }
    arrived = true;
  } finally {
    if (!(held && arrived)) {
      await letGo(context.page);
    }
  }
};

/**
 * Moves the pointer on to `to` within the first element `selector` finds
 * in the page of the test, as a hand does: a button a [`pointerDrag`] left
 * held stays held.
 */
export const pointerMove: BrowserCommand<[selector: string, to: ElementPoint]> = async (
  context,
  selector,
  to,
) => {
  const box = await context.iframe.locator(selector).first().boundingBox();
  if (box === null) {
    throw new Error(`nothing to move over: ${selector}`);
  }
  await context.page.mouse.move(box.x + to.x, box.y + to.y, { steps: DRAG_MOVES });
};

/**
 * Drags with the middle button from `from` to `to` within the first
 * element `selector` finds, as one moves the pages of a PDF; the button is
 * let go whatever fails on the way.
 */
export const middleDrag: BrowserCommand<
  [selector: string, from: ElementPoint, to: ElementPoint]
> = async (context, selector, from, to) => {
  const box = await context.iframe.locator(selector).first().boundingBox();
  if (box === null) {
    throw new Error(`nothing to drag over: ${selector}`);
  }
  const { mouse } = context.page;
  await mouse.move(box.x + from.x, box.y + from.y);
  try {
    await mouse.down({ button: 'middle' });
    await mouse.move(box.x + to.x, box.y + to.y, { steps: DRAG_MOVES });
  } finally {
    await mouse.up({ button: 'middle' });
  }
};

/** Lets go of the button and the key a [`pointerDrag`] left held. */
export const pointerRelease: BrowserCommand = async (context) => {
  await letGo(context.page);
};

declare module 'vitest/browser' {
  interface BrowserCommands {
    pointerDrag: (
      selector: string,
      from: ElementPoint,
      path: readonly ElementPoint[],
      presses?: number,
      shift?: boolean,
      held?: boolean,
    ) => Promise<void>;
    pointerMove: (selector: string, to: ElementPoint) => Promise<void>;
    middleDrag: (selector: string, from: ElementPoint, to: ElementPoint) => Promise<void>;
    pointerRelease: () => Promise<void>;
  }
}
