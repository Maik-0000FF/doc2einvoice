// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import type { DraftEntry } from '#lib/ipc/bindings/DraftEntry.ts';
import type { DraftSlot } from '#lib/ipc/bindings/DraftSlot.ts';
import type { EntryPlace } from '#lib/ipc/bindings/EntryPlace.ts';
import type { EntryScheme } from '#lib/ipc/bindings/EntryScheme.ts';
import type { EditOutcome } from '#lib/ipc/bindings/EditOutcome.ts';
import type { InvoiceDraft } from '#lib/ipc/bindings/InvoiceDraft.ts';

import { isFieldRefusal } from './fields.ts';
import {
  answered,
  candidatesOf,
  isStatedAlone,
  statedValue,
  commonText,
  failed,
  fieldText,
  keyOf,
  marksOf,
  occurrencesOf,
  originCounts,
  originNamed,
  pagesOf,
  placeKey,
  removable,
  schemeOf,
  type Shown,
  shownOf,
  takeOverOf,
  takes,
  valueOriginOf,
  wasRead,
  WHOLE_DRAFT,
  withoutProblem,
  withoutRefusals,
  belongsTo,
  CODE_COUNTRIES,
  codesInCountryOrder,
  countryOfTerm,
  COMMON_SCHEMES,
  USUAL_COUNTRY_SCHEMES,
  SCHEME_CODES,
  schemeOfTerm,
} from './slots.ts';

const INVOICE_NUMBER = 1;
const ITEM_NAME = 153;
const LINE = 25;
const DRAFT = 7;
const OTHER_DRAFT = 8;

const ROUTING: EntryScheme = { identifier: '0088', version: null };
const OTHER_ROUTING: EntryScheme = { identifier: '0204', version: null };

function line(index: number): EntryPlace {
  return { occurrence: { group: LINE, index, id: index }, groupIdentifier: 'BG-25' };
}

// The table of statedValue and isStatedAlone (slots.ts), row by row.
describe('the values an e-invoice states', () => {
  const stated = { origin: 'invoice', stated: true } as const;
  const typed = { origin: 'user', stated: false } as const;

  it.each([
    ['one as it was', [entry(stated)], null, 0, true],
    ['one changed', [entry(typed)], [entry(stated)], 0, true],
    ['one removed', [], [entry(stated)], 0, true],
    ['several', [entry(stated), entry(stated)], null, 0, false],
    ['several, only the second with a place', [], [entry(typed), entry(stated)], 1, false],
    ['none, one typed', [entry(typed)], null, undefined, false],
    ['none, one typed where nothing stood', [entry(typed)], [], undefined, false],
    ['nothing', [], null, undefined, false],
  ] as const)('are told of %s', (_, entries, read, value, alone) => {
    const at = { ...slot({}), entries: [...entries], read: read === null ? null : [...read] };
    expect(statedValue(at)).toBe(value);
    expect(isStatedAlone(at)).toBe(alone);
  });
});

function entry(part: Partial<DraftEntry>): DraftEntry {
  return {
    number: INVOICE_NUMBER,
    term: { identifier: 'BT-1', dataType: 'identifier' },
    within: [],
    text: 'RE-1',
    scheme: null,
    origin: 'rule',
    location: null,
    stated: false,
    ...part,
  };
}

function onPage(page: number): DraftEntry['location'] {
  return { page, left: 1, top: 2, right: 3, bottom: 4 };
}

function slot(part: Partial<DraftSlot>): DraftSlot {
  return {
    number: INVOICE_NUMBER,
    term: { identifier: 'BT-1', dataType: 'identifier' },
    within: [],
    path: [],
    settable: true,
    entries: [entry({})],
    read: null,
    added: false,
    problems: [],
    adjustment: null,
    hints: [],
    pageDifference: null,
    offered: false,
    demandedBy: [],
    removal: 'deletes',
    requirement: 'optional',
    requiredByLaw: [],
    ...part,
  };
}

function draft(part: Partial<InvoiceDraft>): InvoiceDraft {
  return {
    id: DRAFT,
    revision: 1,
    fileName: 'invoice.pdf',
    profile: 'en16931',
    conversion: 'incomplete',
    slots: [slot({})],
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
    ...part,
  };
}

describe('placeKey', () => {
  it('names an occurrence by its identifier, whatever its count is', () => {
    const at = (index: number, id: number | null) => [{ group: LINE, index, id }];
    expect(placeKey(153, at(3, 2))).toBe(placeKey(153, at(1, 2)));
    expect(placeKey(153, at(1, 2))).not.toBe(placeKey(153, at(1, 1)));
    // One to be added is none the draft has, though it has the same number.
    expect(placeKey(153, at(2, null))).not.toBe(placeKey(153, at(2, 2)));
  });
});

