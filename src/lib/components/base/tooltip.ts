// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The pauses of the one hint of the interface (Tooltip.svelte). They are
// tokens of the style (tokens.css); the hint reads them from there, so that
// the style stays their one source.

/** The token of the pause before a hint shown on hover appears. */
export const HOVER_DELAY_TOKEN = '--tooltip-delay-hover';

/** The token of the pause before a hint shown on keyboard focus appears. */
export const FOCUS_DELAY_TOKEN = '--tooltip-delay-focus';
