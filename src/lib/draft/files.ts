// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What is said of the files attached to the e-invoice a draft was made from:
// why one is not exported, and which belong to a supporting document.

import type { Message } from '#lib/file/summary.ts';
import type { MessageKey } from '#lib/i18n/translate.ts';
import type { DocumentFileView } from '#lib/ipc/bindings/DocumentFileView.ts';
import type { GroupStep } from '#lib/ipc/bindings/GroupStep.ts';
import type { InvoiceSourceView } from '#lib/ipc/bindings/InvoiceSourceView.ts';
import type { MissingFile } from '#lib/ipc/bindings/MissingFile.ts';

/** The group of a supporting document, as the standard numbers it. */
const SUPPORTING_DOCUMENT = 'BG-24';

const REASONS: Readonly<Record<MissingFile['reason'], MessageKey>> = {
  noPlace: 'draft.file.noPlace',
  notFound: 'draft.file.notFound',
  onlyFile: 'draft.file.onlyFile',
  emptied: 'draft.file.emptied',
  noReference: 'draft.file.noReference',
  incomplete: 'draft.file.incomplete',
  kind: 'draft.file.kind',
  empty: 'draft.file.empty',
  damaged: 'draft.file.damaged',
  another: 'draft.file.another',
  sameName: 'draft.file.sameName',
};

/** Why a file is not exported, and what can be done where something can. */
export function missingMessage(missing: MissingFile): Message {
  const name = REASONS[missing.reason];
  return missing.reason === 'kind' ? { name, values: { kind: missing.kind } } : { name };
}

/**
 * The files of the supporting document a path of the form leads to.
 *
 * | The path                              | Files             |
 * | ------------------------------------- | ----------------- |
 * | of a supporting document              | those that belong |
 * |                                       | to it             |
 * | of anything else, or a draft that was | none              |
 * | read from pages                       |                   |
 */
export function filesAt(
  source: InvoiceSourceView | undefined,
  path: readonly GroupStep[],
): readonly DocumentFileView[] {
  const step = path.at(-1);
  if (source === undefined || step?.groupIdentifier !== SUPPORTING_DOCUMENT) {
    return [];
  }
  return source.documentFiles.filter(({ document }) => document === step.index);
}
