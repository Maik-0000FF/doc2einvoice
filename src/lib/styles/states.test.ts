// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Every control of the building blocks names a kind states.css draws, and
// carries the class prefix the rules of stylelint.config.mjs look for, so
// that none of its states can be set beside states.css. The blocks are read
// with the parser of Svelte, so that no control escapes the test however its
// markup is written.

import { readdirSync, readFileSync } from 'node:fs';

import { parse } from 'svelte/compiler';
import { describe, expect, it } from 'vitest';

/** The folder of the building blocks. */
const BLOCKS = new URL('../components/base/', import.meta.url);

/** The attribute that makes an element a control, and the prefix of its class. */
const CONTROL_ATTRIBUTE = 'data-control';
const CONTROL_CLASS = /(?:^|\s)control-[a-z-]+/u;

/** An element of a block that is a control: its kind and its classes as written. */
interface Control {
  readonly block: string;
  readonly kind: string;
  readonly classes: string;
}

/** The text an attribute is written with, if it is plain text. */
function textOf(value: unknown): string | undefined {
  if (!Array.isArray(value)) {
    return undefined;
  }
  return value
    .map((part: unknown) =>
      typeof part === 'object' && part !== null && 'data' in part ? String(part.data) : '',
    )
    .join('');
}

/** Every element with the attribute of a control, anywhere in the tree. */
function controlsIn(node: unknown, block: string, found: Control[]): Control[] {
  if (Array.isArray(node)) {
    for (const child of node) {
      controlsIn(child, block, found);
    }
    return found;
  }
  if (typeof node !== 'object' || node === null) {
    return found;
  }
  if ('attributes' in node && Array.isArray(node.attributes)) {
    const attributes = node.attributes as readonly { name?: string; value?: unknown }[];
    const control = attributes.find((attribute) => attribute.name === CONTROL_ATTRIBUTE);
    if (control !== undefined) {
      const classes = attributes.find((attribute) => attribute.name === 'class');
      found.push({
        block,
        kind: textOf(control.value) ?? '',
        classes: textOf(classes?.value) ?? '',
      });
    }
  }
  for (const value of Object.values(node)) {
    controlsIn(value, block, found);
  }
  return found;
}

const states = readFileSync(new URL('./states.css', import.meta.url), 'utf8');
const kinds = new Set(
  [...states.matchAll(/\[data-control='([a-z-]+)'\]/gu)].map((match) => match[1]),
);

const controls = readdirSync(BLOCKS)
  .filter((name) => name.endsWith('.svelte'))
  .flatMap((name) =>
    controlsIn(
      parse(readFileSync(new URL(name, BLOCKS), 'utf8'), { modern: true }).fragment,
      name,
      [],
    ),
  );

describe('the controls of the building blocks', () => {
  it('are found', () => {
    expect(controls.length).toBeGreaterThan(0);
  });

  it.each(controls)('$block names a kind states.css draws: $kind', ({ kind }) => {
    expect(kinds.has(kind)).toBe(true);
  });

  it.each(controls)('$block carries the class prefix of a control', ({ classes }) => {
    expect(classes).toMatch(CONTROL_CLASS);
  });

  it('finds a control written after an attribute that holds an arrow', () => {
    const markup =
      '<button onclick={() => go()} data-control="surface" class="control-x"></button>';
    expect(controlsIn(parse(markup, { modern: true }).fragment, 'probe', [])).toEqual([
      { block: 'probe', kind: 'surface', classes: 'control-x' },
    ]);
  });
});
