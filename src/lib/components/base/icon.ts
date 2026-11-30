// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The shape of an icon of the one icon of the interface (Icon.svelte).

import type { Component } from 'svelte';

/** A drawing of the free icon set, imported one by one from `@lucide/svelte/icons/…`. */
export type IconDrawing = Component<{ class?: string; 'aria-hidden'?: 'true' }>;

/** How large an icon is: beside text, or on a control of a toolbar. */
export type IconSize = 'sm' | 'md';
