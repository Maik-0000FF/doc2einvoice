// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The colours of both appearances in look.css: each one the light
// appearance sets is set again for the dark one, unless it stands in the block
// set for both, and every text and control stands out enough from the grounds it is
// drawn on (WCAG 2.2: 4.5:1 for text, 1.4.3; 3:1 for the borders of controls
// and the focus ring, 1.4.11).
//
// And the roles in roles.css, between the look and the blocks: each takes
// what is set, each is used, no block takes a value that has no role, and
// none takes a role of another.

import { globSync, readFileSync } from 'node:fs';
import { basename } from 'node:path';
import { fileURLToPath } from 'node:url';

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
  ['--color-scrollbar', NON_TEXT],
  ['--color-focus', NON_TEXT],
];

/**
 * The colours of where a value came from (OriginMark.svelte). They stand as
 * text and icon on every ground a field and the status bar have, those of a
 * row under the pointer, of one chosen and of a missing value among them.
 */
const ORIGINS = [
  '--color-origin-read',
  '--color-origin-derived',
  '--color-origin-model',
  '--color-origin-user',
  '--color-origin-invoice',
];
const ORIGIN_GROUNDS = [
  ...GROUNDS,
  '--color-hover',
  '--color-accent-soft',
  '--color-missing-ground',
];

/**
 * The tones of the status bar whose ground is a share of their colour
 * over the ground of the window (`--tone-ground-share`): the counts of the
 * origins stand on it.
 */
const STATUS_TONES = ['--color-danger', '--color-success'];

/** The token that sets how much of its colour a tinted ground takes. */
const TONE_SHARE = '--tone-ground-share';

/**
 * The colours an origin must not be taken for: what is chosen or can be
 * used, a problem, a success and a notice.
 */
const MEANINGS = [
  '--color-accent',
  '--color-selected-ink',
  '--color-danger',
  '--color-warning',
  '--color-success',
  '--color-notice',
];

/**
 * How far apart two colours must lie in CIEDE2000 to be told apart at a
 * glance, not only side by side.
 */
const APART = 10;

/**
 * What a problem and a success are written in: also on a row, in a section
 * and in an entry the pointer or the keyboard is on, and in the status bar on
 * the ground of its own tone.
 */
const TONES = ['--color-danger', '--color-warning', '--color-success'];

