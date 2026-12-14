// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The colours of both appearances in tokens.css: each one the light
// appearance sets is set again for the dark one, unless it stands in the block
// set for both, and every text and control stands out enough from the grounds it is
// drawn on (WCAG 2.2: 4.5:1 for text, 1.4.3; 3:1 for the borders of controls
// and the focus ring, 1.4.11).

import { readFileSync } from 'node:fs';

import postcss from 'postcss';
import { describe, expect, it } from 'vitest';

import { MARK_COLORS, markToken } from './marks.ts';
import { THEME_ATTRIBUTE } from './theme.ts';

/** The selectors the two appearances hang on. */
const LIGHT = ':root';
const DARK = `:root[${THEME_ATTRIBUTE}='dark']`;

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
  ['--color-notice', TEXT],
  ['--color-control-border', NON_TEXT],
  ['--color-scrollbar', NON_TEXT],
  ['--color-focus', NON_TEXT],
];

/** Pairs that stand out from each other on their own. */
const PAIRS: readonly (readonly [string, string, number])[] = [
  ['--color-on-accent', '--color-accent', TEXT],
  ['--color-text', '--color-accent-soft', TEXT],
  ['--color-text', '--color-hover', TEXT],
  ['--color-text-muted', '--color-hover', TEXT],
  ['--color-focus', '--color-hover', NON_TEXT],
  ['--color-on-rail', '--color-rail', TEXT],
  ['--color-on-rail', '--color-rail-hover', TEXT],
  ['--color-focus', '--color-accent-soft', NON_TEXT],
  ['--color-selected-ink', '--color-selected', TEXT],
  ['--color-focus', '--color-selected', NON_TEXT],
  // A frame on a page of the PDF stands out from the paper, in every colour.
  ...MARK_COLORS.map((color) => [markToken(color, 'frame'), '--color-paper', NON_TEXT] as const),
];

/**
 * The colour tokens of the light appearance, of the dark one, and of the
 * block for both; and those any other block sets, which none may.
 */
function colours(): {
  light: Map<string, string>;
  dark: Map<string, string>;
  both: Map<string, string>;
  elsewhere: string[];
} {
  const css = readFileSync(new URL('./tokens.css', import.meta.url), 'utf8');
  const found = {
    light: new Map<string, string>(),
    dark: new Map<string, string>(),
    both: new Map<string, string>(),
    elsewhere: [] as string[],
  };
  postcss.parse(css).walkRules((rule) => {
    const selectors = new Set(rule.selectors);
    const set =
      selectors.has(LIGHT) && selectors.has(DARK)
        ? found.both
        : selectors.has(DARK)
          ? found.dark
          : selectors.has(LIGHT)
            ? found.light
            : undefined;
    rule.walkDecls(/^--color-/u, (declaration) => {
      if (set === undefined) {
        found.elsewhere.push(`${rule.selector} ${declaration.prop}`);
      } else {
        set.set(declaration.prop, declaration.value);
      }
    });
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

const { light, dark, both, elsewhere } = colours();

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
    expect([...dark.keys()].sort()).toEqual([...light.keys()].sort());
  });

  it('sets colours in the blocks of the appearances only', () => {
    expect(elsewhere).toEqual([]);
  });

  it('sets a colour for both appearances only there', () => {
    const twice = [...both.keys()].filter((token) => light.has(token) || dark.has(token));
    expect(twice).toEqual([]);
    expect(both.size).toBeGreaterThan(0);
  });

  describe.each([
    ['light', { get: (token: string) => light.get(token) ?? both.get(token) }],
    ['dark', { get: (token: string) => dark.get(token) ?? both.get(token) }],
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

    it.each(MARK_COLORS)('has %s as a highlighter and as a frame', (color) => {
      expect(value(markToken(color, 'fill'))).not.toBe('');
      expect(value(markToken(color, 'frame'))).not.toBe('');
    });
  });
});

/** The layer tokens, in the order they are set, with their values. */
function layers(): [string, string][] {
  const css = readFileSync(new URL('./tokens.css', import.meta.url), 'utf8');
  const found: [string, string][] = [];
  postcss.parse(css).walkDecls(/^--layer-/u, (declaration) => {
    found.push([declaration.prop, declaration.value]);
  });
  return found;
}

describe('the layers', () => {
  const found = layers();

  it('start with the lowest at 1', () => {
    expect(found[0]?.[1]).toBe('1');
  });

  it('lay each one above the one before', () => {
    const rest = found.slice(1);
    expect(rest.length).toBeGreaterThan(0);
    rest.forEach(([, value], index) => {
      expect(value).toBe(`calc(var(${found[index]?.[0] ?? ''}) + 1)`);
    });
  });

  it('are set once', () => {
    const names = found.map(([name]) => name);
    expect(new Set(names).size).toBe(names.length);
  });
});
