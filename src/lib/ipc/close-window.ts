// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

// Names of the commands as registered by the application core.
export const CLOSE_WINDOW_COMMAND = 'close_window';
export const CLOSE_WINDOW_ANYWAY_COMMAND = 'close_window_anyway';
export const CLOSE_ASKED_HEARD_COMMAND = 'close_asked_heard';
// Name of the event the core sends when the window is to be closed while a
// draft is held.
export const CLOSE_ASKED_EVENT = 'close-asked';

/**
 * Closes the window the same way the close button of its frame does: while
 * a draft is held, the core keeps it open and asks (`onCloseAsked`).
 */
export function closeWindow(): Promise<void> {
  return invoke<undefined>(CLOSE_WINDOW_COMMAND);
}

/** Closes the window without asking again: the question was answered. */
export function closeWindowAnyway(): Promise<void> {
  return invoke<undefined>(CLOSE_WINDOW_ANYWAY_COMMAND);
}

/**
 * Calls `asked` whenever the window is to be closed while a draft is held:
 * by its frame, by the system ending the session, or by quitting. The
 * window stays open until `closeWindowAnyway` is called. The core is told
 * at once that the window heard: only a window that does not answer is
 * closed by a second request without asking.
 */
export function onCloseAsked(asked: () => void): Promise<UnlistenFn> {
  return listen(CLOSE_ASKED_EVENT, () => {
    invoke<undefined>(CLOSE_ASKED_HEARD_COMMAND).catch(() => undefined);
    asked();
  });
}
