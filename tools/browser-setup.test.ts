// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The tables of versionMismatch and browsersNotStarting (browser-setup.ts), row by row.

import { describe, expect, it } from 'vitest';

import { ADVICE, browsersNotStarting, REASON_INDENT, versionMismatch } from './browser-setup.ts';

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
  const REASON = 'Executable does not exist';
  const only =
    (...starting: string[]) =>
    (engine: string): Promise<string | undefined> =>
      Promise.resolve(starting.includes(engine) ? undefined : REASON);

  it('finds nothing wrong where every browser starts', async () => {
    expect(await browsersNotStarting(ENGINES, only('webkit', 'chromium'))).toBeUndefined();
  });

  it('gives the advice first, then the browser that does not start with its reason', async () => {
    const lines = (await browsersNotStarting(ENGINES, only('chromium')))?.split('\n') ?? [];
    expect(lines[1]).toBe(ADVICE);
    expect(lines.slice(2)).toEqual(['webkit:', `${REASON_INDENT}${REASON}`]);
  });

  it('stands every line of a reason in, below the name of its browser', async () => {
    const lines =
      (await browsersNotStarting(['webkit'], () => Promise.resolve('first\nsecond')))?.split(
        '\n',
      ) ?? [];
    expect(lines.slice(2)).toEqual(['webkit:', `${REASON_INDENT}first`, `${REASON_INDENT}second`]);
  });

  it('names every browser that does not start', async () => {
    const said = await browsersNotStarting(ENGINES, only());
    expect(said).toContain('webkit:');
    expect(said).toContain('chromium:');
  });

  it('finds nothing wrong without engines', async () => {
    expect(await browsersNotStarting([], only())).toBeUndefined();
  });
});
