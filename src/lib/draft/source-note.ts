// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What a draft says of the e-invoice it was made from: what of that it does not
// hold, and what the user has to know before working on.

import type { Message } from '#lib/file/summary.ts';
import type { InvoiceSourceView } from '#lib/ipc/bindings/InvoiceSourceView.ts';

/** The most names a sentence lists; the others are counted. */
export const MOST_NAMED = 5;

/** How the note lists names, in the language shown. */
export interface NoteWords {
  /** Names in a row, the last after "and". */
  readonly together: (names: readonly string[]) => string;
  /** How many more there are, as the last of the names. */
  readonly more: (count: number) => string;
}

/** What a draft says of its e-invoice, sentence by sentence, and how loud. */
export interface SourceNote {
  /** A warning where the export lacks something or says it otherwise. */
  readonly tone: 'warning' | 'notice';
  readonly messages: readonly Message[];
}

function named(names: readonly string[], words: NoteWords): string {
  const first = names.slice(0, MOST_NAMED);
  const more = names.length - first.length;
  return words.together(more === 0 ? first : [...first, words.more(more)]);
}

/**
 * The note of a draft made from an e-invoice; none where the draft holds all of
 * it. What weighs most stands first.
 *
 * | Of the e-invoice                             | Said                        | Tone    |
 * | -------------------------------------------- | --------------------------- | ------- |
 * | files are attached                           | which are missing           | warning |
 * | it says it is a test                         | that the export does not    | warning |
 * | lines sum up others                          | which, and that they hold   | warning |
 * |                                              | the amounts already         |         |
 * | the specification it names is replaced       | which it was                | notice  |
 * | other values are not in the draft            | how many                    | notice  |
 */
export function sourceNote(source: InvoiceSourceView, words: NoteWords): SourceNote | undefined {
  const { attachments, test, groupingLines, specification, others } = source;
  const weighs: Message[] = [];
  if (attachments.length > 0) {
    const names = named(attachments, words);
    weighs.push(
      attachments.length === 1
        ? { name: 'draft.source.attachmentsOne', values: { names } }
        : { name: 'draft.source.attachments', values: { names, count: attachments.length } },
    );
  }
  if (test) {
    weighs.push({ name: 'draft.source.test' });
  }
  if (groupingLines.length > 0) {
    weighs.push({
      name: groupingLines.length === 1 ? 'draft.source.groupingOne' : 'draft.source.grouping',
      values: { names: named(groupingLines, words) },
    });
  }
  const messages = [...weighs];
  if (specification !== null) {
    messages.push({ name: 'draft.source.specification', values: { identifier: specification } });
  }
  if (others > 0) {
    messages.push(
      others === 1
        ? { name: 'draft.source.othersOne' }
        : { name: 'draft.source.others', values: { count: others } },
    );
  }
  return messages.length === 0
    ? undefined
    : { tone: weighs.length > 0 ? 'warning' : 'notice', messages };
}

/** Whether there are values left out to list one by one. */
export function hasUntaken(source: InvoiceSourceView): boolean {
  return source.attachments.length > 0 || source.others > 0;
}
