// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The places of a draft, as the table shows them: one row for each business
// term at the occurrences of the groups it stands in. A place is what the
// user changes, so a place with two values read is one row, a place whose
// value was removed stays a row, to be brought back, and a place that lacks a
// value the invoice needs is a row, to be filled.
//
// The application core holds the draft and describes it whole after every
// change. What is shown is the description with the highest revision of the
// draft shown, and beside it why the last change of a place was not made.

import type { Message } from '#lib/file/summary.ts';
import type { DraftEntry } from '#lib/ipc/bindings/DraftEntry.ts';
import type { DraftSlot } from '#lib/ipc/bindings/DraftSlot.ts';
import type { EditOutcome } from '#lib/ipc/bindings/EditOutcome.ts';
import type { EntryScheme } from '#lib/ipc/bindings/EntryScheme.ts';
import type { GroupOccurrence } from '#lib/ipc/bindings/GroupOccurrence.ts';
import type { InvoiceDraft } from '#lib/ipc/bindings/InvoiceDraft.ts';
import type { PageLocation } from '#lib/ipc/bindings/PageLocation.ts';
import type { OriginKind } from '#lib/ipc/bindings/OriginKind.ts';
import schemeCodes from '#lib/ipc/bindings/scheme-codes.json';
import schemeLists from '#lib/ipc/bindings/scheme-lists.json';

import { editRefusalMessage, pageOf } from './summary.ts';

/**
 * Where a row stands: the origin of its value, that it was removed, that it
 * lacks one, that the user added it to fill it, or that it is offered empty
 * and nothing asks for its value.
 */
export type RowOrigin = OriginKind | 'removed' | 'missing' | 'added' | 'empty';

/** What the window shows of a draft. */
export interface Shown {
  /** The draft, as the core described it last. */
  readonly draft: InvoiceDraft;
  /** Why the last change of a place was not made, by the key of the place. */
  readonly problems: ReadonlyMap<string, Message>;
}

/**
 * The key of the draft as a whole, for a change that concerns no single
 * place, such as its profile. No place has it.
 */
export const WHOLE_DRAFT = '';

/** What stands between the parts of the key of a place. */
const KEY_SEPARATOR = ' ';
/** What stands between a group and the index of its occurrence in a key. */
const INDEX_SEPARATOR = '.';
/** What stands between two pages of a row. */
const PAGE_SEPARATOR = ', ';

/**
 * The key of the place of a term at the occurrences named: that of the place
 * the draft shows there, or will show once it is added.
 */
export function placeKey(term: number, within: readonly GroupOccurrence[]): string {
  return [String(term), ...within.map(occurrenceKey)].join(KEY_SEPARATOR);
}

function occurrenceKey(occurrence: GroupOccurrence): string {
  return `${String(occurrence.group)}${INDEX_SEPARATOR}${String(occurrence.index)}`;
}

/**
 * The key of an occurrence of a group that repeats, named by the
 * occurrences around it and itself last: tells it from every other
 * occurrence of the draft. A place has a key of its own (`placeKey`).
 */
export function occurrencesKey(within: readonly GroupOccurrence[]): string {
  return within.map(occurrenceKey).join(KEY_SEPARATOR);
}

/** Tells the place apart from every other place of the draft. */
export function keyOf(slot: DraftSlot): string {
  return placeKey(slot.number, occurrencesOf(slot));
}

/** A draft just read, shown without a problem of a change. */
export function shownOf(draft: InvoiceDraft): Shown {
  return { draft, problems: new Map() };
}

/** The occurrences of a place, exactly as the draft named them. */
export function occurrencesOf(slot: DraftSlot): GroupOccurrence[] {
  return slot.within.map((place) => place.occurrence);
}

/**
 * The text the field of a row shows: the value, if one stands there; nothing
 * if none does or if several do, so that the user chooses among them.
 */
export function fieldText(slot: DraftSlot): string {
  const [only, ...others] = slot.entries;
  return only !== undefined && others.length === 0 ? only.text : '';
}

/**
 * The values read at a place that are shown beside its field, each to be
 * taken over: what was read before the user changed the place, or the
 * values found there if there are several.
 */
