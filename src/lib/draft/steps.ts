// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// How a change of a draft is named where it is undone or done again: by what
// it concerns and what was done, such as "Invoice number changed".

import type { MessageKey } from '#lib/i18n/translate.ts';
import type { GroupStep } from '#lib/ipc/bindings/GroupStep.ts';
import type { StepKind } from '#lib/ipc/bindings/StepKind.ts';
import type { StepView } from '#lib/ipc/bindings/StepView.ts';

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

/** What stands between a field and the section it stands in. */
const WITHIN = ', ';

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
 * | a group added, an occurrence deleted        | the innermost group             |
 * | of the whole draft                          | nothing                         |
 */
export function stepSubject(step: StepView, names: StepNames): string {
  if (step.term !== null) {
    const occurrence = step.path.findLast((each) => each.index !== null);
    const term = names.term(step.term);
    return occurrence === undefined ? term : [term, names.section(occurrence)].join(WITHIN);
  }
  const group = step.path.at(-1);
  return group === undefined ? '' : names.section(group);
}
