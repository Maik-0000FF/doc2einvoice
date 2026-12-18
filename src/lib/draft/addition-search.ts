// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What the search of "Add" finds: every field of the invoice by its name or
// its identifier, where it can be added and where it is there already.

import type { MenuEntry, MenuFound, MenuItem } from '#lib/components/base/menu.ts';
import type { GroupStep } from '#lib/ipc/bindings/GroupStep.ts';
import type { PlacedTerm } from '#lib/ipc/bindings/PlacedTerm.ts';

import {
  type Addable,
  type Addition,
  type AreaNames,
  groupsAround,
  occurrencesAlong,
  type Offer,
  stepOf,
  STRUCTURE,
  termItem,
} from './additions.ts';
import { pathKey, PLACE_SEPARATOR, sectionPlace } from './sections.ts';

/**
 * The most entries shown at once: beyond this, the user types on to narrow
 * them.
 */
export const MOST_HITS = 50;

/**
 * As many places of one field are listed one by one; of more, such as a
 * field of every line, all but the nearest stand in a submenu.
 */
const MOST_PLACES = 3;

/** How the search names what it finds, in the language shown. */
export interface HitNames extends AreaNames {
  /** The name of a field, marked as there already. */
  readonly present: (name: string) => string;
  /** The submenu of the other places of a field, by their number. */
  readonly others: (name: string, count: number) => string;
  /** Said at the end where more was found than is shown. */
  readonly more: string;
}

/** How well a field answers a query: the lower, the better. */
const RANK = { identifier: 0, identifierStart: 1, nameStart: 2, wordStart: 3, within: 4, words: 5 };

/**
 * How well a field answers a query; nothing where it does not. Case does
 * not count, nor the space around the query.
 *
 * | Query              | Field                              | Rank               |
 * | ------------------ | ---------------------------------- | ------------------ |
 * | "BT-2", "bt2", "2" | BT-2 Invoice issue date            | its identifier     |
 * | "BT-2"             | BT-21 Invoice note subject code    | identifier begins  |
 * | "2"                | BT-21                              | none: a number     |
 * |                    |                                    | alone names one    |
 * | "seller"           | Seller name                        | name begins        |
 * | "name"             | Seller name                        | a word begins      |
 * | "ller"             | Seller name                        | within the name    |
 * | "name seller"      | Seller name                        | every word within  |
 * | "name buyer"       | Seller name                        | none               |
 * | "" or spaces       | any                                | none               |
 */
