// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Loads the style sheets of the window into every test in a real browser,
// so that a test lays out what the window lays out. Without base.css, for
// one, the region of announce.ts stands in the flow and pushes what is
// tested down each time a text is said there.
//
// The typefaces are loaded by name before the first test of each file:
// text set in the font standing in for them would move once they arrive,
// between a place a test measures and the drag it makes there. A typeface
// that cannot be loaded stops the file with its name, as its tests would
// lay out in another font.

import { beforeAll } from 'vitest';

import '#lib/styles/window.ts';

/** The values of the look that name the typefaces of the window (look.css). */
const TYPEFACE_TOKENS = ['--look-font-family-base', '--look-font-family-mono'] as const;

beforeAll(async () => {
  const root = getComputedStyle(document.documentElement);
  await Promise.all(
    TYPEFACE_TOKENS.map(async (token) => {
      const family = root.getPropertyValue(token);
      const failed = `the typeface of ${token} does not load: ${family}`;
      // A file that cannot be fetched throws; a family no face is declared
      // for loads nothing and throws not.
      const loaded = await document.fonts.load(`1em ${family}`).catch((error: unknown) => {
        throw new Error(failed, { cause: error });
      });
      if (loaded.length === 0) {
        throw new Error(failed);
      }
    }),
  );
});
