// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import { LOCALES } from '#lib/i18n/locale.ts';
import { MESSAGES } from '#lib/i18n/translate.ts';
import type { DutyView } from '#lib/ipc/bindings/DutyView.ts';
import type { DutyLine } from './duties.ts';

import {
  CONDITION_KEYS,
  conditionOf,
  demandedThere,
  DUTIES,
  dutiesOf,
  dutyLines,
  dutyTexts,
  groupRequired,
} from './duties.ts';

// The table of demandedThere (duties.ts), row by row.
describe('demandedThere', () => {
  it.each([
    ['BT-1', 'en16931', true],
    ['BT-1', 'xrechnung', true],
    ['BT-126', 'en16931', true],
    ['BT-10', 'en16931', false],
    ['BT-10', 'xrechnung', true],
    ['BT-29', 'en16931', false],
    ['BT-9', 'xrechnung', false],
  ] as const)('%s under %s: %s', (term, profile, demanded) => {
    expect(demandedThere(term, profile)).toBe(demanded);
  });
});

// The table of dutiesOf (duties.ts), row by row.
describe('dutiesOf', () => {
  it.each([
    ['BT-1', 'en16931', ['BR-02']],
    ['BT-10', 'en16931', []],
    ['BT-10', 'xrechnung', ['BR-DE-15']],
    ['BT-119', 'xrechnung', ['BR-48', 'BR-DE-14']],
    ['BT-9', 'en16931', []],
    ['BT-9', 'xrechnung', []],
  ] as const)('gives %s under %s the rules %j', (subject, profile, rules) => {
    expect(dutiesOf(subject, profile).map((duty) => duty.rule)).toEqual(rules);
  });
});

// A demand of the table, by default one of a term in every invoice.
const view = (fields: Partial<DutyView>): DutyView => ({
  rule: 'BR-X',
  profile: 'en16931',
  subject: 'BT-1',
  need: 'always',
  group: null,
  repeats: false,
  or: [],
  category: null,
  ...fields,
});

// The same as a line of the help, of no VAT category.
const line = (fields: Partial<DutyLine>): DutyLine => ({
  ...view(fields),
  categories: [],
  scope: null,
  ...fields,
});

// Every demand under a condition has the words of its condition, in every
// language, and words are written only for rules of no VAT category.
describe('the conditions of the demands', () => {
  const conditional = dutyLines(DUTIES.filter((duty) => duty.need === 'when'));
  const joined = (codes: readonly string[]) => codes.join(' or ');

  it('are worded for every demand under a condition', () => {
    for (const each of conditional) {
      expect(conditionOf(each, joined), each.rule).toBeDefined();
    }
  });

  it('are written for rules of no VAT category only, each a demand under a condition', () => {
    const own = new Set(
      DUTIES.filter((duty) => duty.need === 'when' && duty.category === null).map((d) => d.rule),
    );
    expect(new Set(Object.keys(CONDITION_KEYS))).toEqual(own);
  });

  it.each(LOCALES)('are worded in every language (%s)', (locale) => {
    for (const each of conditional) {
      const text = conditionOf(each, joined);
      expect(text === undefined ? '' : MESSAGES[locale][text.key].trim(), each.rule).not.toBe('');
    }
  });
});

// The table of dutyLines (duties.ts), row by row.
describe('dutyLines', () => {
  const seller = (rule: string, category: string, or: readonly string[]) =>
    view({ rule, need: 'when', subject: 'BT-31', category, or: [...or] });
  const three = ['BT-32', 'BT-63'];

  it('keeps a demand of no VAT category as it is', () => {
    expect(dutyLines([view({ rule: 'BR-02' })])).toEqual([line({ rule: 'BR-02' })]);
  });

  it('says the same demand of several categories once', () => {
    const lines = dutyLines([seller('BR-S-02', 'S', three), seller('BR-Z-02', 'Z', three)]);
    expect(lines.map((each) => [each.rule, each.categories, each.scope])).toEqual([
      ['BR-S/Z-02', ['S', 'Z'], '02'],
    ]);
  });

  it('says it once for lines, allowances and charges where all three are the same', () => {
    const lines = dutyLines(['02', '03', '04'].map((scope) => seller(`BR-S-${scope}`, 'S', three)));
    expect(lines.map((each) => [each.rule, each.scope])).toEqual([['BR-S-02/03/04', '01']]);
  });

  it('keeps apart what other alternatives allow', () => {
    const lines = dutyLines([seller('BR-S-02', 'S', three), seller('BR-IC-02', 'K', ['BT-63'])]);
    expect(lines.map((each) => each.rule)).toEqual(['BR-S-02', 'BR-IC-02']);
  });

  it('says the seller VAT identifier under EN 16931 in a few lines, not dozens', () => {
    expect(dutyLines(dutiesOf('BT-31', 'en16931')).length).toBeLessThanOrEqual(4);
  });
});

