// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Loads the style sheets of the window into every test in a real browser,
// so that a test lays out what the window lays out. Without base.css, for
// one, the region of announce.ts stands in the flow and pushes what is
// tested down each time a text is said there.
//
// Every typeface the style sheets ship is loaded before the first test of
// each file: text set in the font standing in for one would move once it
// arrives, between a place a test measures and the drag it makes there.
// That they are those the window writes in, a test of the style sheets
// sees to (tokens.test.ts).
//
// | The typefaces                | Before the tests                         |
// | ---------------------------- | ---------------------------------------- |
// | all load                     | waited for                               |
// | one does not load            | the file stops, naming it                |
// | none declared to the page    | the file stops: nothing could be waited  |
// |                              | for                                      |

import { beforeAll } from 'vitest';

import '#lib/styles/window.ts';

beforeAll(async () => {
  const faces = [...document.fonts];
  if (faces.length === 0) {
    throw new Error('no typeface of the window is declared to the page');
  }
  await Promise.all(
    faces.map((face) =>
      face.load().catch((error: unknown) => {
        throw new Error(`the typeface ${face.family} does not load`, { cause: error });
      }),
    ),
  );
});
