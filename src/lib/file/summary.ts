// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What the interface says when a chosen file is not read at all, before its
// content is looked at: the same for a check and for a draft. The texts
// themselves are in the language files.

import type { MessageKey, MessageValues } from '#lib/i18n/translate.ts';

/** A text of the language files with the values for its placeholders. */
export interface Message {
  /** The name of the text. */
  readonly name: MessageKey;
  readonly values?: MessageValues;
}

/** Why a chosen file was not read, whatever it was to be read for. */
export type FileRefusal =
  | { readonly reason: 'notAFile' }
  | { readonly reason: 'unreadable' }
  | { readonly reason: 'tooLarge'; readonly limitBytes: number };

/** The text that tells the user why a file was not read. */
const FILE_REFUSAL_KEYS: Readonly<Record<FileRefusal['reason'], MessageKey>> = {
  notAFile: 'refusal.notAFile',
  unreadable: 'refusal.unreadable',
  tooLarge: 'refusal.tooLarge',
};

/** Sizes of files are stated in mebibytes. */
export const BYTES_PER_MEBIBYTE = 1024 * 1024;

/** Whether a refusal says that the file was not read at all. */
export function isFileRefusal<Refusal extends { readonly reason: string }>(
  refusal: Refusal,
): refusal is Extract<Refusal, FileRefusal> {
  return Object.hasOwn(FILE_REFUSAL_KEYS, refusal.reason);
}

/** The text that tells the user why a file was not read. */
export function fileRefusalMessage(refusal: FileRefusal): Message {
  const name = FILE_REFUSAL_KEYS[refusal.reason];
  return refusal.reason === 'tooLarge'
    ? { name, values: { mebibytes: refusal.limitBytes / BYTES_PER_MEBIBYTE } }
    : { name };
}
