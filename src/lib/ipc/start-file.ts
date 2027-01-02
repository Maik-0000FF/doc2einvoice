// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { invoke } from '@tauri-apps/api/core';

import type { StartOutcome } from './bindings/StartOutcome.ts';

// Name of the command as registered by the application core.
export const OPEN_START_FILE_COMMAND = 'open_start_file';

/**
 * Opens the file the program was started with: a PDF or a draft file as a
 * draft, anything else as an e-invoice to check. Resolves to `null` if it was
 * started without a file, or if the file was asked for before. The path stays
 * in the application core.
 */
export function openStartFile(): Promise<StartOutcome | null> {
  return invoke<StartOutcome | null>(OPEN_START_FILE_COMMAND);
}
