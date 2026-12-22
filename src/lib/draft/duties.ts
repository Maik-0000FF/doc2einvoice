// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Whether and when the value of a field is required, under the profile of
// the draft: the demands of the rules of the bundled rule sets, as the core
// writes them (`duties.json`), and the words the help says them in.

import type { MessageKey } from '#lib/i18n/translate.ts';
import duties from '#lib/ipc/bindings/duties.json';
import type { DutyView } from '#lib/ipc/bindings/DutyView.ts';
import type { ProfileKind } from '#lib/ipc/bindings/ProfileKind.ts';

/**
 * Whether a rule of a profile demands a business term wherever its group is:
 * in every invoice, or in every one of a group. A demand under a condition
 * does not count, nor one another term meets as well.
 *
 * | Term      | Profile     | Demanded there                               |
 * | --------- | ----------- | -------------------------------------------- |
 * | `BT-1`    | either      | yes: in every invoice                        |
 * | `BT-126`  | either      | yes: in every invoice line                   |
 * | `BT-10`   | EN 16931    | no                                           |
 * | `BT-10`   | XRechnung   | yes                                          |
 * | `BT-29`   | either      | no: BT-30 or BT-31 meets the rule as well    |
 * | `BT-9`    | either      | no: no rule, or only under a condition       |
 */
export function demandedThere(term: string, profile: ProfileKind): boolean {
  return dutiesOf(term, profile).some((duty) => duty.need !== 'when' && duty.or.length === 0);
}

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
  'BR-CO-15': 'draft.duty.when.BR-CO-15',
  'BR-61': 'draft.duty.when.BR-61',
  'BR-DE-16': 'draft.duty.when.BR-DE-16',
  'BR-DE-23-a': 'draft.duty.when.BR-DE-23-a',
  'BR-DE-24-a': 'draft.duty.when.BR-DE-24-a',
  'BR-DE-25-a': 'draft.duty.when.BR-DE-25-a',
  'PEPPOL-EN16931-R041': 'draft.duty.when.PEPPOL-EN16931-R041',
  'PEPPOL-EN16931-R042': 'draft.duty.when.PEPPOL-EN16931-R042',
  'PEPPOL-EN16931-R061': 'draft.duty.when.PEPPOL-EN16931-R061',
};

/**
 * The words of the condition of a rule of a VAT category, by the number its
 * identifier ends in: the rules of every category follow one pattern. 01
 * holds where a line, an allowance or a charge has the category; 02 and 05,
 * 03 and 06, 04 and 07 where a line, an allowance or a charge has it; 10 to
 * 12 where a VAT breakdown has it.
 */
const CATEGORY_SCOPES: Readonly<Record<string, MessageKey>> = {
  '01': 'draft.duty.when.category.any',
  '02': 'draft.duty.when.category.line',
  '03': 'draft.duty.when.category.allowance',
  '04': 'draft.duty.when.category.charge',
  '05': 'draft.duty.when.category.line',
  '06': 'draft.duty.when.category.allowance',
  '07': 'draft.duty.when.category.charge',
  '10': 'draft.duty.when.category.breakdown',
  '11': 'draft.duty.when.category.breakdown',
  '12': 'draft.duty.when.category.breakdown',
};

/** The scope of a rule of a VAT category: the number its identifier ends in. */
function scopeOf(rule: string): string {
  return rule.slice(rule.lastIndexOf('-') + 1);
}

/** The scope of the rules that hold where a line, an allowance or a charge has a category. */
const ANY_SCOPE = '01';

/** The scopes of a line, an allowance and a charge, which together are `ANY_SCOPE`. */
const ITEM_SCOPES: readonly string[] = ['02', '03', '04'];

/**
 * A demand as the help says it: one rule, or the rules of several VAT
 * categories that demand the same in the same way, said once.
 */
export interface DutyLine extends DutyView {
  /** The VAT categories the rules are about; none for a rule of no category. */
  readonly categories: readonly string[];
  /** The scope of the rules of VAT categories, as their identifiers end; none for others. */
  readonly scope: string | null;
}