/** Pairs that stand out from each other on their own. */
const PAIRS: readonly (readonly [string, string, number])[] = [
  ['--color-on-accent', '--color-accent', TEXT],
  ['--color-text', '--color-accent-soft', TEXT],
  ['--color-warning', '--color-missing-ground', TEXT],
  ['--color-text-quiet', '--color-pane', TEXT],
  ['--color-text', '--color-hover', TEXT],
  ['--color-text-muted', '--color-hover', TEXT],
  ['--color-focus', '--color-hover', NON_TEXT],
  ['--color-on-bar', '--color-bar', TEXT],
  ['--color-accent-soft-ink', '--color-accent-soft', TEXT],
  ['--color-text', '--color-pane', TEXT],
  ['--color-text-muted', '--color-pane', TEXT],
  ['--color-text-muted', '--color-pane-head', TEXT],
  ['--color-on-rail', '--color-rail', TEXT],
  ['--color-text', '--color-start-ground', TEXT],
  ['--color-text-muted', '--color-start-ground', TEXT],
  ['--color-main-tile-ink', '--color-main-tile', TEXT],
  ['--color-text-muted', '--color-main-tile', TEXT],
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
  const css = readFileSync(new URL('./look.css', import.meta.url), 'utf8');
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

/** A colour written `#rrggbb` in CIELAB, under daylight (D65). */
function lab(hex: string): [number, number, number] {
  const [red, green, blue] = channels(hex).map((channel) => {
    const share = channel / 255;
    return share <= 0.04045 ? share / 12.92 : ((share + 0.055) / 1.055) ** 2.4;
  }) as [number, number, number];
  const x = (0.4124 * red + 0.3576 * green + 0.1805 * blue) / 0.95047;
  const y = 0.2126 * red + 0.7152 * green + 0.0722 * blue;
  const z = (0.0193 * red + 0.1192 * green + 0.9505 * blue) / 1.08883;
  const part = (value: number): number =>
    value > 216 / 24389 ? Math.cbrt(value) : ((24389 / 27) * value + 16) / 116;
  return [116 * part(y) - 16, 500 * (part(x) - part(y)), 200 * (part(y) - part(z))];
}

/** The difference of two colours in CIELAB, by CIEDE2000. */
function deltaE([l1, a1, b1]: number[], [l2, a2, b2]: number[]): number {
  const [lOne, aOne, bOne, lTwo, aTwo, bTwo] = [l1, a1, b1, l2, a2, b2].map(Number) as [
    number,
    number,
    number,
    number,
    number,
    number,
  ];
  const radians = Math.PI / 180;
  const seventh = (value: number): number => Math.sqrt(value ** 7 / (value ** 7 + 25 ** 7));
  const chromaMean = (Math.hypot(aOne, bOne) + Math.hypot(aTwo, bTwo)) / 2;
  const g = 0.5 * (1 - seventh(chromaMean));
  const [aOneP, aTwoP] = [(1 + g) * aOne, (1 + g) * aTwo];
  const [cOne, cTwo] = [Math.hypot(aOneP, bOne), Math.hypot(aTwoP, bTwo)];
  const hue = (b: number, a: number): number => {
    const angle = Math.atan2(b, a) / radians;
    return angle < 0 ? angle + 360 : angle;
  };
  const [hOne, hTwo] = [hue(bOne, aOneP), hue(bTwo, aTwoP)];
  let hueStep = hTwo - hOne;
  if (cOne * cTwo === 0) {
    hueStep = 0;
  } else if (hueStep > 180) {
    hueStep -= 360;
  } else if (hueStep < -180) {
    hueStep += 360;
  }
  const lightnessStep = lTwo - lOne;
  const chromaStep = cTwo - cOne;
  const hueDistance = 2 * Math.sqrt(cOne * cTwo) * Math.sin((hueStep * radians) / 2);
  const lightnessMean = (lOne + lTwo) / 2;
  const chromaMeanP = (cOne + cTwo) / 2;
  let hueMean = hOne + hTwo;
  if (cOne * cTwo !== 0) {
    if (Math.abs(hOne - hTwo) > 180) {
      hueMean += hueMean < 360 ? 360 : -360;
    }
    hueMean /= 2;
  }
  const t =
    1 -
    0.17 * Math.cos((hueMean - 30) * radians) +
    0.24 * Math.cos(2 * hueMean * radians) +
    0.32 * Math.cos((3 * hueMean + 6) * radians) -
    0.2 * Math.cos((4 * hueMean - 63) * radians);
  const turn = 30 * Math.exp(-(((hueMean - 275) / 25) ** 2));
  const rotation = -Math.sin(2 * turn * radians) * 2 * seventh(chromaMeanP);
  const lightnessWeight =
    1 + (0.015 * (lightnessMean - 50) ** 2) / Math.sqrt(20 + (lightnessMean - 50) ** 2);
  const chromaWeight = 1 + 0.045 * chromaMeanP;
  const hueWeight = 1 + 0.015 * chromaMeanP * t;
  return Math.sqrt(
    (lightnessStep / lightnessWeight) ** 2 +
      (chromaStep / chromaWeight) ** 2 +
      (hueDistance / hueWeight) ** 2 +
      rotation * (chromaStep / chromaWeight) * (hueDistance / hueWeight),
  );
}

/**
 * A colour mixed over another in sRGB, as `color-mix(in srgb, one share,
 * other)` mixes them: each channel the share of the one, the rest of the
 * other.
 */
function mixed(one: string, share: number, other: string): string {
  const under = channels(other);
  const parts = channels(one).map((channel, at) =>
    Math.round(channel * share + (under[at] ?? 0) * (1 - share)),
  );
  return `#${parts.map((part) => part.toString(16).padStart(2, '0')).join('')}`;
}

/** The share of its colour a tinted ground takes, from 0 to 1, as look.css sets it once. */
function toneShare(): number {
  const css = readFileSync(new URL('./look.css', import.meta.url), 'utf8');
  const shares: string[] = [];
  postcss.parse(css).walkDecls(TONE_SHARE, (declaration) => {
    shares.push(declaration.value);
  });
  const [only] = shares;
  if (shares.length !== 1 || only === undefined) {
    throw new Error(`${TONE_SHARE} is not set once`);
  }
  return Number.parseFloat(only) / 100;
}

const { light, dark, both, elsewhere } = colours();

describe('the colour difference formula', () => {
  // Pairs of the reference data of Sharma, Wu and Dalal (2005) for CIEDE2000.
  it.each([
    [[50, 2.6772, -79.7751], [50, 0, -82.7485], 2.0425],
    [[50, 2.5, 0], [73, 25, -18], 27.1492],
    [[60.2574, -34.0099, 36.2677], [60.4626, -34.1751, 39.4387], 1.2644],
    [[2.0776, 0.0795, -1.135], [0.9033, -0.0636, -0.5514], 0.9082],
  ])('gives %j and %j a difference of %d', (one, other, difference) => {
    expect(deltaE(one, other)).toBeCloseTo(difference, 4);
  });
});

describe('the contrast formula', () => {
  it.each([
    ['#000000', '#ffffff', 21],
    ['#ffffff', '#ffffff', 1],
    ['#767676', '#ffffff', 4.54],
  ])('gives %s on %s %d', (one, other, ratio) => {
    expect(contrast(one, other)).toBeCloseTo(ratio, 2);
  });
});

describe('look.css', () => {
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

    it.each(ORIGIN_GROUNDS.flatMap((ground) => TONES.map((token) => [token, ground])))(
      '%s stands out from %s as text of a problem or a success',
      (token, ground) => {
        expect(contrast(value(token), value(ground))).toBeGreaterThanOrEqual(TEXT);
      },
    );

    it.each(TONES)('%s stands out from the status bar in its own tone', (tone) => {
      const ground = mixed(value(tone), toneShare(), value('--color-ground'));
      expect(contrast(value(tone), ground)).toBeGreaterThanOrEqual(TEXT);
    });

    it.each(GROUNDS)('a border that alone says something stands out from %s', (ground) => {
      expect(contrast(value('--color-strong-border'), value(ground))).toBeGreaterThanOrEqual(
        NON_TEXT,
      );
    });

    it.each(PAIRS)('%s stands out from %s by at least %d:1', (token, ground, least) => {
      expect(contrast(value(token), value(ground))).toBeGreaterThanOrEqual(least);
    });

    it.each(ORIGIN_GROUNDS.flatMap((ground) => ORIGINS.map((token) => [token, ground])))(
      '%s stands out from %s as text',
      (token, ground) => {
        expect(contrast(value(token), value(ground))).toBeGreaterThanOrEqual(TEXT);
      },
    );

    it.each(STATUS_TONES.flatMap((tone) => ORIGINS.map((token) => [token, tone])))(
      '%s stands out from the status bar in the tone of %s',
      (token, tone) => {
        const share = toneShare();
        const ground = mixed(value(tone), share, value('--color-ground'));
        expect(contrast(value(token), ground)).toBeGreaterThanOrEqual(TEXT);
      },
    );

    it.each(
      ORIGINS.flatMap((token, at) =>
        [...MEANINGS, ...ORIGINS.slice(at + 1)].map((other) => [token, other]),
      ),
    )('%s is told apart from %s', (token, other) => {
      expect(deltaE(lab(value(token)), lab(value(other)))).toBeGreaterThanOrEqual(APART);
    });

    it.each(MARK_COLORS)('has %s as a highlighter and as a frame', (color) => {
      expect(value(markToken(color, 'fill'))).not.toBe('');
      expect(value(markToken(color, 'frame'))).not.toBe('');
    });
  });
});

