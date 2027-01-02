// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import { LOCALES } from '#lib/i18n/locale.ts';
import { MESSAGES, placeholdersOf } from '#lib/i18n/translate.ts';
import codeLists from '#lib/ipc/bindings/code-lists.json';
import type { CalculationView } from '#lib/ipc/bindings/CalculationView.ts';
import type { DraftEntry } from '#lib/ipc/bindings/DraftEntry.ts';
import type { DraftRefusal } from '#lib/ipc/bindings/DraftRefusal.ts';
import type { EditRefusal } from '#lib/ipc/bindings/EditRefusal.ts';
import type { EmbeddedNote } from '#lib/ipc/bindings/EmbeddedNote.ts';
import type { InvoiceDraft } from '#lib/ipc/bindings/InvoiceDraft.ts';
import type { PageNotes } from '#lib/ipc/bindings/PageNotes.ts';
import type { TaxLawView } from '#lib/ipc/bindings/TaxLawView.ts';
import type { FoundInView } from '#lib/ipc/bindings/FoundInView.ts';

import {
  draftRefusalMessage,
  adjustmentMessage,
  conversionMessage,
  hintCountMessage,
  pageDifferenceCountMessage,
  pageDifferenceMessage,
  hintFormula,
  hintText,
  type HintWords,
  editRefusalMessage,
  embeddedNoteMessages,
  stepFailureMessage,
  occurrenceNumber,
  ORIGIN_KEYS,
  pageNoteMessages,
  pageOf,
  placeOf,
  codeListKey,
  linesOf,
  exampleOf,
  codesInOrder,
  isSystemNamedList,
  suggestionsOf,
  namedCodeListOf,
  systemNamedListOf,
  PROBLEM_KEYS,
  problemTone,
  savedAllMessage,
  isMissingValue,
  keptMessage,
  lawOfChoice,
  lawToMend,
  taxLawCountry,
  representativeMessage,
  taxLawEntries,
  taxLawMessage,
  taxLawName,
  taxLawNames,
  type SaveAllResult,
  type SavedAll,
} from './summary.ts';

// The table of linesOf (summary.ts), row by row.
it.each([
  ['BT-20', 'text', 'several'],
  ['BT-22', 'text', 'several'],
  ['BT-127', 'text', 'several'],
  ['BT-154', 'text', 'several'],
  ['BT-27', 'text', 'asNeeded'],
  ['BT-1', 'identifier', 'one'],
  ['BT-13', 'documentReference', 'one'],
  ['BT-3', 'code', 'one'],
  ['BT-2', 'date', 'one'],
  ['BT-112', 'amount', 'one'],
] as const)('gives the field of %s, of type %s, the lines "%s"', (identifier, dataType, lines) => {
  expect(linesOf({ identifier, dataType })).toBe(lines);
});

it('gives the field of no term one line', () => {
  expect(linesOf(null)).toBe('one');
});

// One of every reason no invoice is read from a file. A reason the core gains
// does not compile in `draftRefusalMessage` before it is added there.
const REFUSALS: readonly DraftRefusal[] = [
  { reason: 'notAFile' },
  { reason: 'unreadable' },
  { reason: 'tooLarge', limitBytes: 64 * 1024 * 1024 },
  { reason: 'notAPdf' },
  { reason: 'encrypted' },
  { reason: 'tooManyPages', pages: 1200, limit: 1000 },
  { reason: 'tooMuchText', limit: 2_000_000 },
  { reason: 'noText' },
  { reason: 'invoiceTooLarge' },
  { reason: 'partTooLarge', limitBytes: 16 * 1024 * 1024 },
  { reason: 'readerFailed' },
  { reason: 'internal' },
];

const NOTHING_LEFT_OUT: PageNotes = { unreadable: 0, offAxis: 0, copied: 0 };

function entry(part: Partial<DraftEntry>): DraftEntry {
  return {
    number: 153,
    term: { identifier: 'BT-153', dataType: 'text' },
    within: [],
    text: 'Sample Item',
    scheme: null,
    origin: 'rule',
    location: null,
    stated: false,
    ...part,
  };
}

describe('draftRefusalMessage', () => {
  it.each(REFUSALS)('gives $reason every value its text asks for', (refusal) => {
    const message = draftRefusalMessage(refusal);
    const given = new Set(Object.keys(message.values ?? {}));

    for (const locale of LOCALES) {
      expect(placeholdersOf(MESSAGES[locale][message.name]), locale).toEqual(given);
    }
  });

  it('gives every refusal a text of its own', () => {
    const keys = REFUSALS.map((refusal) => draftRefusalMessage(refusal).name);

    expect(new Set(keys).size).toBe(REFUSALS.length);
  });
});

// Names groups as a language file would, so that the test does not hang on one.
const GROUP_NAMES_OF_TEST: Readonly<Record<string, string>> = {
  'BG-25': 'Line',
  'BG-32': 'Attribute',
};
const NAMED = (identifier: string, index: number): string =>
  `${GROUP_NAMES_OF_TEST[identifier] ?? identifier} ${occurrenceNumber(index)}`;

