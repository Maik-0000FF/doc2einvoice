// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What the interface says about an invoice read from a PDF: which text names
// where a value came from or why a file was refused, where a value stands,
// and what the reader left out of a page. The texts themselves are in the
// language files.

import type { Message } from '#lib/check/summary.ts';
import type { MessageKey } from '#lib/i18n/translate.ts';
import type { DraftEntry } from '#lib/ipc/bindings/DraftEntry.ts';
import type { DraftRefusal } from '#lib/ipc/bindings/DraftRefusal.ts';
import type { OriginKind } from '#lib/ipc/bindings/OriginKind.ts';
import type { PageNotes } from '#lib/ipc/bindings/PageNotes.ts';

/** The text that names where a value came from. */
export const ORIGIN_KEYS: Readonly<Record<OriginKind, MessageKey>> = {
  rule: 'draft.origin.rule',
  derived: 'draft.origin.derived',
  model: 'draft.origin.model',
  user: 'draft.origin.user',
};

/** The text that explains each thing the reader leaves out of a page. */
const NOTE_KEYS: Readonly<Record<keyof PageNotes, MessageKey>> = {
  unreadable: 'draft.note.unreadable',
  offAxis: 'draft.note.offAxis',
  copied: 'draft.note.copied',
};

/** Sizes of files are stated in mebibytes. */
const BYTES_PER_MEBIBYTE = 1024 * 1024;

/** The first page, line or occurrence is shown as number one. */
const FIRST_SHOWN = 1;

/** What stands between the groups a value stands in. */
const PLACE_SEPARATOR = ', ';

/** The text that tells the user why no invoice was read from a file. */
export function draftRefusalMessage(refusal: DraftRefusal): Message {
  switch (refusal.reason) {
    case 'notAFile':
      return { name: 'refusal.notAFile' };
    case 'unreadable':
      return { name: 'refusal.unreadable' };
    case 'tooLarge':
      return {
        name: 'refusal.tooLarge',
        values: { mebibytes: refusal.limitBytes / BYTES_PER_MEBIBYTE },
      };
    case 'notAPdf':
      return { name: 'draft.refusal.notAPdf' };
    case 'encrypted':
      return { name: 'draft.refusal.encrypted' };
    case 'tooManyPages':
      return {
        name: 'draft.refusal.tooManyPages',
        values: { pages: refusal.pages, limit: refusal.limit },
      };
    case 'tooMuchText':
      return { name: 'draft.refusal.tooMuchText', values: { limit: refusal.limit } };
    case 'noText':
      return { name: 'draft.refusal.noText' };
    case 'readerFailed':
      return { name: 'draft.refusal.readerFailed' };
    case 'internal':
      return { name: 'draft.refusal.internal' };
  }
}

/**
 * Where a value stands, as the groups of the standard name it: `BG-25 2` for
 * the second invoice line, nothing for a value of the invoice itself.
 */
export function placeOf(entry: DraftEntry): string {
  return entry.within
    .map((place) => `${place.group} ${String(place.index + FIRST_SHOWN)}`)
    .join(PLACE_SEPARATOR);
}

/** The page a value was found on, counted from one; nothing if it was found on none. */
export function pageOf(entry: DraftEntry): string {
  return entry.location === null ? '' : String(entry.location.page + FIRST_SHOWN);
}

/**
 * What the reader left out, a text for every count that is not zero, page by
 * page.
 *
 * | Pages                                   | Texts                            |
 * | --------------------------------------- | -------------------------------- |
 * | nothing left out of any                 | none                             |
 * | one kind left out of one page           | one, with the page and the count |
 * | several kinds left out of one page      | one of each kind, for that page  |
 * | something left out of several pages     | those of each page, in its order |
 */
export function pageNoteMessages(pages: readonly PageNotes[]): Message[] {
  const kinds = Object.keys(NOTE_KEYS) as readonly (keyof PageNotes)[];
  return pages.flatMap((notes, index) =>
    kinds
      .filter((kind) => notes[kind] > 0)
      .map((kind) => ({
        name: NOTE_KEYS[kind],
        values: { page: index + FIRST_SHOWN, count: notes[kind] },
      })),
  );
}
