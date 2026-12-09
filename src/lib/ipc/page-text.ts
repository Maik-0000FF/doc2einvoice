// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { invoke } from '@tauri-apps/api/core';

import type { PageText } from './bindings/PageText.ts';

// Name of the command as registered by the application core.
export const PAGE_TEXT_COMMAND = 'page_text';

/**
 * The words of a page of a draft, counted from 0, with their boxes, to lay
 * over the drawn page; null where the draft is not held or has no such page.
 */
export function pageText(draft: number, page: number): Promise<PageText | null> {
  return invoke<PageText | null>(PAGE_TEXT_COMMAND, { draft, page });
}
