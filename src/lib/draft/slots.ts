// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The places of a draft, as the table shows them: one row for each business
// term at the occurrences of the groups it stands in. A place is what the
// user changes, so a place with two values read is one row, and a place whose
// value was removed stays a row, to be brought back.
//
// The application core holds the draft. A row holds what the core answered
// for its place last, and an answer that arrives late is dropped here.

import type { Message } from '#lib/file/summary.ts';
import type { DraftEntry } from '#lib/ipc/bindings/DraftEntry.ts';
import type { EditOutcome } from '#lib/ipc/bindings/EditOutcome.ts';
import type { EntryPlace } from '#lib/ipc/bindings/EntryPlace.ts';
import type { EntryScheme } from '#lib/ipc/bindings/EntryScheme.ts';
import type { GroupOccurrence } from '#lib/ipc/bindings/GroupOccurrence.ts';
import type { InvoiceDraft } from '#lib/ipc/bindings/InvoiceDraft.ts';
import type { KnownTerm } from '#lib/ipc/bindings/KnownTerm.ts';
import type { OriginKind } from '#lib/ipc/bindings/OriginKind.ts';

import { editRefusalMessage, pageOf } from './summary.ts';

/** One place of a draft and what stands there. */
export interface SlotRow {
  /** Tells the place apart from every other place of the draft. */
  readonly key: string;
  /** The number of the business term. */
  readonly number: number;
  /** What the standard says about the term; none for a number that is no term. */
  readonly term: KnownTerm | null;
  /**
   * Whether a value can be set at the place: not for a number that is no
   * term, nor for a term at occurrences of groups it does not stand in. What
   * stands at such a place can only be removed.
   */
  readonly settable: boolean;
  /** The occurrences of the groups the place lies in, outermost first. */
  readonly within: readonly EntryPlace[];
  /** What stands at the place now. */
  readonly entries: readonly DraftEntry[];
  /** What was read there, once the user changed the place; null before. */
  readonly read: readonly DraftEntry[] | null;
  /** The revision of the draft the core answered with for this place last. */
  readonly revision: number;
  /** Why the last change of the place was not made, if it was not. */
  readonly problem: Message | null;
}

/** Where a row stands: the origin of its value, or that it was removed. */
export type RowOrigin = OriginKind | 'removed';

/** What stands between the parts of the key of a place. */
const KEY_SEPARATOR = ' ';
/** What stands between a group and the index of its occurrence in a key. */
const INDEX_SEPARATOR = '.';
/** What stands between two pages of a row. */
const PAGE_SEPARATOR = ', ';

function keyOf(number: number, within: readonly EntryPlace[]): string {
  return [
    String(number),
    ...within.map(
      ({ occurrence }) =>
        `${String(occurrence.group)}${INDEX_SEPARATOR}${String(occurrence.index)}`,
    ),
  ].join(KEY_SEPARATOR);
}

/**
 * The rows of a draft just read, a row for each place, in the order its
 * values are shown in.
 *
 * | Entries                                        | Rows                         |
 * | ---------------------------------------------- | ---------------------------- |
 * | none                                           | none                         |
 * | one at a place                                 | one, with that entry         |
 * | two at one place (candidates)                  | one, with both, in order     |
 * | the same term at two occurrences of a group    | two                          |
 * | two at one place, apart in the list            | one, where the first stands  |
 */
export function slotsOf(draft: InvoiceDraft): SlotRow[] {
  const rows = new Map<string, { first: DraftEntry; entries: DraftEntry[] }>();
  for (const entry of draft.entries) {
    const key = keyOf(entry.number, entry.within);
    const row = rows.get(key);
    if (row === undefined) {
      rows.set(key, { first: entry, entries: [entry] });
    } else {
      row.entries.push(entry);
    }
  }
  return [...rows].map(([key, { first, entries }]) => ({
    key,
    number: first.number,
    term: first.term,
    within: first.within,
    settable: first.settable,
    entries,
    read: null,
    revision: draft.revision,
    problem: null,
  }));
}

