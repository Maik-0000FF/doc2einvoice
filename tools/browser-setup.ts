// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Stops the tests in a real browser before they start where their browsers
// cannot run them, with a message that says what to do, instead of the one
// Playwright gives, which names a missing executable. Two things are told
// apart: the browsers of the Nix shell belonging to another Playwright than
// the one installed from package.json, which a `nix flake update` brings
// about; and a browser that does not start, as on a machine without the
// Nix shell before `npm run browsers:install`. Each engine is started once
// as the tests start it, headless, so that it is the browser they use that
// is tried, whichever parts of it are installed. Only the tests in
// a real browser load this, so that the other commands of Vite run on
// whatever browsers the machine has. Which engines the tests run in is
// checked when the configuration loads (vite.config.ts), for every command:
// the browsers of the tests are made from that list, and a wrong name there
// is a mistake in the repository, not in the machine it runs on.

import process from 'node:process';

import * as browsers from 'playwright';
import type { BrowserType } from 'playwright';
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

/**
 * Which browsers of the engines do not start, if any, and what to do.
 *
 * | Engines            | Start              | Result                         |
 * | ------------------ | ------------------ | ------------------------------ |
 * | webkit, chromium   | both               | nothing                        |
 * | webkit, chromium   | chromium           | names webkit and how to        |
 * |                    |                    | install it                     |
 * | webkit, chromium   | none               | names both                     |
 * | none               | none               | nothing                        |
 */
export async function browsersNotStarting(
  engines: readonly string[],
  starts: (engine: string) => Promise<boolean>,
): Promise<string | undefined> {
  const started = await Promise.all(engines.map(starts));
  const failing = engines.filter((_engine, index) => started[index] !== true);
  if (failing.length === 0) {
    return undefined;
  }
  return (
    `The browsers of the tests do not start: ${failing.join(', ')}. ` +
    'Install them with `npm run browsers:install`, or work in the Nix shell, which brings them.'
  );
}

/** Whether a value is a browser of Playwright, which can be started. */
function isBrowserType(value: unknown): value is BrowserType {
  return (
    typeof value === 'object' &&
    value !== null &&
    'launch' in value &&
    typeof value.launch === 'function'
  );
}

/** Whether the browser of an engine starts as the tests start it. */
async function browserStarts(engine: string): Promise<boolean> {
  const browser: unknown = (browsers as Readonly<Record<string, unknown>>)[engine];
  if (!isBrowserType(browser)) {
    return false;
  }
  try {
    const started = await browser.launch({ headless: true });
    await started.close();
    return true;
  } catch {
    return false;
  }
}

/** Run by Vitest once before the tests in a real browser. */
export default async function setup(): Promise<void> {
  const wrong =
    versionMismatch(process.env[manifest.config.playwrightVersionVariable], playwright.version) ??
    (await browsersNotStarting(manifest.config.browserEngines, browserStarts));
  if (wrong !== undefined) {
    throw new Error(wrong);
  }
}
