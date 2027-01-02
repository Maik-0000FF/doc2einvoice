// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The problems of a draft as the status bar lists them: what keeps it from
// becoming an invoice, each with what it concerns, so that choosing one
// leads there. The problems of the fields come first, in the order of the
// form, then those of the groups, as the conversion found them.

import { TAX_LAW_NAME } from '#lib/app/actions.ts';
import type { MenuEntry } from '#lib/components/base/menu.ts';
import type { Message } from '#lib/file/summary.ts';
import type { MessageKey } from '#lib/i18n/translate.ts';
import type { DraftSlot } from '#lib/ipc/bindings/DraftSlot.ts';
import type { EntryScheme } from '#lib/ipc/bindings/EntryScheme.ts';
import type { GroupProblem } from '#lib/ipc/bindings/GroupProblem.ts';
import type { HintView } from '#lib/ipc/bindings/HintView.ts';
import type { PageDifferenceView } from '#lib/ipc/bindings/PageDifferenceView.ts';
import type { OriginKind } from '#lib/ipc/bindings/OriginKind.ts';
import type { ConversionKind } from '#lib/ipc/bindings/ConversionKind.ts';
import type { InvoiceDraft } from '#lib/ipc/bindings/InvoiceDraft.ts';
import type { ProblemKindView } from '#lib/ipc/bindings/ProblemKindView.ts';

import { keyOf, schemeOfTerm } from './slots.ts';
import type { HistoryLists, HistoryState } from './steps.ts';
import { isMissingValue, problemTone } from './summary.ts';

/** How a problem is shown, and the frame of the control it concerns. */
export type ProblemTone = ReturnType<typeof problemTone>;

/** The problems of a value that concern its scheme, not its text. */
const SCHEME_PROBLEMS: readonly ProblemKindView[] = [
  'schemeMissing',
  'schemeNotAllowed',
  'schemeBlank',
  'schemeVersionNotAllowed',
];

/** The scheme the choice of a place offers, if it has one. */
function offeredScheme(slot: DraftSlot): ReturnType<typeof schemeOfTerm> {
  return slot.term === null ? undefined : schemeOfTerm(slot.term.identifier);
}

/** The tone of several problems: a wrong value weighs more than a missing one. */
function toneOf(problems: readonly ProblemKindView[]): ProblemTone | undefined {
  const tones = problems.map(problemTone);
  return tones.includes('danger') ? 'danger' : tones[0];
}

/**
 * The tone the frame of the text of a field takes; none for a sound value.
 *
 * | The field                                  | Tone    |
 * | ------------------------------------------ | ------- |
 * | sound                                      | none    |
 * | missing its value                          | warning |
 * | holding a wrong value                      | danger  |
 * | a wrong value and a missing one            | danger  |
 * | its scheme alone wrong or missing, a       | none: the choice is framed |
 * | choice of the scheme before it             | (`schemeTone`)             |
 * | the same, without such a choice            | danger  |
 */
export function valueTone(slot: DraftSlot): ProblemTone | undefined {
  const chooses = offeredScheme(slot) !== undefined;
  return toneOf(slot.problems.filter((problem) => !chooses || !SCHEME_PROBLEMS.includes(problem)));
}

/**
 * The tone the frame of the choice of a scheme takes, given the scheme it
 * shows; none for a sound one.
 *
 * | The field                                     | Tone    |
 * | --------------------------------------------- | ------- |
 * | a value whose scheme is missing or wrong      | danger  |
 * | its value missing, no scheme chosen, and the  | warning |
 * | term asks for one                             |         |
 * | the same, a scheme chosen                     | none    |
 * | the same, the term does not ask for a scheme  | none    |
 * | empty, and nothing asks for its value         | none    |
 * | sound, or wrong in its text alone             | none    |
 */
export function schemeTone(slot: DraftSlot, shown: EntryScheme | null): ProblemTone | undefined {
  const lacks = shown === null && offeredScheme(slot)?.required === true;
  return toneOf(
    slot.problems.filter(
      (problem) => SCHEME_PROBLEMS.includes(problem) || (lacks && isMissingValue(problem)),
    ),
  );
}

/**
 * What a problem concerns, as plain data a menu can carry: the place of a
 * field by its key, or a group by its position among the problems of the
 * groups.
 */
export type ProblemTarget =
  | { readonly kind: 'field'; readonly key: string }
  | { readonly kind: 'group'; readonly index: number };

/**
 * The problems one source asks to be solved, as the status bar lists them:
 * named with their count, as the entries of a menu that leads to each.
 */
export interface SourceProblems {
  readonly source: ProblemSource;
  readonly label: string;
  readonly entries: readonly MenuEntry<ProblemTarget>[];
  /** Whether one of them is a value that is wrong, not one still lacking. */
  readonly wrong: boolean;
}

/**
 * The amounts of a draft that differ from what their parts make, as the
 * status bar lists them after its problems: named with their count, as the
 * entries of a menu that leads to each. They never stand in the way.
 */
export interface DraftHints {
  readonly label: string;
  readonly entries: readonly MenuEntry<ProblemTarget>[];
}

/** One hint of a draft, with the field it stands at. */
export interface DraftHint {
  readonly target: Extract<ProblemTarget, { kind: 'field' }>;
  readonly hint: HintView;
  readonly slot: DraftSlot;
}

/**
 * The hints of a draft, in the order of the form.
 *
 * | Draft                          | Hints                          |
 * | ------------------------------ | ------------------------------ |
 * | none                           | none                           |
 * | fields without hints           | none                           |
 * | fields with hints              | each, at its field, in the order of the form |
 */
