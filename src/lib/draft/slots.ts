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
import type { GroupPlace } from '#lib/ipc/bindings/GroupPlace.ts';
import type { InvoiceDraft } from '#lib/ipc/bindings/InvoiceDraft.ts';
import type { PageLocation } from '#lib/ipc/bindings/PageLocation.ts';
import type { ProfileKind } from '#lib/ipc/bindings/ProfileKind.ts';
import type { OriginKind } from '#lib/ipc/bindings/OriginKind.ts';
import codeCountries from '#lib/ipc/bindings/code-countries.json';
import schemeCodes from '#lib/ipc/bindings/scheme-codes.json';
import schemeLists from '#lib/ipc/bindings/scheme-lists.json';

import { editRefusalMessage, pageOf } from './summary.ts';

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
/** What stands between a group and what tells its occurrence in a key. */
const OCCURRENCE_SEPARATOR = '.';
/** What marks the count of an occurrence the draft does not have yet. */
const NEW_MARK = '+';
/** What stands between two pages of a row. */
const PAGE_SEPARATOR = ', ';

/**
 * The key of the place of a term at the occurrences named: that of the place
 * the draft shows there, or will show once it is added.
 */
export function placeKey(term: number, within: readonly GroupOccurrence[]): string {
  return [String(term), ...within.map(occurrenceKey)].join(KEY_SEPARATOR);
}

/**
 * What tells an occurrence from the others of its group: its identifier, so
 * that what is known of a place by its key, as what is typed there, stays
 * with the occurrence when one before it is deleted and its count changes.
 * One to be added has none yet, only its count.
 */
export function occurrenceMark({ id, index }: Pick<GroupOccurrence, 'id' | 'index'>): string {
  return id === null ? `${NEW_MARK}${String(index)}` : String(id);
}

function occurrenceKey(occurrence: GroupOccurrence): string {
  return `${String(occurrence.group)}${OCCURRENCE_SEPARATOR}${occurrenceMark(occurrence)}`;
}

/**
 * The key of a group of the draft, at the occurrence named where it repeats:
 * tells it from every other group and occurrence. A place has a key of its
 * own (`placeKey`).
 */
