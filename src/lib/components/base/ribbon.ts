// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What the owner of the ribbon says of it (Ribbon.svelte, RibbonRow.svelte).

import type { IconDrawing } from './icon.ts';

/** A group of the ribbon: its name, its items, and how it gives way. */
export interface RibbonGroup<Item> {
  readonly label: string;
  /** The icon of the one button it becomes where room lacks. */
  readonly icon: IconDrawing;
  readonly items: readonly Item[];
  /**
   * How long it stays among groups that show as many buttons, the higher
   * the longer; without it, it gives way first (ribbon-fit.ts).
   */
  readonly stays?: number | undefined;
}

/** A tab of the ribbon: its name and its groups. */
export interface RibbonTab<Item> {
  readonly label: string;
  readonly groups: readonly RibbonGroup<Item>[];
}

/** The texts of the ribbon itself. */
export interface RibbonTexts {
  /** What the list of a group is for, given the name of the group. */
  readonly listHint: (group: string) => string;
  /** The name of the menu at the end of the row, and what it is for. */
  readonly menu: string;
  readonly menuHint: string;
}
