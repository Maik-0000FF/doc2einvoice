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
 * Puts the pointer on the element so that it enters it however it stood
 * before: at a corner first, then in the middle. A pointer left standing by
 * an earlier test where the element now lies would enter nothing on a move
 * to where it already is.
 */
export async function pointAt(element: Element): Promise<void> {
  await userEvent.hover(element, { position: { x: 1, y: 1 } });
  await userEvent.hover(element);
}
