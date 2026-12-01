// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { invoke } from '@tauri-apps/api/core';

// Name of the command as registered by the application core.
const CLOSE_WINDOW_COMMAND = 'close_window';

/** Closes the window the same way the close button of its frame does. */
export function closeWindow(): Promise<void> {
  return invoke<undefined>(CLOSE_WINDOW_COMMAND);
}
