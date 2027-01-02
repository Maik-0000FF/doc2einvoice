// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What the interface says about an invoice read from a PDF: which text names
// where a value came from or why a file was refused, where a value stands,
// and what the reader left out of a page. The texts themselves are in the
// language files.

import { fileRefusalMessage, isFileRefusal, type Message } from '#lib/file/summary.ts';
import codeLists from '#lib/ipc/bindings/code-lists.json';
import examples from '#lib/ipc/bindings/examples.json';
import runningTexts from '#lib/ipc/bindings/running-texts.json';
import listedCodes from '#lib/ipc/bindings/listed-codes.json';
import systemNamedCodes from '#lib/ipc/bindings/system-named-codes.json';
import allCodes from '#lib/ipc/bindings/all-codes.json';
import xrechnungRecommended from '#lib/ipc/bindings/xrechnung-recommended-codes.json';
import {
  CODE_NAMES,
  COUNTRY_LIST,
  type MessageKey,
  type NamedCodeList,
  type SystemNamedCodeList,
} from '#lib/i18n/translate.ts';
import type { FieldLines } from '#lib/components/base/fields.ts';
import type { KnownTerm } from '#lib/ipc/bindings/KnownTerm.ts';
import { PARTIAL_PROFILE_NAMES } from '#lib/check/summary.ts';
import type { EmbeddedNote } from '#lib/ipc/bindings/EmbeddedNote.ts';
import { BYTES_PER_MEBIBYTE } from '#lib/file/summary.ts';
import type { DraftEntry } from '#lib/ipc/bindings/DraftEntry.ts';
import type { DataTypeKind } from '#lib/ipc/bindings/DataTypeKind.ts';
import type { DraftRefusal } from '#lib/ipc/bindings/DraftRefusal.ts';
import type { EntryPlace } from '#lib/ipc/bindings/EntryPlace.ts';
import type { AdjustmentReasonKind } from '#lib/ipc/bindings/AdjustmentReasonKind.ts';
import type { AdjustmentView } from '#lib/ipc/bindings/AdjustmentView.ts';
import type { CalculationView } from '#lib/ipc/bindings/CalculationView.ts';
import type { HintView } from '#lib/ipc/bindings/HintView.ts';
import type { PageDifferenceView } from '#lib/ipc/bindings/PageDifferenceView.ts';
import type { EditRefusal } from '#lib/ipc/bindings/EditRefusal.ts';
import type { HistoryNote } from '#lib/ipc/bindings/HistoryNote.ts';
import type { InvoiceDraft } from '#lib/ipc/bindings/InvoiceDraft.ts';
import type { OriginKind } from '#lib/ipc/bindings/OriginKind.ts';
import type { SaveFailure } from '#lib/ipc/bindings/SaveFailure.ts';
import type { PageNotes } from '#lib/ipc/bindings/PageNotes.ts';
import type { ProfileKind } from '#lib/ipc/bindings/ProfileKind.ts';
import type { ProblemKindView } from '#lib/ipc/bindings/ProblemKindView.ts';
import type { MenuEntry } from '#lib/components/base/menu.ts';
import type { FoundInView } from '#lib/ipc/bindings/FoundInView.ts';
import type { TaxLawChoiceView } from '#lib/ipc/bindings/TaxLawChoiceView.ts';
import type { TaxLawView } from '#lib/ipc/bindings/TaxLawView.ts';

import { PLACE_SEPARATOR } from './sections.ts';

/** The text that names where a value came from. */
export const ORIGIN_KEYS: Readonly<Record<OriginKind, MessageKey>> = {
  rule: 'draft.origin.rule',
  derived: 'draft.origin.derived',
  model: 'draft.origin.model',
  user: 'draft.origin.user',
  invoice: 'draft.origin.invoice',
};

/**
 * The word each origin is counted with in the status bar: that of the
 * origin, a suggestion said short, as a count stands in a narrow bar.
 */
export const ORIGIN_COUNT_KEYS: Readonly<Record<OriginKind, MessageKey>> = {
  rule: 'draft.origin.rule',
  derived: 'draft.origin.derived',
  model: 'draft.origin.suggested',
  user: 'draft.origin.user',
  invoice: 'draft.origin.invoice',
};

/** The text that explains each thing the reader leaves out of a page. */
const NOTE_KEYS: Readonly<Record<keyof PageNotes, MessageKey>> = {
  unreadable: 'draft.note.unreadable',
  offAxis: 'draft.note.offAxis',
  copied: 'draft.note.copied',
};

/** The first page, line or occurrence is shown as number one. */
const FIRST_SHOWN = 1;

/** The text that tells the user why no invoice was read from a file. */
export function draftRefusalMessage(refusal: DraftRefusal): Message {
  if (isFileRefusal(refusal)) {
    return fileRefusalMessage(refusal);
  }
  switch (refusal.reason) {
    case 'notAPdf':
      return { name: 'draft.refusal.notAPdf' };
    case 'encrypted':
      return { name: 'draft.refusal.encrypted' };
    case 'tooManyPages':
      return {
        name: 'draft.refusal.tooManyPages',
        values: { pages: refusal.pages, limit: refusal.limit },
      };
    case 'tooMuchText':
      return { name: 'draft.refusal.tooMuchText', values: { limit: refusal.limit } };
    case 'noText':
      return { name: 'draft.refusal.noText' };
    case 'readerFailed':
      return { name: 'draft.refusal.readerFailed' };
    case 'newerDraftFile':
      return { name: 'draft.refusal.newerDraftFile', values: { format: refusal.format } };
    case 'damagedDraftFile':
      return { name: 'draft.refusal.damagedDraftFile' };
    case 'partTooLarge':
      return {
        name: 'draft.refusal.partTooLarge',
        values: { mebibytes: refusal.limitBytes / BYTES_PER_MEBIBYTE },
      };
    case 'invoiceTooLarge':
      return { name: 'draft.refusal.invoiceTooLarge' };
    case 'internal':
      return { name: 'draft.refusal.internal' };
  }
}

/** The number of an occurrence of a group as it is shown: counted from one. */
export function occurrenceNumber(index: number): string {
  return String(index + FIRST_SHOWN);
}

/**
 * Where a value stands, as the groups of the standard name it: each
 * occurrence of a group that repeats, from the outermost in, as `sectionName`
 * names it in the language shown; nothing for a value of the invoice itself.
 * It names the place of an entry or of a row of the table alike.
 */