describe('placeOf and pageOf', () => {
  it('name nothing for a value of the invoice itself that was found nowhere', () => {
    expect(placeOf(entry({}), NAMED)).toBe('');
    expect(pageOf(entry({}))).toBe('');
  });

  it('count occurrences and pages from one', () => {
    const found = entry({
      within: [
        { occurrence: { group: 25, index: 1, id: 1 }, groupIdentifier: 'BG-25' },
        { occurrence: { group: 32, index: 0, id: 0 }, groupIdentifier: 'BG-32' },
      ],
      location: { page: 0, left: 1, top: 2, right: 3, bottom: 4 },
    });

    expect(placeOf(found, NAMED)).toBe('Line 2, Attribute 1');
    expect(pageOf(found)).toBe('1');
  });
});

describe('pageNoteMessages', () => {
  it('says nothing where nothing was left out', () => {
    expect(pageNoteMessages([])).toEqual([]);
    expect(pageNoteMessages([NOTHING_LEFT_OUT, NOTHING_LEFT_OUT])).toEqual([]);
  });

  it('names every kind that was left out, page by page', () => {
    const messages = pageNoteMessages([
      NOTHING_LEFT_OUT,
      { unreadable: 3, offAxis: 0, copied: 12 },
      { unreadable: 0, offAxis: 40, copied: 0 },
    ]);

    expect(messages).toEqual([
      { name: 'draft.note.unreadable', values: { page: 2, count: 3 } },
      { name: 'draft.note.copied', values: { page: 2, count: 12 } },
      { name: 'draft.note.offAxis', values: { page: 3, count: 40 } },
    ]);
  });

  it('gives every text the values it asks for', () => {
    const messages = pageNoteMessages([{ unreadable: 1, offAxis: 1, copied: 1 }]);

    expect(messages).toHaveLength(3);
    for (const message of messages) {
      const given = new Set(Object.keys(message.values ?? {}));
      for (const locale of LOCALES) {
        expect(placeholdersOf(MESSAGES[locale][message.name]), locale).toEqual(given);
      }
    }
  });
});

describe('the names of the origins', () => {
  it('gives every one a text of its own', () => {
    const texts = Object.values(ORIGIN_KEYS);

    expect(new Set(texts).size).toBe(texts.length);
  });
});

// One of every reason a change of a draft is refused. A reason the core gains
// does not compile in `editRefusalMessage` before it is added there.
const EDIT_REFUSALS: readonly EditRefusal[] = [
  { reason: 'unknownTerm' },
  { reason: 'misplaced' },
  { reason: 'tooLong', limit: 10_000 },
  { reason: 'nothingThere' },
  { reason: 'nothingToRestore' },
  { reason: 'internal' },
];

describe('editRefusalMessage', () => {
  it.each(EDIT_REFUSALS)('gives $reason every value its text asks for', (refusal) => {
    const message = editRefusalMessage(refusal);
    const given = new Set(Object.keys(message.values ?? {}));

    for (const locale of LOCALES) {
      expect(placeholdersOf(MESSAGES[locale][message.name]), locale).toEqual(given);
    }
  });

  it('gives every refusal a text of its own', () => {
    const keys = EDIT_REFUSALS.map((refusal) => editRefusalMessage(refusal).name);

    expect(new Set(keys).size).toBe(EDIT_REFUSALS.length);
  });

  // A value refused when it is confirmed says why in the text a value read
  // gets for the same problem: one case, one text.
  it('says why an invalid value is refused in the text of its problem', () => {
    for (const problem of Object.keys(PROBLEM_KEYS) as (keyof typeof PROBLEM_KEYS)[]) {
      expect(editRefusalMessage({ reason: 'invalid', problem })).toEqual({
        name: PROBLEM_KEYS[problem],
      });
    }
  });
});

// The table of stepFailureMessage (summary.ts), row by row.
describe('stepFailureMessage', () => {
  it.each<EditRefusal>([
    { reason: 'gone' },
    { reason: 'misplaced' },
    { reason: 'nothingThere' },
    { reason: 'nothingToRestore' },
  ])('says of $reason that the place does not exist there', (refusal) => {
    expect(stepFailureMessage(refusal)).toEqual({ name: 'draft.history.placeMissing' });
  });

  it('says anything else as of a change just asked for', () => {
    const refusal: EditRefusal = { reason: 'stillDemanded' };
    expect(stepFailureMessage(refusal)).toEqual(editRefusalMessage(refusal));
  });
});