/**
 * The demands as the help says them: the rules of the VAT categories that
 * demand the same of the same term, in the same scope and with the same
 * alternatives, said once with all their categories; and where they do so
 * for lines, allowances and charges alike, said once for all three. Their
 * rules are written short, as `BR-S/Z-02/03/04`. Every other demand stands
 * as it is, in its order.
 *
 * | Demands                                          | Lines                            |
 * | ------------------------------------------------ | -------------------------------- |
 * | `BR-02`                                          | `BR-02`                          |
 * | `BR-S-02`, `BR-Z-02`, the same alternatives      | `BR-S/Z-02`, categories S and Z  |
 * | `BR-S-02`, `-03`, `-04`, the same categories     | `BR-S-02/03/04`, scope 01        |
 * | `BR-S-02`, `BR-IC-02`, other alternatives        | two lines                        |
 */
export function dutyLines(duties: readonly DutyView[]): DutyLine[] {
  interface Group {
    readonly duty: DutyView;
    readonly scope: string;
    readonly categories: string[];
    readonly families: string[];
  }
  const order: (DutyLine | Group)[] = [];
  const groups = new Map<string, Group>();
  for (const duty of duties) {
    if (duty.category === null) {
      order.push({ ...duty, categories: [], scope: null });
      continue;
    }
    const scope = scopeOf(duty.rule);
    const key = [duty.profile, duty.need, duty.subject, [...duty.or].sort().join(), scope].join(
      '|',
    );
    const found = groups.get(key);
    const family = duty.rule.slice(0, duty.rule.lastIndexOf('-'));
    if (found === undefined) {
      const group: Group = { duty, scope, categories: [duty.category], families: [family] };
      groups.set(key, group);
      order.push(group);
    } else if (!found.categories.includes(duty.category)) {
      found.categories.push(duty.category);
      found.families.push(family);
    }
  }
  // Groups of lines, allowances and charges with the same categories become one.
  const merged = new Map<string, Group[]>();
  for (const group of groups.values()) {
    if (ITEM_SCOPES.includes(group.scope)) {
      const key = [
        group.duty.profile,
        group.duty.subject,
        [...group.duty.or].sort().join(),
        [...group.categories].sort().join(),
      ].join('|');
      merged.set(key, [...(merged.get(key) ?? []), group]);
    }
  }
  const dropped = new Set<Group>();
  const joined = new Map<Group, string>();
  for (const together of merged.values()) {
    const first = together[0];
    if (first !== undefined && together.length === ITEM_SCOPES.length) {
      joined.set(first, ANY_SCOPE);
      together.slice(1).forEach((group) => dropped.add(group));
    }
  }
  const short = (families: readonly string[], scopes: readonly string[]): string =>
    `${families[0] ?? ''}${families
      .slice(1)
      .map((family) => `/${family.slice(family.indexOf('-') + 1)}`)
      .join('')}-${scopes.join('/')}`;
  return order.flatMap((entry): DutyLine[] => {
    if (!('families' in entry)) {
      return [entry];
    }
    if (dropped.has(entry)) {
      return [];
    }
    const scope = joined.get(entry);
    return [
      {
        ...entry.duty,
        rule: short(entry.families, scope === undefined ? [entry.scope] : ITEM_SCOPES),
        categories: entry.categories,
        scope: scope ?? entry.scope,
      },
    ];
  });
}

/** The words of a condition and the values of their placeholders. */
export interface ConditionText {
  readonly key: MessageKey;
  readonly values: Readonly<Record<string, string>>;
}

/**
 * The words of the condition of a demand, if it holds under one: those
 * written for its rule, or, for rules of VAT categories, those of their
 * scope with their categories named.
 *
 * | Line                              | Condition                              |
 * | --------------------------------- | -------------------------------------- |
 * | `BR-53`                           | its own words                          |
 * | `BR-S-02`, category S, scope 02   | a line has the category S              |
 * | `BR-S/Z-02/03/04`, scope 01       | a line, an allowance or a charge has S or Z |
 * | `BR-IC-10`, category K, scope 10  | a VAT breakdown has the category K     |
 * | a rule of neither                 | none                                   |
 */
