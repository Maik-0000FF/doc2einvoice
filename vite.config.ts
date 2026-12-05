// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import path from 'node:path';
import process from 'node:process';

import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import { playwright } from '@vitest/browser-playwright';
import { defineConfig } from 'vitest/config';

import manifest from './package.json' with { type: 'json' };
import { bundledPackages } from './tools/bundled-packages.ts';

// The desktop shell loads the dev server from a fixed address, so the port must
// match `build.devUrl` in src-tauri/tauri.conf.json (JSON cannot import it).
const DEV_SERVER_PORT = 1420;
const HMR_PORT = 1421;
const LOOPBACK_HOST = '127.0.0.1';

// Tests of what holds its state in runes: the building blocks of the
// interface, which need a document, and the state of the window. A test
// file with this ending is found wherever it stands; one outside the folder
// of the building blocks would otherwise never run.
const RUNE_TESTS = 'src/**/*.test.svelte.ts';

// Tests that need a real browser: what jsdom does not do, such as moving the
// focus, laying out and scrolling. They run in the engines the WebView is built
// on: WebKit on Linux and macOS, Chromium (WebView2) on Windows. The WebKit of
// Playwright is a patched build, close to WebKitGTK but not the same. The
// manifest names the engines once, for this file, the Nix shell and the CI,
// which install them.
const BROWSER_TESTS = 'src/**/*.browser.test.svelte.ts';
const PLAYWRIGHT_ENGINES = ['chromium', 'firefox', 'webkit'] as const;
type Engine = (typeof PLAYWRIGHT_ENGINES)[number];

// | browserEngines in the manifest | Result                      |
// |--------------------------------|-----------------------------|
// | ["webkit", "chromium"]         | both engines                |
// | ["webkit"]                     | WebKit only                 |
// | []                             | fails: no engine            |
// | ["webkit", "safari"]           | fails, names "safari"       |
// | ["webkit", "webkit"]           | fails, names "webkit" twice |
function browserEngines(names: readonly string[]): Engine[] {
  const isEngine = (name: string): name is Engine =>
    (PLAYWRIGHT_ENGINES as readonly string[]).includes(name);
  const unknown = names.filter((name) => !isEngine(name));
  if (names.length === 0 || unknown.length > 0 || new Set(names).size !== names.length) {
    throw new Error(
      `config.browserEngines in package.json must name each of ` +
        `${PLAYWRIGHT_ENGINES.join(', ')} at most once and at least one: ${JSON.stringify(names)}`,
    );
  }
  return names.filter(isEngine);
}
const BROWSER_ENGINES = browserEngines(manifest.config.browserEngines);

// The development shell brings the browsers and names the version of
// Playwright they belong to. Playwright from package.json can drive only the
// browsers of its own version, and otherwise fails with a message that names
// a missing executable. A difference is named here instead.
const nixPlaywrightVersion = process.env['NIX_PLAYWRIGHT_VERSION'];
if (
  nixPlaywrightVersion !== undefined &&
  nixPlaywrightVersion !== manifest.devDependencies.playwright
) {
  throw new Error(
    `The browsers of the Nix shell belong to Playwright ${nixPlaywrightVersion}, ` +
      `package.json pins ${manifest.devDependencies.playwright}. ` +
      'Pin the same version in both places.',
  );
}

// Where the build writes down the packages in the bundle of the window. The
// manifest states the place once, for this build and for the generator of the
// list of libraries, which reads the file.
const BUNDLED_PACKAGES_LIST = path.join(
  manifest.config.noticesDirectory,
  manifest.config.bundledPackagesList,
);

// Set by the Tauri CLI only when developing against a mobile device.
const remoteDevHost = process.env['TAURI_DEV_HOST'];

export default defineConfig({
  // The desktop shell has no server to render pages, so the frontend is built
  // as a static single-page application with index.html as the fallback.
  plugins: [
    sveltekit({ adapter: adapter({ fallback: 'index.html' }) }),
    bundledPackages(BUNDLED_PACKAGES_LIST),
  ],

  // Keep Rust compiler errors visible in the shared terminal.
  clearScreen: false,

  server: {
    port: DEV_SERVER_PORT,
    strictPort: true,
    host: remoteDevHost ?? LOOPBACK_HOST,
    ...(remoteDevHost === undefined
      ? {}
      : { hmr: { protocol: 'ws', host: remoteDevHost, port: HMR_PORT } }),
    watch: {
      ignored: ['**/src-tauri/**'],
    },
  },

  test: {
    projects: [
      {
        extends: true,
        test: {
          name: 'logic',
          include: ['src/**/*.test.ts', 'tools/**/*.test.ts'],
        },
      },
      {
        // Components are mounted into a document as the window would, with
        // the browser build of Svelte.
        extends: true,
        resolve: { conditions: ['browser'] },
        test: {
          name: 'components',
          include: [RUNE_TESTS],
          exclude: [BROWSER_TESTS],
          environment: 'jsdom',
        },
      },
      {
        extends: true,
        test: {
          name: 'browser',
          include: [BROWSER_TESTS],
          browser: {
            enabled: true,
            provider: playwright(),
            headless: true,
            // A failing test says what failed; no picture of the page is kept.
            screenshotFailures: false,
            instances: BROWSER_ENGINES.map((browser) => ({ browser })),
          },
        },
      },
    ],
  },
});
