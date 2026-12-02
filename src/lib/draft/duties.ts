// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Whether and when the value of a field is required, under the profile of
// the draft: the demands of the rules of the bundled rule sets, as the core
// writes them (`duties.json`), and the words the help says them in.

import type { MessageKey } from '#lib/i18n/translate.ts';
import duties from '#lib/ipc/bindings/duties.json';
import type { DutyView } from '#lib/ipc/bindings/DutyView.ts';
import type { ProfileKind } from '#lib/ipc/bindings/ProfileKind.ts';

/** Every demand of the rules, as the core writes them. */
export const DUTIES: readonly DutyView[] = duties as DutyView[];

/** The profile every other one applies first: its rules hold under all. */
const BASE_PROFILE: ProfileKind = 'en16931';

/**
 * The demands on a business term or group under a profile: those of its own
 * rules and those of EN 16931, which XRechnung applies first.
 *
 * | Subject   | Profile     | Demands                                   |
 * | --------- | ----------- | ----------------------------------------- |
 * | `BT-1`    | EN 16931    | BR-02                                     |
 * | `BT-10`   | EN 16931    | none: only XRechnung demands it           |
 * | `BT-10`   | XRechnung   | BR-DE-15                                  |
 * | `BT-119`  | XRechnung   | BR-48 (EN 16931) and BR-DE-14             |
 * | `BT-9`    | either      | none                                      |
 */
export function dutiesOf(subject: string, profile: ProfileKind): DutyView[] {
  return DUTIES.filter(
    (duty) =>
      duty.subject === subject && (duty.profile === profile || duty.profile === BASE_PROFILE),
  );
}

/**
 * The words of the condition of each demand that holds only under one, by
 * the identifier of its rule. Every such rule has them, which a test holds
 * to the demands the core writes.
 */
export const CONDITION_KEYS: Readonly<Record<string, MessageKey>> = {
  'BR-48': 'draft.duty.when.BR-48',
  'BR-53': 'draft.duty.when.BR-53',
  'BR-61': 'draft.duty.when.BR-61',
  'BR-DE-16': 'draft.duty.when.BR-DE-16',
  'BR-DE-23-a': 'draft.duty.when.BR-DE-23-a',
  'BR-DE-24-a': 'draft.duty.when.BR-DE-24-a',
  'BR-DE-25-a': 'draft.duty.when.BR-DE-25-a',
  'PEPPOL-EN16931-R041': 'draft.duty.when.PEPPOL-EN16931-R041',
  'PEPPOL-EN16931-R042': 'draft.duty.when.PEPPOL-EN16931-R042',
  'PEPPOL-EN16931-R061': 'draft.duty.when.PEPPOL-EN16931-R061',
};

/** A text and the values of its placeholders, as the help says a demand. */
export interface DutyText {
  readonly key: MessageKey;
  readonly values: Readonly<Record<string, string>>;
}

/**
 * Whether a business group must be in every invoice under a profile, as
 * the seller's postal address must; then a value demanded in it is
 * demanded in every invoice as well.
 */
export function groupRequired(group: string, profile: ProfileKind): boolean {
  return dutiesOf(group, profile).some((duty) => duty.need === 'always');
}

/**
 * How the help says a demand under the profile of the draft, given how it
 * names a profile, a group and a condition. A demand that may be met by
 * another term says that as well.
 *
 * | Need        | Its group                     | Says                                          |
 * | ----------- | ----------------------------- | --------------------------------------------- |
 * | always      | –                             | required, with the rule                       |
 * | inGroup     | required, occurs once         | required, with the rule: the group is always there |
 * | inGroup     | required, repeats (the lines) | required in every one of the group            |
 * | inGroup     | not required                  | required in every one of the group the invoice has |
 * | when        | –                             | required if its condition holds               |
 * | when, without words for its condition | – | required under a condition: never read as always |
 * | any, `or`   | –                             | and what will do instead                      |
 */
export function dutyTexts(
  duty: DutyView,
  profile: ProfileKind,
  name: {
    readonly profile: (profile: ProfileKind) => string;
    readonly group: (identifier: string) => string;
    readonly condition: (key: MessageKey) => string;
    readonly subjects: (identifiers: readonly string[]) => string;
  },
): DutyText[] {
  const base = { profile: name.profile(duty.profile), rule: duty.rule };
  const condition = Object.hasOwn(CONDITION_KEYS, duty.rule)
    ? CONDITION_KEYS[duty.rule]
    : undefined;
  const main = ((): DutyText => {
    if (duty.need === 'inGroup' && duty.group !== null) {
      const values = { ...base, group: name.group(duty.group) };
      if (!groupRequired(duty.group, profile)) {
        return { key: 'draft.duty.inGroup', values };
      }
      return duty.repeats
        ? { key: 'draft.duty.inEvery', values }
        : { key: 'draft.duty.always', values: base };
    }
    if (duty.need === 'when') {
      return condition === undefined
        ? { key: 'draft.duty.whenUnstated', values: base }
        : { key: 'draft.duty.when', values: { ...base, condition: name.condition(condition) } };
    }
    return { key: 'draft.duty.always', values: base };
  })();
  return duty.or.length === 0
    ? [main]
    : [main, { key: 'draft.duty.or', values: { others: name.subjects(duty.or) } }];
}
