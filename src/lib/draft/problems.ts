// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The problems of a draft as the status bar lists them: what keeps it from
// becoming an invoice, each with what it concerns, so that choosing one
// leads there. The problems of the fields come first, in the order of the
// form, then those of the groups, as the conversion found them.

import type { MenuEntry } from '#lib/components/base/menu.ts';
import type { DraftSlot } from '#lib/ipc/bindings/DraftSlot.ts';
import type { GroupProblem } from '#lib/ipc/bindings/GroupProblem.ts';
import type { ConversionKind } from '#lib/ipc/bindings/ConversionKind.ts';
import type { InvoiceDraft } from '#lib/ipc/bindings/InvoiceDraft.ts';
import type { ProblemKindView } from '#lib/ipc/bindings/ProblemKindView.ts';

import { keyOf } from './slots.ts';

/**
 * What a problem concerns, as plain data a menu can carry: the place of a
 * field by its key, or a group by its position among the problems of the
 * groups.
 */
export type ProblemTarget =
  | { readonly kind: 'field'; readonly key: string }
  | { readonly kind: 'group'; readonly index: number };

/**
 * What the status bar says of a draft: the state of the invoice in words,
 * and its problems as the entries of a menu that leads to each.
 */
export interface DraftStatus {
  readonly text: string;
  readonly problems: readonly MenuEntry<ProblemTarget>[];
  /** How many of them are values still lacking, and how many are wrong. */
  readonly missing: number;
  readonly errors: number;
  /** Whether the draft becomes an invoice, does not, or could not be checked. */
  readonly conversion: ConversionKind;
}

/** The tone of the status bar of a draft. */
export type StatusTone = 'success' | 'warning' | 'danger';

/**
 * The tone the status bar takes for a draft.
 *
 * | Draft                                       | Tone    |
 * | ------------------------------------------- | ------- |
 * | could not be checked                        | danger  |
 * | a value that is wrong                       | danger  |
 * | values lacking, none wrong                  | warning |
 * | no invoice yet, nothing listed              | warning |
 * | becomes an invoice                          | success |
 */
export function statusTone(status: DraftStatus): StatusTone {
  if (status.conversion === 'failed' || status.errors > 0) {
    return 'danger';
  }
  return status.conversion === 'complete' && status.missing === 0 ? 'success' : 'warning';
}

/** One problem of a draft, with what it concerns. */
export type DraftProblem =
  | {
      readonly target: Extract<ProblemTarget, { kind: 'field' }>;
      readonly problem: ProblemKindView;
      readonly slot: DraftSlot;
    }
  | {
      readonly target: Extract<ProblemTarget, { kind: 'group' }>;
      readonly problem: ProblemKindView;
      readonly group: GroupProblem;
    };

/**
 * The problems of a draft, each once.
 *
 * | Draft                                    | Problems                          |
 * | ---------------------------------------- | --------------------------------- |
 * | none                                     | none                              |
 * | a field with a problem                   | that problem, at the field        |
 * | a field with two problems                | both, in the order the field has  |
 * |                                          | them                              |
 * | fields in the order of the form          | in that order                     |
 * | a problem of a group                     | after those of the fields, by its |
 * |                                          | position among them               |
 */
export function problemsOf(draft: InvoiceDraft | undefined): DraftProblem[] {
  if (draft === undefined) {
    return [];
  }
  const fields = draft.slots.flatMap((slot) =>
    slot.problems.map((problem): DraftProblem => ({
      target: { kind: 'field', key: keyOf(slot) },
      problem,
      slot,
    })),
  );
  const groups = draft.groupProblems.map((group, index): DraftProblem => ({
    target: { kind: 'group', index },
    problem: group.kind,
    group,
  }));
  return [...fields, ...groups];
}