/** The layer tokens, in the order they are set, with their values. */
function layers(): [string, string][] {
  const css = readFileSync(new URL('./roles.css', import.meta.url), 'utf8');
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

/** A value taken, as `var(--menu-gap)` or `var(--key-border, …)`. */
const TAKEN = /var\((--[\w-]+)/gu;
/** A value set where it is used: in a style, or on an element by the markup or a program. */
const SET = /(?:^|[\s;{]|style:|setProperty\(\s*['"])(--[\w-]+)['"]?\s*[:=,]/gmu;

/** The part of roles.css whose roles several blocks take on purpose. */
const SHARED = 'Taken by several blocks';

/**
 * The files a part of roles.css belongs to, each by its whole name.
 *
 * | Heading                               | Files                            |
 * | ------------------------------------- | -------------------------------- |
 * | Menu.svelte                           | Menu.svelte                      |
 * | Toast.svelte, ToastHost.svelte        | both                             |
 * | The window (+page.svelte)             | +page.svelte                     |
 * | SearchField.svelte                    | SearchField.svelte, not          |
 * |                                       | Field.svelte                     |
 * | Taken by several blocks               | none                             |
 */
const namesOfFiles = (heading: string): string[] => heading.match(/[+\w-]+\.\w+/gu) ?? [];

/** The names a pattern finds in a text. */
const namesIn = (text: string, pattern: RegExp): string[] =>
  [...text.matchAll(pattern)].map((match) => match[1] ?? '');

describe('the roles', () => {
  const read = (file: string): string =>
    readFileSync(new URL(file, import.meta.url), 'utf8').replace(/\/\*[\s\S]*?\*\//gu, '');
  const look = read('./look.css');
  const roles = read('./roles.css');
  const names = namesIn(roles, SET);
  const set = new Set([...namesIn(look, SET), ...names]);
  const folder = fileURLToPath(new URL('../../', import.meta.url));
  const sources = globSync('**/*.{svelte,css,ts}', { cwd: folder })
    .filter((file) => !/(?:look|roles)\.css$|\.test\./u.test(file))
    .map((file) => ({ file, text: readFileSync(`${folder}${file}`, 'utf8') }));

  it('are found, each set once', () => {
    expect(names.length).toBeGreaterThan(0);
    expect(names.filter((name, at) => names.indexOf(name) !== at)).toEqual([]);
  });

  it('take only what is set', () => {
    expect(namesIn(roles, TAKEN).filter((name) => !set.has(name))).toEqual([]);
  });

  it('are each used', () => {
    const rest = [roles, ...sources.map(({ text }) => text)].join('\n');
    const used = (name: string): boolean =>
      new RegExp(`(?:var\\(|['"\`])${name}(?![\\w-])`, 'u').test(rest);
    expect(names.filter((name) => !used(name))).toEqual([]);
  });

  it('are taken by the blocks they belong to, or stand with the shared ones', () => {
    const owners = new Map<string, string>();
    const css = readFileSync(new URL('./roles.css', import.meta.url), 'utf8');
    for (const part of css.split(/(?=\/\* ---- )/u).slice(1)) {
      const owner = /^\/\* ---- (.+) ---- \*\//u.exec(part)?.[1] ?? '';
      for (const name of namesIn(part.replace(/\/\*[\s\S]*?\*\//gu, ''), SET)) {
        owners.set(name, owner);
      }
    }
    expect(owners.size).toBe(names.length);
    // The global styles draw the states of every block (states.css).
    const foreign = sources
      .filter(({ file }) => file.endsWith('.svelte'))
      .flatMap(({ file, text }) =>
        namesIn(text, TAKEN)
          .filter((name) => {
            const owner = owners.get(name);
            return (
              owner !== undefined &&
              owner !== SHARED &&
              !namesOfFiles(owner).includes(basename(file))
            );
          })
          .map((name) => `${file} takes ${name} of ${owners.get(name) ?? ''}`),
      );
    expect(foreign).toEqual([]);
  });

  it('cover all the blocks take, beside what a block sets itself', () => {
    const own = new Set(sources.flatMap(({ text }) => namesIn(text, SET)));
    const unknown = sources.flatMap(({ file, text }) =>
      namesIn(text, TAKEN)
        .filter((name) => !set.has(name) && !own.has(name) && !name.endsWith('-'))
        .map((name) => `${file}: ${name}`),
    );
    expect(unknown).toEqual([]);
  });
});

// The typefaces shipped (fonts.css) and the families of the look that name
// them (look.css): each family of the look begins with a typeface shipped,
// and each typeface shipped begins a family of the look. So the tests in a
// real browser, which load every typeface shipped, wait for every one the
// window writes in.
describe('the typefaces', () => {
  const firstOf = (families: string): string =>
    (families.split(',')[0] ?? '').trim().replace(/^['"]|['"]$/gu, '');
  const shipped = new Set<string>();
  postcss
    .parse(readFileSync(new URL('./fonts.css', import.meta.url), 'utf8'))
    .walkAtRules('font-face', (rule) => {
      rule.walkDecls('font-family', (declaration) => {
        shipped.add(firstOf(declaration.value));
      });
    });
  const named = new Set<string>();
  postcss
    .parse(readFileSync(new URL('./look.css', import.meta.url), 'utf8'))
    .walkDecls(/^--look-font-family-/u, (declaration) => {
      named.add(firstOf(declaration.value));
    });

  it('shipped are those the look names first', () => {
    expect(shipped.size).toBeGreaterThan(0);
    expect([...named].sort()).toEqual([...shipped].sort());
  });
});
