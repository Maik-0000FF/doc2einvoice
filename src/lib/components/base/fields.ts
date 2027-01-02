// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The fields of a form (Field.svelte) as another part finds them: a field is
// marked with what its owner tells it apart by (`mark`, written as
// `data-field`), and its control takes the focus. What shows a field from
// outside, such as a menu that adds one or a list that leads to one, goes
// through here, so that how a field is found is said once.

import type { ActionDefinition } from './actions.ts';
import { KEY } from './keys.ts';
import { scrollIntoArea } from './scroll-area.ts';
import { SELECT_ATTRIBUTE } from './select.ts';

/**
 * What marks a field that demands a value, after its name and in the legend
 * of the form that explains it: the asterisk of common forms.
 */
export const REQUIRED_MARK = '*';

/** What finds the fields within an element. */
const FIELD = '[data-field]';
/** What finds the control of a field. */
const FIELD_CONTROL = `input, textarea, [${SELECT_ATTRIBUTE}]`;

/**
 * What a text field of the program takes nothing of the system for: no
 * spelling is checked or corrected, no first letter made capital, and no
 * earlier entries are offered. Invoice numbers and identifiers are no words,
 * and each of these would change them or draw underlines and lists of the
 * system. Set on every text field (TextField.svelte, SearchField.svelte).
 */
export const NO_SYSTEM_TEXT_HELP = {
  spellcheck: 'false',
  autocomplete: 'off',
  autocorrect: 'off',
  autocapitalize: 'off',
} as const;

/**
 * What marks the control a field takes its value in (TextField.svelte). A
 * field may hold another control before it, such as the choice of a scheme;
 * the focus goes to the value all the same.
 */
export const FIELD_VALUE_ATTRIBUTE = 'data-field-value';
const FIELD_VALUE = `[${FIELD_VALUE_ATTRIBUTE}]`;
/** What text is typed into. */
const TEXT_INPUT = 'input:is([type="text"], [type="search"]), textarea, [contenteditable]';

/** Whether an event came to what text is typed into: its keys are its own. */
export function isTextInput(target: EventTarget | null): boolean {
  return target instanceof Element && target.matches(TEXT_INPUT);
}

/**
 * How many lines a text field holds (TextField.svelte).
 *
 * | Lines      | The field                                                    |
 * | ---------- | ------------------------------------------------------------ |
 * | `one`      | one line, whatever its value                                 |
 * | `several`  | several lines, also while it is empty                        |
 * | `asNeeded` | several lines once its value holds a line break, else one:   |
 * |            | a field of one line would drop the break when it is typed in |
 */
export type FieldLines = 'one' | 'several' | 'asNeeded';

/** What the keys do in a field of several lines, where Enter begins a line. */
export const LINES_ACTIONS = {
  apply: { keys: [{ key: KEY.Enter, command: true }] },
} as const satisfies Record<string, ActionDefinition>;

/** A line break, as any system writes it. */
const LINE_BREAK = /\r\n|\r|\n/gu;

/** Whether a text holds a line break. */
export function holdsLineBreak(text: string): boolean {
  return text.search(LINE_BREAK) >= 0;
}

/** A text with each of its line breaks written as `written`. */
export function withLineBreaks(text: string, written: string): string {
  return text.replaceAll(LINE_BREAK, written);
}

/** How a field of several lines writes a line break, whatever was typed or pasted. */
export const LINE_FEED = '\n';

/**
 * What marks a text field while it holds typing that was not sent yet
 * (TextField.svelte): the keys that undo are its own then.
 */
export const TYPING_ATTRIBUTE = 'data-typing';

/**
 * What marks a text field while typing taken back in it can be done again: the
 * keys that redo are its own then, also where all of it was taken back.
 */
export const RETYPING_ATTRIBUTE = 'data-retyping';

/** What marks a field whose text was refused, its owner saying why at it. */
export const REFUSED_ATTRIBUTE = 'data-refused';

/** What a key asks for: to take something back, or to do it again. */
export type UndoWay = 'undo' | 'redo';

/**
 * Whether the keys that undo and redo belong to the element with the focus,
 * to take back what was typed there, and not to the draft.
 *
 * | The element with the focus                       | Its own |
 * | ------------------------------------------------ | ------- |
 * | a field of a value, typing in it not sent yet    | yes     |
 * | the same, all its typing taken back              | to redo |
 * | a field of a value, as its value shows it        | no      |
 * | any other text field, such as a search           | yes     |
 * | a button, a list, a checkbox, nothing            | no      |
 */
export function keepsUndo(element: EventTarget | null, way: UndoWay): boolean {
  if (!(element instanceof HTMLElement) || !element.matches(TEXT_INPUT)) {
    return false;
  }
  return (
    !element.matches(FIELD_VALUE) ||
    element.hasAttribute(TYPING_ATTRIBUTE) ||
    (way === 'redo' && element.hasAttribute(RETYPING_ATTRIBUTE))
  );
}

/** The control of a field that takes the focus: that of its value, else its first. */
function controlOf(field: HTMLElement | undefined): HTMLElement | undefined {
  return (
    field?.querySelector<HTMLElement>(FIELD_VALUE) ??
    field?.querySelector<HTMLElement>(FIELD_CONTROL) ??
    undefined
  );
}