// The table of takes (slots.ts), row by row.
describe('takes', () => {
  const shown = shownOf(draft({ revision: 2 }));
  const changed = (part: Partial<InvoiceDraft>): EditOutcome => ({
    kind: 'changed',
    draft: draft(part),
  });

  it('takes a change for the draft shown, as new as it or newer', () => {
    expect(takes(shown, DRAFT, changed({ revision: 3 }))).toBe(true);
    expect(takes(shown, DRAFT, changed({ revision: 2 }))).toBe(true);
  });

  it('takes no change older than what is shown', () => {
    expect(takes(shown, DRAFT, changed({ revision: 1 }))).toBe(false);
  });

  it('takes no change for another draft', () => {
    expect(takes(shown, OTHER_DRAFT, changed({ id: OTHER_DRAFT, revision: 3 }))).toBe(false);
  });

  it('takes no refusal and nothing of a closed draft', () => {
    expect(takes(shown, DRAFT, { kind: 'closed' })).toBe(false);
  });
});

describe('keyOf and occurrencesOf', () => {
  it('tell every place apart and name its occurrences as the draft does', () => {
    const places = [
      slot({}),
      slot({ number: ITEM_NAME, within: [line(0)] }),
      slot({ number: ITEM_NAME, within: [line(1)] }),
    ];

    expect(new Set(places.map(keyOf)).size).toBe(places.length);
    expect(places.map(keyOf)).not.toContain(WHOLE_DRAFT);
    expect(occurrencesOf(places[1] ?? slot({}))).toEqual([{ group: LINE, index: 0, id: 0 }]);
  });
});

describe('what a row shows', () => {
  const read = entry({ location: onPage(0) });
  const derived = entry({ text: 'RE-7', origin: 'derived', location: onPage(2) });
  const typed = entry({ text: 'RE-2', origin: 'user' });
  const emptied = entry({ text: '', origin: 'user' });
  // A provision of tax law, as the core cites it.
  const PROVISION = { source: '§ 14 Abs. 4 Satz 1 Nr. 1 UStG', or: [] };

  // | Place                           | Field   | Origin    | Pages  | Candidates     |
  const table: [string, Partial<DraftSlot>, string, string | null, string, DraftEntry[]][] = [
    ['one read', { entries: [read] }, 'RE-1', 'rule', '1', []],
    ['two read', { entries: [read, derived] }, '', null, '', [read, derived]],
    ['removed', { entries: [], read: [read] }, '', null, '1', [read]],
    ['missing', { entries: [] }, '', null, '', []],
    ['typed empty', { entries: [emptied], read: [read] }, '', 'user', '1', [read]],
    [
      'typed over two',
      { entries: [typed], read: [read, derived] },
      'RE-2',
      'user',
      '1, 3',
      [read, derived],
    ],
    ['typed where none', { entries: [typed], read: [] }, 'RE-2', 'user', '', []],
    ['added', { entries: [], added: true }, '', null, '', []],
    ['added, emptied again', { entries: [], read: [], added: true }, '', null, '', []],
    ['added and filled', { entries: [typed], read: [], added: true }, 'RE-2', 'user', '', []],
    ['offered, nothing asks', { entries: [], offered: true }, '', null, '', []],
    [
      'offered, a rule asks',
      { entries: [], offered: true, problems: ['missing'] },
      '',
      null,
      '',
      [],
    ],
    [
      'offered, the law asks',
      { entries: [], offered: true, demandedBy: [PROVISION] },
      '',
      null,
      '',
      [],
    ],
    ['the law asks', { entries: [], demandedBy: [PROVISION] }, '', null, '', []],
    ['offered and filled', { entries: [typed], offered: true }, 'RE-2', 'user', '', []],
  ];

  it.each(table)('%s', (_, part, field, origin, pages, candidates) => {
    const place = slot(part);
    expect(fieldText(place)).toBe(field);
    expect(valueOriginOf(place) ?? null).toBe(origin);
    expect(pagesOf(place)).toBe(pages);
    expect(candidatesOf(place)).toEqual(candidates);
  });
});

// The table of originNamed (slots.ts), row by row.
describe('originNamed', () => {
  it.each([
    ['rule', true, false],
    ['user', true, false],
    ['derived', true, true],
    ['model', true, true],
  ] as const)('%s: named while shown %s, while hidden %s', (origin, shown, hidden) => {
    expect(originNamed(origin, true)).toBe(shown);
    expect(originNamed(origin, false)).toBe(hidden);
  });
});