export function placeOf(
  entry: { readonly within: readonly EntryPlace[] },
  sectionName: (groupIdentifier: string, index: number) => string,
): string {
  return entry.within
    .map((place) => sectionName(place.groupIdentifier, place.occurrence.index))
    .join(PLACE_SEPARATOR);
}

/** The page a value was found on, counted from one; nothing if it was found on none. */
export function pageOf(entry: DraftEntry): string {
  return entry.location === null ? '' : String(entry.location.page + FIRST_SHOWN);
}

/**
 * What the reader left out, a text for every count that is not zero, page by
 * page.
 *
 * | Pages                                   | Texts                            |
 * | --------------------------------------- | -------------------------------- |
 * | nothing left out of any                 | none                             |
 * | one kind left out of one page           | one, with the page and the count |
 * | several kinds left out of one page      | one of each kind, for that page  |
 * | something left out of several pages     | those of each page, in its order |
 */
export function pageNoteMessages(pages: readonly PageNotes[]): Message[] {
  const kinds = Object.keys(NOTE_KEYS) as readonly (keyof PageNotes)[];
  return pages.flatMap((notes, index) =>
    kinds
      .filter((kind) => notes[kind] > 0)
      .map((kind) => ({
        name: NOTE_KEYS[kind],
        values: { page: index + FIRST_SHOWN, count: notes[kind] },
      })),
  );
}

/** The text that tells the user why a change of a draft was not made. */
export function editRefusalMessage(refusal: EditRefusal): Message {
  switch (refusal.reason) {
    case 'unknownTerm':
      return { name: 'draft.edit.refusal.unknownTerm' };
    case 'misplaced':
      return { name: 'draft.edit.refusal.misplaced' };
    case 'tooLong':
      return { name: 'draft.edit.refusal.tooLong', values: { limit: refusal.limit } };
    case 'nothingThere':
      return { name: 'draft.edit.refusal.nothingThere' };
    case 'nothingToRestore':
      return { name: 'draft.edit.refusal.nothingToRestore' };
    case 'gone':
      return { name: 'draft.edit.refusal.gone' };
    case 'stillDemanded':
      return { name: 'draft.edit.refusal.stillDemanded' };
    case 'invalid':
      // The same text as for a value read: one case, one text.
      return { name: PROBLEM_KEYS[refusal.problem] };
    case 'lawNotHeld':
      return { name: 'draft.edit.refusal.lawNotHeld' };
    case 'notACountry':
      return { name: 'draft.edit.refusal.notACountry' };
    case 'internal':
      return { name: 'draft.edit.refusal.internal' };
  }
}

/**
 * The text that tells the user why a step of the history was not made.
 *
 * | The change was refused, as                     | Told                       |
 * | ---------------------------------------------- | -------------------------- |
 * | its section or value is not there where the    | that the place does not    |
 * | step stands                                    | exist there                |
 * | anything else, as the invoice needs the group  | as for a change just asked |
 * | it deletes                                     | for                        |
 */
export function stepFailureMessage(refusal: EditRefusal): Message {
  switch (refusal.reason) {
    case 'gone':
    case 'misplaced':
    case 'nothingThere':
    case 'nothingToRestore':
      return { name: 'draft.history.placeMissing' };
    default:
      return editRefusalMessage(refusal);
  }
}

/** The text that says what keeps a value or a group from going into an invoice. */
export const PROBLEM_KEYS: Readonly<Record<ProblemKindView, MessageKey>> = {
  missing: 'draft.problem.missing',
  missingByLaw: 'draft.problem.missingByLaw',
  conflict: 'draft.problem.conflict',
  blank: 'draft.problem.blank',
  forbiddenCharacter: 'draft.problem.forbiddenCharacter',
  notADate: 'draft.problem.notADate',
  notANumber: 'draft.problem.notANumber',
  tooManyDecimals: 'draft.problem.tooManyDecimals',
  negativePrice: 'draft.problem.negativePrice',
  baseQuantityNotPositive: 'draft.problem.baseQuantityNotPositive',
  lineSignsDisagree: 'draft.problem.lineSignsDisagree',
  totalsDoNotAddUp: 'draft.problem.totalsDoNotAddUp',
  unknownCode: 'draft.problem.unknownCode',
  schemeMissing: 'draft.problem.schemeMissing',
  schemeNotAllowed: 'draft.problem.schemeNotAllowed',
  schemeBlank: 'draft.problem.schemeBlank',
  schemeVersionNotAllowed: 'draft.problem.schemeVersionNotAllowed',
  givenByProfile: 'draft.problem.givenByProfile',
  bothVatPoints: 'draft.problem.bothVatPoints',
  unknownTerm: 'draft.problem.unknownTerm',
  misplaced: 'draft.problem.misplaced',
  gap: 'draft.problem.gap',
  notSupported: 'draft.problem.notSupported',
  notTakenUp: 'draft.problem.notTakenUp',
  unfinished: 'draft.problem.unfinished',
};

/** The text that says why the invoice states a value otherwise than the page. */
const ADJUSTMENT_KEYS: Readonly<Record<AdjustmentReasonKind, MessageKey>> = {
  creditNoteSign: 'draft.adjustment.creditNoteSign',
  signByTotals: 'draft.adjustment.signByTotals',
};

/** The text that says how and why the invoice states a value otherwise. */
export function adjustmentMessage(adjustment: AdjustmentView): Message {
  return { name: ADJUSTMENT_KEYS[adjustment.reason], values: { written: adjustment.written } };
}

/** The signs a recalculated formula is written with, the same in every language. */
const FORMULA = { times: ' × ', divided: ' / ', plus: ' + ', minus: ' − ' } as const;

/** The name of each sum a recalculation holds an amount against. */
const SUM_KEYS = {
  lineNetSum: 'draft.recalculated.lineNetSum',
  allowanceSum: 'draft.recalculated.allowanceSum',
  chargeSum: 'draft.recalculated.chargeSum',
  vatTotal: 'draft.recalculated.vatTotal',
} as const satisfies Partial<Record<CalculationView['kind'], MessageKey>>;

/**
 * How the parts of a recalculation are said: amounts and other numbers in
 * the notation of the user, a message in the language of the user, and a
 * VAT category by its name and code.
 */
export interface HintWords {
  readonly amount: (value: string) => string;
  readonly number: (value: string) => string;
  readonly say: (message: Message) => string;
  readonly category: (code: string) => string;
}

/** Whether a number as a draft writes it is the value given. */
function isValue(text: string, value: number): boolean {
  return Number(text) === value;
}