export function candidatesOf(slot: DraftSlot): readonly DraftEntry[] {
  if (slot.read !== null) {
    return slot.read;
  }
  return slot.entries.length > 1 ? slot.entries : [];
}

/** A list of schemes, as the core names it: of electronic addresses or of identifiers. */
export type SchemeList = keyof typeof schemeCodes;

/** Every scheme the standard allows, by its list, as the core writes them. */
export const SCHEME_CODES: Readonly<Record<SchemeList, readonly string[]>> = schemeCodes;

/**
 * The schemes most invoices use, offered first and named in the choice: an
 * email address, the Leitweg-ID, the German VAT number, a GLN and a DUNS
 * number. Every other scheme of the list is offered by its code.
 */
export const COMMON_SCHEMES: Readonly<Record<SchemeList, readonly string[]>> = {
  electronicAddress: ['EM', '0204', '9930', '0088', '0060'],
  identifier: ['0088', '0060', '0204'],
};

/** The scheme a business term names beside its value: from which list, and whether it must. */
export interface TermScheme {
  readonly list: SchemeList;
  readonly required: boolean;
}

const TERM_SCHEMES: Readonly<Record<string, TermScheme>> = schemeLists as Record<
  string,
  TermScheme
>;

/**
 * The scheme a business term names beside its value, as the core writes it.
 *
 * | Term     | Scheme                                     |
 * | -------- | ------------------------------------------ |
 * | `BT-49`  | electronic address, required               |
 * | `BT-29`  | identifier, optional                       |
 * | `BT-1`   | none                                       |
 */
