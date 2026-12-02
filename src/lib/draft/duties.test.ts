// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import { LOCALES } from '#lib/i18n/locale.ts';
import { MESSAGES } from '#lib/i18n/translate.ts';
import type { DutyView } from '#lib/ipc/bindings/DutyView.ts';

import { CONDITION_KEYS, DUTIES, dutiesOf, dutyTexts, groupRequired } from './duties.ts';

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

// Every demand under a condition has the words of its condition, in every
// language, and no words stand for a rule that is no such demand.
describe('the conditions of the demands', () => {
  const conditional = new Set(DUTIES.filter((duty) => duty.need === 'when').map((d) => d.rule));

  it('are worded for every demand under a condition, and for no other', () => {
    expect(new Set(Object.keys(CONDITION_KEYS))).toEqual(conditional);
  });

  it.each(LOCALES)('are worded in every language (%s)', (locale) => {
    for (const key of Object.values(CONDITION_KEYS)) {
      expect(MESSAGES[locale][key].trim(), key).not.toBe('');
    }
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
    condition: (key: string) => `condition ${key}`,
    subjects: (identifiers: readonly string[]) => identifiers.join(' or '),
  };
  const duty = (fields: Partial<DutyView>): DutyView => ({
    rule: 'BR-X',
    profile: 'en16931',
    subject: 'BT-1',
    need: 'always',
    group: null,
    repeats: false,
    or: [],
    ...fields,
  });
  const base = { profile: 'EN16931', rule: 'BR-X' };

  it('says a demand in every invoice', () => {
    expect(dutyTexts(duty({}), 'en16931', name)).toEqual([
      { key: 'draft.duty.always', values: base },
    ]);
  });

  it('says a demand in a required group that occurs once as one in every invoice', () => {
    expect(dutyTexts(duty({ need: 'inGroup', group: 'BG-5' }), 'en16931', name)).toEqual([
      { key: 'draft.duty.always', values: base },
    ]);
  });

  it('says a demand in a required group that repeats as one in every occurrence', () => {
    expect(
      dutyTexts(duty({ need: 'inGroup', group: 'BG-25', repeats: true }), 'en16931', name),
    ).toEqual([{ key: 'draft.duty.inEvery', values: { ...base, group: 'group BG-25' } }]);
  });

  it('says a demand in a group that may be missing as one in every one the invoice has', () => {
    expect(dutyTexts(duty({ need: 'inGroup', group: 'BG-20' }), 'en16931', name)).toEqual([
      { key: 'draft.duty.inGroup', values: { ...base, group: 'group BG-20' } },
    ]);
  });

  it('takes the profile of the draft for whether the group is required', () => {
    const contact = duty({ need: 'inGroup', group: 'BG-6' });
    expect(dutyTexts(contact, 'en16931', name)[0]?.key).toBe('draft.duty.inGroup');
    expect(dutyTexts(contact, 'xrechnung', name)[0]?.key).toBe('draft.duty.always');
  });

  it('says a demand under its condition', () => {
    expect(dutyTexts(duty({ rule: 'BR-53', need: 'when' }), 'en16931', name)).toEqual([
      {
        key: 'draft.duty.when',
        values: { profile: 'EN16931', rule: 'BR-53', condition: 'condition draft.duty.when.BR-53' },
      },
    ]);
  });

  it('never says a demand under an unworded condition as one in every invoice', () => {
    expect(dutyTexts(duty({ need: 'when' }), 'en16931', name)[0]?.key).toBe(
      'draft.duty.whenUnstated',
    );
  });

  it('says what will do instead', () => {
    expect(dutyTexts(duty({ or: ['BT-98'] }), 'en16931', name)[1]).toEqual({
      key: 'draft.duty.or',
      values: { others: 'BT-98' },
    });
  });
});
