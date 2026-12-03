// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Holds the TypeScript bindings generated from the Rust types to what is
// committed. The Rust tests write them; this script is run around those
// tests.
//
// | Called              | When                 | What it does                         |
// | ------------------- | -------------------- | ------------------------------------ |
// | with `clear`        | before the Rust tests | takes every binding away, so that    |
// |                     |                      | the tests write all of them anew     |
// | without an argument | after the Rust tests | fails if what stands there differs   |
// |                     |                      | from what is committed               |
// | with anything else  | any time             | fails, and says how it is called     |
//
// | After the tests, a binding is            | The check                           |
// | ---------------------------------------- | ----------------------------------- |
// | written as committed                     | passes                              |
// | written otherwise                        | fails: changed                      |
// | written and not committed                | fails: new                          |
// | not written, taken away before           | fails: missing. No type stands      |
// |                                          | behind it any more                  |
// | not written, never taken away            | passes, though nothing stands       |
// |                                          | behind it: only `clear` finds it    |
//
// Whoever runs `clear` and then no test, or only some, is left without the
// bindings; `git restore` brings the committed ones back.

import { execFileSync } from 'node:child_process';
import { readdirSync, rmSync } from 'node:fs';
import path from 'node:path';
import process from 'node:process';

const BINDINGS_DIRECTORY = 'src/lib/ipc/bindings';

/** The argument that takes the bindings away. */
const CLEAR = 'clear';

/** Takes every file of the bindings away; the folder stays. */
function clear() {
  for (const name of readdirSync(BINDINGS_DIRECTORY)) {
    rmSync(path.join(BINDINGS_DIRECTORY, name), { recursive: true });
  }
}

/** Fails if the bindings differ from the committed ones. */
function check() {
  // Lists changed, missing and untracked files and changes nothing in the
  // repository.
  const differences = execFileSync(
    'git',
    ['status', '--porcelain', '--untracked-files=all', '--', BINDINGS_DIRECTORY],
    { encoding: 'utf8' },
  ).trim();

  if (differences !== '') {
    console.error(`The generated bindings differ from the committed ones:\n${differences}`);
    process.exit(1);
  }
}

const given = process.argv.slice(2);
if (given.length === 0) {
  check();
} else if (given.length === 1 && given[0] === CLEAR) {
  clear();
} else {
  console.error(`Usage: node tools/check-bindings.mjs [${CLEAR}]`);
  process.exit(2);
}
