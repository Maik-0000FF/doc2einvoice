// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { invoke } from '@tauri-apps/api/core';

// Name of the command as registered by the application core.
export const SET_WINDOW_TITLE_COMMAND = 'set_window_title';

/**
 * Names the window in its frame, the taskbar and the switcher of windows.
 * The title of the page is not passed on to the window by itself.
 */
export function setWindowTitle(title: string): Promise<void> {
  return invoke<undefined>(SET_WINDOW_TITLE_COMMAND, { title });
}