// The table of commonText (slots.ts), row by row.
describe('commonText', () => {
  it.each<[string, DraftSlot['entries'], string | undefined]>([
    ['no value', [], undefined],
    ['one value', [entry({ text: 'a' })], 'a'],
    ['the same text twice', [entry({ text: 'a' }), entry({ text: 'a' })], 'a'],
    ['different texts', [entry({ text: 'a' }), entry({ text: 'b' })], undefined],
  ])('%s', (_case, entries, text) => {
    expect(commonText(slot({ entries }))).toBe(text);
  });
});

describe('schemeOf', () => {
  const withScheme = entry({ scheme: ROUTING });
  const otherScheme = entry({ text: 'RE-7', scheme: OTHER_ROUTING });

  const table: [string, Partial<DraftSlot>, EntryScheme | null][] = [
    ['one value with a scheme', { entries: [withScheme] }, ROUTING],
    ['one value without a scheme', { entries: [entry({})] }, null],
    ['removed, the read share a scheme', { entries: [], read: [withScheme, withScheme] }, ROUTING],
    ['several sharing a scheme', { entries: [withScheme, { ...withScheme, text: 'x' }] }, ROUTING],
    ['several differing in their schemes', { entries: [withScheme, otherScheme] }, null],
    ['nothing and nothing read', { entries: [], read: [] }, null],
  ];

  it.each(table)('%s', (_, part, scheme) => {
    expect(schemeOf(slot(part))).toEqual(scheme);
  });
});

describe('answered', () => {
  const place = keyOf(slot({}));
  const before: Shown = {
    draft: draft({}),
    problems: new Map([[place, { name: 'draft.edit.refusal.internal' }]]),
  };

  it('shows the draft a change answers with and drops the problem of its place', () => {
    const later = draft({ revision: 2, conversion: 'complete' });

    const after = answered(before, place, DRAFT, { kind: 'changed', draft: later });

    expect(after.draft).toBe(later);
    expect(after.problems.has(place)).toBe(false);
  });

  it('drops an answer whose revision is below the one shown', () => {
    const after = answered(before, place, DRAFT, {
      kind: 'changed',
      draft: draft({ revision: 0 }),
    });

    expect(after).toBe(before);
  });

  it('drops an answer for a draft that is no longer shown', () => {
    const after = answered(before, place, OTHER_DRAFT, {
      kind: 'changed',
      draft: draft({ id: OTHER_DRAFT, revision: 5 }),
    });

    expect(after).toBe(before);
  });

  it('keeps the draft and names why a change was refused', () => {
    const after = answered(shownOf(draft({})), place, DRAFT, {
      kind: 'refused',
      refusal: { reason: 'tooLong', limit: 10 },
    });

    expect(after.problems.get(place)).toEqual({
      name: 'draft.edit.refusal.tooLong',
      values: { limit: 10 },
    });
  });

  it('passes over the answer for a closed draft', () => {
    expect(answered(before, place, DRAFT, { kind: 'closed' })).toBe(before);
  });

  it('names a change that could not be sent, for the draft it was meant for', () => {
    const shown = shownOf(draft({}));

    expect(
      failed(shown, WHOLE_DRAFT, DRAFT, new Error('no core')).problems.get(WHOLE_DRAFT),
    ).toEqual({
      name: 'draft.edit.failed',
      values: { detail: 'Error: no core' },
    });
    expect(failed(shown, WHOLE_DRAFT, OTHER_DRAFT, new Error('no core'))).toBe(shown);
  });
});

describe('withoutProblem', () => {
  it('forgets what was said of a place, and leaves what is shown alone where nothing was', () => {
    const place = keyOf(slot({}));
    const said: Shown = {
      draft: draft({}),
      problems: new Map([[place, { name: 'draft.read.unreadableDay', values: { example: 'x' } }]]),
    };

    expect(withoutProblem(said, place).problems.has(place)).toBe(false);
    const quiet = shownOf(draft({}));
    expect(withoutProblem(quiet, place)).toBe(quiet);
  });
});

describe('withoutRefusals', () => {
  it('drops the refusals of fields, keeps what the core said, and leaves a quiet view alone', () => {
    const said: Shown = {
      draft: draft({}),
      problems: new Map([
        ['typed', { name: 'draft.read.ambiguousNumber', values: {} }],
        ['answered', { name: 'draft.edit.failed', values: { detail: 'x' } }],
      ]),
    };

    expect([...withoutRefusals(said, isFieldRefusal).problems.keys()]).toEqual(['answered']);
    const quiet = shownOf(draft({}));
    expect(withoutRefusals(quiet, isFieldRefusal)).toBe(quiet);
  });
});

