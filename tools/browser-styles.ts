// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Loads the style sheets of the window into every test in a real browser,
// so that a test lays out what the window lays out. Without base.css, for
// one, the region of announce.ts stands in the flow and pushes what is
// tested down each time a text is said there.
//
// The typefaces are loaded before the first test: text set in the font
// standing in for them would move once they arrive, between a place a test
// measures and the drag it makes there.

import { beforeAll } from 'vitest';

import '#lib/styles/window.ts';

beforeAll(async () => {
  await Promise.all([...document.fonts].map((face) => face.load()));
});
