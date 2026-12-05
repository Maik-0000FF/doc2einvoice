// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The tables of versionMismatch and missingBrowsers (browser-setup.ts), row by row.

import { describe, expect, it } from 'vitest';

import { missingBrowsers, versionMismatch } from './browser-setup.ts';

const INSTALLED = '1.60.0';

describe('versionMismatch', () => {
  it('finds nothing wrong without a shell', () => {
    expect(versionMismatch(undefined, INSTALLED)).toBeUndefined();
  });

  it('finds nothing wrong where both name the same version', () => {
    expect(versionMismatch(INSTALLED, INSTALLED)).toBeUndefined();
  });

  it.each(['1.61.0', ''])('names both versions where the shell names %j', (shell) => {
    const said = versionMismatch(shell, INSTALLED);
    expect(said).toContain(JSON.stringify(shell));
    expect(said).toContain(INSTALLED);
  });
});

describe('missingBrowsers', () => {
  const ENGINES = ['webkit', 'chromium'];
  const only =
    (...installed: string[]) =>
    (engine: string): boolean =>
      installed.includes(engine);

  it('finds nothing missing where every browser is installed', () => {
    expect(missingBrowsers(ENGINES, only('webkit', 'chromium'))).toBeUndefined();
  });

  it('names the browser missing and how to install it', () => {
    const said = missingBrowsers(ENGINES, only('chromium'));
    expect(said).toContain('webkit');
    expect(said).not.toContain('chromium');
    expect(said).toContain('npm run browsers:install');
  });

  it('names every browser missing', () => {
    expect(missingBrowsers(ENGINES, only())).toContain('webkit, chromium');
  });

  it('finds nothing missing without engines', () => {
    expect(missingBrowsers([], only())).toBeUndefined();
  });
});
