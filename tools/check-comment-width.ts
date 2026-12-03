// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Fails if a line of a comment is wider than the width the formatters hold
// code to. They leave comments as they are written, so a comment that grew
// by a few words stays too wide until someone sees it.
//
// | Line                                             | Counted                  |
// | ------------------------------------------------ | ------------------------ |
// | a comment up to the width                        | fine                     |
// | a comment one character wider                    | too wide                 |
// | code, however wide                               | not a comment: left to the formatter |
// | a comment after code on its line                 | not counted: the line is code |
// | a further line of a comment that began with `/*` or `<!--` and has not ended | counted as its first line is |
// | the line such a comment ends on                  | counted; the next line is code again |
// | `/*` inside a line of code (`'src/**/*.ts'`)     | opens nothing: a comment begins a line |
// | a row of a table in a comment (`// | a | b |`)   | not counted: a row cannot be wrapped |
// | a comment that holds an address (`https://…`)    | not counted: an address cannot be wrapped |
// | a word for a tool (`svelte-ignore`, `SPDX-…`)    | not counted: its form is the tool's |
// | `#` in a file that marks comments otherwise      | code: an attribute, a colour, an anchor |
// | a file of another publisher, or one generated    | not read                 |
// | a kind of file not named here                    | not read                 |
//
// Usage: node tools/check-comment-width.ts

import { execFileSync } from 'node:child_process';
import { readFileSync, realpathSync } from 'node:fs';
import path from 'node:path';
import process from 'node:process';
import { fileURLToPath } from 'node:url';

/** The file that states the width code is held to, and the name it has there. */
const FORMAT_FILE = '.prettierrc.json';
const WIDTH_NAME = 'printWidth';

/** What starts a comment, or goes on with one, by the ending of the file. */
const COMMENT_MARKS: Readonly<Record<string, readonly string[]>> = {
  '.rs': ['//'],
  '.ts': ['//', '/*', '*'],
  '.js': ['//', '/*', '*'],
  '.mjs': ['//', '/*', '*'],
  '.svelte': ['//', '/*', '*', '<!--'],
  '.css': ['/*', '*'],
  '.sh': ['#'],
  '.yml': ['#'],
  '.toml': ['#'],
};

/**
 * The marks that open a comment of several lines, each with what ends it.
 * Its further lines need no mark of their own.
 */
const BLOCKS: Readonly<Record<string, string>> = { '/*': '*/', '<!--': '-->' };

/** What follows the mark of a comment of documentation in Rust. */
const DOC_MARKS: readonly string[] = ['/', '!'];

/** What a row of a table starts with. */
const TABLE_MARK = '|';

/** What an address holds. */
const ADDRESS_MARK = '://';

/** Words that tools read in a comment; such a comment has the form the tool asks for. */
const TOOL_WORDS: readonly string[] = [
  'SPDX-',
  'svelte-ignore',
  'eslint-disable',
  'prettier-ignore',
  'stylelint-disable',
  'shellcheck',
];

/** Folders whose files are those of other publishers, or are generated. */
const NOT_READ: readonly string[] = [
  'vendor/',
  'rulesets/',
  'schemas/',
  'tests/conformance/',
  'src/lib/ipc/bindings/',
];

/** A line of a comment that is too wide. */
export interface WideLine {
  readonly file: string;
  /** The number of the line, from 1. */
  readonly line: number;
  /** How many characters it has. */
  readonly width: number;
}

/** The text of a comment after its mark, if the line is one of a comment. */
export function commentText(line: string, marks: readonly string[]): string | undefined {
  const text = line.trimStart();
  const mark = marks.find((each) => text.startsWith(each));
  if (mark === undefined) {
    return undefined;
  }
  let rest = text.slice(mark.length);
  while (DOC_MARKS.some((each) => rest.startsWith(each))) {
    rest = rest.slice(1);
  }
  return rest.trimStart();
}

/** Whether a comment may be wider than the width: it cannot be wrapped. */
export function mayBeWide(comment: string): boolean {
  return (
    comment.startsWith(TABLE_MARK) ||
    comment.includes(ADDRESS_MARK) ||
    TOOL_WORDS.some((word) => comment.includes(word))
  );
}

/** Whether a file is read: one of this repository, of a kind with comments known here. */
export function isRead(file: string): boolean {
  return (
    Object.hasOwn(COMMENT_MARKS, path.extname(file)) &&
    !NOT_READ.some((folder) => file.startsWith(folder))
  );
}

/** The lines of comments in a text that are wider than `width` characters. */
export function wideLines(file: string, text: string, width: number): WideLine[] {
  const marks = COMMENT_MARKS[path.extname(file)] ?? [];
  // What ends the comment of several lines the line stands in, if it does.
  let ends: string | undefined;
  return text.split('\n').flatMap((line, index) => {
    const marked = commentText(line, marks);
    const comment = marked ?? (ends === undefined ? undefined : line.trim());
    const opened = marks.find((mark) => line.trimStart().startsWith(mark) && mark in BLOCKS);
    const closing = ends ?? (opened === undefined ? undefined : BLOCKS[opened]);
    ends = closing === undefined || line.includes(closing) ? undefined : closing;
    const characters = Array.from(line.trimEnd()).length;
    return comment === undefined || characters <= width || mayBeWide(comment)
      ? []
      : [{ file, line: index + 1, width: characters }];
  });
}

/** The width the formatters hold code to, as their file states it. */
function formatWidth(): number {
  const stated: unknown = JSON.parse(readFileSync(FORMAT_FILE, 'utf8'));
  const width =
    typeof stated === 'object' && stated !== null && WIDTH_NAME in stated
      ? stated[WIDTH_NAME]
      : undefined;
  if (typeof width !== 'number') {
    throw new Error(`${FORMAT_FILE} states no ${WIDTH_NAME}`);
  }
  return width;
}

function main(): void {
  const width = formatWidth();
  const files = execFileSync('git', ['ls-files'], { encoding: 'utf8' })
    .split('\n')
    .filter((file) => file !== '' && isRead(file));
  const wide = files.flatMap((file) => wideLines(file, readFileSync(file, 'utf8'), width));
  for (const each of wide) {
    console.error(`${each.file}:${String(each.line)}: ${String(each.width)} characters`);
  }
  if (wide.length > 0) {
    console.error(
      `${String(wide.length)} lines of comments are wider than ${String(width)} characters.`,
    );
    process.exit(1);
  }
}

// Run as a script, not read by a test. The path it was called with says so
// on every version of the platform that runs this file. Both paths are
// followed to the file itself: the platform names the script by its real
// path, and the repository may be reached through a link.
const called = process.argv[1];
if (called !== undefined && realpathSync(called) === realpathSync(fileURLToPath(import.meta.url))) {
  main();
}
