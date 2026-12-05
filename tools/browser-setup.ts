// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Stops the tests in a real browser before they start where their browsers
// cannot run them, with a message that says what to do and, below it, what
// Playwright gives as the reason, in full. Two things are told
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
 * How long a browser may take to start before it counts as not starting,
 * and to close before it is left.
 */
const LAUNCH_TIMEOUT_MS = 30_000;

/** What to do where a browser does not start, after the reasons Playwright gives. */
export const ADVICE =
  'Without the Nix shell, `npm run browsers:install` installs the browsers; on Debian ' +
  'and Ubuntu, `npm run browsers:install -- --with-deps` also installs the system ' +
  'libraries they need. In the Nix shell, the reason below says what is wrong.';

/** What each line of the reason of an engine stands in by, below its name. */
export const REASON_INDENT = '    ';

/**
 * Which browsers of the engines do not start, if any: what to do first, so
 * that it stands in view, then each engine with the reason Playwright gives,
 * in full and stood in, as it may run over many lines.
 *
 * | Engines            | Start                | Result                         |
 * | ------------------ | -------------------- | ------------------------------ |
 * | webkit, chromium   | both                 | nothing                        |
 * | webkit, chromium   | chromium             | the advice, then webkit with   |
 * |                    |                      | its reason stood in            |
 * | webkit, chromium   | none                 | names both, each with its      |
 * |                    |                      | reason                         |
 * | none               | none                 | nothing                        |
 */
export async function browsersNotStarting(
  engines: readonly string[],
  start: (engine: string) => Promise<string | undefined>,
): Promise<string | undefined> {
  const reasons = await Promise.all(engines.map(start));
  const failing = engines.flatMap((engine, index) => {
    const reason = reasons[index];
    if (reason === undefined) {
      return [];
    }
    const lines = reason.split('\n').map((line) => `${REASON_INDENT}${line}`);
    return [`${engine}:`, ...lines];
  });
  if (failing.length === 0) {
    return undefined;
  }
  return ['The browsers of the tests do not start.', ADVICE, ...failing].join('\n');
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

/**
 * Starts the browser of an engine as the tests start it, headless, and
 * closes it again. Returns why it did not start, or nothing where it did; a
 * browser that started and fails to close, or does not close in time,
 * counts as started.
 */
async function startBrowser(engine: string): Promise<string | undefined> {
  const browser: unknown = (browsers as Readonly<Record<string, unknown>>)[engine];
  if (!isBrowserType(browser)) {
    return 'Playwright knows no browser of this name.';
  }
  let started: Awaited<ReturnType<BrowserType['launch']>>;
  // Headless, as the provider in vite.config.ts starts the browsers, which
  // gives them no other option; where it comes to give one, this has to
  // follow it.
  try {
    started = await browser.launch({ headless: true, timeout: LAUNCH_TIMEOUT_MS });
  } catch (error) {
    return error instanceof Error ? error.message : String(error);
  }
  // It started, which is what is asked; closing it is no part of that, and
  // neither a failure nor a hang of it holds the tests up. A browser that
  // does not close in time is left as it is: Playwright takes the browsers
  // it started down when the process ends, and such a hang is rare enough
  // not to be worth more.
  let timer: ReturnType<typeof setTimeout> | undefined;
  const late = new Promise<void>((done) => {
    timer = setTimeout(done, LAUNCH_TIMEOUT_MS);
  });
  try {
    await Promise.race([started.close(), late]);
  } catch {
    // As above: the browser started.
  } finally {
    clearTimeout(timer);
  }
  return undefined;
}

/** Run by Vitest once before the tests in a real browser. */
export default async function setup(): Promise<void> {
  const wrong =
    versionMismatch(process.env[manifest.config.playwrightVersionVariable], playwright.version) ??
    (await browsersNotStarting(manifest.config.browserEngines, startBrowser));
  if (wrong !== undefined) {
    throw new Error(wrong);
  }
}