function fieldsIn(within: Element | undefined): HTMLElement[] {
  return [...(within?.querySelectorAll<HTMLElement>(FIELD) ?? [])];
}

/** The marks of the fields within an element, in their order. */
export function fieldMarks(within: Element | undefined): string[] {
  return fieldsIn(within).map((field) => field.dataset['field'] ?? '');
}

/**
 * The position of the field with a mark among the fields within an element,
 * counted from zero; -1 where no field has it.
 */
export function fieldPosition(within: Element | undefined, mark: string): number {
  return fieldMarks(within).indexOf(mark);
}

/**
 * Gives the control of the field with a mark the focus. Returns whether a
 * field took it.
 *
 * | Fields within the element          | Done                      |
 * | ---------------------------------- | ------------------------- |
 * | one has the mark                   | its control focused, the  |
 * |                                    | field in view: true       |
 * | none has it, or there is no element | nothing: false           |
 * | the field has no control           | nothing: false            |
 */
export function focusMarkedField(within: Element | undefined, mark: string): boolean {
  return focusOf(fieldsIn(within).find((field) => field.dataset['field'] === mark));
}

/** The buttons of a field, but for that of its help. */
const FIELD_BUTTON = ':scope > :not(.field__head) button:not(:disabled)';

/**
 * Gives the focus back to the field with a mark, and tells whether it has it.
 *
 * | The field                              | Done                           |
 * | -------------------------------------- | ------------------------------ |
 * | can be typed in                        | its control focused: true      |
 * | takes no value, as a misplaced one     | its first button focused: true |
 * | is not drawn, or in a closed row       | nothing: false                 |
 */
export function focusBackInField(within: Element | undefined, mark: string): boolean {
  const field = fieldsIn(within).find((each) => each.dataset['field'] === mark);
  if (field === undefined) {
    return false;
  }
  focusOf(field);
  if (!field.contains(document.activeElement)) {
    field.querySelector<HTMLElement>(FIELD_BUTTON)?.focus();
  }
  return field.contains(document.activeElement);
}

/**
 * Brings the field with a mark into view and leaves the focus where it is.
 * Returns whether a field has the mark.
 */
export function showMarkedField(within: Element | undefined, mark: string): boolean {
  const field = fieldsIn(within).find((each) => each.dataset['field'] === mark);
  if (field === undefined) {
    return false;
  }
  scrollIntoArea(field);
  return true;
}

/**
 * Gives the focus to the control of the field at a position, or of the last
 * field where there are fewer: the field that took the place of one that
 * went. Returns whether a field took it.
 *
 * | Position                           | Done                             |
 * | ---------------------------------- | -------------------------------- |
 * | of a field                         | its control focused, the field   |
 * |                                    | in view: true                    |
 * | beyond the last field              | the control of the last: true    |
 * | negative, or there is no field     | nothing: false                   |
 */
export function focusFieldAt(within: Element | undefined, position: number): boolean {
  const fields = fieldsIn(within);
  return focusOf(position < 0 ? undefined : (fields[position] ?? fields.at(-1)));
}

// The control takes the focus, and the whole field is brought into view,
// its name and what is said below it with it: the focus alone would bring
// only the control and leave the rest cut off at the edge of the form. A
// field higher than the form shows its control first.
function focusOf(field: HTMLElement | undefined): boolean {
  const control = controlOf(field);
  if (field === undefined || control === undefined) {
    return false;
  }
  control.focus({ preventScroll: true });
  field.scrollIntoView({ block: 'nearest' });
  control.scrollIntoView({ block: 'nearest' });
  return true;
}

/**
 * Names now where the focus goes on from the field with a mark, and returns
 * what moves it there later: to the first field after it, in the order of
 * the form, whose control takes the focus. The marks are those of all fields
 * of the form, also of those not drawn; `show` draws the field of a mark
 * where it can, as by opening its row. The fields after it are named now, as
 * they stand when Enter is pressed; when it moves, the first of them still
 * there and not disabled takes the focus, so that a field that left the form
 * meanwhile, as one a filter hides once it is fixed, is passed over. Returns
 * whether a field took the focus.
 *
 * | Fields after the one marked, at the moment it moves | Done                  |
 * | --------------------------------------------------- | --------------------- |
 * | the next one there, its control enabled             | its control focused,  |
 * |                                                     | in view: true         |
 * | the next one not drawn, `show` draws it             | the same              |
 * | the next one gone or disabled, a later one there    | that one: true        |
 * | none named, or none of them left                    | nothing: false        |
 * | the field marked not in the form when named         | nothing: false        |
 */
export function nextFieldOf(
  within: Element | undefined,
  marks: readonly string[],
  mark: string,
  show: (mark: string) => void,
): () => boolean {
  const position = marks.indexOf(mark);
  const after = position < 0 ? [] : marks.slice(position + 1);
  return () =>
    after.some((next) => {
      show(next);
      const field = fieldsIn(within).find((each) => each.dataset['field'] === next);
      const control = controlOf(field);
      return control !== undefined && !control.matches(':disabled') && focusOf(field);
    });
}