describe('the texts of the conversion', () => {
  it('give every kind of problem a text of its own', () => {
    const keys = Object.values(PROBLEM_KEYS);

    expect(new Set(keys).size).toBe(keys.length);
    for (const locale of LOCALES) {
      for (const key of keys) {
        expect(placeholdersOf(MESSAGES[locale][key]), `${locale} ${key}`).toEqual(new Set());
      }
    }
  });

  it.each(['creditNoteSign', 'signByTotals'] as const)(
    'give the adjustment %s every value its text asks for',
    (reason) => {
      const message = adjustmentMessage({ reason, written: '-10.00' });

      for (const locale of LOCALES) {
        expect(placeholdersOf(MESSAGES[locale][message.name]), locale).toEqual(
          new Set(['written']),
        );
      }
    },
  );

  // | Conversion | Problems of places and groups | Text               |
  it('say whether a draft becomes an invoice, counting what stands in the way', () => {
    const base: InvoiceDraft = {
      id: 1,
      revision: 0,
      fileName: 'invoice.pdf',
      profile: 'en16931',
      conversion: 'complete',
      slots: [],
      discardable: [],
      kept: [],
      groupProblems: [],
      pages: [],
      pdf: 'drawable',
      unsaved: false,
      history: { steps: [], marker: 0, folders: [], canBack: false, canOn: false },
      savedName: null,
      readOnly: false,
      historyNote: null,
      embeddedNote: null,
      madeFromInvoice: null,
      taxLaw: {
        choice: { kind: 'automatic' },
        detected: { kind: 'country', country: 'DE', found: 'sellerCountry' },
        seller: 'DE',
        kept: null,
        check: { kind: 'checked', country: 'DE' },
        automatic: { kind: 'checked', country: 'DE' },
        countries: [{ country: 'DE', held: true }],
      },
    };
    const slot = {
      number: 1,
      term: null,
      within: [],
      path: [],
      settable: true,
      entries: [],
      read: null,
      added: false,
      problems: ['missing', 'blank'] as const,
      adjustment: null,
      hints: [],
      pageDifference: null,
      offered: false,
      demandedBy: [],
      removal: 'deletes' as const,
      requirement: 'optional' as const,
      requiredByLaw: [],
    };

    expect(conversionMessage(base)).toEqual({ name: 'draft.conversion.complete' });
    expect(conversionMessage({ ...base, conversion: 'failed' })).toEqual({
      name: 'draft.conversion.failed',
    });
    expect(
      conversionMessage({
        ...base,
        conversion: 'incomplete',
        slots: [{ ...slot, problems: [...slot.problems] }],
        discardable: [],
        kept: [],
        groupProblems: [{ groupIdentifier: 'BG-25', within: [], kind: 'missing' }],
      }),
    ).toEqual({ name: 'draft.conversion.incomplete', values: { count: 3 } });
  });
});

describe('problemTone and exampleOf', () => {
  it('show a value still to be filled in as a task and every other problem as an error', () => {
    const tones = Object.keys(PROBLEM_KEYS).map((kind) => [kind, problemTone(kind as never)]);
    const warnings = tones.filter(([, tone]) => tone === 'warning').map(([kind]) => kind);

    expect(warnings).toEqual(['missing', 'missingByLaw', 'gap']);
  });

  it('takes a value missing by the standard or by tax law as missing, and nothing else', () => {
    const missing = Object.keys(PROBLEM_KEYS).filter((kind) => isMissingValue(kind as never));
    expect(missing).toEqual(['missing', 'missingByLaw']);
  });

  // The examples are made and tested in the model; here only that they are
  // found by the identifier of their term, and nothing else is.
  it.each([
    ['BT-2', '2026-11-21'],
    ['BT-5', 'EUR'],
    ['BT-40', 'DE'],
    ['BT-1', undefined],
    ['BT-999', undefined],
    ['toString', undefined],
  ] as const)('gives %s the example %s', (identifier, example) => {
    expect(exampleOf(identifier)).toBe(example);
  });

  it('gives every example its place in the text that shows it', () => {
    for (const locale of LOCALES) {
      expect(placeholdersOf(MESSAGES[locale]['draft.placeholder']), locale).toEqual(
        new Set(['example']),
      );
    }
  });
});

describe('codeListKey', () => {
  it.each([
    ['BT-5', 'draft.codeList.currency'],
    ['BT-40', 'draft.codeList.country'],
    ['BT-151', 'draft.codeList.vatCategory'],
    ['BT-130', 'draft.codeList.unit'],
    ['BT-3', 'draft.codeList.invoiceType'],
    ['BT-1', undefined],
    ['toString', undefined],
  ] as const)('gives %s the text %s', (identifier, key) => {
    expect(codeListKey(identifier)).toBe(key);
  });

  it('names a text for every list the model names', () => {
    for (const identifier of Object.keys(codeLists)) {
      expect(codeListKey(identifier), identifier).toBeDefined();
    }
  });
});

// The tables of namedCodeListOf and systemNamedListOf (summary.ts), row by row.
describe('namedCodeListOf', () => {
  it.each([
    ['BT-151', 'vatCategory'],
    ['BT-3', 'invoiceType'],
    ['BT-130', 'unit'],
    ['BT-5', undefined],
    ['BT-40', undefined],
    ['BT-1', undefined],
    ['toString', undefined],
  ])('gives %s the list %s', (identifier, list) => {
    expect(namedCodeListOf(identifier)).toBe(list);
  });
});

describe('systemNamedListOf', () => {
  it.each([
    ['BT-40', 'country'],
    ['BT-55', 'country'],
    ['BT-5', 'currency'],
    ['BT-151', undefined],
    ['BT-1', undefined],
    ['toString', undefined],
  ])('gives %s the list %s', (identifier, list) => {
    expect(systemNamedListOf(identifier)).toBe(list);
  });
});

