// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// How a change of a draft is named where it is undone or done again: by what
// it concerns and what was done, such as "Invoice number changed"; and the
// lists of the changes such a one is chosen from.

import type { MenuEntry } from '#lib/components/base/menu.ts';
import { LETTERS } from '#lib/i18n/format.ts';
import type { MessageKey, MessageValues } from '#lib/i18n/translate.ts';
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

/** A change as a list names it. */
export interface StepEntry {
  readonly id: number;
  readonly name: string;
  /** The value it set, as its field shows it; none for a change of another kind. */
  readonly value: string | undefined;
  /** The changes that go with it when it is chosen. */
  readonly takes: readonly number[];
}

/** The changes that can be undone and done again, the next one first. */
export type HistoryLists = Readonly<Record<HistoryWay, readonly StepEntry[]>>;

/** The heading of each list: it says that a change is chosen alone. */
const HEADINGS: Readonly<Record<HistoryWay, MessageKey>> = {
  undo: 'app.undoList',
  redo: 'app.redoList',
};

/**
 * A value as a list shows it beside the change that set it.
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

/**
 * The entries of the list of one way, under a heading that says that a change
 * is chosen alone.
 *
 * | The change                         | Its entry                             |
 * | ---------------------------------- | ------------------------------------- |
 * | goes alone, set a value            | its name, the value beside it         |
 * | goes alone, of another kind        | its name                              |
 * | takes one or more along            | its name with their number, and they  |
 * |                                    | are marked while it is at hand        |
 * | none                               | no entry at all: nothing to open      |
 */
export function historyEntries(
  way: HistoryWay,
  steps: readonly StepEntry[],
  say: (key: MessageKey, values?: MessageValues) => string,
): MenuEntry<number>[] {
  if (steps.length === 0) {
    return [];
  }
  return [
    { kind: 'heading', label: say(HEADINGS[way]) },
    ...steps.map(
      (step) =>
        ({
          kind: 'item',
          id: step.id,
          label: withOthers(step.name, step.takes.length, say),
          note: step.value === undefined ? undefined : shortValue(step.value),
          takes: step.takes,
          disabled: false,
        }) as const,
    ),
  ];
}

/** The name of a change with how many others go with it, where any do. */
export function withOthers(
  name: string,
  others: number,
  say: (key: MessageKey, values?: MessageValues) => string,
): string {
  if (others === 0) {
    return name;
  }
  return say(others === 1 ? 'draft.step.withOne' : 'draft.step.withMore', {
    step: name,
    count: others,
  });
}
