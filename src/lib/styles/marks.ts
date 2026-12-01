// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The colours of the marks on the pages of a PDF, as the settings chose them.
// Each colour stands in tokens.css twice, as a highlighter and as a frame
// (`--color-mark-<colour>-fill`, `-frame`); the marks take the chosen ones
// through two tokens the root is given here.

import type { MessageKey } from '#lib/i18n/translate.ts';
import type { MarkColor } from '#lib/ipc/bindings/MarkColor.ts';

/**
 * The name of every colour a mark can take, in the order the settings offer
 * them. A colour the core adds has to be named here before this compiles.
 */
export const MARK_COLOR_LABELS: Readonly<Record<MarkColor, MessageKey>> = {
  yellow: 'settings.markYellow',
  green: 'settings.markGreen',
  blue: 'settings.markBlue',
  pink: 'settings.markPink',
  orange: 'settings.markOrange',
};

/** Every colour a mark can take, in the order the settings offer them. */
export const MARK_COLORS = Object.keys(MARK_COLOR_LABELS) as readonly MarkColor[];

/** The part of a mark a colour is for. */
export type MarkPart = 'fill' | 'frame';

/** The tokens the marks are drawn with (PdfView.svelte). */
const MARK_TOKENS: Readonly<Record<MarkPart, string>> = {
  fill: '--color-pdf-mark-fill',
  frame: '--color-pdf-mark-frame',
};

/** The token of a colour as a highlighter or as a frame. */
export function markToken(color: MarkColor, part: MarkPart): string {
  return `--color-mark-${color}-${part}`;
}

/** Gives the marks the colours chosen. */
export function showMarks(
  fill: MarkColor,
  frame: MarkColor,
  root: HTMLElement = document.documentElement,
): void {
  root.style.setProperty(MARK_TOKENS.fill, `var(${markToken(fill, 'fill')})`);
  root.style.setProperty(MARK_TOKENS.frame, `var(${markToken(frame, 'frame')})`);
}
