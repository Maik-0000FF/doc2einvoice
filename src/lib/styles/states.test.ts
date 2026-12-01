// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Every control of the building blocks names a kind states.css draws, and
// carries the class prefix the rules of stylelint.config.mjs look for, so
// that none of its states can be set beside states.css.

import { readdirSync, readFileSync } from 'node:fs';

import { describe, expect, it } from 'vitest';

/** The folder of the building blocks. */
const BLOCKS = new URL('../components/base/', import.meta.url);

/** The class prefix of a control. */
const CONTROL_CLASS = /class="control-[a-z-]+/u;

/** An element that is a control, with its kind. */
const CONTROL = /<[a-z]+\s(?:[^>]*?\s)?data-control="([a-z-]+)"[^>]*>/gsu;

const states = readFileSync(new URL('./states.css', import.meta.url), 'utf8');
const kinds = new Set(
  [...states.matchAll(/\[data-control='([a-z-]+)'\]/gu)].map((match) => match[1]),
);

const controls = readdirSync(BLOCKS)
  .filter((name) => name.endsWith('.svelte'))
  .flatMap((name) =>
    [...readFileSync(new URL(name, BLOCKS), 'utf8').matchAll(CONTROL)].map((match) => ({
      name,
      element: match[0],
      kind: match[1] ?? '',
    })),
  );

describe('the controls of the building blocks', () => {
  it('are found', () => {
    expect(controls.length).toBeGreaterThan(0);
  });

  it.each(controls)('$name names a kind states.css draws: $kind', ({ kind }) => {
    expect(kinds.has(kind)).toBe(true);
  });

  it.each(controls)('$name carries the class prefix of a control', ({ element }) => {
    expect(element).toMatch(CONTROL_CLASS);
  });
});
