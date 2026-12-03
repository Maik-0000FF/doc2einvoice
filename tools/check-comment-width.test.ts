// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The check of the width of comments, row by row of its table
// (check-comment-width.ts).

import { describe, expect, it } from 'vitest';

import { commentText, isRead, mayBeWide, wideLines } from './check-comment-width.ts';

const WIDTH = 20;

// The tag of a licence line, put together here: written out, the licence
// check of the repository would read the line of the test as one.
const LICENCE_TAG = ['SPDX', 'License', 'Identifier'].join('-');

/** A comment of exactly `length` characters, mark and indent included. */
function comment(length: number, start = '  // '): string {
  return start + 'x'.repeat(length - start.length);
}

describe('wideLines', () => {
  it('finds a comment one character wider than the width, and not one at it', () => {
    const text = [comment(WIDTH), comment(WIDTH + 1)].join('\n');
    expect(wideLines('a.ts', text, WIDTH)).toEqual([{ file: 'a.ts', line: 2, width: WIDTH + 1 }]);
  });

  it('counts characters, not bytes, and no white space at the end', () => {
    const umlauts = `// ${'ä'.repeat(WIDTH - 3)}`;
    expect(wideLines('a.ts', `${umlauts}\n${comment(WIDTH)}   `, WIDTH)).toEqual([]);
  });

  it('leaves code to the formatter, however wide, also with a comment behind it', () => {
    const code = `const value = ${'1'.repeat(WIDTH)}; // why`;
    expect(wideLines('a.ts', code, WIDTH)).toEqual([]);
  });

  it.each([
    ['a row of a table', `// | ${'x'.repeat(WIDTH)} |`],
    ['a row of a table in documentation', `/// | ${'x'.repeat(WIDTH)} |`],
    ['an address', `// see https://example.org/${'x'.repeat(WIDTH)}`],
    ['a word for a tool', `<!-- svelte-ignore ${'a11y_'.repeat(WIDTH)} -->`],
    ['a licence line', `// ${LICENCE_TAG}: ${'x'.repeat(WIDTH)}`],
  ])('does not count %s', (_name, line) => {
    expect(wideLines('a.svelte', line, WIDTH)).toEqual([]);
  });

  it.each([
    ['a.rs', '//'],
    ['a.rs', '///'],
    ['a.rs', '//!'],
    ['a.ts', '/**'],
    ['a.ts', ' *'],
    ['a.css', '/*'],
    ['a.svelte', '<!--'],
    ['a.sh', '#'],
    ['a.yml', '#'],
    ['a.toml', '#'],
  ])('knows the comments of %s that start with %s', (file, mark) => {
    const line = `${mark} ${'x'.repeat(WIDTH)}`;
    expect(wideLines(file, line, WIDTH)).toHaveLength(1);
  });

  it('counts the further lines of a comment of several lines, to the line it ends on', () => {
    const wide = 'x'.repeat(WIDTH + 1);
    const css = ['/* begins', `   ${wide}`, `   ${wide} */`, `.a { --b: "${wide}"; }`];
    expect(wideLines('a.css', css.join('\n'), WIDTH).map((each) => each.line)).toEqual([2, 3]);
    const svelte = ['<!-- begins', wide, '-->', `<p>${wide}</p>`];
    expect(wideLines('a.svelte', svelte.join('\n'), WIDTH).map((each) => each.line)).toEqual([2]);
  });

  it('ends a comment on the line it begins on, and does not count a table inside one', () => {
    const wide = 'x'.repeat(WIDTH + 1);
    const text = ['/* one line */', `const a = '${wide}';`, '/*', `| ${wide} |`, '*/'];
    expect(wideLines('a.ts', text.join('\n'), WIDTH)).toEqual([]);
  });

  it('opens no comment where its mark stands inside a line of code', () => {
    const wide = 'x'.repeat(WIDTH + 1);
    const text = ["const files = 'src/**/*.ts';", `const a = '${wide}';`];
    expect(wideLines('a.ts', text.join('\n'), WIDTH)).toEqual([]);
  });

  it.each([
    ['a.rs', `#[derive(${'X'.repeat(WIDTH)})]`],
    ['a.css', `#${'x'.repeat(WIDTH)} { color: red; }`],
    ['a.ts', `#${'x'.repeat(WIDTH)} = 1;`],
  ])('takes # in %s for code', (file, line) => {
    expect(wideLines(file, line, WIDTH)).toEqual([]);
  });
});

describe('commentText', () => {
  it.each([
    ['  // text', ['//'], 'text'],
    ['/// text', ['//'], 'text'],
    ['//! text', ['//'], 'text'],
    [' * text', ['//', '/*', '*'], 'text'],
    ['/** text', ['//', '/*', '*'], '* text'],
    ['const a = 1; // text', ['//'], undefined],
    ['', ['//'], undefined],
  ])('reads %j', (line, marks, text) => {
    expect(commentText(line, marks)).toBe(text);
  });
});

describe('mayBeWide', () => {
  it.each([
    ['| a | b |', true],
    ['see https://example.org', true],
    ['eslint-disable-next-line no-console', true],
    ['a plain sentence', false],
    ['a | b, with a bar inside', false],
  ])('says of %j: %s', (text, wide) => {
    expect(mayBeWide(text)).toBe(wide);
  });
});

describe('isRead', () => {
  it.each([
    ['src/lib/draft/duties.ts', true],
    ['crates/doc2einvoice-model/src/values.rs', true],
    ['tools/verify-vendor.sh', true],
    ['.github/workflows/ci.yml', true],
    ['vendor/xee-interpreter/src/lib.rs', false],
    ['rulesets/xrechnung/common.sch', false],
    ['src/lib/ipc/bindings/Settings.ts', false],
    ['README.md', false],
    ['Cargo.lock', false],
  ])('says of %s: %s', (file, read) => {
    expect(isRead(file)).toBe(read);
  });
});
