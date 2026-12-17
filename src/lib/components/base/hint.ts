// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What the one hint of the interface says (Tooltip.svelte).
//
// | Given                     | Shown                                          |
// | ------------------------- | ---------------------------------------------- |
// | a text                    | the text                                       |
// | a text and keys           | the text, the keys after it drawn as a key     |
// | a name as well            | a card: the icon, the name in bold, the keys   |
// |                           | at the end of the row, the text below          |

import type { IconDrawing } from './icon.ts';

/** A hint of more than a text. */
export interface HintParts {
  /** What the control does, or why it cannot be used, in a sentence or two. */
  readonly text: string;
  /** The keys that do the same, as a menu names them. */
  readonly keys?: string | undefined;
  /**
   * The name of the control: the hint is then a card. Assistive technology
   * hears the name from the control and not from the card again.
   */
  readonly name?: string | undefined;
  /** The icon of the control, on a card. */
  readonly icon?: IconDrawing | undefined;
}

/** What a hint says: a text alone, or its parts. */
export type Hint = string | HintParts;

/** The parts of a hint, also of a text alone. */
export function partsOf(hint: Hint): HintParts {
  return typeof hint === 'string' ? { text: hint } : hint;
}