export function groupKey({ group, within }: GroupPlace): string {
  return [String(group), ...within.map(occurrenceKey)].join(KEY_SEPARATOR);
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
 * The text every value at a place says; none where there is no value or they
 * differ. A scheme chosen goes with it at once.
 *
 * | Values at the place                   | Text     |
 * | ------------------------------------- | -------- |
 * | none                                  | none     |
 * | one                                   | its text |
 * | several with the same text, as read   | that one |
 * | twice on the pages                    |          |
 * | several with different texts          | none     |
 */
export function commonText(slot: DraftSlot): string | undefined {
  const [first, ...others] = slot.entries;
  return others.every((entry) => entry.text === first?.text) ? first?.text : undefined;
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

/**
 * Which of the values read at a place the key and the button of its field lead
 * to in the e-invoice, by its order among them; none where that states none. Of
 * several each has a button of its own beside it, and the key leads to the
 * first.
 *
 * | Read at the place                | The key   | The button of the field |
 * | -------------------------------- | --------- | ----------------------- |
 * | one value, as it was or changed  | it        | it                      |
 * | several                          | the first | none                    |
 * | none, or none the e-invoice      | none      | none                    |
 * | states                           |           |                         |
 */
export function statedValue(slot: DraftSlot): number | undefined {
  const at = valuesRead(slot).findIndex((entry) => entry.stated);
  return at < 0 ? undefined : at;
}

/** Whether the field has the button, and no value one of its own. */
export function isStatedAlone(slot: DraftSlot): boolean {
  return valuesRead(slot).length === 1 && statedValue(slot) !== undefined;
}

/** What was read at a place, in its order: set aside, or as it stands. */
function valuesRead(slot: DraftSlot): readonly DraftEntry[] {
  return slot.read ?? slot.entries;
}

/** A list of schemes, as the core names it: of electronic addresses or of identifiers. */
export type SchemeList = keyof typeof schemeCodes;

/** Every scheme the standard allows, by its list, as the core writes them. */
export const SCHEME_CODES: Readonly<Record<SchemeList, readonly string[]>> = schemeCodes;

/**
 * The schemes used across borders that most invoices name, offered right
 * after those of the country at hand: an email address, a GLN and a DUNS
 * number, and among identifiers the Legal Entity Identifier.
 */
export const COMMON_SCHEMES: Readonly<Record<SchemeList, readonly string[]>> = {
  electronicAddress: ['EM', '0088', '0060'],
  identifier: ['0088', '0060', '0199'],
};

/**
 * The schemes a field offers above all others under a profile, by the
 * profile and the business term: under XRechnung the buyer's electronic
 * address is as a rule the Leitweg-ID of the public buyer the invoice goes to.
 */
export const PROFILE_SCHEMES: Readonly<
  Record<ProfileKind, Readonly<Partial<Record<string, readonly string[]>>>>
> = {
  en16931: {},
  xrechnung: { 'BT-49': ['0204'] },
};

/**
 * The countries codes belong to, by list and code, as the core writes them:
 * the schemes a country issues and the reasons for an exemption the law of
 * one country names. A code of no country is not in it.
 */
export const CODE_COUNTRIES: Readonly<Record<string, Readonly<Record<string, readonly string[]>>>> =
  codeCountries;

/**
 * The schemes of a country invoices use most, by country and list, most
 * used first; the country's other schemes follow them by name. A country not
 * named here offers all its schemes by name. For Germany: the Leitweg-ID of
 * public buyers, the German VAT identification number as an address, and the
 * German electronic business address.
 */
export const USUAL_COUNTRY_SCHEMES: Readonly<
  Record<string, Readonly<Partial<Record<SchemeList, readonly string[]>>>>
> = {
  DE: { electronicAddress: ['0204', '9930', '0246'], identifier: ['0204', '0246'] },
};

/** Whether a code of a list belongs to the country. */
export function belongsTo(list: string, code: string, country: string): boolean {
  const countries = Object.hasOwn(CODE_COUNTRIES, list) ? CODE_COUNTRIES[list] : undefined;
  return (
    countries !== undefined &&
    Object.hasOwn(countries, code) &&
    (countries[code] ?? []).includes(country)
  );
}

/**
 * Codes in the order a field offers them: those of the country first, the
 * usual ones of it in their order and the others by name, then the common
 * ones, then all others by name. Each comes once; none is left out.
 *
 * | Country            | Order                                                  |
 * | ------------------ | ------------------------------------------------------ |
 * | `DE`               | the usual ones of Germany, its other ones by name, the common ones not among them, the rest by name |
 * | none               | the common ones, the rest by name                      |
 * | one no code has    | as none                                                |
 * | a common code of the country | among those of the country, not twice        |
 * | a usual one that is not of the list | left out: only codes of the list are offered |
 */
export function codesInCountryOrder(
  list: string,
  codes: readonly string[],
  common: readonly string[],
  country: string | undefined,
  usual: readonly string[],
  compare: (a: string, b: string) => number,
): string[] {
  const ofCountry =
    country === undefined ? [] : codes.filter((code) => belongsTo(list, code, country));
  const usualOfCountry = usual.filter((code) => ofCountry.includes(code));
  const countryOrder = [
    ...usualOfCountry,
    ...ofCountry.filter((code) => !usualOfCountry.includes(code)).sort(compare),
  ];
  const first = [...countryOrder, ...common.filter((code) => !countryOrder.includes(code))];
  const rest = codes.filter((code) => !first.includes(code)).sort(compare);
  return [...first, ...rest];
}

/**
 * The code of a country a draft holds in a business term, such as the
 * seller's (`BT-40`), as the core reads it for the tax law: the text its
 * place says, without the space around it, in capitals.
 *
 * | The place of the term                | Country          |
 * | ------------------------------------ | ---------------- |
 * | says `DE`                            | `DE`             |
 * | says `de` or ` DE `                  | `DE`             |
 * | says `XX`                            | `XX`: no country; no code belongs to it |
 * | says nothing, or only space          | none             |
 * | holds values that differ             | none             |
 * | is not in the draft                  | none             |
 */
export function countryOfTerm(draft: InvoiceDraft, identifier: string): string | undefined {
  const slot = draft.slots.find((place) => place.term?.identifier === identifier);
  const text = slot === undefined ? undefined : commonText(slot)?.trim().toUpperCase();
  return text === '' ? undefined : text;
}

/**
 * The scheme a business term names beside its value: from which list,
 * whether it must, and the business term of the country whose schemes fit
 * it first, if it has one.
 */
export interface TermScheme {
  readonly list: SchemeList;
  readonly required: boolean;
  readonly country: string | null;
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
 * | `BT-49`  | electronic address, required, by the buyer's country (`BT-55`) |
 * | `BT-29`  | identifier, optional, by the seller's country (`BT-40`) |
 * | `BT-60`  | identifier, optional, by no country        |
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
export const ORIGIN_ORDER: readonly OriginKind[] = ['invoice', 'rule', 'derived', 'model', 'user'];

/**
 * The origins that are always named: such a value does not stand in the PDF,
 * which has to be seen whatever the user hides.
 */
const ALWAYS_NAMED: readonly OriginKind[] = ['derived', 'model'];

/**
 * Whether an origin is named, at a field and among the counts, given the
 * setting that shows the origins.
 *
 * | Origin                | Origins shown | Origins hidden |
 * | --------------------- | ------------- | -------------- |
 * | read, entered, stated | named         | not named      |
 * | by the e-invoice      |               |                |
 * | calculated, suggested | named         | named          |
 */
export function originNamed(origin: OriginKind, originsShown: boolean): boolean {
  return originsShown || ALWAYS_NAMED.includes(origin);
}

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
 * Whether a value was read at a place before it was changed: what
 * "Restore" brings back, so it is offered only there. A place that held
 * nothing when it was first changed keeps an empty list, which brings back
 * nothing.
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
