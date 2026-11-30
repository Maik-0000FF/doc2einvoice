// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The colours of both appearances in tokens.css: each one the light
// appearance sets is set again for the dark one, unless it is the same in
// both, and every text and control stands out enough from the grounds it is
// drawn on (WCAG 2.2: 4.5:1 for text, 1.4.3; 3:1 for the borders of controls
// and the focus ring, 1.4.11).

import { readFileSync } from 'node:fs';

import postcss from 'postcss';
import { describe, expect, it } from 'vitest';

import { THEME_ATTRIBUTE } from './theme.ts';

/** The selectors the two appearances hang on. */
const LIGHT = ':root';
const DARK = `:root[${THEME_ATTRIBUTE}='dark']`;

/** Colours that are the same in both appearances: the paper of a PDF page. */
const SAME_IN_BOTH = new Set(['--color-paper']);

const TEXT = 4.5;
const NON_TEXT = 3;

/** The grounds text and controls are drawn on. */
const GROUNDS = ['--color-ground', '--color-surface', '--color-control-fill'];

/** What must stand out from every ground, and by how much. */
const ON_GROUNDS: readonly (readonly [string, number])[] = [
  ['--color-text', TEXT],
  ['--color-text-muted', TEXT],
  ['--color-danger', TEXT],
  ['--color-warning', TEXT],
  ['--color-success', TEXT],
  ['--color-control-border', NON_TEXT],
  ['--color-focus', NON_TEXT],
];

/** Pairs that stand out from each other on their own. */
const PAIRS: readonly (readonly [string, string, number])[] = [
  ['--color-on-accent', '--color-accent', TEXT],
];

/** The colour tokens each selector sets. */
function colours(): Map<string, Map<string, string>> {
  const css = readFileSync(new URL('./tokens.css', import.meta.url), 'utf8');
  const found = new Map<string, Map<string, string>>();
  postcss.parse(css).walkRules((rule) => {
    const set = found.get(rule.selector) ?? new Map<string, string>();
    rule.walkDecls(/^--color-/u, (declaration) => {
      set.set(declaration.prop, declaration.value);
    });
    found.set(rule.selector, set);
  });
  return found;
}

/** The parts of a colour written `#rrggbb`. */
function channels(hex: string): [number, number, number] {
  const digits = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/iu.exec(hex);
  if (digits === null) {
    throw new Error(`${hex} is not written as #rrggbb`);
  }
  return [digits[1], digits[2], digits[3]].map((part) => Number.parseInt(part ?? '', 16)) as [
    number,
    number,
    number,
  ];
}

/** The relative luminance of WCAG 2.2. */
function luminance(hex: string): number {
  const [red, green, blue] = channels(hex).map((channel) => {
    const share = channel / 255;
    return share <= 0.04045 ? share / 12.92 : ((share + 0.055) / 1.055) ** 2.4;
  }) as [number, number, number];
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
}

/** The contrast ratio of WCAG 2.2, from 1 to 21. */
function contrast(one: string, other: string): number {
  const [lighter, darker] = [luminance(one), luminance(other)].sort((a, b) => b - a) as [
    number,
    number,
  ];
  return (lighter + 0.05) / (darker + 0.05);
}

const all = colours();
const light = all.get(LIGHT) ?? new Map<string, string>();
const dark = all.get(DARK) ?? new Map<string, string>();

describe('the contrast formula', () => {
  it.each([
    ['#000000', '#ffffff', 21],
    ['#ffffff', '#ffffff', 1],
    ['#767676', '#ffffff', 4.54],
  ])('gives %s on %s %d', (one, other, ratio) => {
    expect(contrast(one, other)).toBeCloseTo(ratio, 2);
  });
});

describe('tokens.css', () => {
  it('sets every colour of the light appearance again for the dark one', () => {
    const differing = [...light.keys()].filter((token) => !SAME_IN_BOTH.has(token));
    expect([...dark.keys()].sort()).toEqual(differing.sort());
  });

  describe.each([
    ['light', light],
    ['dark', { get: (token: string) => dark.get(token) ?? light.get(token) }],
  ])('in the %s appearance', (_name, theme) => {
    const value = (token: string): string => {
      const found = theme.get(token);
      if (found === undefined) {
        throw new Error(`${token} is not set`);
      }
      return found;
    };

    it.each(
      GROUNDS.flatMap((ground) => ON_GROUNDS.map(([token, least]) => [token, ground, least])),
    )('%s stands out from %s by at least %d:1', (token, ground, least) => {
      expect(contrast(value(String(token)), value(String(ground)))).toBeGreaterThanOrEqual(
        Number(least),
      );
    });

    it.each(PAIRS)('%s stands out from %s by at least %d:1', (token, ground, least) => {
      expect(contrast(value(token), value(ground))).toBeGreaterThanOrEqual(least);
    });
  });
});
