// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What the window shows, the program draws itself: a control the system or
// the web view draws follows the theme of the system, not the one of the
// program. Every component is read with the parser of Svelte, so that no
// such form escapes however its markup is written.
//
// | Written in a component                         | Allowed                     |
// | ---------------------------------------------- | --------------------------- |
// | `<select>`, `<datalist>`                       | no: a list of the system    |
// | `<input type="date">` and the other types the  | no: a picker of the system  |
// | system draws a picker for (time, month, week,  |                             |
// | colour, number, range, file, …)                |                             |
// | `<input>` without a type, of type text, a      | yes                         |
// | check box                                      |                             |
// | `<input type={…}>`, a type not written out     | no: it cannot be checked    |
// | `title` on an element, also on                 | no: a hint of the system    |
// | `<svelte:element>`                             |                             |
// | `<svelte:element this="select">`, a tag        | as that element             |
// | written out                                    |                             |
// | `title` given to a component of the program    | yes: a prop, such as the    |
// |                                                | name of a section           |
// | `title` inside `<svg>`                         | yes: the name of a drawing, |
// |                                                | never shown as a hint here  |
//
// Attributes spread onto an element cannot be read here: `Overlay.svelte`
// takes no `title` by its type, which the check of the types holds, and
// `TextField.svelte` spreads what it lists itself. A test file is no
// component and is not read.

import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

import { parse } from 'svelte/compiler';
import { describe, expect, it } from 'vitest';

/** The folder all components lie under. */
const SOURCES = new URL('../', import.meta.url);

/** Elements the system draws itself, as lists. */
const SYSTEM_ELEMENTS: ReadonlySet<string> = new Set(['select', 'datalist']);

/** The types of an input the system or the web view draws as it likes. */
const SYSTEM_INPUT_TYPES: ReadonlySet<string> = new Set([
  'color',
  'date',
  'datetime-local',
  'file',
  'month',
  'number',
  'range',
  'time',
  'week',
]);

/** A form found where the program should draw its own. */
interface Found {
  readonly file: string;
  readonly what: string;
}

/** The text an attribute is written with; undefined where it is an expression. */
function textOf(value: unknown): string | undefined {
  if (value === true) {
    return '';
  }
  if (!Array.isArray(value)) {
    return undefined;
  }
  const parts = value as readonly unknown[];
  if (parts.some((part) => typeof part !== 'object' || part === null || !('data' in part))) {
    return undefined;
  }
  return parts.map((part) => String((part as { data: unknown }).data)).join('');
}

/** What is wrong with an element of the markup, if anything. */
function nativeFormOf(
  name: string,
  attributes: readonly { name?: string; value?: unknown }[],
): string | undefined {
  if (SYSTEM_ELEMENTS.has(name)) {
    return `<${name}>`;
  }
  if (attributes.some((attribute) => attribute.name === 'title')) {
    return `title on <${name}>`;
  }
  if (name === 'input') {
    const type = attributes.find((attribute) => attribute.name === 'type');
    if (type === undefined) {
      return undefined;
    }
    const written = textOf(type.value);
    if (written === undefined) {
      return '<input> of a type not written out';
    }
    return SYSTEM_INPUT_TYPES.has(written) ? `<input type="${written}">` : undefined;
  }
  return undefined;
}

/**
 * The name of an element: a `<svelte:element>` whose tag is written out goes
 * by that tag, one whose tag is an expression by `svelte:element`.
 */
function elementName(node: object & { name: unknown }): string {
  const tag = 'tag' in node ? node.tag : undefined;
  const written =
    typeof tag === 'object' &&
    tag !== null &&
    'type' in tag &&
    tag.type === 'Literal' &&
    'value' in tag &&
    typeof tag.value === 'string'
      ? tag.value
      : undefined;
  return written ?? String(node.name);
}

/** Every native form in the markup, the inside of drawings left out. */
function nativeFormsIn(node: unknown, file: string, found: Found[]): Found[] {
  if (Array.isArray(node)) {
    for (const child of node) {
      nativeFormsIn(child, file, found);
    }
    return found;
  }
  if (typeof node !== 'object' || node === null) {
    return found;
  }
  const element =
    'type' in node && (node.type === 'RegularElement' || node.type === 'SvelteElement');
  if (element && 'name' in node) {
    const name = elementName(node);
    if (name === 'svg') {
      return found;
    }
    const attributes =
      'attributes' in node && Array.isArray(node.attributes)
        ? (node.attributes as readonly { name?: string; value?: unknown }[])
        : [];
    const what = nativeFormOf(name, attributes);
    if (what !== undefined) {
      found.push({ file, what });
    }
  }
  for (const value of Object.values(node)) {
    nativeFormsIn(value, file, found);
  }
  return found;
}

/** Every component under the folder, by its path from there. */
function componentsUnder(folder: URL): string[] {
  return readdirSync(folder, { recursive: true, encoding: 'utf8' })
    .filter((path) => path.endsWith('.svelte'))
    .map((path) => join(path));
}

describe('the components of the program', () => {
  const components = componentsUnder(SOURCES);

  it('are found', () => {
    expect(components.length).toBeGreaterThan(0);
  });

  it('draw no list, picker or hint of the system', () => {
    const found = components.flatMap((path) =>
      nativeFormsIn(
        parse(readFileSync(new URL(path, SOURCES), 'utf8'), { modern: true }).fragment,
        path,
        [],
      ),
    );
    expect(found).toEqual([]);
  });
});

describe('the check of the native forms', () => {
  const formsOf = (markup: string): string[] =>
    nativeFormsIn(parse(markup, { modern: true }).fragment, 'test', []).map((each) => each.what);

  it('finds every form of the table', () => {
    expect(
      formsOf(
        '<select></select><datalist></datalist><input type="date" /><input type="number" />' +
          '<input type={kind} /><span title="x"></span>' +
          '<svelte:element this={tag} title="x"></svelte:element>' +
          '<svelte:element this="datalist"></svelte:element>',
      ),
    ).toEqual([
      '<select>',
      '<datalist>',
      '<input type="date">',
      '<input type="number">',
      '<input> of a type not written out',
      'title on <span>',
      'title on <svelte:element>',
      '<datalist>',
    ]);
  });

  it('leaves alone what the program draws itself', () => {
    expect(
      formsOf(
        '<input /><input type="text" /><input type="checkbox" />' +
          '<Section title="x" /><svg><title>x</title></svg>',
      ),
    ).toEqual([]);
  });

  it('finds a form however deep it is written', () => {
    expect(formsOf('{#if a}{#each b as c}<div><select></select></div>{/each}{/if}')).toEqual([
      '<select>',
    ]);
  });
});