// The table of codesInOrder (summary.ts), row by row.
describe('codesInOrder', () => {
  it('puts the codes XRechnung recommends first, marked, under XRechnung', () => {
    const codes = codesInOrder('invoiceType', 'xrechnung');
    expect(codes.slice(0, 2)).toEqual([
      { code: '326', recommended: true },
      { code: '380', recommended: true },
    ]);
    expect(codes.filter((entry) => entry.recommended)).toHaveLength(8);
    expect(codes.map((entry) => entry.code).sort()).toEqual(
      codesInOrder('invoiceType', 'en16931')
        .map((entry) => entry.code)
        .sort(),
    );
  });

  it('keeps the order of the list and marks none under EN 16931', () => {
    const codes = codesInOrder('invoiceType', 'en16931');
    expect(codes[0]).toEqual({ code: '71', recommended: false });
    expect(codes.some((entry) => entry.recommended)).toBe(false);
  });

  it('marks none of a list XRechnung recommends nothing of', () => {
    expect(codesInOrder('unit', 'xrechnung').some((entry) => entry.recommended)).toBe(false);
  });
});

// The tables of suggestionsOf and isSystemNamedList (summary.ts), row by row.
describe('suggestionsOf', () => {
  const none = (): undefined => undefined;
  const byText = (a: string, b: string): number => a.localeCompare(b);

  it('offers what the help lists first, then every other code, each once', () => {
    const first = [{ code: 'C62', name: 'Unit' }];
    const found = suggestionsOf('BT-130', first, none, byText);
    expect(found[0]).toEqual({ code: 'C62', name: 'Unit' });
    expect(found.filter((entry) => entry.code === 'C62')).toHaveLength(1);
    expect(found.length).toBeGreaterThan(2000);
  });

  it('names the other codes as it is told', () => {
    const found = suggestionsOf('BT-40', [], (_list, code) => `name ${code}`, byText);
    expect(found.find((entry) => entry.code === 'DE')).toEqual({ code: 'DE', name: 'name DE' });
  });

  it('offers nothing for a term that takes no codes', () => {
    expect(suggestionsOf('BT-1', [], none, byText)).toEqual([]);
    expect(suggestionsOf('toString', [], none, byText)).toEqual([]);
  });

  it('orders the other codes by their name, a code without one by the code', () => {
    const names: Readonly<Record<string, string>> = { DE: 'b', FR: 'a' };
    const found = suggestionsOf('BT-40', [], (_list, code) => names[code], byText);
    const at = (code: string) => found.findIndex((entry) => entry.code === code);
    expect(at('FR')).toBeLessThan(at('DE'));
  });
});

describe('isSystemNamedList', () => {
  it.each([
    ['country', true],
    ['currency', true],
    ['unit', false],
    ['toString', false],
  ])('says whether the system names %s: %s', (list, named) => {
    expect(isSystemNamedList(list)).toBe(named);
  });
});

// The table of savedAllMessage, row by row.
describe('savedAllMessage', () => {
  const list = (names: readonly string[]): string => names.join(' + ');
  // A text with its values, as the tests read it: the key, and the values
  // in brackets.
  const say = (key: string, values?: Readonly<Record<string, string>>): string =>
    values === undefined ? key : `${key}[${Object.values(values).join(' ')}]`;
  const SAVED_A: SaveAllResult = { kind: 'saved', name: 'a.d2e' };
  const SAVED_B: SaveAllResult = { kind: 'saved', name: 'b.d2e' };
  const NO_FILE: SaveAllResult = { kind: 'skipped', name: 'scan.pdf', reason: 'noFile' };
  const READ_ONLY: SaveAllResult = { kind: 'skipped', name: 'd.d2e', reason: 'readOnly' };
  const FAILED_C: SaveAllResult = { kind: 'failed', name: 'c.d2e' };
  const UNCHANGED: SaveAllResult = { kind: 'unchanged' };
  const CANCELLED: SaveAllResult = { kind: 'cancelled' };

  it.each<[string, readonly SaveAllResult[], SavedAll | undefined]>([
    ['nothing, cancelled before any was saved', [UNCHANGED, CANCELLED], undefined],
    [
      'the files saved to before it was cancelled',
      [SAVED_A, CANCELLED],
      { parts: [{ name: 'app.saveAllSaved', values: { names: 'a.d2e' } }], tone: 'neutral' },
    ],
    ['nothing to save', [UNCHANGED], { parts: [{ name: 'app.saveAllNothing' }], tone: 'neutral' }],
    [
      'the files saved to',
      [SAVED_A, UNCHANGED, SAVED_B],
      {
        parts: [{ name: 'app.saveAllSaved', values: { names: 'a.d2e + b.d2e' } }],
        tone: 'neutral',
      },
    ],
    [
      'each left by its name and why',
      [NO_FILE, READ_ONLY],
      {
        parts: [
          {
            name: 'app.saveAllSkipped',
            values: {
              names:
                'app.saveAllSkippedItem[scan.pdf app.saveAllNoFile] + ' +
                'app.saveAllSkippedItem[d.d2e app.saveAllReadOnly]',
            },
          },
        ],
        tone: 'warning',
      },
    ],
    [
      'each at once, in order, with the worst tone',
      [FAILED_C, NO_FILE, SAVED_A],
      {
        parts: [
          { name: 'app.saveAllSaved', values: { names: 'a.d2e' } },
          {
            name: 'app.saveAllSkipped',
            values: { names: 'app.saveAllSkippedItem[scan.pdf app.saveAllNoFile]' },
          },
          { name: 'app.saveAllFailed', values: { names: 'c.d2e' } },
        ],
        tone: 'danger',
      },
    ],
  ])('says %s', (_case, results, message) => {
    expect(savedAllMessage(results, list, say)).toEqual(message);
  });
});

