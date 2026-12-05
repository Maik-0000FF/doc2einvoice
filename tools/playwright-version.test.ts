// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The table of versionMismatch (playwright-version.ts), row by row.

import { describe, expect, it } from 'vitest';

import { versionMismatch } from './playwright-version.ts';

const PINNED = '1.60.0';

describe('versionMismatch', () => {
  it('finds nothing wrong without a shell', () => {
    expect(versionMismatch(undefined, PINNED)).toBeUndefined();
  });

  it('finds nothing wrong where both name the same version', () => {
    expect(versionMismatch(PINNED, PINNED)).toBeUndefined();
  });

  it.each(['1.61.0', ''])('names both versions where the shell names %j', (shell) => {
    const said = versionMismatch(shell, PINNED);
    expect(said).toContain(JSON.stringify(shell));
    expect(said).toContain(PINNED);
  });
});
