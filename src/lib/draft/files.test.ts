// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import { LOCALES } from '#lib/i18n/locale.ts';
import { translate } from '#lib/i18n/translate.ts';
import type { GroupStep } from '#lib/ipc/bindings/GroupStep.ts';
import type { InvoiceSourceView } from '#lib/ipc/bindings/InvoiceSourceView.ts';
import type { MissingFile } from '#lib/ipc/bindings/MissingFile.ts';

import { filesAt, missingMessage } from './files.ts';

describe('the files of a draft', () => {
  const source: InvoiceSourceView = {
    attachments: [],
    documentFiles: [
      { document: 0, name: 'a.pdf', missing: null },
      { document: 1, name: 'b.pdf', missing: null },
      { document: 1, name: 'c.pdf', missing: { reason: 'another' } },
    ],
    others: 0,
    specification: null,
    test: false,
    groupingLines: [],
  };
  const step = (groupIdentifier: string, index: number | null): GroupStep => ({
    group: Number(groupIdentifier.slice(3)),
    groupIdentifier,
    index,
    id: index,
  });
  const names = (path: GroupStep[], of: InvoiceSourceView | undefined = source): string[] =>
    filesAt(of, path).map(({ name }) => name);

  // The table of filesAt, row by row.
  it('are found at their supporting document', () => {
    expect(names([step('BG-24', 1)])).toEqual(['b.pdf', 'c.pdf']);
    expect(names([step('BG-24', 2)])).toEqual([]);
    expect(names([step('BG-25', 1)])).toEqual([]);
    expect(names([])).toEqual([]);
    expect(filesAt(undefined, [step('BG-24', 1)])).toEqual([]);
  });

  it.each(LOCALES)('say why one is missing, each reason by itself (%s)', (locale) => {
    const reasons: MissingFile[] = [
      { reason: 'noPlace' },
      { reason: 'notFound' },
      { reason: 'onlyFile' },
      { reason: 'emptied' },
      { reason: 'noReference' },
      { reason: 'incomplete' },
      { reason: 'kind', kind: 'application/zip' },
      { reason: 'empty' },
      { reason: 'damaged' },
      { reason: 'another' },
      { reason: 'sameName' },
    ];
    const said = reasons.map((reason) => {
      const { name, values } = missingMessage(reason);
      return translate(locale, name, values);
    });
    expect(new Set(said).size).toBe(reasons.length);
    expect(said.filter((each) => each.includes('application/zip'))).toHaveLength(1);
  });
});