// The tables of taxLawMessage, taxLawName and taxLawEntries (summary.ts),
// row by row.
describe('the tax law of a draft', () => {
  const name = (code: string): string => `country ${code}`;
  const MENU = 'Tax law';
  const FOUND = (found: FoundInView): string => `found ${found}`;
  const COUNTRIES: TaxLawView['countries'] = [
    { country: 'AT', held: false },
    { country: 'DE', held: true },
  ];
  const found = (country: string): TaxLawView['detected'] => ({
    kind: 'country',
    country,
    found: 'sellerCountry',
  });
  const law = (
    choice: TaxLawView['choice'],
    detected: TaxLawView['detected'],
    check: TaxLawView['check'],
    automatic: TaxLawView['check'] = check,
    seller: string | null = null,
    kept: string | null = null,
  ): TaxLawView => ({ choice, detected, check, automatic, seller, kept, countries: COUNTRIES });
  const GERMANY: TaxLawView['check'] = { kind: 'checked', country: 'DE' };
  const CHOSEN_DE: TaxLawView['choice'] = { kind: 'country', country: 'DE' };
  const AUTOMATIC: TaxLawView['choice'] = { kind: 'automatic' };

  it('says nothing where the law checked agrees with the draft, and names a seller code that is none beside a chosen law', () => {
    expect(taxLawMessage(law(AUTOMATIC, found('DE'), GERMANY), name, MENU, FOUND)).toBeUndefined();
    expect(taxLawMessage(law(CHOSEN_DE, found('DE'), GERMANY), name, MENU, FOUND)).toBeUndefined();
    expect(
      taxLawMessage(law(CHOSEN_DE, { kind: 'nothing' }, GERMANY), name, MENU, FOUND),
    ).toBeUndefined();
    expect(
      taxLawMessage(
        law(CHOSEN_DE, { kind: 'notACountry', code: 'XX' }, GERMANY),
        name,
        MENU,
        FOUND,
      ),
    ).toEqual({
      name: 'draft.taxLaw.chosenNotACountry',
      values: { chosen: 'country DE', what: 'found sellerCountry', code: 'XX' },
    });
  });

  it('says that a law chosen differs from the country found, and where it was found', () => {
    expect(taxLawMessage(law(CHOSEN_DE, found('AT'), GERMANY), name, MENU, FOUND)).toEqual({
      name: 'draft.taxLaw.chosenDiffers',
      values: { chosen: 'country DE', what: 'found sellerCountry', detected: 'country AT' },
    });
    const byVat: TaxLawView['detected'] = {
      kind: 'country',
      country: 'AT',
      found: 'sellerVatIdentifier',
    };
    expect(taxLawMessage(law(CHOSEN_DE, byVat, GERMANY), name, MENU, FOUND)).toEqual({
      name: 'draft.taxLaw.chosenDiffers',
      values: { chosen: 'country DE', what: 'found sellerVatIdentifier', detected: 'country AT' },
    });
    expect(
      taxLawMessage(
        law(CHOSEN_DE, { ...byVat, found: 'taxRepresentativeVatIdentifier' }, GERMANY),
        name,
        MENU,
        FOUND,
      )?.values?.['what'],
    ).toBe('found taxRepresentativeVatIdentifier');
  });

  it('says why no tax law is checked', () => {
    expect(
      taxLawMessage(
        law({ kind: 'unchecked' }, found('DE'), { kind: 'unchecked' }),
        name,
        MENU,
        FOUND,
      ),
    ).toEqual({ name: 'draft.taxLaw.unchecked' });
    expect(
      taxLawMessage(law(AUTOMATIC, { kind: 'nothing' }, { kind: 'noCountry' }), name, MENU, FOUND),
    ).toEqual({ name: 'draft.taxLaw.noCountry', values: { menu: MENU } });
    expect(
      taxLawMessage(
        law(AUTOMATIC, { kind: 'notACountry', code: 'XX' }, { kind: 'notACountry' }),
        name,
        MENU,
        FOUND,
      ),
    ).toEqual({ name: 'draft.taxLaw.notACountry', values: { code: 'XX' } });
    expect(
      taxLawMessage(
        law(AUTOMATIC, found('AT'), { kind: 'notHeld', country: 'AT' }),
        name,
        MENU,
        FOUND,
      ),
    ).toEqual({
      name: 'draft.taxLaw.notHeld',
      values: { country: 'country AT' },
    });
  });

  it('asks to mend the law only where none was found, or no code stands', () => {
    expect(lawToMend(law(AUTOMATIC, found('DE'), GERMANY))).toBe(false);
    expect(lawToMend(law(AUTOMATIC, { kind: 'nothing' }, { kind: 'noCountry' }))).toBe(true);
    expect(
      lawToMend(law(AUTOMATIC, { kind: 'notACountry', code: 'XX' }, { kind: 'notACountry' })),
    ).toBe(true);
    expect(lawToMend(law({ kind: 'unchecked' }, found('DE'), { kind: 'unchecked' }))).toBe(false);
    expect(lawToMend(law(AUTOMATIC, found('AT'), { kind: 'notHeld', country: 'AT' }))).toBe(false);
  });

  it('takes the law of a choice from the choice, and that of automatic from the core', () => {
    const pending = (choice: TaxLawView['choice']): TaxLawView =>
      law(choice, found('AT'), GERMANY, { kind: 'notHeld', country: 'AT' });
    expect(lawOfChoice(pending({ kind: 'unchecked' }))).toEqual({ kind: 'unchecked' });
    expect(lawOfChoice(pending(CHOSEN_DE))).toEqual(GERMANY);
    expect(lawOfChoice(pending(AUTOMATIC))).toEqual({ kind: 'notHeld', country: 'AT' });
    // Automatic chosen, not answered yet: the button names what it will check.
    expect(taxLawName(pending(AUTOMATIC), name)).toEqual({ name: 'draft.taxLaw.buttonNotHeld' });
  });

  it('names the seller beside a law found by the tax representative in another country', () => {
    const byRepresentative: TaxLawView['detected'] = {
      kind: 'country',
      country: 'AT',
      found: 'taxRepresentativeVatIdentifier',
    };
    const notHeld: TaxLawView['check'] = { kind: 'notHeld', country: 'AT' };
    expect(
      representativeMessage(law(AUTOMATIC, byRepresentative, notHeld, notHeld, 'DE'), name, FOUND),
    ).toEqual({
      name: 'draft.taxLaw.byRepresentative',
      values: {
        detected: 'country AT',
        what: 'found taxRepresentativeVatIdentifier',
        sellerWhat: 'found sellerCountry',
        seller: 'country DE',
      },
    });
    expect(
      representativeMessage(law(AUTOMATIC, byRepresentative, notHeld, notHeld, 'AT'), name, FOUND),
    ).toBeUndefined();
    expect(
      representativeMessage(law(AUTOMATIC, byRepresentative, notHeld, notHeld, null), name, FOUND),
    ).toBeUndefined();
    expect(
      representativeMessage(law(AUTOMATIC, found('AT'), notHeld, notHeld, 'DE'), name, FOUND),
    ).toBeUndefined();
    expect(
      representativeMessage(law(CHOSEN_DE, byRepresentative, GERMANY, notHeld, 'DE'), name, FOUND),
    ).toBeUndefined();
  });

  it('lists every name the button may show, a held country and what automatic may come to', () => {
    expect(taxLawNames(law(AUTOMATIC, found('DE'), GERMANY), name)).toEqual([
      'country DE',
      { name: 'draft.taxLaw.buttonNotHeld' },
      { name: 'draft.taxLaw.buttonNotACountry' },
      { name: 'draft.taxLaw.buttonNotDetected' },
      { name: 'draft.taxLaw.buttonDiffers' },
      { name: 'draft.taxLaw.none' },
    ]);
  });

  it('says where values that name the country differ, and asks to mend it', () => {
    for (const where of [
      'sellerCountry',
      'sellerVatIdentifier',
      'taxRepresentativeVatIdentifier',
    ] as const) {
      const differs = law(
        AUTOMATIC,
        { kind: 'differs', found: where },
        { kind: 'differs', found: where },
      );
      expect(taxLawMessage(differs, name, MENU, FOUND)).toEqual({
        name: 'draft.taxLaw.valuesDiffer',
        values: { what: `found ${where}`, menu: MENU },
      });
      expect(lawToMend(differs)).toBe(true);
      expect(taxLawName(differs, name)).toEqual({ name: 'draft.taxLaw.buttonDiffers' });
      expect(taxLawEntries(differs, name, FOUND)[0]?.note).toEqual({
        name: 'draft.taxLaw.valuesDifferNote',
        values: { what: `found ${where}` },
      });
      expect(
        taxLawMessage(
          law(CHOSEN_DE, { kind: 'differs', found: where }, GERMANY),
          name,
          MENU,
          FOUND,
        ),
      ).toEqual({
        name: 'draft.taxLaw.chosenValuesDiffer',
        values: { chosen: 'country DE', what: `found ${where}` },
      });
    }
  });

  it('names a tax law the draft file chose that this version does not check, while automatic', () => {
    const kept = (choice: TaxLawView['choice']): TaxLawView =>
      law(choice, found('DE'), GERMANY, GERMANY, null, 'AT');
    expect(keptMessage(kept(AUTOMATIC), name)).toEqual({
      name: 'draft.taxLaw.keptChoice',
      values: { country: 'country AT' },
    });
    expect(keptMessage(kept(CHOSEN_DE), name)).toBeUndefined();
    expect(keptMessage(law(AUTOMATIC, found('DE'), GERMANY), name)).toBeUndefined();
    const notHeld: TaxLawView['check'] = { kind: 'notHeld', country: 'AT' };
    expect(
      keptMessage(law(AUTOMATIC, found('AT'), notHeld, notHeld, null, 'AT'), name),
    ).toBeUndefined();
  });

  it('names the law of the country found last, checked on while the draft names none', () => {
    const KEPT: TaxLawView['check'] = { kind: 'kept', country: 'DE' };
    const kept = law(AUTOMATIC, { kind: 'nothing' }, KEPT);
    expect(taxLawName(kept, name)).toBe('country DE');
    expect(taxLawMessage(kept, name, MENU, FOUND)).toEqual({
      name: 'draft.taxLaw.kept',
      values: { country: 'country DE', menu: MENU },
    });
    expect(lawToMend(kept)).toBe(false);
    expect(taxLawCountry(kept)).toBe('DE');
  });

  it('names the law chosen as the button shows it', () => {
    expect(taxLawName(law(AUTOMATIC, found('DE'), GERMANY), name)).toBe('country DE');
    expect(
      taxLawName(law(AUTOMATIC, found('AT'), { kind: 'notHeld', country: 'AT' }), name),
    ).toEqual({
      name: 'draft.taxLaw.buttonNotHeld',
    });
    expect(taxLawName(law(AUTOMATIC, { kind: 'nothing' }, { kind: 'noCountry' }), name)).toEqual({
      name: 'draft.taxLaw.buttonNotDetected',
    });
    expect(
      taxLawName(
        law(AUTOMATIC, { kind: 'notACountry', code: 'XX' }, { kind: 'notACountry' }),
        name,
      ),
    ).toEqual({ name: 'draft.taxLaw.buttonNotACountry' });
    expect(taxLawName(law(CHOSEN_DE, found('AT'), GERMANY), name)).toBe('country DE');
    expect(
      taxLawName(law({ kind: 'unchecked' }, found('DE'), { kind: 'unchecked' }), name),
    ).toEqual({ name: 'draft.taxLaw.none' });
  });

  it('lists automatic first, then the countries, then no check', () => {
    const entries = taxLawEntries(law(CHOSEN_DE, found('DE'), GERMANY), name, FOUND);
    expect(entries.map((each) => each.choice)).toEqual([
      { kind: 'automatic' },
      { kind: 'country', country: 'AT' },
      { kind: 'country', country: 'DE' },
      { kind: 'unchecked' },
    ]);
    expect(entries.map((each) => [each.chosen, each.available, each.parted])).toEqual([
      [false, true, false],
      [false, false, true],
      [true, true, false],
      [false, true, true],
    ]);
    expect(entries[0]?.note).toEqual({
      name: 'draft.taxLaw.automaticNote',
      values: { country: 'country DE' },
    });
    expect(entries[1]?.note).toEqual({ name: 'draft.taxLaw.notSupported' });
    expect(entries[2]?.note).toBeUndefined();
  });

  it('notes at automatic what stands that is no code of a country, as the status bar does', () => {
    const [automatic] = taxLawEntries(
      law(AUTOMATIC, { kind: 'notACountry', code: 'Deutschland' }, { kind: 'notACountry' }),
      name,
      FOUND,
    );
    expect(automatic?.note).toEqual({
      name: 'draft.taxLaw.notACountryNote',
      values: { code: 'Deutschland' },
    });
  });

  it('notes at automatic that no country was detected', () => {
    const [automatic] = taxLawEntries(
      law(AUTOMATIC, { kind: 'nothing' }, { kind: 'noCountry' }),
      name,
      FOUND,
    );
    expect(automatic?.chosen).toBe(true);
    expect(automatic?.note).toEqual({ name: 'draft.taxLaw.notDetected' });
  });
});

