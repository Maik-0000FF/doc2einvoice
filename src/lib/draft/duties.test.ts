// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import { LOCALES } from '#lib/i18n/locale.ts';
import { MESSAGES } from '#lib/i18n/translate.ts';
import type { DutyView } from '#lib/ipc/bindings/DutyView.ts';

import { CONDITION_KEYS, DUTIES, dutiesOf, dutyTexts } from './duties.ts';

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
    or: [],
    ...fields,
  });

  it('says a demand in every invoice', () => {
    expect(dutyTexts(duty({}), name)).toEqual([
      { key: 'draft.duty.always', values: { profile: 'EN16931', rule: 'BR-X' } },
    ]);
  });

  it('says a demand in every occurrence of a group', () => {
    expect(dutyTexts(duty({ need: 'inGroup', group: 'BG-25' }), name)).toEqual([
      {
        key: 'draft.duty.inGroup',
        values: { profile: 'EN16931', rule: 'BR-X', group: 'group BG-25' },
      },
    ]);
  });

  it('says a demand under its condition', () => {
    expect(dutyTexts(duty({ rule: 'BR-53', need: 'when' }), name)).toEqual([
      {
        key: 'draft.duty.when',
        values: { profile: 'EN16931', rule: 'BR-53', condition: 'condition draft.duty.when.BR-53' },
      },
    ]);
  });

  it('never says a demand under an unworded condition as one in every invoice', () => {
    expect(dutyTexts(duty({ need: 'when' }), name)[0]?.key).toBe('draft.duty.whenUnstated');
  });

  it('says what will do instead', () => {
    expect(dutyTexts(duty({ or: ['BT-98'] }), name)[1]).toEqual({
      key: 'draft.duty.or',
      values: { others: 'BT-98' },
    });
  });
});
