// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The tables of versionMismatch and browsersNotStarting (browser-setup.ts), row by row.

import { describe, expect, it } from 'vitest';

import { browsersNotStarting, versionMismatch } from './browser-setup.ts';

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

describe('browsersNotStarting', () => {
  const ENGINES = ['webkit', 'chromium'];
  const only =
    (...starting: string[]) =>
    (engine: string): Promise<boolean> =>
      Promise.resolve(starting.includes(engine));

  it('finds nothing wrong where every browser starts', async () => {
    expect(await browsersNotStarting(ENGINES, only('webkit', 'chromium'))).toBeUndefined();
  });

  it('names the browser that does not start and how to install it', async () => {
    const said = await browsersNotStarting(ENGINES, only('chromium'));
    expect(said).toContain('webkit');
    expect(said).not.toContain('chromium');
    expect(said).toContain('npm run browsers:install');
  });

  it('names every browser that does not start', async () => {
    expect(await browsersNotStarting(ENGINES, only())).toContain('webkit, chromium');
  });

  it('finds nothing wrong without engines', async () => {
    expect(await browsersNotStarting([], only())).toBeUndefined();
  });
});