// The table of hintFormula (summary.ts), row by row, with words that mark
// what was said how.
describe('hintFormula', () => {
  const words: HintWords = {
    amount: (value) => `a${value}`,
    number: (value) => `n${value}`,
    say: (message) => `${message.name}${JSON.stringify(message.values ?? {})}`,
    category: (code) => `c${code}`,
  };
  const percent = (value: string): string =>
    `draft.recalculated.percent${JSON.stringify({ value: `n${value}` })}`;
  const line = (base: string, charges: string, allowances: string): CalculationView => ({
    kind: 'lineNetAmount',
    quantity: '2',
    price: '10.00',
    baseQuantity: base,
    charges,
    allowances,
  });

  it.each<[string, CalculationView, string]>([
    ['a line, base quantity one', line('1', '0', '0'), 'n2 × a10.00'],
    ['a line for a base quantity of five', line('5', '0', '0'), 'n2 × (a10.00 / n5)'],
    [
      'a line with charges and allowances',
      line('1', '1.00', '2.00'),
      'n2 × a10.00 + a1.00 − a2.00',
    ],
    [
      'an allowance',
      { kind: 'adjustmentAmount', base: '200.00', percentage: '10' },
      `a200.00 × ${percent('10')}`,
    ],
    [
      'the tax of a rate',
      { kind: 'taxAmount', taxable: '100.00', rate: '19' },
      `a100.00 × ${percent('19')}`,
    ],
    [
      'the total with VAT',
      { kind: 'totalWithVat', withoutVat: '95.00', vat: '18.05' },
      'a95.00 + a18.05',
    ],
    ['a sum', { kind: 'lineNetSum' }, 'draft.recalculated.lineNetSum{}'],
    [
      'the total without VAT',
      { kind: 'totalWithoutVat', lines: '100.00', charges: '5.00' },
      'a100.00 + a5.00',
    ],
    [
      'the same without charges',
      { kind: 'totalWithoutVat', lines: '100.00', charges: '0' },
      'draft.recalculated.lineNetSum{}',
    ],
    [
      'the amount due',
      { kind: 'amountDue', withVat: '119.00', rounding: '0.01' },
      'a119.00 + a0.01',
    ],
    [
      'the same rounded down',
      { kind: 'amountDue', withVat: '119.00', rounding: '-0.01' },
      'a119.00 − a0.01',
    ],
    [
      'the same without a rounding',
      { kind: 'amountDue', withVat: '119.00', rounding: '0' },
      'draft.recalculated.totalWithVat{}',
    ],
    [
      'a taxable amount gathered by rate',
      { kind: 'taxableAmount', category: 'S', rate: '19' },
      `draft.recalculated.taxableAtRate${JSON.stringify({ category: 'cS', rate: percent('19') })}`,
    ],
    [
      'any other taxable amount',
      { kind: 'taxableAmount', category: 'Z', rate: null },
      `draft.recalculated.taxable${JSON.stringify({ category: 'cZ' })}`,
    ],
  ])('writes %s', (_, calculation, formula) => {
    expect(hintFormula(calculation, words)).toBe(formula);
  });

  it('says the formula, what it makes and what the field holds', () => {
    const text = hintText(
      { calculation: line('1', '0', '0'), calculated: '20.00', written: '20.01' },
      words,
    );
    expect(text).toBe(
      `draft.recalculated.text${JSON.stringify({ formula: 'n2 × a10.00', calculated: 'a20.00', written: 'a20.01' })}`,
    );
  });

  it('says of the amount due that nothing is paid', () => {
    const text = hintText(
      {
        calculation: { kind: 'amountDue', withVat: '671.15', rounding: '0' },
        calculated: '671.15',
        written: '470.15',
      },
      words,
    );
    expect(text).toContain('draft.recalculated.textNothingPaid');
    expect(text).toContain('a470.15');
  });

  it('counts one difference apart from more', () => {
    expect(hintCountMessage(1)).toEqual({ name: 'draft.recalculated.countOne' });
    expect(hintCountMessage(3)).toEqual({ name: 'draft.recalculated.count', values: { count: 3 } });
  });
});