describe('marksOf', () => {
  const typed = entry({ origin: 'user', location: null, stated: false });
  it.each([
    ['one read on page 0', slot({ entries: [entry({ location: onPage(0) })] }), [0]],
    [
      'changed: typed, read on page 0',
      slot({ entries: [typed], read: [entry({ location: onPage(0) })] }),
      [0],
    ],
    [
      'two read, on page 0 and page 1',
      slot({ entries: [entry({ location: onPage(0) }), entry({ location: onPage(1) })] }),
      [0, 1],
    ],
    [
      'the same place twice',
      slot({ entries: [entry({ location: onPage(0) })], read: [entry({ location: onPage(0) })] }),
      [0],
    ],
    ['typed only', slot({ entries: [typed] }), []],
  ])('marks %s on pages %j', (_case, place, pages) => {
    expect(marksOf(place).map((mark) => mark.page)).toEqual(pages);
  });
});

describe('takeOverOf', () => {
  const first = entry({ text: 'RE-1', location: onPage(0) });
  const second = entry({ text: 'RE-2', location: onPage(1) });
  const typed = (text: string) => entry({ text, origin: 'user' });
  it.each([
    ['changed, one value was read', slot({ entries: [typed('X')], read: [first] }), first, 'none'],
    [
      'changed, two were read, the field holds another',
      slot({ entries: [typed('X')], read: [first, second] }),
      first,
      'offered',
    ],
    [
      'changed, two were read, the field holds this one',
      slot({ entries: [typed('RE-1')], read: [first, second] }),
      first,
      'taken',
    ],
    ['not changed, two read', slot({ entries: [first, second] }), first, 'offered'],
  ] as const)('%s: %s', (_case, place, candidate, offered) => {
    expect(takeOverOf(place, candidate)).toBe(offered);
  });
});

// The tables of wasRead and removable (slots.ts), row by row.
describe('wasRead and removable', () => {
  it('counts a value as read only where one stood before the change', () => {
    expect(wasRead(slot({ read: null }))).toBe(false);
    expect(wasRead(slot({ read: [] }))).toBe(false);
    expect(wasRead(slot({ read: [entry({})] }))).toBe(true);
  });

  it('deletes a place with a value, or an empty one the user added', () => {
    expect(removable(slot({}))).toBe(true);
    expect(removable(slot({ entries: [], added: true }))).toBe(true);
    expect(removable(slot({ entries: [], added: false }))).toBe(false);
  });
});

describe('the schemes of values', () => {
  it('knows the scheme of a term as the core writes it', () => {
    expect(schemeOfTerm('BT-49')).toEqual({
      list: 'electronicAddress',
      required: true,
      country: 'BT-55',
    });
    expect(schemeOfTerm('BT-29')).toEqual({
      list: 'identifier',
      required: false,
      country: 'BT-40',
    });
    expect(schemeOfTerm('BT-60')).toEqual({ list: 'identifier', required: false, country: null });
    expect(schemeOfTerm('BT-1')).toBeUndefined();
  });

  it('offers as common only schemes of their list, and of no country', () => {
    for (const [list, codes] of Object.entries(COMMON_SCHEMES) as [
      keyof typeof SCHEME_CODES,
      readonly string[],
    ][]) {
      for (const code of codes) {
        expect(SCHEME_CODES[list]).toContain(code);
        expect(Object.hasOwn(CODE_COUNTRIES[list] ?? {}, code), code).toBe(false);
      }
    }
  });
});

// The table of countryOfTerm (slots.ts), row by row.
describe('countryOfTerm', () => {
  const COUNTRY = { identifier: 'BT-55', dataType: 'code' } as const;
  const of = (...texts: string[]): string | undefined =>
    countryOfTerm(
      draft({
        slots: [
          slot({ term: COUNTRY, entries: texts.map((text) => entry({ term: COUNTRY, text })) }),
        ],
      }),
      'BT-55',
    );

  it.each([
    [['DE'], 'DE'],
    [['de'], 'DE'],
    [[' DE '], 'DE'],
    [['XX'], 'XX'],
    [[''], undefined],
    [['  '], undefined],
    [['DE', 'FR'], undefined],
    [[], undefined],
  ])('reads %j as %j', (texts, country) => {
    expect(of(...texts)).toBe(country);
  });

  it('names no country for a term the draft does not hold', () => {
    expect(countryOfTerm(draft({ slots: [] }), 'BT-55')).toBeUndefined();
  });
});

