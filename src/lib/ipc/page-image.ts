// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { convertFileSrc } from '@tauri-apps/api/core';

import schemes from './bindings/schemes.json';

/**
 * The address the window loads a page of a draft or a check from, drawn
 * `width` pixels wide. The scheme is the one the core answers on; the platform
 * decides how it is written (`page://localhost/...` on Linux and macOS,
 * `http://page.localhost/...` on Windows), and Tauri's own function knows
 * both.
 */
export function pageImageUrl(document: number, page: number, width: number): string {
  return convertFileSrc(`${String(document)}/${String(page)}/${String(width)}`, schemes.page);
}

/**
 * The address the window loads a picture of the first page of a PDF opened
 * last from, by the number of its entry, drawn `width` pixels wide. The
 * path of the file stays in the core.
 */
export function previewImageUrl(entry: number, width: number): string {
  return convertFileSrc(`${String(entry)}/${String(width)}`, schemes.preview);
}
