// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { invoke } from '@tauri-apps/api/core';

import type { CheckPage } from './bindings/CheckPage.ts';

// Name of the command as registered by the application core.
export const CHECK_PAGES_COMMAND = 'check_pages';

/**
 * The size of each page of the PDF the invoice of a check is embedded in; null
 * where they cannot be shown. They are drawn and their text is had as those of
 * a draft (page-image.ts, page-text.ts).
 */
export function checkPages(check: number): Promise<CheckPage[] | null> {
  return invoke<CheckPage[] | null>(CHECK_PAGES_COMMAND, { check });
}
