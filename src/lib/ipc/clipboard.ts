// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The clipboard of the system, as the menu of a text field reaches it
// (TextMenu.svelte). The application core reads and writes it: the web view
// hands its clipboard to a script only on a paste of the keys, which the keys
// themselves still do.

import { invoke } from '@tauri-apps/api/core';

// Names of the commands as registered by the application core.
export const CLIPBOARD_TEXT_COMMAND = 'clipboard_text';
export const COPY_TEXT_COMMAND = 'copy_text';

/** The text on the clipboard; null where it holds none or cannot be read. */
export function clipboardText(): Promise<string | null> {
  return invoke<string | null>(CLIPBOARD_TEXT_COMMAND);
}

/** Puts the text on the clipboard; resolves to whether it is there. */
export function copyText(text: string): Promise<boolean> {
  return invoke<boolean>(COPY_TEXT_COMMAND, { text });
}