export function conditionOf(
  line: DutyLine,
  categories: (codes: readonly string[]) => string,
): ConditionText | undefined {
  if (Object.hasOwn(CONDITION_KEYS, line.rule)) {
    const key = CONDITION_KEYS[line.rule];
    return key === undefined ? undefined : { key, values: {} };
  }
  if (line.categories.length === 0 || line.scope === null) {
    return undefined;
  }
  const key = Object.hasOwn(CATEGORY_SCOPES, line.scope) ? CATEGORY_SCOPES[line.scope] : undefined;
  return key === undefined ? undefined : { key, values: { category: categories(line.categories) } };
}

/** A text and the values of its placeholders, as the help says a demand. */
export interface DutyText {
  readonly key: MessageKey;
  readonly values: Readonly<Record<string, string>>;
}

/** What stands between the rules that make a demand together. */
const RULES_TOGETHER = ', ';

/**
 * The demand that a business group be in every invoice under a profile, as
 * the seller's postal address must be; none where it may be missing.
 */
function groupDemand(group: string, profile: ProfileKind): DutyView | undefined {
  return dutiesOf(group, profile).find((duty) => duty.need === 'always');
}

/**
 * Whether a business group must be in every invoice under a profile; then
 * a value demanded in it is demanded in every invoice as well.
 */
export function groupRequired(group: string, profile: ProfileKind): boolean {
  return groupDemand(group, profile) !== undefined;
}

/**
 * How the help says a demand under the profile of the draft, given how it
 * names a profile, a group, a condition and VAT categories. A demand that
 * may be met by another term says that as well.
 *
 * | Need        | Its group                     | Says                                          |
 * | ----------- | ----------------------------- | --------------------------------------------- |
 * | always      | –                             | required, with the rule                       |
 * | inGroup     | required, occurs once         | required, with the rule: the group is always there |
 * | inGroup     | required, repeats (the lines) | required in every one of the group            |
 * | inGroup     | required under the profile of the draft only, not under that of the rule | as above, but said of the profile of the draft and with both rules: neither demands it alone |
 * | inGroup     | not required                  | required in every one of the group the invoice has |
 * | when        | –                             | required if its condition holds               |
 * | when, without words for its condition | – | required under a condition: never read as always |
 * | any, `or`   | –                             | and what will do instead                      |
 */
export function dutyTexts(
  line: DutyLine,
  profile: ProfileKind,
  name: {
    readonly profile: (profile: ProfileKind) => string;
    readonly group: (identifier: string) => string;
    readonly condition: (text: ConditionText) => string;
    readonly categories: (codes: readonly string[]) => string;
    readonly subjects: (identifiers: readonly string[]) => string;
  },
): DutyText[] {
  const base = { profile: name.profile(line.profile), rule: line.rule };
  const condition = conditionOf(line, name.categories);
  const main = ((): DutyText => {
    if (line.need === 'inGroup' && line.group !== null) {
      const group = name.group(line.group);
      const demand = groupDemand(line.group, profile);
      if (demand === undefined) {
        return { key: 'draft.duty.inGroup', values: { ...base, group } };
      }
      const said = groupRequired(line.group, line.profile)
        ? base
        : {
            profile: name.profile(demand.profile),
            rule: [line.rule, demand.rule].join(RULES_TOGETHER),
          };
      return line.repeats
        ? { key: 'draft.duty.inEvery', values: { ...said, group } }
        : { key: 'draft.duty.always', values: said };
    }
    if (line.need === 'when') {
      return condition === undefined
        ? { key: 'draft.duty.whenUnstated', values: base }
        : { key: 'draft.duty.when', values: { ...base, condition: name.condition(condition) } };
    }
    return { key: 'draft.duty.always', values: base };
  })();
  return line.or.length === 0
    ? [main]
    : [main, { key: 'draft.duty.or', values: { others: name.subjects(line.or) } }];
}
