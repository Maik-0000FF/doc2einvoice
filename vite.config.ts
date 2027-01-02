// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import path from 'node:path';
import process from 'node:process';

import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import { playwright } from '@vitest/browser-playwright';
import { configDefaults, defineConfig } from 'vitest/config';
import type { BrowserInstanceOption } from 'vitest/node';

import manifest from './package.json' with { type: 'json' };
import { bundledPackages } from './tools/bundled-packages.ts';
import { middleDrag, pointerDrag, pointerMove, pointerRelease } from './tools/browser-commands.ts';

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
type Engine = BrowserInstanceOption['browser'];

// The manifest names the engines Playwright brings and those the tests run
// in. They are checked here, for every command; the Nix shell stops at a
// name it cannot bring, and the tests in a real browser start each engine
// before they run (tools/browser-setup.ts).
//
// | Known                     | Engines          | Result                  |
// | ------------------------- | ---------------- | ----------------------- |
// | chromium, firefox, webkit | webkit, chromium | both engines            |
// | chromium, firefox, webkit | webkit           | WebKit only             |
// | chromium, firefox, webkit | none             | fails: no engine        |
// | chromium, firefox, webkit | webkit, safari   | fails, names both lists |
// | chromium, firefox, webkit | webkit, webkit   | fails, names both lists |
function browserEngines(known: readonly string[], names: readonly string[]): Engine[] {
  const unknown = names.filter((name) => !known.includes(name));
  if (names.length === 0 || unknown.length > 0 || new Set(names).size !== names.length) {
    throw new Error(
      `config.browserEngines in package.json must name each of ` +
        `${JSON.stringify(known)} at most once and at least one: ${JSON.stringify(names)}`,
    );
  }
  // The known names are those of Playwright, as its type names them.
  return names as Engine[];
}
const BROWSER_ENGINES = browserEngines(
  manifest.config.playwrightEngines,
  manifest.config.browserEngines,
);

// Checks that the browsers of the tests can run them, before the tests in a
// real browser and only then.
const BROWSER_SETUP = 'tools/browser-setup.ts';

// Lets go of the mouse before each of them.
const BROWSER_POINTER = 'tools/browser-pointer.ts';

// Loads the style sheets of the window into each test file and waits for
// its typefaces.
const BROWSER_STYLES = 'tools/browser-styles.ts';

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
          exclude: [...configDefaults.exclude, BROWSER_TESTS],
          environment: 'jsdom',
        },
      },
      {
        extends: true,
        // The modules the window is tested with in place of its core are
        // known before the first test, so that finding them does not reload
        // the page under a test that runs.
        optimizeDeps: { include: ['@tauri-apps/api/mocks', '@tauri-apps/api/event'] },
        test: {
          name: 'browser',
          include: [BROWSER_TESTS],
          globalSetup: [BROWSER_SETUP],
          setupFiles: [BROWSER_POINTER, BROWSER_STYLES],
          browser: {
            enabled: true,
            provider: playwright(),
            headless: true,
            // A failing test says what failed; no picture of the page is kept.
            screenshotFailures: false,
            instances: BROWSER_ENGINES.map((browser) => ({ browser })),
            // What the tests ask the browser to do beyond the events of a page.
            commands: { middleDrag, pointerDrag, pointerMove, pointerRelease },
          },
        },
      },
    ],
  },
});