/** The occurrences of a place, exactly as the draft named them. */
export function occurrencesOf(row: SlotRow): GroupOccurrence[] {
  return row.within.map((place) => place.occurrence);
}

/**
 * The text the field of a row shows: the value, if one stands there; nothing
 * if none does or if several do, so that the user chooses among them.
 */
export function fieldText(row: SlotRow): string {
  const [only, ...others] = row.entries;
  return only !== undefined && others.length === 0 ? only.text : '';
}

/**
 * The values read at a place that are shown beside its field, each to be
 * taken over: what was read before the user changed the place, or the
 * values found there if there are several.
 */
export function candidatesOf(row: SlotRow): readonly DraftEntry[] {
  if (row.read !== null) {
    return row.read;
  }
  return row.entries.length > 1 ? row.entries : [];
}

/**
 * The scheme sent with a value typed into the field: the field holds only
 * the text, and a value typed over must not lose the scheme it is formed
 * after.
 *
 * | Place                                                  | Scheme sent                  |
 * | ------------------------------------------------------ | ---------------------------- |
 * | one value, with a scheme                               | that one                     |
 * | one value, without a scheme                            | none                         |
 * | no value or several, the values read share a scheme    | that one                     |
 * | no value or several, the values read differ in theirs  | none                         |
 * | no value and nothing read                              | none                         |
 */
export function schemeOf(row: SlotRow): EntryScheme | null {
  const [only, ...others] = row.entries;
  if (only !== undefined && others.length === 0) {
    return only.scheme;
  }
  const [first, ...rest] = candidatesOf(row);
  if (first === undefined) {
    return null;
  }
  const same = rest.every(
    (entry) =>
      entry.scheme?.identifier === first.scheme?.identifier &&
      entry.scheme?.version === first.scheme?.version,
  );
  return same ? first.scheme : null;
}

/**
 * Where the value of a row came from; nothing for several values, each of
 * which names its own beside the field.
 */
export function originOf(row: SlotRow): RowOrigin | null {
  const [only, ...others] = row.entries;
  if (only === undefined) {
    return 'removed';
  }
  return others.length === 0 ? only.origin : null;
}

/**
 * The pages, counted from one, the value of a row was found on. A value the
 * user typed was found on no page: its place is marked where the values read
 * there were found. Several values each name their own page.
 */
export function pagesOf(row: SlotRow): string {
  if (row.entries.length > 1) {
    return '';
  }
  const [only] = row.entries;
  const found = only === undefined ? '' : pageOf(only);
  if (found !== '') {
    return found;
  }
  const pages = (row.read ?? []).map(pageOf).filter((page) => page !== '');
  return [...new Set(pages)].join(PAGE_SEPARATOR);
}

/**
 * A row after the core answered a change of its place. `sentFor` is the
 * draft the change was sent for, `shown` the one shown when the answer
 * arrives.
 *
 * | Answer                                              | Row afterwards                              |
 * | --------------------------------------------------- | ------------------------------------------- |
 * | changed, revision not below the one of the row      | as the answer says, without a problem       |
 * | changed, revision below the one of the row          | unchanged: a later answer is shown already  |
 * | any, while another draft is shown                   | unchanged                                   |
 * | refused                                             | its values unchanged, with the reason       |
 * | superseded                                          | unchanged: the draft is being replaced      |
 */
export function answered(
  row: SlotRow,
  sentFor: number,
  shown: number,
  outcome: EditOutcome,
): SlotRow {
  if (sentFor !== shown) {
    return row;
  }
  switch (outcome.kind) {
    case 'changed':
      if (outcome.slot.revision < row.revision) {
        return row;
      }
      return {
        ...row,
        entries: outcome.slot.entries,
        read: outcome.slot.read,
        revision: outcome.slot.revision,
        problem: null,
      };
    case 'refused':
      return { ...row, problem: editRefusalMessage(outcome.refusal) };
    case 'superseded':
      return row;
  }
}

/** A row whose change could not be sent to the core at all. */
export function failed(row: SlotRow, error: unknown): SlotRow {
  return { ...row, problem: { name: 'draft.edit.failed', values: { detail: String(error) } } };
}