/**
 * What an amount was recalculated as, written out with its parts; a sum by
 * its name.
 *
 * | Calculation                         | Formula                                  |
 * | ----------------------------------- | ---------------------------------------- |
 * | a line, base quantity one           | `2 × 10,00`                              |
 * | a line for a base quantity of five  | `2 × (10,00 / 5)`                        |
 * | a line with charges and allowances  | `2 × 10,00 + 1,00 − 2,00`, each only     |
 * |                                     | where it is not zero                     |
 * | an allowance or a charge            | `200,00 × 10 %`                          |
 * | the tax of a rate                   | `100,00 × 19 %`                          |
 * | the total with VAT                  | `95,00 + 18,05`                          |
 * | the total without VAT               | `100,00 + 5,00`; without charges the     |
 * |                                     | name of the sum of the lines             |
 * | the amount due                      | `119,00 + 0,01` or `119,00 − 0,01`;      |
 * |                                     | without a rounding the name of the total |
 * | a sum                               | its name: `Summe der Positionsbeträge`   |
 * | a taxable amount gathered by rate   | the category by name and code, at its    |
 * |                                     | rate                                     |
 * | any other taxable amount            | the category by name and code            |
 */
export function hintFormula(calculation: CalculationView, words: HintWords): string {
  const percent = (value: string): string =>
    words.say({ name: 'draft.recalculated.percent', values: { value: words.number(value) } });
  switch (calculation.kind) {
    case 'lineNetAmount': {
      const quantity = words.number(calculation.quantity);
      const price = words.amount(calculation.price);
      const base = words.number(calculation.baseQuantity);
      let formula = isValue(calculation.baseQuantity, 1)
        ? quantity + FORMULA.times + price
        : `${quantity}${FORMULA.times}(${price}${FORMULA.divided}${base})`;
      if (!isValue(calculation.charges, 0)) {
        formula += FORMULA.plus + words.amount(calculation.charges);
      }
      if (!isValue(calculation.allowances, 0)) {
        formula += FORMULA.minus + words.amount(calculation.allowances);
      }
      return formula;
    }
    case 'adjustmentAmount':
      return words.amount(calculation.base) + FORMULA.times + percent(calculation.percentage);
    case 'taxAmount':
      return words.amount(calculation.taxable) + FORMULA.times + percent(calculation.rate);
    case 'totalWithoutVat':
      return isValue(calculation.charges, 0)
        ? words.say({ name: 'draft.recalculated.lineNetSum' })
        : words.amount(calculation.lines) + FORMULA.plus + words.amount(calculation.charges);
    case 'amountDue': {
      const { withVat, rounding } = calculation;
      if (isValue(rounding, 0)) {
        return words.say({ name: 'draft.recalculated.totalWithVat' });
      }
      return rounding.startsWith('-')
        ? words.amount(withVat) + FORMULA.minus + words.amount(rounding.slice(1))
        : words.amount(withVat) + FORMULA.plus + words.amount(rounding);
    }
    case 'totalWithVat':
      return words.amount(calculation.withoutVat) + FORMULA.plus + words.amount(calculation.vat);
    case 'taxableAmount': {
      const category = words.category(calculation.category);
      return calculation.rate === null
        ? words.say({ name: 'draft.recalculated.taxable', values: { category } })
        : words.say({
            name: 'draft.recalculated.taxableAtRate',
            values: { category, rate: percent(calculation.rate) },
          });
    }
    case 'lineNetSum':
    case 'allowanceSum':
    case 'chargeSum':
    case 'vatTotal':
      return words.say({ name: SUM_KEYS[calculation.kind] });
  }
}

/**
 * What a field says of an amount that differs from what its parts make. Of the
 * amount due it says that nothing is paid, as is reckoned with then: a paid
 * amount missing is the likely cause, and the amount due itself right.
 */
export function hintText(hint: HintView, words: HintWords): string {
  return words.say({
    name:
      hint.calculation.kind === 'amountDue'
        ? 'draft.recalculated.textNothingPaid'
        : 'draft.recalculated.text',
    values: {
      formula: hintFormula(hint.calculation, words),
      calculated: words.amount(hint.calculated),
      written: words.amount(hint.written),
    },
  });
}

/**
 * What a field says of a value the pages show otherwise than the e-invoice:
 * that it was read so, as the reading may be wrong. `show` writes a value as the
 * field does.
 *
 * | The PDF has     | Place known | Named           |
 * | --------------- | ----------- | --------------- |
 * | one page        | or not      | the PDF         |
 * | several pages   | yes         | the page by its number |
 * | several pages   | no          | the PDF         |
 */
export function pageDifferenceMessage(
  difference: PageDifferenceView,
  pages: number,
  show: (text: string) => string,
): Message {
  const values = { printed: show(difference.printed), stated: show(difference.stated) };
  return pages > 1 && difference.location !== null
    ? {
        name: 'draft.pageDifference.onPage',
        values: { ...values, page: difference.location.page + 1 },
      }
    : { name: 'draft.pageDifference.text', values };
}

/** How many values the pages show otherwise than the e-invoice, as the status bar says it. */
export function pageDifferenceCountMessage(count: number): Message {
  return count === 1
    ? { name: 'draft.pageDifference.countOne' }
    : { name: 'draft.pageDifference.count', values: { count } };
}

/** How many amounts of a draft differ from what their parts make, as the status bar says it. */
export function hintCountMessage(count: number): Message {
  return count === 1
    ? { name: 'draft.recalculated.countOne' }
    : { name: 'draft.recalculated.count', values: { count } };
}

/**
 * The text that says whether a draft becomes an invoice.
 *
 * | Conversion  | Text                                         |
 * | ----------- | -------------------------------------------- |
 * | complete    | it does                                      |
 * | incomplete  | how many problems stand in the way           |
 * | failed      | the conversion failed, the values are kept   |
 *
 * The count is that of the problems shown: each kind once at each place, and
 * each problem of a group. Totals that do not add up count once for every
 * total they are shown at, though one of them is wrong.
 */
export function conversionMessage(draft: InvoiceDraft): Message {
  switch (draft.conversion) {
    case 'complete':
      return { name: 'draft.conversion.complete' };
    case 'incomplete': {
      const count =
        draft.slots.reduce((sum, slot) => sum + slot.problems.length, 0) +
        draft.groupProblems.length;
      return { name: 'draft.conversion.incomplete', values: { count } };
    }
    case 'failed':
      return { name: 'draft.conversion.failed' };
  }
}

/** The name of the choice to check no tax law, on the button and in its menu. */
const NO_CHECK_NAME: MessageKey = 'draft.taxLaw.none';

