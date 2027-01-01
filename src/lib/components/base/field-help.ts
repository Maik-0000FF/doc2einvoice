// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The keys of a field of a form (Field.svelte) while the focus is in it: the
// one that opens its help (FieldHelp.svelte), and the one that shows where its
// value was read.

import type { ActionDefinition, KeyBinding } from './actions.ts';
import { KEY } from './keys.ts';

/** What a key does in a field. */
export type FieldAction = 'help' | 'place';

/** F1, the key of help on Windows and Linux. */
const HELP_KEY: KeyBinding = { key: KEY.F1 };

/**
 * Command and ?, the key of help on macOS, where F1 without fn is a key of
 * the screen's brightness. `?` needs Shift on most layouts.
 */
const HELP_KEY_MAC: KeyBinding = { key: '?', command: true, shift: true };

/** F4, which shows the place the value of the field was read at. */
const PLACE_KEY: KeyBinding = { key: KEY.F4 };

/**
 * The actions of a field, with the key of the system named first in a hint.
 * Both keys of the help work everywhere: F1 with fn on macOS, and Ctrl+?
 * elsewhere. The place has the same key on every system.
 *
 * | System  | Named first | Also works |
 * | ------- | ----------- | ---------- |
 * | macOS   | ⌘ and ?     | F1         |
 * | other   | F1          | Ctrl and ? |
 */
export function fieldActions(macOS: boolean): Readonly<Record<FieldAction, ActionDefinition>> {
  return {
    help: { keys: macOS ? [HELP_KEY_MAC, HELP_KEY] : [HELP_KEY, HELP_KEY_MAC] },
    place: { keys: [PLACE_KEY] },
  };
}