export function schemeOfTerm(identifier: string): TermScheme | undefined {
  return Object.hasOwn(TERM_SCHEMES, identifier) ? TERM_SCHEMES[identifier] : undefined;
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
export function schemeOf(slot: DraftSlot): EntryScheme | null {
  const [only, ...others] = slot.entries;
  if (only !== undefined && others.length === 0) {
    return only.scheme;
  }
  const [first, ...rest] = candidatesOf(slot);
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
 * Where the value of a row came from; nothing for several values of
 * different origins, each of which names its own beside the field.
 *
 * | Place                                   | Origin                 |
 * | --------------------------------------- | ---------------------- |
 * | one value                               | its origin             |
 * | several values of one origin            | that origin            |
 * | several values of different origins     | none                   |
 * | none, the user removed what was read    | removed                |
 * | none, never held one, a rule or the law | missing                |
 * | asks for it                             |                        |
 * | none, never held one, offered, and      | empty                  |
 * | nothing asks for it                     |                        |
 * | none, the user added the place          | added                  |
 * | none, added, filled and emptied again   | added                  |
 */
export function originOf(slot: DraftSlot): RowOrigin | null {
  const [only] = slot.entries;
  if (only === undefined) {
    if (slot.added) {
      return 'added';
    }
    if (slot.read !== null) {
      return 'removed';
    }
    const asked = slot.problems.length > 0 || slot.demandedBy.length > 0;
    return slot.offered && !asked ? 'empty' : 'missing';
  }
  return valueOriginOf(slot) ?? null;
}

/**
 * The origin the values of a place share, which its field marks and the
 * status bar counts: the one rule for both. None for a place without a
 * value, or with values of different origins.
 *
 * | Values                                  | Origin            |
 * | --------------------------------------- | ----------------- |
 * | none                                    | none              |
 * | one                                     | its origin        |
 * | several of one origin, as values read that disagree | that origin |
 * | several of different origins            | none              |
 */
export function valueOriginOf(slot: DraftSlot): OriginKind | undefined {
  const [first, ...rest] = slot.entries;
  return rest.every((entry) => entry.origin === first?.origin) ? first?.origin : undefined;
}

/** The origins in the order the status bar counts them: as the values come about. */
export const ORIGIN_ORDER: readonly OriginKind[] = ['rule', 'derived', 'model', 'user'];

/** How many places of a draft hold a value of an origin. */
export interface OriginCount {
  readonly origin: OriginKind;
  readonly count: number;
}

/**
 * How many places of a draft hold a value, by the origin of that value, in
 * the order of `ORIGIN_ORDER`; an origin no place has is left out. A place
 * counts once, by the origin its field marks (`valueOriginOf`).
 *
 * | Draft                                          | Counts                    |
 * | ---------------------------------------------- | ------------------------- |
 * | none                                           | none                      |
 * | 12 places read, 2 calculated, 3 entered        | read 12, calculated 2, entered 3 |
 * | only places read                               | read                      |
 * | a place with two values read                   | read 1                    |
 * | a place removed, missing, empty or added empty | not counted               |
 * | a value read, typed over by the user           | entered                   |
 * | a value suggested                              | suggested                 |
 */
export function originCounts(draft: InvoiceDraft | undefined): OriginCount[] {
  const counted = new Map<OriginKind, number>();
  for (const slot of draft?.slots ?? []) {
    const origin = valueOriginOf(slot);
    if (origin !== undefined) {
      counted.set(origin, (counted.get(origin) ?? 0) + 1);
    }
  }
  return ORIGIN_ORDER.flatMap((origin) => {
    const count = counted.get(origin) ?? 0;
    return count === 0 ? [] : [{ origin, count }];
  });
}

/**
 * Whether a place can be brought back to what was read from the PDF: only
 * where something was read there.
 *
 * | Place                          | Restorable |
 * | ------------------------------ | ---------- |
 * | a value was read there         | yes        |
 * | nothing was read there         | no         |
 */
export function restorable(slot: DraftSlot): boolean {
  return slot.read !== null;
}

/**
 * Whether a value was read at a place before it was changed: what
 * "Restore" brings back. A place that held nothing when it was first
 * changed keeps an empty list, which brings back nothing.
 *
 * | Place                                    | Was read |
 * | ---------------------------------------- | -------- |
 * | never changed (`read` none)              | no       |
 * | changed, held nothing before (`read` []) | no       |
 * | changed, held a value before             | yes      |
 */
export function wasRead(slot: DraftSlot): boolean {
  return (slot.read ?? []).length > 0;
}

/**
 * Whether a place can be deleted from the draft: one with a value, or one
 * the user added. An empty place that was not added is no field to delete.
 *
 * | Place                          | Removable |
 * | ------------------------------ | --------- |
 * | holds a value                  | yes       |
 * | empty, added by the user       | yes       |
 * | empty, not added               | no        |
 */
export function removable(slot: DraftSlot): boolean {
  return slot.entries.length > 0 || slot.added;
}

/**
 * The pages, counted from one, the value of a row was found on. A value the
 * user typed was found on no page: its place is marked where the values read
 * there were found. Several values each name their own page.
 */
export function pagesOf(slot: DraftSlot): string {
  if (slot.entries.length > 1) {
    return '';
  }
  const [only] = slot.entries;
  const found = only === undefined ? '' : pageOf(only);
  if (found !== '') {
    return found;
  }
  const pages = (slot.read ?? []).map(pageOf).filter((page) => page !== '');
  return [...new Set(pages)].join(PAGE_SEPARATOR);
}

/**
 * Whether an answer of the core puts a change into what is shown: a change
 * made, for the draft still shown, and not older than what is shown.
 *
 * | Answer                                   | Shown            | Takes |
 * | ---------------------------------------- | ---------------- | ----- |
 * | changed, the same draft, as new or newer | that draft       | yes   |
 * | changed, the same draft, older           | a later revision | no    |
 * | changed, for another draft               | another draft    | no    |
 * | refused or closed                        | any              | no    |
 */
export function takes(shown: Shown, sentFor: number, outcome: EditOutcome): boolean {
  return (
    sentFor === shown.draft.id &&
    outcome.kind === 'changed' &&
    outcome.draft.revision >= shown.draft.revision
  );
}

/**
 * What is shown after the core answered a change. `key` names the place the
 * change was made at, or the whole draft; `sentFor` the draft it was sent for.
 *
 * | Answer                                              | Shown afterwards                            |
 * | --------------------------------------------------- | ------------------------------------------- |
 * | changed, revision not below the one shown           | the draft of the answer; the place without a problem |
 * | changed, revision below the one shown               | unchanged: a later answer is shown already  |
 * | any, while another draft is shown                   | unchanged                                   |
 * | refused                                             | the draft unchanged, the place with the reason |
 * | closed                                              | unchanged: its tab is being closed          |
 */
export function answered(shown: Shown, key: string, sentFor: number, outcome: EditOutcome): Shown {
  if (sentFor !== shown.draft.id) {
    return shown;
  }
  switch (outcome.kind) {
    case 'changed': {
      if (!takes(shown, sentFor, outcome)) {
        return shown;
      }
      const problems = new Map(shown.problems);
      problems.delete(key);
      return { draft: outcome.draft, problems };
    }
    case 'refused':
      return withProblem(shown, key, editRefusalMessage(outcome.refusal));
    case 'closed':
      return shown;
  }
}

/** What is shown when a change could not be sent to the core at all. */
export function failed(shown: Shown, key: string, sentFor: number, error: unknown): Shown {
  if (sentFor !== shown.draft.id) {
    return shown;
  }
  return withProblem(shown, key, { name: 'draft.edit.failed', values: { detail: String(error) } });
}

function withProblem(shown: Shown, key: string, problem: Message): Shown {
  const problems = new Map(shown.problems);
  problems.set(key, problem);
  return { draft: shown.draft, problems };
}

/** What is shown when a field refuses what was typed into it, before the core is asked. */
export function refusedAtField(shown: Shown, key: string, reason: Message): Shown {
  return withProblem(shown, key, reason);
}

/**
 * What is shown when the user gives up what a field refused, by Escape or by
 * typing the old value again: nothing is said of the place any more.
 */
export function withoutProblem(shown: Shown, key: string): Shown {
  if (!shown.problems.has(key)) {
    return shown;
  }
  const problems = new Map(shown.problems);
  problems.delete(key);
  return { draft: shown.draft, problems };
}

/**
 * What is shown once the notation changes: the refusals of fields are
 * dropped, as the fields drop the texts they concern; what the core said
 * stays.
 */
export function withoutRefusals(shown: Shown, isRefusal: (problem: Message) => boolean): Shown {
  const problems = new Map([...shown.problems].filter(([, problem]) => !isRefusal(problem)));
  return problems.size === shown.problems.size ? shown : { draft: shown.draft, problems };
}

/**
 * Where the values of a place were found on the pages: the values it holds
 * and, once changed, the ones read, each place once. A value typed or worked
 * out has no place.
 *
 * | Values                                         | Places            |
 * | ---------------------------------------------- | ----------------- |
 * | one read on page 0                             | page 0            |
 * | changed: typed, read on page 0                 | page 0 (the read) |
 * | two read, on page 0 and page 1                 | page 0, page 1    |
 * | read on page 0, and the same place read again  | page 0, once      |
 * | typed only                                     | none              |
 */
export function marksOf(slot: DraftSlot): PageLocation[] {
  const places = new Map<string, PageLocation>();
  for (const value of [...slot.entries, ...(slot.read ?? [])]) {
    const place = value.location;
    if (place !== null) {
      places.set(JSON.stringify(place), place);
    }
  }
  return [...places.values()];
}

/** Whether a value read is offered to be taken over, and whether that is still to do. */
export type TakeOver = 'none' | 'offered' | 'taken';

/**
 * Whether a value read beside the field is offered to be taken over. Taking
 * one over sets exactly that value, as typed: it is for choosing among
 * several values. Where one value was read and the user changed it, bringing
 * it back is what restoring does, so nothing is offered beside it.
 *
 * | Place                                             | The value read | Offered |
 * | ------------------------------------------------- | -------------- | ------- |
 * | changed, one value was read                       | that one       | none    |
 * | changed, two were read, the field holds another   | either         | offered |
 * | changed, two were read, the field holds this one  | this one       | taken   |
 * | not changed, two read, the field holds none       | either         | offered |
 */
export function takeOverOf(slot: DraftSlot, candidate: DraftEntry): TakeOver {
  if (slot.read !== null && slot.read.length === 1) {
    return 'none';
  }
  return fieldText(slot) === candidate.text ? 'taken' : 'offered';
}
