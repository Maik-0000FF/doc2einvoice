// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The keys of a field of a form (Field.svelte): the one that opens its help
// (FieldHelp.svelte) while the focus is in the field.

import type { ActionDefinition, KeyBinding } from './actions.ts';
import { KEY } from './keys.ts';

/** What a key does in a field. */
export type FieldAction = 'help';

/** F1, the key of help on Windows and Linux. */
const HELP_KEY: KeyBinding = { key: KEY.F1 };

/**
 * Command and ?, the key of help on macOS, where F1 without fn is a key of
 * the screen's brightness. `?` needs Shift on most layouts.
 */
const HELP_KEY_MAC: KeyBinding = { key: '?', command: true, shift: true };

/**
 * The actions of a field, with the key of the system named first in a hint.
 * Both keys work everywhere: F1 with fn on macOS, and Ctrl+? elsewhere.
 *
 * | System  | Named first | Also works |
 * | ------- | ----------- | ---------- |
 * | macOS   | ⌘ and ?     | F1         |
 * | other   | F1          | Ctrl and ? |
 */
export function fieldActions(macOS: boolean): Readonly<Record<FieldAction, ActionDefinition>> {
  return { help: { keys: macOS ? [HELP_KEY_MAC, HELP_KEY] : [HELP_KEY, HELP_KEY_MAC] } };
}