export function hintsOf(draft: InvoiceDraft | undefined): DraftHint[] {
  return (draft?.slots ?? []).flatMap((slot) =>
    slot.hints.map((hint): DraftHint => ({
      target: { kind: 'field', key: keyOf(slot) },
      hint,
      slot,
    })),
  );
}

/** A value of a draft that the pages show otherwise, with the field it stands at. */
export interface DraftPageDifference {
  readonly target: Extract<ProblemTarget, { kind: 'field' }>;
  readonly difference: PageDifferenceView;
  readonly slot: DraftSlot;
}

/** The values the pages show otherwise than the e-invoice, in the order of the form. */
export function pageDifferencesOf(draft: InvoiceDraft | undefined): DraftPageDifference[] {
  return (draft?.slots ?? []).flatMap((slot) =>
    slot.pageDifference === null
      ? []
      : [{ target: { kind: 'field', key: keyOf(slot) }, difference: slot.pageDifference, slot }],
  );
}

/**
 * What the status bar says of a draft: the state of the invoice in words,
 * and its problems, a list for each source that asks for any, in the order
 * of `PROBLEM_SOURCES`; after them its hints and what its pages show
 * otherwise, where there is any, and how many of its values came from where.
 */
export interface DraftStatus {
  /**
   * Each origin its values have, with the words that count it, and the
   * entries of its menu: a submenu for each section with values of it,
   * whose entries lead to their fields.
   */
  readonly origins: readonly {
    readonly origin: OriginKind;
    readonly text: string;
    readonly entries: readonly MenuEntry<ProblemTarget>[];
  }[];
  readonly text: string;
  readonly problems: readonly SourceProblems[];
  readonly hints: DraftHints | undefined;
  /** The values the pages show otherwise than the e-invoice, listed as the hints are. */
  readonly pageDifferences: DraftHints | undefined;
  /** How many of them are values still lacking, and how many are wrong. */
  readonly missing: number;
  readonly errors: number;
  /** What is to say of the tax law of the draft, where anything is. */
  readonly lawNotice: string | undefined;
  /**
   * Whether no tax law is checked for a reason the user can mend: none was
   * found, the country of the seller is no code of one, or values that name
   * the country differ (`lawToMend`).
   */
  readonly lawToMend: boolean;
  /** Whether the draft becomes an invoice, does not, or could not be checked. */
  readonly conversion: ConversionKind;
  /** Whether an action on the history can be taken back, and one done again. */
  readonly history: HistoryState;
  /** The changes to be taken back or done again one by one, the newest first. */
  readonly historyLists: HistoryLists;
}

/**
 * What asks for a problem to be solved: the standard of the e-invoice, by the
 * profile of the draft, or the tax law checked. The core tells them apart by
 * the kind of the problem; the interface only groups them.
 */
export type ProblemSource = 'standard' | 'taxLaw';

/** The sources in the order they are listed: the standard first, as the form asks for it first. */
export const PROBLEM_SOURCES: readonly ProblemSource[] = ['standard', 'taxLaw'];

/** The name of each source, as the status bar heads its problems with it. */
export const PROBLEM_SOURCE_KEYS: Readonly<Record<ProblemSource, MessageKey>> = {
  standard: 'draft.problemSource.standard',
  taxLaw: TAX_LAW_NAME,
};

/**
 * The source of a problem.
 *
 * | Problem                              | Source   |
 * | ------------------------------------ | -------- |
 * | a value tax law asks for is missing  | tax law  |
 * | any other                            | standard |
 */
export function sourceOf(kind: ProblemKindView): ProblemSource {
  return kind === 'missingByLaw' ? 'taxLaw' : 'standard';
}

/**
 * How many problems are values still lacking, and how many are values that
 * are wrong, by the tone each is shown in (`problemTone`).
 *
 * | Problems                                   | Lacking | Wrong |
 * | ------------------------------------------ | ------- | ----- |
 * | none                                       | 0       | 0     |
 * | a value missing by the standard or by law, | each    | 0     |
 * | an occurrence missing                      |         |       |
 * | a value that is wrong, such as a blank one | 0       | each  |
 * | of fields and of groups, mixed             | each counted by its tone |
 */
export function countByTone(problems: readonly DraftProblem[]): {
  readonly lacking: number;
  readonly wrong: number;
} {
  const wrong = problems.filter((each) => problemTone(each.problem) === 'danger').length;
  return { lacking: problems.length - wrong, wrong };
}

/**
 * What the count of a source says, in the form for one and for more: how
 * many values it still lacks and how many are wrong, each only where there
 * is one.
 *
 * | Lacking | Wrong | Said                       |
 * | ------- | ----- | -------------------------- |
 * | 1       | 0     | 1 is missing               |
 * | 3       | 0     | 3 are missing              |
 * | 0       | 1     | 1 error                    |
 * | 3       | 2     | 3 are missing, 2 errors    |
 * | 0       | 0     | nothing                    |
 */
export function countMessages(lacking: number, wrong: number): Message[] {
  const said = (count: number, one: MessageKey, more: MessageKey): Message[] =>
    count === 0 ? [] : [{ name: count === 1 ? one : more, values: { count } }];
  return [
    ...said(lacking, 'app.problemsLackingOne', 'app.problemsLacking'),
    ...said(wrong, 'app.problemsWrongOne', 'app.problemsWrong'),
  ];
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
 * | becomes an invoice, but no tax law is       | warning |
 * | checked for a reason the user can mend      |         |
 * | becomes an invoice, the tax law checked, or | success |
 * | none by choice or for a country not held    |         |
 */
export function statusTone(status: DraftStatus): StatusTone {
  if (status.conversion === 'failed' || status.errors > 0) {
    return 'danger';
  }
  return status.conversion === 'complete' && status.missing === 0 && !status.lawToMend
    ? 'success'
    : 'warning';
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
