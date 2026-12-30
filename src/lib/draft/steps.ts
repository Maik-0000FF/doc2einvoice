// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// How a change of a draft is named where it is taken back or done again and
// in its history: by what it concerns and what was done, such as "Invoice
// number changed".

import type { MenuEntry } from '#lib/components/base/menu.ts';
import { withLineBreaks } from '#lib/components/base/fields.ts';
import { LETTERS } from '#lib/i18n/format.ts';
import type { MessageKey } from '#lib/i18n/translate.ts';
import type { FolderView } from '#lib/ipc/bindings/FolderView.ts';
import type { GroupStep } from '#lib/ipc/bindings/GroupStep.ts';
import type { HistoryView } from '#lib/ipc/bindings/HistoryView.ts';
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

/**
 * The steps whose place holds another value once an action on the history was
 * done, each as it is told before it and after it: what is typed there and
 * not taken was meant for the value before.
 *
 * | The step                                     | Among them |
 * | -------------------------------------------- | ---------- |
 * | is made now and was not, or the other way,   | yes        |
 * | also as it failed or does not any more       |            |
 * | was made and is deleted, or came and is made | yes        |
 * | was put at another place, also as that was   | yes        |
 * | taken back or done again                     |            |
 * | any other                                    | no         |
 */
export function stepsChanged(before: HistoryView, after: HistoryView): readonly StepView[] {
  const made = (history: HistoryView): ReadonlySet<number> =>
    new Set(
      history.steps
        .slice(0, history.marker)
        .filter((step) => !step.suppressed && step.failed === null)
        .map(({ id }) => id),
    );
  const [madeBefore, madeAfter] = [made(before), made(after)];
  const moved = stepsMoved(before, after);
  return [...before.steps, ...after.steps].filter(
    ({ id }) => moved.has(id) || madeBefore.has(id) !== madeAfter.has(id),
  );
}

/**
 * The steps put at another place among those before and after an action, which
 * moves one at most.
 *
 * | The steps both have                 | Moved                                 |
 * | ----------------------------------- | ------------------------------------- |
 * | in the same order                   | none                                  |
 * | one further on or back              | that one                              |
 * | two neighbours the other way around | both: which of them was moved is not  |
 * |                                     | to be told                            |
 * | in any other order                  | all from the first to the last that   |
 * |                                     | stands elsewhere                      |
 */
function stepsMoved(before: HistoryView, after: HistoryView): ReadonlySet<number> {
  const ids = (history: HistoryView, other: HistoryView): number[] => {
    const known = new Set(other.steps.map(({ id }) => id));
    return history.steps.map(({ id }) => id).filter((id) => known.has(id));
  };
  const [was, is] = [ids(before, after), ids(after, before)];
  const first = was.findIndex((id, at) => id !== is[at]);
  if (first < 0) {
    return new Set();
  }
  const last = was.findLastIndex((id, at) => id !== is[at]);
  const [stretch, now] = [was.slice(first, last + 1), is.slice(first, last + 1)];
  // Without the one moved, the others stand as they stood.
  const alone = [...stretch.slice(0, 1), ...stretch.slice(-1)].filter((id) => {
    const others = now.filter((each) => each !== id);
    return stretch.filter((each) => each !== id).every((each, at) => each === others[at]);
  });
  return new Set(alone.length > 0 ? alone : stretch);
}

/** What the hint of a folder of the history says, by how many steps it holds. */
export function folderHintKey(count: number, open: boolean): MessageKey {
  if (count === 1) {
    return open ? 'draft.history.folderOpenOne' : 'draft.history.folderFoldedOne';
  }
  return open ? 'draft.history.folderOpen' : 'draft.history.folderFolded';
}

/**
 * The name of a new folder: with the number after that of the folders there,
 * or the next one no folder has.
 *
 * | The folders there      | Named      |
 * | ---------------------- | ---------- |
 * | none                   | Folder 1   |
 * | Folder 1, Lines        | Folder 3   |
 * | Folder 1, Folder 3     | Folder 4   |
 */
export function freeFolderName(
  folders: readonly FolderView[],
  name: (number: number) => string,
): string {
  let number = folders.length + 1;
  while (folders.some((folder) => folder.name === name(number))) {
    number += 1;
  }
  return name(number);
}

/** How many characters of a value a list shows: enough to tell two apart. */
const VALUE_SHOWN = 32;

/** What stands for the rest of a value cut short. */
const CUT = '…';

/** How many letters are shown before the place two long values differ at. */
const BEFORE_CHANGE = 12;

/** What stands for a line break in a value shown on one line. */
const BREAK = '↵';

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

