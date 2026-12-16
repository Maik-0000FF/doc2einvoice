// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import js from '@eslint/js';
import prettier from 'eslint-config-prettier';
import svelte from 'eslint-plugin-svelte';
import { defineConfig } from 'eslint/config';
import globals from 'globals';
import ts from 'typescript-eslint';

/**
 * What tells the name of a key in a text, for the check further down: a
 * word of two letters or more that begins with a capital, or a space alone.
 */
const NAMED_KEY = String.raw`/^([A-Z][A-Za-z0-9]+| )$/`;

export default defineConfig(
  {
    ignores: [
      'build/',
      '.svelte-kit/',
      'coverage/',
      'node_modules/',
      'target/',
      'vendor/',
      'rulesets/',
      'schemas/',
      'tests/conformance/',
      'src-tauri/gen/',
      'src/lib/ipc/bindings/',
      '.direnv/',
      'private/',
      '.private/',
    ],
  },
  js.configs.recommended,
  ts.configs.strictTypeChecked,
  ts.configs.stylisticTypeChecked,
  svelte.configs.recommended,
  prettier,
  svelte.configs.prettier,
  {
    languageOptions: {
      globals: { ...globals.browser, ...globals.node },
      parserOptions: {
        projectService: true,
        tsconfigRootDir: import.meta.dirname,
      },
    },
  },
  {
    files: ['**/*.svelte', '**/*.svelte.ts', '**/*.svelte.js'],
    languageOptions: {
      parserOptions: {
        projectService: true,
        extraFileExtensions: ['.svelte'],
        parser: ts.parser,
      },
    },
  },
  {
    // Every heading, control, table and list of facts is drawn by one building
    // block under components/base/, which sets its look and its behaviour. A
    // view that writes one of the elements below itself fails the check. Text
    // and the containers that lay a view out (p, section, article, footer)
    // stay free.
    files: ['src/**/*.svelte'],
    ignores: ['src/lib/components/base/**'],
    rules: {
      // What is told for a moment has one way: a second place to draw it
      // would drift apart from the first.
      'no-restricted-imports': [
        'error',
        {
          patterns: [
            {
              regex: '/Toast\\.svelte$',
              message: 'Tell it by `toast` in src/lib/components/base/toast.svelte.ts.',
            },
          ],
        },
      ],
      'svelte/no-restricted-html-elements': [
        'error',
        {
          elements: [
            'a',
            'button',
            'dd',
            'details',
            'dialog',
            'dl',
            'dt',
            'fieldset',
            'form',
            'h1',
            'h2',
            'h3',
            'h4',
            'h5',
            'h6',
            'input',
            'label',
            'optgroup',
            'option',
            'progress',
            'select',
            'summary',
            'table',
            'tbody',
            'td',
            'textarea',
            'th',
            'thead',
            'tr',
          ],
          message: 'Use the building block under src/lib/components/base/ instead.',
        },
      ],
    },
  },
  {
    // The name of a key, as an event of the keyboard names it, is written
    // once, in keys.ts, and taken from there: where a key is compared, told
    // apart in a switch or bound to an action, a name written out fails the
    // check. A name is what the standard gives a key that writes no sign of
    // its own, a word that begins with a capital, and the space bar. The
    // check holds to how a name is used, as the same words stand elsewhere
    // for other things. It does not see a name in a list or a set that a key
    // is looked up in. The tests name keys as they are pressed, apart from
    // what they test.
    files: ['src/**/*.ts', 'src/**/*.svelte', 'tools/**/*.ts'],
    ignores: ['src/lib/components/base/keys.ts', '**/*.test.ts', '**/*.test.svelte.ts'],
    rules: {
      'no-restricted-syntax': [
        'error',
        ...[
          "BinaryExpression:has(> MemberExpression[property.name='key'])",
          "BinaryExpression:has(> Identifier[name='key'])",
          "SwitchStatement[discriminant.property.name='key'] > SwitchCase",
          "SwitchStatement[discriminant.name='key'] > SwitchCase",
          "Property[key.name='key']",
        ].map((where) => ({
          selector: `${where} > Literal[value=${NAMED_KEY}]`,
          message: 'Take the name of a key from KEY in src/lib/components/base/keys.ts.',
        })),
      ],
    },
  },
  {
    // The root-level JavaScript configuration files and the scripts under
    // tools/ are outside the TypeScript project, so the rules that need type
    // information do not apply to them.
    files: ['*.js', 'tools/**/*.mjs'],
    extends: [ts.configs.disableTypeChecked],
  },
);