export function rankOf(identifier: string, name: string, query: string): number | undefined {
  const wanted = query.trim().toLocaleLowerCase();
  if (wanted === '') {
    return undefined;
  }
  const own = identifier.toLocaleLowerCase();
  const number = own.slice(own.indexOf('-') + 1);
  const text = name.toLocaleLowerCase();
  const words = wanted.split(/\s+/);
  if (wanted === own || wanted === own.replace('-', '') || wanted === number) {
    return RANK.identifier;
  }
  if (own.startsWith(wanted)) {
    return RANK.identifierStart;
  }
  if (text.startsWith(wanted)) {
    return RANK.nameStart;
  }
  if (text.split(/[\s(/-]+/).some((word) => word.startsWith(wanted))) {
    return RANK.wordStart;
  }
  if (text.includes(wanted)) {
    return RANK.within;
  }
  return words.length > 1 && words.every((word) => text.includes(word)) ? RANK.words : undefined;
}

/** How many steps two paths have in common from the first on. */
function shared(one: readonly GroupStep[], other: readonly GroupStep[]): number {
  const apart = one.findIndex((_step, at) => {
    return pathKey(one.slice(0, at + 1)) !== pathKey(other.slice(0, at + 1));
  });
  return apart < 0 ? one.length : apart;
}

/**
 * The entries for a query, the best answers first, those alike in the order
 * of the standard.
 *
 * | The field                                | Entries                            |
 * | ---------------------------------------- | ---------------------------------- |
 * | has no place yet                         | its name and section; its groups   |
 * |                                          | come with it where they lack       |
 * | has a place                              | the same, marked as there: chosen, |
 * |                                          | it leads to the field              |
 * | stands in a group that repeats           | one for each occurrence, then one  |
 * |                                          | for a further occurrence, with the |
 * |                                          | one it would stand in              |
 * | the same, of more than a few             | the one nearest to the section     |
 * |                                          | worked in last, else the last; the |
 * |                                          | further one; a submenu of the      |
 * |                                          | others                             |
 * | more entries than are shown at once      | the first ones, and that there are |
 * |                                          | more                               |
 * | no field answers                         | none                               |
 */
export function additionHits(
  { offerAt, stepsAt, alongAt }: Addable,
  workedIn: readonly GroupStep[],
  query: string,
  names: HitNames,
): MenuFound<Addition> {
  // Every field of a section asks for the same offer.
  const offers = new Map<string, Offer>();
  const offerOnce = (path: readonly GroupStep[]): Offer => {
    const key = pathKey(path);
    const known = offers.get(key) ?? offerAt(path);
    offers.set(key, known);
    return known;
  };

  const hitAt = (
    term: PlacedTerm,
    path: readonly GroupStep[],
    place: string,
  ): MenuItem<Addition> => {
    const offered = offerOnce(path).terms.find((each) => each.term === term.number);
    const item: MenuItem<Addition> =
      offered === undefined
        ? {
            kind: 'item',
            id: [
              { term: term.number, identifier: term.identifier, within: occurrencesAlong(path) },
            ],
            label: names.present(names.term(term.identifier)),
            note: term.identifier,
            disabled: false,
          }
        : termItem(offered, names, alongAt(path));
    return { ...item, label: `${item.label}${PLACE_SEPARATOR}${place}` };
  };

  // Every path a group stands at: each occurrence of those around it that
  // repeat, the first of one that has none.
  const pathsOf = (term: PlacedTerm): readonly (readonly GroupStep[])[] =>
    groupsAround(term).reduce<readonly (readonly GroupStep[])[]>(
      (paths, group) =>
        paths.flatMap((path) => {
          const steps = stepsAt(path).filter((step) => step.group === group.number);
          return (steps.length > 0 ? steps : [stepOf(group, group.repeatable ? 0 : null)]).map(
            (step) => [...path, step],
          );
        }),
      [[]],
    );

  // The field in a further occurrence of the innermost group around it that
  // repeats; none where that group has none yet, or its last one is empty
  // and stands for the next.
  const furtherHit = (
    term: PlacedTerm,
    nearest: readonly GroupStep[],
  ): MenuItem<Addition> | undefined => {
    const at = nearest.findLastIndex((step) => step.index !== null);
    const step = nearest[at];
    if (step === undefined) {
      return undefined;
    }
    const around = nearest.slice(0, at);
    const further = offerOnce(around).further.find(
      (each) => each.identifier === step.groupIdentifier,
    );
    const next = further?.terms[0]?.within.at(-1);
    const taken = stepsAt(around).some(
      (each) => each.group === step.group && each.index === next?.index,
    );
    if (further === undefined || next === undefined || taken) {
      return undefined;
    }
    const path = [...around, { ...step, index: next.index, id: next.id }, ...nearest.slice(at + 1)];
    const group = names.group(further.identifier);
    const named =
      further.fills === undefined ? names.further(group) : names.missing(group, further.fills);
    // Within another occurrence, such as the allowances of a line, that one
    // is named as well: each has a further one of its own.
    const inside = around.some((each) => each.index !== null)
      ? [named, sectionPlace(around, names.section)]
      : [named];
    return hitAt(term, path, inside.join(PLACE_SEPARATOR));
  };

  const hitsOf = (term: PlacedTerm): MenuEntry<Addition>[] => {
    const paths = pathsOf(term);
    const listed = (path: readonly GroupStep[]): MenuItem<Addition> =>
      hitAt(term, path, sectionPlace(path, names.section));
    const nearest = paths.reduce((best, path) =>
      shared(path, workedIn) >= shared(best, workedIn) ? path : best,
    );
    const further = furtherHit(term, nearest);
    const last = further === undefined ? [] : [further];
    if (paths.length <= MOST_PLACES) {
      return [...paths.map(listed), ...last];
    }
    const others = paths.filter((path) => path !== nearest);
    return [
      listed(nearest),
      ...last,
      {
        kind: 'submenu',
        label: names.others(names.term(term.identifier), others.length),
        items: others.map(listed),
      },
    ];
  };

  const answers = STRUCTURE.terms
    .flatMap((term) => {
      const rank = rankOf(term.identifier, names.term(term.identifier), query);
      return rank === undefined ? [] : [{ term, rank }];
    })
    .sort((one, other) => one.rank - other.rank);
  const hits: MenuEntry<Addition>[] = [];
  for (const { term } of answers) {
    if (hits.length >= MOST_HITS) {
      return {
        entries: [...hits.slice(0, MOST_HITS), { kind: 'heading', label: names.more }],
        more: true,
      };
    }
    hits.push(...hitsOf(term));
  }
  return { entries: hits, more: false };
}