/** A change as the lists of undoing and doing again name it. */
export interface StepEntry {
  readonly id: number;
  readonly name: string;
  /** The value it set, as its field shows it; none for a change of another kind. */
  readonly value: string | undefined;
}

/**
 * The changes each list offers, the newest first: those made, to be taken
 * back one by one, and those taken back so, to be made again.
 */
export type HistoryLists = Readonly<Record<HistoryWay, readonly StepEntry[]>>;

/** What an entry of such a list stands for: the last action, or a change alone. */
export type HistoryChoice = 'last' | number;

const LAST_LABELS: Readonly<Record<HistoryWay, MessageKey>> = {
  undo: 'app.undoLast',
  redo: 'app.redoLast',
};

const HEADINGS: Readonly<Record<HistoryWay, MessageKey>> = {
  undo: 'app.undoList',
  redo: 'app.redoList',
};

/**
 * The entries of the list of one way: the last action first, as its key
 * takes it, then the changes under a heading that says that one is taken
 * alone.
 *
 * | The list                        | Its entries                             |
 * | ------------------------------- | --------------------------------------- |
 * | an action to go, changes        | the last action, its keys; the heading; |
 * |                                 | each change, its value beside it        |
 * | no action to go, changes        | the same, the last action disabled      |
 * | an action to go, no change      | the last action alone                   |
 * | neither                         | none: nothing to open                   |
 */
export function historyEntries(
  way: HistoryWay,
  last: { readonly can: boolean; readonly keys: string | undefined },
  steps: readonly StepEntry[],
  say: (key: MessageKey) => string,
): MenuEntry<HistoryChoice>[] {
  if (!last.can && steps.length === 0) {
    return [];
  }
  return [
    {
      kind: 'item',
      id: 'last',
      label: say(LAST_LABELS[way]),
      keys: last.keys,
      disabled: !last.can,
    },
    ...(steps.length === 0
      ? []
      : [
          { kind: 'heading', label: say(HEADINGS[way]) } as const,
          ...steps.map(
            (step) =>
              ({
                kind: 'item',
                id: step.id,
                label: step.name,
                note: step.value === undefined ? undefined : shortValue(step.value),
                disabled: false,
              }) as const,
          ),
        ]),
  ];
}

/** The letters of a value on one line, each line break as "↵". */
function lettersOf(value: string): string[] {
  const line = withLineBreaks(value, ` ${BREAK} `).replace(/\s+/gu, ' ').trim();
  return Array.from(LETTERS.segment(line), (each) => each.segment);
}

/** The letters from `from` on, as many as there is room for, "…" where some are left out. */
function cutFrom(letters: readonly string[], from: number): string {
  const to = from + VALUE_SHOWN;
  const shown = letters.slice(from, to).join('');
  return (from > 0 ? CUT + shown.trimStart() : shown).trimEnd() + (letters.length > to ? CUT : '');
}

/**
 * A value as the list of the changes shows it.
 *
 * | The value                              | Shown                             |
 * | -------------------------------------- | --------------------------------- |
 * | short                                  | whole                             |
 * | longer than there is room for          | its beginning, the rest as "…"    |
 * | over several lines                     | on one line, each break as "↵"    |
 */
export function shortValue(value: string): string {
  return cutFrom(lettersOf(value), 0);
}

/**
 * The values before and after a change as the hint of a step of the history
 * shows them, each as `shortValue` shows one, but so that the change can be
 * seen: both are cut at the same place.
 *
 * | The values                             | Shown                             |
 * | -------------------------------------- | --------------------------------- |
 * | one of them is none                    | none, and the other's beginning   |
 * | they differ within what is shown       | the beginning of both             |
 * | they differ further on                 | both from shortly before the      |
 * |                                        | first difference on, after "…"    |
 * | they are the same as shown             | the beginning of both             |
 */
export function shortChange(
  before: string | undefined,
  after: string | undefined,
): { before: string | undefined; after: string | undefined } {
  const old = before === undefined ? undefined : lettersOf(before);
  const now = after === undefined ? undefined : lettersOf(after);
  let from = 0;
  if (old !== undefined && now !== undefined) {
    const longest = Math.max(old.length, now.length);
    let differs = 0;
    while (differs < longest && old[differs] === now[differs]) {
      differs += 1;
    }
    from = differs < VALUE_SHOWN || differs === longest ? 0 : differs - BEFORE_CHANGE;
  }
  return {
    before: old === undefined ? undefined : cutFrom(old, from),
    after: now === undefined ? undefined : cutFrom(now, from),
  };
}
