// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Installs the browsers the tests in a real browser run in, as package.json
// names them in `config.browserEngines`. For a machine without the Nix shell,
// which brings them itself; the CI installs them the same way. The browsers
// are those of the Playwright pinned in package.json, run by its own command
// line. What follows the name of the script goes on to it: `--with-deps`
// also installs the system libraries the browsers need, which Playwright
// does with apt and so only on Debian and Ubuntu, as in the CI.

import { spawnSync } from 'node:child_process';
import { createRequire } from 'node:module';
import path from 'node:path';
import process from 'node:process';

import manifest from '../package.json' with { type: 'json' };

/** The command line of Playwright, beside its manifest. */
const PLAYWRIGHT_CLI = path.join(
  path.dirname(createRequire(import.meta.url).resolve('playwright/package.json')),
  'cli.js',
);

// The Nix shell brings the browsers itself, where Playwright could not write
// them anyway.
if (process.env[manifest.config.playwrightVersionVariable] !== undefined) {
  console.log('The Nix shell brings the browsers of the tests already; nothing to install.');
  process.exit(0);
}

const installed = spawnSync(
  process.execPath,
  [PLAYWRIGHT_CLI, 'install', ...process.argv.slice(2), ...manifest.config.browserEngines],
  { stdio: 'inherit' },
);
if (installed.error !== undefined) {
  console.error(`Playwright could not be started: ${installed.error.message}`);
} else if (installed.signal !== null) {
  console.error(`Playwright was stopped by ${installed.signal}.`);
}
process.exitCode = installed.status ?? 1;
