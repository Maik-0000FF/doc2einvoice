// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Every call of the interface against the command of the core it names: the
// core refuses one whose arguments carry other names, and the tests of the
// views stand in for the core, so nothing else would tell.
//
// | In the call                             | The command                      |
// | --------------------------------------- | -------------------------------- |
// | its name                                | is one the core has              |
// | an argument                             | is taken by it, under that name  |
// | an argument left out                    | may be left out (`Option`)       |

import { readdirSync, readFileSync } from 'node:fs';

import { describe, expect, it } from 'vitest';

import type { DraftPlace } from './edit-draft.ts';

/** What the framework hands a command itself. */
const FRAMEWORK = /^(?:AppHandle|(?:tauri::)?WebviewWindow|State\b)/u;

/** The arguments a spread stands for, held to its type. */
const SPREADS: Readonly<Record<string, Readonly<Record<string, true>>>> = {
  place: { draft: true, term: true, within: true } satisfies Record<keyof DraftPlace, true>,
};

interface Argument {
  readonly name: string;
  readonly optional: boolean;
}

const read = (path: string): string => readFileSync(new URL(path, import.meta.url), 'utf8');
const camel = (name: string): string =>
  name.replace(/_(\w)/gu, (_, letter: string) => letter.toUpperCase());

/** The parts of a list, parted by the commas outside of all brackets. */
function partsOf(list: string): string[] {
  const parts = [''];
  let depth = 0;
  for (const letter of list) {
    depth += '<({['.includes(letter) ? 1 : '>)}]'.includes(letter) ? -1 : 0;
    if (letter === ',' && depth === 0) {
      parts.push('');
    } else {
      parts.push(`${parts.pop() ?? ''}${letter}`);
    }
  }
  return parts.map((part) => part.trim()).filter((part) => part !== '');
}

const commands = new Map<string, Argument[]>(
  [
    ...read('../../../src-tauri/src/commands.rs').matchAll(
      /#\[tauri::command\][\s\S]*?\npub (?:async )?fn (\w+)\(([\s\S]*?)\)(?: ->[^{]*)? \{/gu,
    ),
  ].map(([, name = '', list = '']) => [
    name,
    partsOf(list)
      .map((part) => /^(\w+): ([\s\S]+)$/u.exec(part) ?? [])
      .filter(([, , type = '']) => !FRAMEWORK.test(type))
      .map(([, argument = '', type = '']) => ({
        name: camel(argument),
        optional: type.startsWith('Option<'),
      })),
  ]),
);

const calls = readdirSync(new URL('.', import.meta.url))
  .filter((file) => file.endsWith('.ts') && !file.endsWith('.test.ts'))
  .flatMap((file) => {
    const text = read(file);
    const names = new Map(
      [...text.matchAll(/const (\w+_COMMAND) = '(\w+)'/gu)].map(([, key = '', name = '']) => [
        key,
        name,
      ]),
    );
    return [...text.matchAll(/\binvoke(?:<[^(]*>)?\(\s*(\w+)(?:,\s*\{([\s\S]*?)\})?,?\s*\)/gu)].map(
      ([, key = '', sent = '']) => ({
        command: names.get(key) ?? `${file}: ${key}`,
        sent: partsOf(sent).flatMap((part) =>
          part.startsWith('...')
            ? Object.keys(SPREADS[part.slice(3)] ?? { [part]: true })
            : [/^\w+/u.exec(part)?.[0] ?? part],
        ),
      }),
    );
  });

describe('the calls of the core', () => {
  it('are all found, as the commands are', () => {
    const written = readdirSync(new URL('.', import.meta.url))
      .filter((file) => file.endsWith('.ts') && !file.endsWith('.test.ts'))
      .reduce((count, file) => count + [...read(file).matchAll(/\binvoke[<(]/gu)].length, 0);
    expect(calls).toHaveLength(written);
    expect(commands.size).toBe(
      [...read('../../../src-tauri/src/commands.rs').matchAll(/^#\[tauri::command\]/gmu)].length,
    );
  });

  it.each(calls)('$command is sent what it takes', ({ command, sent }) => {
    const takes = commands.get(command);
    expect(takes).toBeDefined();
    const names = takes?.map((argument) => argument.name) ?? [];
    expect(sent.filter((name) => !names.includes(name))).toEqual([]);
    const needed = takes?.filter((argument) => !argument.optional) ?? [];
    expect(needed.map((argument) => argument.name).filter((name) => !sent.includes(name))).toEqual(
      [],
    );
  });
});
