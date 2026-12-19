// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// How a change of a draft is named where it is taken back or done again and
// in its history: by what it concerns and what was done, such as "Invoice
// number changed".

import { LETTERS } from '#lib/i18n/format.ts';
import type { MessageKey } from '#lib/i18n/translate.ts';
import type { GroupStep } from '#lib/ipc/bindings/GroupStep.ts';
import type { StepKind } from '#lib/ipc/bindings/StepKind.ts';
import type { StepView } from '#lib/ipc/bindings/StepView.ts';

import { PLACE_SEPARATOR, sectionPlace } from './sections.ts';

/** Going back in the history of a draft, or on. */
export type HistoryWay = 'undo' | 'redo';

/** What is said of each kind of change; `{name}` is what it concerns. */
export const STEP_KEYS: Readonly<Record<StepKind, MessageKey>> = {
  set: 'draft.step.set',
  emptied: 'draft.step.emptied',
  removed: 'draft.step.removed',
  restored: 'draft.step.restored',
  added: 'draft.step.added',
  discarded: 'draft.step.removed',
  standard: 'draft.step.standard',
  taxLaw: 'draft.step.taxLaw',
};

/** How many characters of a value a list shows: enough to tell two apart. */
const VALUE_SHOWN = 32;

/** What stands for the rest of a value cut short. */
const CUT = '…';

/** How the names of terms and groups are had, in the language shown. */
export interface StepNames {
  readonly term: (identifier: string) => string;
  /** The name of a section, with the number of its occurrence where it repeats. */
  readonly section: (step: GroupStep) => string;
}

/**
 * What a change concerns, by name.
 *
 * | The change                                  | Named                           |
 * | ------------------------------------------- | ------------------------------- |
 * | of a field that stands once                 | its term                        |
 * | of a field in an occurrence of a group, at  | its term and the innermost such |
 * | any depth                                   | occurrence                      |
 * | a group added, an occurrence deleted        | the innermost group, and the    |
 * |                                             | occurrences around it           |
 * | of the whole draft                          | nothing                         |
 */
export function stepSubject(step: StepView, names: StepNames): string {
  if (step.term !== null) {
    const occurrence = step.path.findLast((each) => each.index !== null);
    const term = names.term(step.term.identifier);
    return occurrence === undefined
      ? term
      : [term, names.section(occurrence)].join(PLACE_SEPARATOR);
  }
  return sectionPlace(step.path, (path) => {
    const group = path.at(-1);
    return group === undefined ? '' : names.section(group);
  });
}

/**
 * The text that says how many of the changes of the history are applied:
 * one change is named in the singular.
 *
 * | Changes in the history | Text            |
 * | ---------------------- | --------------- |
 * | one                    | in the singular |
 * | none, or more than one | in the plural   |
 */
export function markerAtKey(count: number): MessageKey {
  return count === 1 ? 'draft.history.markerAtOne' : 'draft.history.markerAt';
}

/** Whether there is an action to take back, and one to do again. */
export type HistoryState = Readonly<Record<HistoryWay, boolean>>;

/**
 * A value as the hint of a step of the history shows it, before and after
 * the change.
 *
 * | The value                              | Shown                             |
 * | -------------------------------------- | --------------------------------- |
 * | short                                  | whole                             |
 * | longer than there is room for          | its beginning, the rest as "…"    |
 * | over several lines                     | on one line                       |
 */
export function shortValue(value: string): string {
  const line = value.replace(/\s+/gu, ' ').trim();
  const characters = Array.from(LETTERS.segment(line), (each) => each.segment);
  return characters.length <= VALUE_SHOWN
    ? line
    : characters.slice(0, VALUE_SHOWN).join('').trimEnd() + CUT;
}
