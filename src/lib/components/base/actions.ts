// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What every table of actions shares: the keys that do an action, its button,
// how its hint names the keys, and which action a pressed key does. A table
// of actions (of the view of a PDF, of the window) is a record of these.

import type { IconDrawing } from './icon.ts';
import { KEY } from './keys.ts';
import type { MessageKey, MessageValues } from '#lib/i18n/translate.ts';

/** How a part of the interface gets its texts: by their names in the messages. */
export type Say = (key: MessageKey, values?: MessageValues) => string;

/**
 * A key that does an action. `command` is Ctrl, or Command on macOS; `shift`
 * lets Shift be held as well, where a layout needs it to reach the key (`+`
 * on a US layout is Shift and `=`); `withShift` demands Shift, as a second
 * action on the key of a first does (Ctrl and Shift and O beside Ctrl and O),
 * and a hint names it. Alt never: Ctrl and Alt is AltGr on some layouts,
 * which writes other characters.
 */
export interface KeyBinding {
  readonly key: string;
  readonly command?: boolean;
  readonly shift?: boolean;
  readonly withShift?: boolean;
}

/** The button of an action: its icon, its name and what it does. */
export interface ActionButton {
  readonly icon: IconDrawing;
  readonly label: MessageKey;
  readonly hint: MessageKey;
}

/** An action: its button, if it has one, and its keys. */
export interface ActionDefinition {
  readonly button?: ActionButton;
  /** The keys that do it; the first is named in the hint. */
  readonly keys: readonly KeyBinding[];
}

/** A key as it was pressed: the fields of a keyboard event that matter here. */
export interface KeyPress {
  readonly key: string;
  readonly ctrlKey: boolean;
  readonly metaKey: boolean;
  readonly shiftKey: boolean;
  readonly altKey: boolean;
}

/** Whether the keys are named as on macOS, with Command for Ctrl. */
export const MAC_OS = typeof navigator !== 'undefined' && navigator.userAgent.includes('Mac');

/** The names of keys that are not written as they are. */
const KEY_NAMES: Readonly<Partial<Record<string, MessageKey>>> = {
  [KEY.PageUp]: 'action.keyPageUp',
  [KEY.PageDown]: 'action.keyPageDown',
  [KEY.Home]: 'action.keyHome',
  [KEY.End]: 'action.keyEnd',
  [KEY.Insert]: 'action.keyInsert',
};

/**
 * The keys that do an action, as a menu and a hint name them: its first
 * binding, or nothing if it has none.
 *
 * | First key                     | Named (English) |
 * | ----------------------------- | --------------- |
 * | Ctrl and -                    | Ctrl+-          |
 * | PageDown                      | Page Down       |
 * | Command and + (macOS)         | ⌘+              |
 * | Ctrl and Shift (demanded), O  | Ctrl+Shift+O    |
 * | Shift (demanded) and F1       | Shift+F1        |
 * | Ctrl and + (Shift allowed)    | Ctrl++          |
 * | none                          | nothing         |
 */
export function keysOf(definition: ActionDefinition, say: Say, macOS: boolean): string | undefined {
  const binding = definition.keys[0];
  if (binding === undefined) {
    return undefined;
  }
  const name = KEY_NAMES[binding.key];
  const key = name === undefined ? binding.key : say(name);
  // The modifiers from the outermost on: the key is named after the last.
  const modifiers: MessageKey[] = [
    ...(binding.command === true
      ? [macOS ? ('action.keyCommand' as const) : ('action.keyCtrl' as const)]
      : []),
    ...(binding.withShift === true ? ['action.keyShift' as const] : []),
  ];
  return modifiers.reduceRight(
    (named, modifier) => say('action.keyWith', { modifier: say(modifier), key: named }),
    key,
  );
}

/**
 * The hint of a button: what it does, and the keys that do it as well
 * (`keysOf`). `hint` takes the place of the text of its button where what it
 * does right now can be said better.
 */
export function hintOf(
  definition: ActionDefinition,
  say: Say,
  macOS: boolean,
  hint = definition.button === undefined ? '' : say(definition.button.hint),
): string {
  const keys = keysOf(definition, say, macOS);
  return keys === undefined ? hint : say('action.hintWithKeys', { hint, keys });
}

/**
 * Which action of a table a pressed key does, or none: the key is left to
 * whatever else takes it then. The key of the number pad gives the same
 * `key` as the one of the main field.
 *
 * | Pressed                            | Binding               | Matches |
 * | ---------------------------------- | --------------------- | ------- |
 * | key alone                          | key                   | yes     |
 * | Ctrl or Command and key            | command, key          | yes     |
 * | Ctrl and key                       | key (no command)      | no      |
 * | key alone                          | command, key          | no      |
 * | Shift and key                      | shift, key            | yes     |
 * | Shift and key                      | key (no shift)        | no      |
 * | Shift and key                      | withShift, key        | yes     |
 * | key alone                          | withShift, key        | no      |
 * | Ctrl and Shift and key             | command, withShift    | yes     |
 * | Ctrl and key                       | command, withShift    | no      |
 * | Alt (or AltGr) with anything       | any                   | no      |
 */
export function actionOfKey<Action extends string>(
  actions: Readonly<Record<Action, ActionDefinition>>,
  pressed: KeyPress,
): Action | undefined {
  if (pressed.altKey) {
    return undefined;
  }
  const command = pressed.ctrlKey || pressed.metaKey;
  const matches = (binding: KeyBinding): boolean =>
    binding.key === pressed.key &&
    (binding.command ?? false) === command &&
    (binding.withShift === true ? pressed.shiftKey : !pressed.shiftKey || binding.shift === true);
  return (Object.keys(actions) as Action[]).find((action) => actions[action].keys.some(matches));
}