/** What the texts name where values that differ were found, as `{what}`. */
export const FOUND_KEYS: Readonly<Record<FoundInView, MessageKey>> = {
  sellerCountry: 'draft.taxLaw.found.sellerCountry',
  sellerVatIdentifier: 'draft.taxLaw.found.sellerVatIdentifier',
  taxRepresentativeVatIdentifier: 'draft.taxLaw.found.taxRepresentativeVatIdentifier',
};

// What the status bar says beside a law chosen by hand that the draft
// disagrees with: the country found elsewhere, or the seller's country that
// is no code, which the choice does not mend.
function chosenMessage(
  law: TaxLawView,
  chosen: string,
  countryName: (code: string) => string,
  foundName: (found: FoundInView) => string,
): Message | undefined {
  const { choice, detected } = law;
  if (choice.kind !== 'country') {
    return undefined;
  }
  switch (detected.kind) {
    case 'country':
      return detected.country === chosen
        ? undefined
        : {
            name: 'draft.taxLaw.chosenDiffers',
            values: {
              chosen: countryName(chosen),
              what: foundName(detected.found),
              detected: countryName(detected.country),
            },
          };
    case 'notACountry':
      return {
        name: 'draft.taxLaw.chosenNotACountry',
        values: {
          chosen: countryName(chosen),
          what: foundName('sellerCountry'),
          code: detected.code,
        },
      };
    case 'differs':
      return {
        name: 'draft.taxLaw.chosenValuesDiffer',
        values: { chosen: countryName(chosen), what: foundName(detected.found) },
      };
    case 'nothing':
      return undefined;
  }
}

/**
 * The text the status bar shows of the tax law of a draft, where there is
 * anything to say: a draft checked against no tax law may lack what one
 * demands, and a mistyped country of the seller must not switch the check off
 * unseen. A law chosen that differs from the country the draft names is said
 * as well, and blocks nothing. `countryName` names a country by its code;
 * `menuName` is the name of the menu of the ribbon a law is chosen in.
 *
 * | Checked             | Chosen     | Detected        | Text                                 |
 * | ------------------- | ---------- | --------------- | ------------------------------------ |
 * | `DE`                | automatic  | `DE`            | none                                 |
 * | `DE`                | `DE`       | `DE`, nothing   | none                                 |
 * | `DE`                | `DE`       | `AT`            | `DE` chosen, and where `AT` was found: |
 * |                     |            |                 | the seller's country or a VAT identifier |
 * | `DE`                | `DE`       | `XX`, no code   | `DE` chosen, `XX` is no country code |
 * | `DE`                | `DE`       | they differ     | `DE` chosen, and where they differ   |
 * | none: so chosen     | unchecked  | anything        | tax law is not checked               |
 * | none: no country    | automatic  | nothing         | none detected, choose one            |
 * | none: no code       | automatic  | `XX`            | that it is no code, with what stands |
 * | none: values differ | automatic  | they differ     | that they differ, and where; choose one |
 * | none: not held      | automatic  | `AT`            | that it is not supported, named      |
 * | none: not held      | `AT`       | anything        | the same                             |
 * | `DE`, kept          | automatic  | nothing now     | none found any more, `DE` found last  |
 * |                     |            |                 | checked on; choose another           |
 */
export function taxLawMessage(
  law: TaxLawView,
  countryName: (code: string) => string,
  menuName: string,
  foundName: (found: FoundInView) => string,
): Message | undefined {
  const noCountry: Message = { name: 'draft.taxLaw.noCountry', values: { menu: menuName } };
  const { check, detected } = law;
  switch (check.kind) {
    case 'checked':
      return chosenMessage(law, check.country, countryName, foundName);
    case 'unchecked':
      return { name: 'draft.taxLaw.unchecked' };
    case 'noCountry':
      return noCountry;
    case 'notACountry':
      return detected.kind === 'notACountry'
        ? { name: 'draft.taxLaw.notACountry', values: { code: detected.code } }
        : noCountry;
    case 'differs':
      return {
        name: 'draft.taxLaw.valuesDiffer',
        values: { what: foundName(check.found), menu: menuName },
      };
    case 'notHeld':
      return { name: 'draft.taxLaw.notHeld', values: { country: countryName(check.country) } };
    case 'kept':
      return {
        name: 'draft.taxLaw.kept',
        values: { country: countryName(check.country), menu: menuName },
      };
  }
}

/**
 * What the status bar says of a tax law the draft file chose that this
 * version does not check yet: it is kept and written back while the draft is
 * checked automatically, and the user has not seen it chosen.
 *
 * | Chosen     | Kept   | Text                                   |
 * | ---------- | ------ | -------------------------------------- |
 * | automatic  | `AT`   | the file chooses `AT`, checked automatically |
 * | automatic, `AT` found and not held | `AT` | none: the status bar says `AT` already |
 * | automatic  | none   | none                                   |
 * | anything else | any | none: the choice gave it up            |
 */
export function keptMessage(
  law: TaxLawView,
  countryName: (code: string) => string,
): Message | undefined {
  const { choice, check, kept } = law;
  // The law found is that country, not held as the kept one is not: the
  // status bar names it once.
  const named = check.kind === 'notHeld' && check.country === kept;
  return choice.kind === 'automatic' && kept !== null && !named
    ? { name: 'draft.taxLaw.keptChoice', values: { country: countryName(kept) } }
    : undefined;
}

/**
 * What the status bar adds where the tax law was found by the tax
 * representative and the seller sits in another country: the law of the
 * place of supply holds, but the seller's country is said beside it, as the
 * user may expect that one.
 *
 * | Chosen     | Found by                | Seller's country | Text                    |
 * | ---------- | ----------------------- | ---------------- | ----------------------- |
 * | automatic  | the representative, `AT` | `DE`           | `AT` by the representative; the seller's is `DE` |
 * | automatic  | the representative, `AT` | `AT`, none     | none                    |
 * | automatic  | the seller, a VAT identifier | anything    | none                    |
 * | a country, unchecked | anything      | anything         | none: the choice says it |
 */
export function representativeMessage(
  law: TaxLawView,
  countryName: (code: string) => string,
  foundName: (found: FoundInView) => string,
): Message | undefined {
  const { choice, detected, seller } = law;
  return choice.kind === 'automatic' &&
    detected.kind === 'country' &&
    detected.found === 'taxRepresentativeVatIdentifier' &&
    seller !== null &&
    seller !== detected.country
    ? {
        name: 'draft.taxLaw.byRepresentative',
        values: {
          detected: countryName(detected.country),
          what: foundName(detected.found),
          sellerWhat: foundName('sellerCountry'),
          seller: countryName(seller),
        },
      }
    : undefined;
}

