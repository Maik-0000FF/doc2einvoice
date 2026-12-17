// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Colours stand in one place: the look (look.css). Everywhere else a colour is
// refused in every form it can take, so that a change of the light or the dark
// appearance is made there and nowhere else.
//
// A colour token (`--color-…`) is likewise set in the look only: a
// component that set its own would be a second source.
//
// The other values of the look (`--look-…`) are taken by the roles alone
// (roles.css), which say what each is used for: a block that took one past
// its role could not be changed without the others. Nor does a block state a
// measure (`5px`): that is a role as well.
//
// Layers too: a z-index is only ever a layer token (`--layer-…`), whose
// order stands in the roles once, so that what lies above what is decided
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

// States stand in one place too (src/lib/styles/states.css): how a control
// looks under the pointer, with the focus of the keyboard, while on, while
// disabled and while running. A building block marks its control and sets
// none of this itself; a view only arranges building blocks and sets no look
// at all. So what a control looks like cannot drift apart between blocks.

/** Tokens no style but the look and the roles may set. */
const TOKENS_SET_ELSEWHERE = [/^--color-/u, /^--look-/u, /^--layer-/u];

/** A measure with its unit, as `5px` or `0.5rem`; shares and the size of the window are none. */
const MEASURE = /(?<![\w.-])-?(?:\d*\.)?\d+(?:px|rem|em|ch|ms|s)\b/u;

/**
 * What only a role takes or states: a value of the look, and a measure. A
 * block that stated one itself would have a second source beside its roles.
 */
const ROLES_ALONE = { '/.*/': ['/--look-/', MEASURE] };

/** The states states.css alone draws. */
const STATE_PSEUDO_CLASSES = [
  'hover',
  'focus',
  'focus-visible',
  'focus-within',
  'active',
  'disabled',
];

/** The attributes of states that states.css alone reads. */
const STATE_ATTRIBUTES = [
  'aria-pressed',
  'aria-current',
  'aria-selected',
  'aria-checked',
  'aria-disabled',
  'aria-busy',
];

/** What states.css sets on a control; a block gives its ground and frame as variables. */
const STATE_PROPERTIES = [
  'background',
  'background-color',
  'border',
  'border-color',
  'color',
  'opacity',
  'cursor',
  'outline',
  'box-shadow',
];

/**
 * A class of a control, a variant of it as well (`control-button--primary`),
 * with what may follow it within the same compound: attributes and pseudo-
 * classes. Written once; the two patterns below are built from it.
 */
const CONTROL_SELECTOR = String.raw`\.control-[a-z0-9-]*(?:\[[^\]]*\]|:[a-z-]+(?:\([^)]*\))?)*`;

/**
 * A rule for a control itself: its selector ends in a class of a control. A
 * rule for a part inside a control (`.control-file-row .file-row__name`) is
 * none.
 */
const CONTROL_RULE = `/${CONTROL_SELECTOR}$/`;

/**
 * A list of selectors in which a control stands before another selector
 * (`.control-x, .other`): `CONTROL_RULE` looks at the end of the whole list
 * only, so this one finds the control before a comma.
 */
const CONTROL_IN_LIST = `/${CONTROL_SELECTOR}\\s*,/`;

/** The look of things, which only building blocks and global styles set. */
const LOOK_PROPERTIES = [
  /^color$/u,
  /^background/u,
  /^border(?!-radius)/u,
  /^font/u,
  /^box-shadow$/u,
  /^opacity$/u,
  /^outline/u,
  /^cursor$/u,
  /^text-decoration/u,
  /^text-overflow$/u,
  /^transform/u,
  /^transition/u,
  /^filter$/u,
  /^visibility$/u,
];

/** @type {import('stylelint').Config} */
export default {
  ignoreFiles: ['src/lib/styles/look.css'],
  overrides: [
    {
      // The roles: they take the values of the look, and set the layers.
      files: ['src/lib/styles/roles.css'],
      rules: {
        'declaration-property-value-disallowed-list': null,
        'property-disallowed-list': [/^--color-/u, /^--look-/u],
      },
    },
    {
      // Every area that scrolls is one (scroll-area.ts): nothing scrolls by a
      // rule of its own, with the bar of the system.
      files: ['**/*.svelte'],
      customSyntax: 'postcss-html',
      rules: {
        'declaration-property-value-disallowed-list': {
          ...ROLES_ALONE,
          '/^overflow(-x|-y|-block|-inline)?$/': ['/auto/', '/scroll/'],
        },
      },
    },
    {
      // The building blocks: no state of their own.
      files: ['src/lib/components/base/*.svelte'],
      rules: {
        'selector-pseudo-class-disallowed-list': STATE_PSEUDO_CLASSES,
        'selector-attribute-name-disallowed-list': STATE_ATTRIBUTES,
        'rule-selector-property-disallowed-list': {
          [CONTROL_RULE]: STATE_PROPERTIES,
          [CONTROL_IN_LIST]: STATE_PROPERTIES,
        },
      },
    },
    {
      // The views: arrangement only.
      files: ['src/lib/components/*.svelte', 'src/routes/**/*.svelte'],
      rules: {
        'property-disallowed-list': [...TOKENS_SET_ELSEWHERE, ...LOOK_PROPERTIES],
        'selector-pseudo-class-disallowed-list': STATE_PSEUDO_CLASSES,
        'selector-attribute-name-disallowed-list': STATE_ATTRIBUTES,
      },
    },
  ],
  rules: {
    'color-no-hex': true,
    'color-named': 'never',
    'function-disallowed-list': COLOUR_FUNCTIONS,
    'property-disallowed-list': TOKENS_SET_ELSEWHERE,
    'declaration-property-value-disallowed-list': ROLES_ALONE,
    'declaration-property-value-allowed-list': { 'z-index': [/^var\(--layer-[a-z-]+\)$/u] },
  },
};
