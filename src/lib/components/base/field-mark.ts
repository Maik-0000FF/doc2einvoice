// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What the mark at the end of a field (FieldMark.svelte) shares with the
// field that keeps room for it and with its tests.

import type { IconSize } from './icon.ts';

/** The size of the mark, which a field keeps room for at its end. */
export const FIELD_MARK_SIZE: IconSize = 'sm';

/** The attribute that says which mark is shown: `sending` or `taken`. */
export const FIELD_MARK_ATTRIBUTE = 'data-field-mark';

/** The token that says how long the tick of a value taken stays (tokens.css). */
export const TAKEN_TIME_TOKEN = '--field-taken-time';