/**
 * Whether no tax law is checked for a reason the user can mend, so that the
 * status bar asks for it: no country was found, the country of the seller is
 * no code of one, or values that name the country differ. A law not checked
 * by choice, or one the program does not hold yet, leaves nothing to mend.
 *
 * | Checked                          | To mend |
 * | -------------------------------- | ------- |
 * | a law                            | no      |
 * | none: no country, no code, values that differ | yes |
 * | none: so chosen, law not held    | no      |
 */
export function lawToMend(law: TaxLawView): boolean {
  return (
    law.check.kind === 'noCountry' ||
    law.check.kind === 'notACountry' ||
    law.check.kind === 'differs'
  );
}

/**
 * The country whose tax law a draft falls under, as far as it is known: the
 * one checked, or chosen though its law is not held; else the seller's.
 *
 * | Check                            | Country               |
 * | -------------------------------- | --------------------- |
 * | the law of `FR`                  | `FR`                  |
 * | the law of `DE`, kept            | `DE`                  |
 * | chosen, law of `ES` not held     | `ES`                  |
 * | none, seller in `DE`             | `DE`                  |
 * | none, no seller's country        | none                  |
 */
export function taxLawCountry(law: TaxLawView): string | undefined {
  return law.check.kind === 'checked' || law.check.kind === 'notHeld' || law.check.kind === 'kept'
    ? law.check.country
    : (law.seller ?? undefined);
}

/**
 * The law the choice of a draft checks, taken from the choice itself, so that
 * a choice the core has not answered yet is shown as it will be: no check,
 * the country chosen, or what the core says automatic checks.
 *
 * | Chosen     | Checks                              |
 * | ---------- | ----------------------------------- |
 * | unchecked  | none: so chosen                     |
 * | `DE`       | the law of Germany                  |
 * | automatic  | what the core says it checks        |
 */
export function lawOfChoice(law: TaxLawView): TaxLawView['check'] {
  switch (law.choice.kind) {
    case 'unchecked':
      return { kind: 'unchecked' };
    case 'country':
      return { kind: 'checked', country: law.choice.country };
    case 'automatic':
      return law.automatic;
  }
}

// What the button says where automatic checks no law, by why it checks none.
const AUTOMATIC_NAMES = {
  notHeld: 'draft.taxLaw.buttonNotHeld',
  notACountry: 'draft.taxLaw.buttonNotACountry',
  noCountry: 'draft.taxLaw.buttonNotDetected',
  differs: 'draft.taxLaw.buttonDiffers',
} as const satisfies Record<string, MessageKey>;

// The name of what automatic checks: the country, or what came of it.
function automaticName(
  check: TaxLawView['check'],
  countryName: (code: string) => string,
): Message | string {
  switch (check.kind) {
    case 'checked':
      return countryName(check.country);
    case 'notHeld':
      return { name: AUTOMATIC_NAMES.notHeld };
    case 'notACountry':
      return { name: AUTOMATIC_NAMES.notACountry };
    case 'differs':
      return { name: AUTOMATIC_NAMES.differs };
    case 'kept':
      return countryName(check.country);
    case 'noCountry':
    case 'unchecked':
      return { name: AUTOMATIC_NAMES.noCountry };
  }
}

/**
 * Every name the button of the tax law may show (`taxLawName`): each country
 * whose law can be checked, what automatic may come to, and no check. The
 * button keeps the width of the widest, so that nothing beside it moves.
 */
export function taxLawNames(
  law: TaxLawView,
  countryName: (code: string) => string,
): (Message | string)[] {
  return [
    ...law.countries.filter((each) => each.held).map((each) => countryName(each.country)),
    ...Object.values(AUTOMATIC_NAMES).map((name): Message => ({ name })),
    { name: NO_CHECK_NAME },
  ];
}

/**
 * The name of the tax law checked, as the button of the choice shows it:
 * the country alone, so that the button stays narrow; whether it was chosen
 * or found, the menu says, where automatic is ticked and names it.
 *
 * A country is named only where its law is checked (`lawOfChoice`): one
 * found whose law is not held is no law of the draft, and the status bar
 * says why. Automatic that checks nothing says what came of it, never
 * "automatic" alone, which would read as a law that is checked.
 *
 * | Chosen     | Detected          | Checked | Name          |
 * | ---------- | ----------------- | ------- | ------------- |
 * | automatic  | `DE`              | `DE`    | Germany       |
 * | automatic  | `AT`              | none    | Not supported |
 * | automatic  | nothing           | none    | Not detected  |
 * | automatic  | values that differ | none   | Ambiguous     |
 * | automatic  | nothing, `DE` found last | `DE` | Germany: the status bar says it was found last |
 * | automatic  | no code (`XX`)    | none    | No country code |
 * | `DE`       | anything          | `DE`    | Germany       |
 * | unchecked  | anything          | none    | Don't check   |
 */
export function taxLawName(
  law: TaxLawView,
  countryName: (code: string) => string,
): Message | string {
  switch (law.choice.kind) {
    case 'automatic':
      return automaticName(lawOfChoice(law), countryName);
    case 'country':
      return countryName(law.choice.country);
    case 'unchecked':
      return { name: NO_CHECK_NAME };
  }
}

/**
 * The menu of the tax law of a draft, as the ribbon shows it: the law
 * checked on its button, which looks on while one is, and the choices as
 * its entries.
 */
export interface TaxLawMenu {
  readonly label: string;
  readonly on: boolean;
  /** Every text the button may show, so that it keeps the width of the widest. */
  readonly labels: readonly string[];
  readonly entries: readonly MenuEntry<TaxLawChoiceView>[];
}

/** One choice of a tax law, as the menu of the ribbon lists it. */
export interface TaxLawEntry {
  readonly choice: TaxLawChoiceView;
  /** The text of the entry: a message, or the name of a country as it is. */
  readonly label: Message | string;
  /** What is said beside it, such as the country detected. */
  readonly note: Message | undefined;
  readonly chosen: boolean;
  /** Whether it can be chosen: a country whose law is not held cannot. */
  readonly available: boolean;
  /** Whether a line parts it from the entries before it. */
  readonly parted: boolean;
}

