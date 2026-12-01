// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Colours stand in one place: the design tokens. Everywhere else a colour is
// refused in every form it can take, so that a change of the light or the dark
// appearance is made there and nowhere else.
//
// A colour token (`--color-…`) is likewise set in the tokens only: a
// component that set its own would be a second source.
//
// Layers too: a z-index is only ever a layer token (`--layer-…`), whose
// order stands in the tokens once, so that what lies above what is decided
// there and nowhere else.
//
// What this does not see: a colour written in the markup (a `style:`
// directive of a component) or in TypeScript (drawn on a canvas, say). Neither
// occurs; a colour there would come from a token as well.

/** The functions that write a colour. */
const COLOUR_FUNCTIONS = [
  'rgb',
  'rgba',
  'hsl',
  'hsla',
  'hwb',
  'lab',
  'lch',
  'oklab',
  'oklch',
  'color',
  'color-mix',
  'light-dark',
];

/** @type {import('stylelint').Config} */
export default {
  ignoreFiles: ['src/lib/styles/tokens.css'],
  overrides: [{ files: ['**/*.svelte'], customSyntax: 'postcss-html' }],
  rules: {
    'color-no-hex': true,
    'color-named': 'never',
    'function-disallowed-list': COLOUR_FUNCTIONS,
    'property-disallowed-list': [/^--color-/u, /^--layer-/u],
    'declaration-property-value-allowed-list': { 'z-index': [/^var\(--layer-[a-z-]+\)$/u] },
  },
};
