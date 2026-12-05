// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Stops the tests in a real browser before they start where the browsers of
// the Nix shell do not belong to the Playwright installed from package.json.
// Playwright can drive only the browsers of its own version, and otherwise
// fails with a message that names a missing executable; a `nix flake update`
// brings such a difference about. Only the tests in a real browser load this,
// so that the other commands of Vite run on whatever browsers the shell
// brings. Which engines the tests run in is checked when the configuration
// loads (vite.config.ts), for every command: the browsers of the tests are
// made from that list, and a wrong name there is a mistake in the repository,
// not in the machine it runs on.

import process from 'node:process';

import playwright from 'playwright/package.json' with { type: 'json' };

import manifest from '../package.json' with { type: 'json' };

/**
 * What is wrong between the version of the browsers of the shell and the
 * version of the Playwright installed, if anything.
 *
 * | Shell names        | Installed | Result                         |
 * | ------------------ | --------- | ------------------------------ |
 * | nothing (no shell) | 1.60.0    | nothing: the browsers are      |
 * |                    |           | those Playwright installed     |
 * |                    |           | itself                         |
 * | 1.60.0             | 1.60.0    | nothing                        |
 * | 1.61.0             | 1.60.0    | names both versions            |
 * | an empty text      | 1.60.0    | names both versions            |
 */
export function versionMismatch(shell: string | undefined, installed: string): string | undefined {
  if (shell === undefined || shell === installed) {
    return undefined;
  }
  return (
    `The browsers of the Nix shell belong to Playwright ${JSON.stringify(shell)}, ` +
    `the Playwright installed is ${installed}. Pin the same version in package.json.`
  );
}

/** Run by Vitest once before the tests in a real browser. */
export default function setup(): void {
  const mismatch = versionMismatch(
    process.env[manifest.config.playwrightVersionVariable],
    playwright.version,
  );
  if (mismatch !== undefined) {
    throw new Error(mismatch);
  }
}