/**
 * What the choice of automatic says beside it: what was found, as the status
 * bar says it, so that the two never disagree.
 *
 * | Detected                 | Note                                 |
 * | ------------------------ | ------------------------------------ |
 * | `DE`                     | detected: Germany                    |
 * | `Deutschland`, no code   | no country code: the text, as it stands |
 * | values that differ       | that they differ, and where          |
 * | nothing                  | not detected                         |
 */
function automaticNote(
  detected: TaxLawView['detected'],
  countryName: (code: string) => string,
  foundName: (found: FoundInView) => string,
): Message {
  switch (detected.kind) {
    case 'country':
      return {
        name: 'draft.taxLaw.automaticNote',
        values: { country: countryName(detected.country) },
      };
    case 'notACountry':
      return { name: 'draft.taxLaw.notACountryNote', values: { code: detected.code } };
    case 'differs':
      return { name: 'draft.taxLaw.valuesDifferNote', values: { what: foundName(detected.found) } };
    case 'nothing':
      return { name: 'draft.taxLaw.notDetected' };
  }
}

/**
 * The choices of a tax law, in the order the menu lists them: automatic
 * first, as it is what holds unless the user decides otherwise, then the
 * countries of the core in their order, then no check at the end, as the
 * choice that switches the check off.
 *
 * | Entry              | Note                       | Available     | Chosen                 |
 * | ------------------ | -------------------------- | ------------- | ---------------------- |
 * | automatic          | the country detected, or   | yes           | where chosen so        |
 * |                    | the text that is no code,  |               |                        |
 * |                    | or that none is            |               |                        |
 * | a country held     | none                       | yes           | where that country is  |
 * | a country not held | not supported yet          | no            | never                  |
 * | don't check        | none                       | yes, parted   | where chosen so        |
 */
export function taxLawEntries(
  law: TaxLawView,
  countryName: (code: string) => string,
  foundName: (found: FoundInView) => string,
): TaxLawEntry[] {
  const { choice, detected } = law;
  const automatic: TaxLawEntry = {
    choice: { kind: 'automatic' },
    label: { name: 'draft.taxLaw.automatic' },
    note: automaticNote(detected, countryName, foundName),
    chosen: choice.kind === 'automatic',
    available: true,
    parted: false,
  };
  const countries = law.countries.map((each, index): TaxLawEntry => ({
    choice: { kind: 'country', country: each.country },
    label: countryName(each.country),
    note: each.held ? undefined : { name: 'draft.taxLaw.notSupported' },
    chosen: choice.kind === 'country' && choice.country === each.country,
    available: each.held,
    parted: index === 0,
  }));
  const none: TaxLawEntry = {
    choice: { kind: 'unchecked' },
    label: { name: NO_CHECK_NAME },
    note: undefined,
    chosen: choice.kind === 'unchecked',
    available: true,
    parted: true,
  };
  return [automatic, ...countries, none];
}

/**
 * Whether a problem is a value still to be given, whether the standard or
 * tax law asks for it: such a value a provision of the law names is said by
 * that provision alone.
 *
 * | Problem                                 | A value missing |
 * | --------------------------------------- | --------------- |
 * | missing by the standard, by tax law     | yes             |
 * | an occurrence missing (gap), any other  | no              |
 */
export function isMissingValue(kind: ProblemKindView): boolean {
  return kind === 'missing' || kind === 'missingByLaw';
}

/**
 * How urgently a problem is shown: a value still to be filled in is a task
 * that lies ahead, a value that is wrong is an error.
 *
 * | Problem                                        | Tone     |
 * | ---------------------------------------------- | -------- |
 * | a value or an occurrence the invoice still needs | warning |
 * | a value tax law still asks for                 | warning  |
 * | any other                                      | danger   |
 */
export function problemTone(kind: ProblemKindView): 'warning' | 'danger' {
  return isMissingValue(kind) || kind === 'gap' ? 'warning' : 'danger';
}

/** The examples of values, by the identifier of their term, as the model makes them. */
const EXAMPLES: Readonly<Record<string, string>> = examples;

/**
 * An example of a value of the business term, in the form a draft writes
 * it, if the model gives one: a day, a number, or a code of its list. A text,
 * an identifier or a reference has none.
 *
 * | Identifier                         | Example          |
 * | ---------------------------------- | ---------------- |
 * | a term with an example (`BT-5`)    | it (`EUR`)       |
 * | a term without one (`BT-1`)        | none             |
 * | none the model names, `toString`   | none: only own keys |
 */
export function exampleOf(identifier: string): string | undefined {
  return Object.hasOwn(EXAMPLES, identifier) ? EXAMPLES[identifier] : undefined;
}

/** The code list of each coded term, by its identifier, as the model names it. */
const CODE_LISTS: Readonly<Record<string, string>> = codeLists;

/** The text that says which codes a list holds, by the name of the list. */
const CODE_LIST_KEYS: Readonly<Record<string, MessageKey>> = {
  invoiceType: 'draft.codeList.invoiceType',
  currency: 'draft.codeList.currency',
  country: 'draft.codeList.country',
  vatCategory: 'draft.codeList.vatCategory',
  unit: 'draft.codeList.unit',
  vatPointDate: 'draft.codeList.vatPointDate',
  noteSubject: 'draft.codeList.noteSubject',
  paymentMeans: 'draft.codeList.paymentMeans',
  allowanceReason: 'draft.codeList.allowanceReason',
  chargeReason: 'draft.codeList.chargeReason',
  vatExemptionReason: 'draft.codeList.vatExemptionReason',
};

/**
 * The text that says which codes the business term takes, if its values are
 * codes of a list the model knows.
 *
 * | Identifier                        | Text                       |
 * | --------------------------------- | -------------------------- |
 * | a coded term (`BT-5`)             | that of its list           |
 * | any other term (`BT-1`)           | none                       |
 * | none the model names, `toString`  | none: only own keys        |
 */
export function codeListKey(identifier: string): MessageKey | undefined {
  const list = Object.hasOwn(CODE_LISTS, identifier) ? CODE_LISTS[identifier] : undefined;
  return list !== undefined && Object.hasOwn(CODE_LIST_KEYS, list)
    ? CODE_LIST_KEYS[list]
    : undefined;
}

/**
 * The text that says what kind of value a term takes, by its data type, as
 * the help of a field says it. Every data type has one, or this does not
 * compile.
 */