// The table of conditionOf (duties.ts), row by row.
describe('conditionOf', () => {
  const named = (codes: readonly string[]) => `named ${codes.join('+')}`;

  it.each([
    [line({ rule: 'BR-53', need: 'when' }), { key: 'draft.duty.when.BR-53', values: {} }],
    [
      line({ rule: 'BR-S-02', need: 'when', categories: ['S'], scope: '02' }),
      { key: 'draft.duty.when.category.line', values: { category: 'named S' } },
    ],
    [
      line({ rule: 'BR-S/Z-02/03/04', need: 'when', categories: ['S', 'Z'], scope: '01' }),
      { key: 'draft.duty.when.category.any', values: { category: 'named S+Z' } },
    ],
    [
      line({ rule: 'BR-IC-10', need: 'when', categories: ['K'], scope: '10' }),
      { key: 'draft.duty.when.category.breakdown', values: { category: 'named K' } },
    ],
    [line({ rule: 'BR-X', need: 'when' }), undefined],
  ])('words %o', (each, text) => {
    expect(conditionOf(each, named)).toEqual(text);
  });
});

// The table of groupRequired (duties.ts), row by row.
describe('groupRequired', () => {
  it.each([
    ['BG-5', 'en16931', true],
    ['BG-25', 'en16931', true],
    ['BG-6', 'en16931', false],
    ['BG-6', 'xrechnung', true],
    ['BG-20', 'xrechnung', false],
  ] as const)('says whether %s is required under %s: %s', (group, profile, required) => {
    expect(groupRequired(group, profile)).toBe(required);
  });
});

// The table of dutyTexts (duties.ts), row by row.
describe('dutyTexts', () => {
  const name = {
    profile: (profile: string) => profile.toUpperCase(),
    group: (identifier: string) => `group ${identifier}`,
    condition: (text: { key: string }) => `condition ${text.key}`,
    categories: (codes: readonly string[]) => codes.join('+'),
    subjects: (identifiers: readonly string[]) => identifiers.join(' or '),
  };
  const base = { profile: 'EN16931', rule: 'BR-X' };

  it('says a demand in every invoice', () => {
    expect(dutyTexts(line({}), 'en16931', name)).toEqual([
      { key: 'draft.duty.always', values: base },
    ]);
  });

  it('says a demand in a required group that occurs once as one in every invoice', () => {
    expect(dutyTexts(line({ need: 'inGroup', group: 'BG-5' }), 'en16931', name)).toEqual([
      { key: 'draft.duty.always', values: base },
    ]);
  });

  it('says a demand in a required group that repeats as one in every occurrence', () => {
    expect(
      dutyTexts(line({ need: 'inGroup', group: 'BG-25', repeats: true }), 'en16931', name),
    ).toEqual([{ key: 'draft.duty.inEvery', values: { ...base, group: 'group BG-25' } }]);
  });

  it('says a demand in a group that may be missing as one in every one the invoice has', () => {
    expect(dutyTexts(line({ need: 'inGroup', group: 'BG-20' }), 'en16931', name)).toEqual([
      { key: 'draft.duty.inGroup', values: { ...base, group: 'group BG-20' } },
    ]);
  });

  it('takes the profile of the draft for whether the group is required', () => {
    const contact = line({ need: 'inGroup', group: 'BG-6' });
    expect(dutyTexts(contact, 'en16931', name)[0]?.key).toBe('draft.duty.inGroup');
    expect(dutyTexts(contact, 'xrechnung', name)[0]?.key).toBe('draft.duty.always');
  });

  it('says a demand its group makes one in every invoice of the profile of the draft, with both rules', () => {
    const contact = line({ need: 'inGroup', group: 'BG-6' });
    expect(dutyTexts(contact, 'xrechnung', name)).toEqual([
      { key: 'draft.duty.always', values: { profile: 'XRECHNUNG', rule: 'BR-X, BR-DE-2' } },
    ]);
  });

  it('says the payment account of an XRechnung as demanded there, not in EN 16931 alone', () => {
    const [account] = dutyLines(dutiesOf('BT-81', 'xrechnung'));
    expect(account === undefined ? [] : dutyTexts(account, 'xrechnung', name)).toEqual([
      { key: 'draft.duty.always', values: { profile: 'XRECHNUNG', rule: 'BR-49, BR-DE-1' } },
    ]);
    const [plain] = dutyLines(dutiesOf('BT-81', 'en16931'));
    expect(plain === undefined ? [] : dutyTexts(plain, 'en16931', name)).toEqual([
      {
        key: 'draft.duty.inGroup',
        values: { profile: 'EN16931', rule: 'BR-49', group: 'group BG-16' },
      },
    ]);
  });

  it('says a demand under its condition', () => {
    expect(dutyTexts(line({ rule: 'BR-53', need: 'when' }), 'en16931', name)).toEqual([
      {
        key: 'draft.duty.when',
        values: { profile: 'EN16931', rule: 'BR-53', condition: 'condition draft.duty.when.BR-53' },
      },
    ]);
  });

  it('never says a demand under an unworded condition as one in every invoice', () => {
    expect(dutyTexts(line({ need: 'when' }), 'en16931', name)[0]?.key).toBe(
      'draft.duty.whenUnstated',
    );
  });

  it('says what will do instead', () => {
    expect(dutyTexts(line({ or: ['BT-98'] }), 'en16931', name)[1]).toEqual({
      key: 'draft.duty.or',
      values: { others: 'BT-98' },
    });
  });
});