// The table of codesInCountryOrder (slots.ts), row by row.
describe('codesInCountryOrder', () => {
  const byCode = (a: string, b: string): number => a.localeCompare(b);
  const codes = ['EM', '9930', '0204', '0088', '9957', '0002'];
  const common = ['EM', '0088'];
  const order = (
    country: string | undefined,
    usual: readonly string[] = [],
    first: readonly string[] = common,
  ): string[] => codesInCountryOrder('electronicAddress', codes, first, country, usual, byCode);

  it('offers those of the country first by name, then the common ones, then the rest', () => {
    expect(order('DE')).toEqual(['0204', '9930', 'EM', '0088', '0002', '9957']);
  });

  it('offers the usual ones of the country first, in their order', () => {
    expect(order('DE', ['9930', '0204'])).toEqual(['9930', '0204', 'EM', '0088', '0002', '9957']);
  });

  it('leaves out a usual one that is not of the list or not of the country', () => {
    expect(order('DE', ['ZZZZ', '9957', '9930'])).toEqual([
      '9930',
      '0204',
      'EM',
      '0088',
      '0002',
      '9957',
    ]);
  });

  it('offers the common ones first without a country, or with one no code has', () => {
    const plain = ['EM', '0088', '0002', '0204', '9930', '9957'];
    expect(order(undefined)).toEqual(plain);
    expect(order('XX')).toEqual(plain);
  });

  it('offers a common code of the country once, among those of the country', () => {
    expect(order('DE', [], ['9930', 'EM'])).toEqual(['0204', '9930', 'EM', '0002', '0088', '9957']);
  });

  it('offers as usual only schemes of their country and of their list', () => {
    for (const [country, lists] of Object.entries(USUAL_COUNTRY_SCHEMES)) {
      for (const [list, usual] of Object.entries(lists) as [
        keyof typeof SCHEME_CODES,
        readonly string[],
      ][]) {
        for (const code of usual) {
          expect(SCHEME_CODES[list], code).toContain(code);
          expect(belongsTo(list, code, country), `${country} ${code}`).toBe(true);
        }
      }
    }
  });
});

// The table of originCounts (slots.ts), row by row.
describe('originCounts', () => {
  const of = (origin: DraftEntry['origin'], count = 1): DraftSlot[] =>
    Array.from({ length: count }, () => slot({ entries: [entry({ origin })] }));

  it('counts nothing without a draft', () => {
    expect(originCounts(undefined)).toEqual([]);
  });

  it('counts the places by the origin of their value, in the order values come about', () => {
    const slots = [...of('user', 3), ...of('rule', 12), ...of('derived', 2)];
    expect(originCounts(draft({ slots }))).toEqual([
      { origin: 'rule', count: 12 },
      { origin: 'derived', count: 2 },
      { origin: 'user', count: 3 },
    ]);
  });

  it('leaves out an origin no place has', () => {
    expect(originCounts(draft({ slots: of('rule', 2) }))).toEqual([{ origin: 'rule', count: 2 }]);
  });

  it('counts a place with two values read once', () => {
    const twice = slot({ entries: [entry({}), entry({ text: 'RE-2' })] });
    expect(originCounts(draft({ slots: [twice] }))).toEqual([{ origin: 'rule', count: 1 }]);
  });

  it('counts no place without a value', () => {
    const removed = slot({ entries: [], read: [entry({})] });
    const missing = slot({ entries: [], problems: ['missing'] });
    const empty = slot({ entries: [], offered: true });
    const added = slot({ entries: [], added: true });
    expect(originCounts(draft({ slots: [removed, missing, empty, added] }))).toEqual([]);
  });

  it('counts a value the user typed over a value read as entered', () => {
    const typed = slot({ entries: [entry({ origin: 'user' })], read: [entry({})] });
    expect(originCounts(draft({ slots: [typed] }))).toEqual([{ origin: 'user', count: 1 }]);
  });

  it('counts a value suggested', () => {
    expect(originCounts(draft({ slots: of('model') }))).toEqual([{ origin: 'model', count: 1 }]);
  });
});

// The table of valueOriginOf (slots.ts), row by row.
describe('valueOriginOf', () => {
  it('marks the origin the values share, and none for no value or several of different origins', () => {
    expect(valueOriginOf(slot({ entries: [entry({ origin: 'derived' })] }))).toBe('derived');
    expect(valueOriginOf(slot({ entries: [] }))).toBeUndefined();
    expect(valueOriginOf(slot({ entries: [entry({}), entry({})] }))).toBe('rule');
    expect(
      valueOriginOf(slot({ entries: [entry({}), entry({ origin: 'user' })] })),
    ).toBeUndefined();
  });
});