export const DATA_TYPE_KEYS: Readonly<Record<DataTypeKind, MessageKey>> = {
  amount: 'draft.help.kind.amount',
  unitPriceAmount: 'draft.help.kind.unitPriceAmount',
  quantity: 'draft.help.kind.quantity',
  percentage: 'draft.help.kind.percentage',
  date: 'draft.help.kind.date',
  code: 'draft.help.kind.code',
  identifier: 'draft.help.kind.identifier',
  text: 'draft.help.kind.text',
  documentReference: 'draft.help.kind.documentReference',
  binaryObject: 'draft.help.kind.binaryObject',
};

/**
 * The codes the help of a field lists and a field offers before all others,
 * by their list, in the order the core writes them.
 */
export const LISTED_CODES: Readonly<Partial<Record<NamedCodeList, readonly string[]>>> =
  listedCodes;

/**
 * The list whose codes the interface names, if the business term takes
 * codes of one: the kinds of invoice, the VAT categories, the common units.
 *
 * | Identifier                         | List             |
 * | ---------------------------------- | ---------------- |
 * | a term of a named list (`BT-151`)  | it (`vatCategory`) |
 * | a coded term of another (`BT-5`)   | none: currencies are named by the system |
 * | any other term (`BT-1`)            | none             |
 * | none the model names, `toString`   | none: only own keys |
 */
export function namedCodeListOf(identifier: string): NamedCodeList | undefined {
  const list = Object.hasOwn(CODE_LISTS, identifier) ? CODE_LISTS[identifier] : undefined;
  return list !== undefined && Object.hasOwn(CODE_NAMES.en, list)
    ? (list as NamedCodeList)
    : undefined;
}

/**
 * The codes the help of a field lists with the names the system gives them,
 * by their list, as the core writes them: the member states of the
 * European Union and the most traded currencies.
 */
export const SYSTEM_NAMED_CODES: Readonly<Record<SystemNamedCodeList, readonly string[]>> =
  systemNamedCodes;

/**
 * The list of codes the system names, if the business term takes codes of
 * one.
 *
 * | Identifier                         | List      |
 * | ---------------------------------- | --------- |
 * | a country code (`BT-40`)           | `country` |
 * | a currency code (`BT-5`)           | `currency` |
 * | a term of a named list (`BT-151`)  | none      |
 * | any other term (`BT-1`)            | none      |
 * | none the model names, `toString`   | none: only own keys |
 */
export function systemNamedListOf(identifier: string): SystemNamedCodeList | undefined {
  const list = Object.hasOwn(CODE_LISTS, identifier) ? CODE_LISTS[identifier] : undefined;
  return list !== undefined && Object.hasOwn(SYSTEM_NAMED_CODES, list)
    ? (list as SystemNamedCodeList)
    : undefined;
}

/**
 * The codes XRechnung recommends, by their list, as the core writes them
 * from its rule BR-DE-17: a warning, so the other codes stay valid.
 */
export const XRECHNUNG_RECOMMENDED: Readonly<Partial<Record<NamedCodeList, readonly string[]>>> =
  xrechnungRecommended;

/**
 * The codes of a list in the order the help shows them under a profile:
 * under XRechnung, those it recommends first, in its order, each marked;
 * the rest after them in the order of the list.
 *
 * | List          | Profile    | Order                                  |
 * | ------------- | ---------- | -------------------------------------- |
 * | `invoiceType` | XRechnung  | recommended first, marked; then the rest |
 * | `invoiceType` | EN 16931   | the order of the list, none marked     |
 * | `unit`        | XRechnung  | the order of the list, none marked     |
 */
export function codesInOrder(
  list: NamedCodeList,
  profile: ProfileKind,
): { readonly code: string; readonly recommended: boolean }[] {
  const all = LISTED_CODES[list] ?? [];
  const recommended = profile === 'xrechnung' ? (XRECHNUNG_RECOMMENDED[list] ?? []) : [];
  return [
    ...recommended.map((code) => ({ code, recommended: true })),
    ...all
      .filter((code) => !recommended.includes(code))
      .map((code) => ({ code, recommended: false })),
  ];
}

/** Every code the standard allows, by its list, as the core writes them. */
export const ALL_CODES: Readonly<Record<string, readonly string[]>> = allCodes;

/**
 * The lists whose fields take nothing but their codes, in every field that
 * takes a code of them, such as the country of the seller, of the buyer or
 * of the delivery. A country outside the list is wrong in each, and in
 * that of the seller it would switch the check of the tax law off as well.
 * The lists the conversion checks a code against are closed as well, so
 * that the field refuses what the conversion would. The other lists still
 * leave a code outside them to the conversion and the rules.
 */
export const CLOSED_CODE_LISTS: ReadonlySet<string> = new Set([
  COUNTRY_LIST,
  ...([
    'vatPointDate',
    'noteSubject',
    'paymentMeans',
    'allowanceReason',
    'chargeReason',
    'vatExemptionReason',
  ] satisfies (keyof typeof CODE_LIST_KEYS)[]),
]);

/** The terms whose value is running text, as the core lists them. */
const RUNNING_TEXTS: ReadonlySet<string> = new Set(runningTexts);

/**
 * How many lines the field of a term holds.
 *
 * | Term                                       | Lines                        |
 * | ------------------------------------------ | ---------------------------- |
 * | running text, as the payment terms         | several                      |
 * | any other text, as a name                  | several where its value      |
 * |                                            | holds a line break, else one |
 * | an amount, a day, a code, an identifier, a | one                          |
 * | reference, or no term of the standard      |                              |
 */
export function linesOf(term: KnownTerm | null): FieldLines {
  if (term?.dataType !== 'text') {
    return 'one';
  }
  return RUNNING_TEXTS.has(term.identifier) ? 'several' : 'asNeeded';
}

/** The list of codes a business term takes, if it takes codes of one. */
export function codeListOf(identifier: string): string | undefined {
  return Object.hasOwn(CODE_LISTS, identifier) ? CODE_LISTS[identifier] : undefined;
}

/**
 * The codes a coded field suggests, in the order it offers them: those the
 * help lists first (as the help orders and marks them), then every other
 * code the standard allows, each with its name, in the order of their names.
 *
 * | Term                 | Suggests                                            |
 * | -------------------- | --------------------------------------------------- |
 * | a unit (`BT-130`)    | the common units, then the others by name           |
 * | a country (`BT-40`)  | the member states, then every other country by name |
 * | an invoice type      | every type; under XRechnung the recommended first    |
 * | not coded (`BT-1`)   | nothing                                             |
 */
