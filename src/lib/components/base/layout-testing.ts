// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What the tests in a real browser measure of the layout alike, and how a
// control is drawn, and how the pointer is put on it.

import { userEvent } from 'vitest/browser';

/** What a layout may be off by: a part of a pixel, as edges are rounded. */
export const SUBPIXEL = 0.5;

/**
 * Whether an element is drawn with the focus of the keyboard: a line inside
 * (states.css) or a ring around it (base.css).
 */
export function drawnFocused(element: Element): boolean {
  const style = getComputedStyle(element);
  const ring = style.outlineStyle !== 'none' && Number.parseFloat(style.outlineWidth) > 0;
  return style.boxShadow.includes('inset') || ring;
}

/**
 * Puts the pointer on the element so that its hint (Tooltip.svelte) knows
 * it is there: moved onto the element, and told the hint around it as well.
 * Telling the hint is a way round for the tests alone: a headless engine on
 * a server was seen to send no entering of the pointer to some hints for a
 * move the browser made, and a pointer left standing by an earlier test
 * where the element now lies would enter nothing on a move to where it
 * already is. A test with this helper therefore does not show that a real
 * pointer brings a hint; that was checked by hand in the program.
 */
export async function pointAt(element: Element): Promise<void> {
  await userEvent.hover(element);
  const box = element.getBoundingClientRect();
  element.closest('.tooltip')?.dispatchEvent(
    new PointerEvent('pointerenter', {
      clientX: box.left + box.width / 2,
      clientY: box.top + box.height / 2,
    }),
  );
}
