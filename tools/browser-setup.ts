// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Stops the tests in a real browser before they start where their browsers
// cannot run them, with a message that says what to do, instead of the one
// Playwright gives, which names a missing executable. Two things are told
// apart: the browsers of the Nix shell belonging to another Playwright than
// the one installed from package.json, which a `nix flake update` brings
// about; and the browsers not being installed at all, as on a machine
// without the Nix shell before `npm run browsers:install`. Only the tests in
// a real browser load this, so that the other commands of Vite run on
// whatever browsers the machine has. Which engines the tests run in is
// checked when the configuration loads (vite.config.ts), for every command:
// the browsers of the tests are made from that list, and a wrong name there
// is a mistake in the repository, not in the machine it runs on.

import { existsSync } from 'node:fs';
import process from 'node:process';

import { chromium, firefox, webkit } from 'playwright';
import playwright from 'playwright/package.json' with { type: 'json' };

import manifest from '../package.json' with { type: 'json' };

/** The browsers of Playwright, by the names the manifest gives the engines. */
const BROWSERS: Readonly<Record<string, { executablePath: () => string }>> = {
  chromium,
  firefox,
  webkit,
};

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

/**
 * What is missing of the browsers of the engines, if anything.
 *
 * | Engines            | Installed          | Result                         |
 * | ------------------ | ------------------ | ------------------------------ |
 * | webkit, chromium   | both               | nothing                        |
 * | webkit, chromium   | chromium           | names webkit and how to        |
 * |                    |                    | install it                     |
 * | webkit, chromium   | none               | names both                     |
 * | none               | none               | nothing                        |
 */
export function missingBrowsers(
  engines: readonly string[],
  installed: (engine: string) => boolean,
): string | undefined {
  const missing = engines.filter((engine) => !installed(engine));
  if (missing.length === 0) {
    return undefined;
  }
  return (
    `The browsers of the tests are not installed: ${missing.join(', ')}. ` +
    'Install them with `npm run browsers:install`, or work in the Nix shell, which brings them.'
  );
}

/** Whether the browser of an engine is where Playwright looks for it. */
function browserInstalled(engine: string): boolean {
  const browser = BROWSERS[engine];
  return browser !== undefined && existsSync(browser.executablePath());
}

/** Run by Vitest once before the tests in a real browser. */
export default function setup(): void {
  const wrong =
    versionMismatch(process.env[manifest.config.playwrightVersionVariable], playwright.version) ??
    missingBrowsers(manifest.config.browserEngines, browserInstalled);
  if (wrong !== undefined) {
    throw new Error(wrong);
  }
}