export function suggestionsOf(
  identifier: string,
  first: readonly {
    readonly code: string;
    readonly name: string;
    readonly note?: string | undefined;
  }[],
  nameOf: (list: string, code: string) => string | undefined,
  compare: (a: string, b: string) => number,
): { code: string; name?: string | undefined; note?: string | undefined }[] {
  const list = codeListOf(identifier);
  if (list === undefined || !Object.hasOwn(ALL_CODES, list)) {
    return [];
  }
  const listed = new Set(first.map((entry) => entry.code));
  const rest = (ALL_CODES[list] ?? [])
    .filter((code) => !listed.has(code))
    .map((code) => ({ code, name: nameOf(list, code) }));
  rest.sort((a, b) => compare(a.name ?? a.code, b.name ?? b.code));
  return [...first, ...rest];
}

/** Whether the system names the codes of a list, as it names countries and currencies. */
export function isSystemNamedList(list: string): list is SystemNamedCodeList {
  return Object.hasOwn(SYSTEM_NAMED_CODES, list);
}

/** What the window says where a draft was not saved, by the reason. */
export const SAVE_FAILURE_TEXT: Readonly<Record<SaveFailure, MessageKey>> = {
  unwritable: 'app.saveFailed',
  tooLarge: 'app.saveTooLarge',
  openElsewhere: 'app.saveOpenElsewhere',
  heldElsewhere: 'app.saveHeldElsewhere',
  internal: 'app.saveInternal',
};

/** What the window says of the history of a draft in its draft file. */
export const HISTORY_NOTE_TEXT: Readonly<Record<HistoryNote, MessageKey>> = {
  damaged: 'draft.historyNote.damaged',
  newer: 'draft.historyNote.newer',
  differs: 'draft.historyNote.differs',
  leftOut: 'draft.historyNote.leftOut',
  backupLeftOut: 'draft.historyNote.backupLeftOut',
  noBackup: 'draft.historyNote.noBackup',
};

/**
 * What a draft says of an invoice its PDF embeds and the program does not
 * check: what it is, and that the draft was made of the printed text.
 */
export function embeddedNoteMessages(note: EmbeddedNote): Message[] {
  const madeOfText: Message = { name: 'embedded.note.madeOfText' };
  switch (note.kind) {
    case 'lessThanInvoice':
      return [
        {
          name: 'embedded.note.lessThanInvoice',
          values: { profile: PARTIAL_PROFILE_NAMES[note.profile] },
        },
        madeOfText,
      ];
    case 'zugferd1':
      return [{ name: 'embedded.note.zugferd1' }, madeOfText];
    case 'several':
      return [{ name: 'refusal.severalInvoices' }, madeOfText];
    case 'damaged':
      return [{ name: 'refusal.embeddedDamaged' }, madeOfText];
    case 'tooLarge':
      return [
        {
          name: 'refusal.embeddedTooLarge',
          values: { mebibytes: note.limitBytes / BYTES_PER_MEBIBYTE },
        },
        madeOfText,
      ];
  }
}

/** Why saving all left a draft with changes unsaved, without asking. */
export type SaveAllSkip = 'noFile' | 'readOnly' | 'changedElsewhere' | 'losesHistory';

/** What saving all came to for one draft. */
export type SaveAllResult =
  | { readonly kind: 'unchanged' }
  /** The user cancelled where it was asked how to save: no other is saved. */
  | { readonly kind: 'cancelled' }
  | { readonly kind: 'saved'; readonly name: string }
  | { readonly kind: 'skipped'; readonly name: string; readonly reason: SaveAllSkip }
  | { readonly kind: 'failed'; readonly name: string };

/** The name of each reason a draft was left unsaved. */
export const SAVE_ALL_SKIP_TEXT: Readonly<Record<SaveAllSkip, MessageKey>> = {
  noFile: 'app.saveAllNoFile',
  readOnly: 'app.saveAllReadOnly',
  changedElsewhere: 'app.saveAllChangedElsewhere',
  losesHistory: 'app.saveAllLosesHistory',
};

/** What stands between the parts of what the status bar says once all drafts were saved. */
export const SAVED_ALL_SEPARATOR = '; ';

/**
 * How long what the status bar says once all drafts were saved stands there:
 * long enough to read a line, short enough not to stand beside what came
 * after it.
 */
export const SAVED_ALL_NOTICE_MS = 8000;

/** What the status bar says once all drafts were saved, part by part. */
export interface SavedAll {
  /** The parts, in the order they are said. */
  readonly parts: readonly Message[];
  /** The tone of the bar: what went worst. */
  readonly tone: 'neutral' | 'warning' | 'danger';
}

/**
 * What the status bar says once all drafts were saved, from what came of
 * each; `list` joins names the way the language does, `say` says a text with
 * its values. Each draft left unsaved is named with its reason, as its tab
 * names it.
 *
 * | Came of the drafts               | Parts said                       | Tone    |
 * | -------------------------------- | -------------------------------- | ------- |
 * | nothing to save                  | all are saved already            | neutral |
 * | cancelled before any was saved   | nothing                          | none    |
 * | some saved                       | the files saved to               | neutral |
 * | some left unsaved                | each by its name, and why        | warning |
 * | some could not be saved          | the files not saved              | danger  |
 * | any of these at once             | each, in the order above         | worst   |
 */
export function savedAllMessage(
  results: readonly SaveAllResult[],
  list: (names: readonly string[]) => string,
  say: (key: MessageKey, values?: Readonly<Record<string, string>>) => string,
): SavedAll | undefined {
  const saved = results.flatMap((result) => (result.kind === 'saved' ? [result.name] : []));
  const skipped = results.flatMap((result) =>
    result.kind === 'skipped'
      ? [
          say('app.saveAllSkippedItem', {
            name: result.name,
            reason: say(SAVE_ALL_SKIP_TEXT[result.reason]),
          }),
        ]
      : [],
  );
  const failed = results.flatMap((result) => (result.kind === 'failed' ? [result.name] : []));
  const parts: Message[] = [];
  if (saved.length > 0) {
    parts.push({ name: 'app.saveAllSaved', values: { names: list(saved) } });
  }
  if (skipped.length > 0) {
    parts.push({ name: 'app.saveAllSkipped', values: { names: list(skipped) } });
  }
  if (failed.length > 0) {
    parts.push({ name: 'app.saveAllFailed', values: { names: list(failed) } });
  }
  if (parts.length === 0) {
    if (results.some((result) => result.kind === 'cancelled')) {
      return undefined;
    }
    parts.push({ name: 'app.saveAllNothing' });
  }
  const tone = failed.length > 0 ? 'danger' : skipped.length > 0 ? 'warning' : 'neutral';
  return { parts, tone };
}