// Every note on an embedded invoice says what it is, and that the draft was
// made of the printed text, with every value its texts ask for.
it.each<EmbeddedNote>([
  { kind: 'lessThanInvoice', profile: 'minimum' },
  { kind: 'lessThanInvoice', profile: 'basicWl' },
  { kind: 'zugferd1' },
  { kind: 'several' },
  { kind: 'damaged' },
  { kind: 'tooLarge', limitBytes: 32 * 1024 * 1024 },
])('says of an embedded invoice of $kind why it is not checked', (note) => {
  const messages = embeddedNoteMessages(note);
  expect(messages.at(-1)).toEqual({ name: 'embedded.note.madeOfText' });
  expect(messages).toHaveLength(2);
  for (const { name, values } of messages) {
    for (const locale of LOCALES) {
      expect(placeholdersOf(MESSAGES[locale][name]), `${locale} ${name}`).toEqual(
        new Set(Object.keys(values ?? {})),
      );
    }
  }
});

// The table of pageDifferenceMessage (summary.ts), row by row.
describe('pageDifferenceMessage', () => {
  const location = { page: 1, left: 0, top: 0, right: 1, bottom: 1 };
  const show = (text: string): string => `s${text}`;
  const values = { printed: 's2', stated: 's1' };

  it.each([
    ['one page', 1, location, { name: 'draft.pageDifference.text', values }],
    [
      'several pages',
      3,
      location,
      { name: 'draft.pageDifference.onPage', values: { ...values, page: 2 } },
    ],
    ['several pages, no place', 3, null, { name: 'draft.pageDifference.text', values }],
  ])('names the page of %s', (_, pages, place, message) => {
    const difference = { stated: '1', printed: '2', location: place };
    expect(pageDifferenceMessage(difference, pages, show)).toEqual(message);
  });

  it('counts one difference apart from more', () => {
    expect(pageDifferenceCountMessage(1)).toEqual({ name: 'draft.pageDifference.countOne' });
    expect(pageDifferenceCountMessage(2)).toEqual({
      name: 'draft.pageDifference.count',
      values: { count: 2 },
    });
  });
});
