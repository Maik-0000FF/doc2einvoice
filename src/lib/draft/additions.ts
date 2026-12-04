// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What can be added to a draft at a section of its form: the business terms
// of the group that have no place yet, and the groups within it that have
// none. Where the terms and groups stand is written by the core
// (`structure.json`); what a profile demands comes from its rules
// (`duties.ts`). A group is added by its places: those its rules demand, so
// that a new invoice line begins with what every line needs.

import type { MenuEntry, MenuItem } from '#lib/components/base/menu.ts';
import type { DraftSlot } from '#lib/ipc/bindings/DraftSlot.ts';
import type { GroupOccurrence } from '#lib/ipc/bindings/GroupOccurrence.ts';
import type { GroupStep } from '#lib/ipc/bindings/GroupStep.ts';
import type { PlacedGroup } from '#lib/ipc/bindings/PlacedGroup.ts';
import type { PlacedTerm } from '#lib/ipc/bindings/PlacedTerm.ts';
import type { ProfileKind } from '#lib/ipc/bindings/ProfileKind.ts';
import structure from '#lib/ipc/bindings/structure.json';
import type { StructureView } from '#lib/ipc/bindings/StructureView.ts';

import { dutiesOf, groupRequired } from './duties.ts';
import { pathKey } from './sections.ts';

/** Where the terms and groups of the standard stand, as the core writes it. */
export const STRUCTURE: StructureView = structure;

/** The occurrence a repeatable group is added at where it has none yet. */
const FIRST_OCCURRENCE = 0;

/** A place to add: a business term at the occurrences of its groups. */
export interface PlaceToAdd {
  readonly term: number;
  /** The identifier of the term, such as `BT-153`. */
  readonly identifier: string;
  readonly within: readonly GroupOccurrence[];
}

/** A term of a section that has no place yet. */
export interface TermOffer extends PlaceToAdd {
  /** Whether a rule of the profile demands it in every such group. */
  readonly required: boolean;
}

/** A group within a section that has no place yet. */
export interface GroupOffer {
  /** The identifier of the group, such as `BG-13`. */
  readonly identifier: string;
  /**
   * The places the rules of the profile demand once the group is there:
   * adding the group adds these. None where they demand nothing.
   */
  readonly demanded: readonly PlaceToAdd[];
  /** Every term of the group itself, to choose the first from where nothing is demanded. */
  readonly terms: readonly TermOffer[];
}

/** What a section offers to add. */
export interface Offer {
  readonly terms: readonly TermOffer[];
  readonly groups: readonly GroupOffer[];
}

/** The occurrences a path names: those of its groups that repeat. */
function occurrencesOf(path: readonly GroupStep[]): GroupOccurrence[] {
  return path.flatMap((step) =>
    step.index === null ? [] : [{ group: step.group, index: step.index }],
  );
}

/** The group with a number. Every number the structure names has one. */
function groupOf(number: number): PlacedGroup | undefined {
  return STRUCTURE.groups.find((group) => group.number === number);
}

/** A group and the groups around it, by their identifiers. */
function chainOf(group: PlacedGroup): string[] {
  const chain: string[] = [];
  for (
    let current: PlacedGroup | undefined = group;
    current !== undefined;
    current = current.parent === null ? undefined : groupOf(current.parent)
  ) {
    chain.push(current.identifier);
  }
  return chain;
}

/** A group and the groups within it that stand once, at every depth. */
function onceWithin(group: PlacedGroup): PlacedGroup[] {
  return [
    group,
    ...STRUCTURE.groups
      .filter((inner) => inner.parent === group.number && !inner.repeatable)
      .flatMap(onceWithin),
  ];
}

/** Whether a rule of the profile demands a term wherever its group is. */
function requiredThere(term: PlacedTerm, profile: ProfileKind): boolean {
  return dutiesOf(term.identifier, profile).some(
    (duty) => duty.need !== 'when' && duty.or.length === 0,
  );
}

/**
 * The terms the rules of a profile demand once a group is added, in the
 * group and in the groups that stand once within it.
 *
 * | Demand on the term                                      | Added with the group |
 * | ------------------------------------------------------- | -------------------- |
 * | in every invoice                                        | yes                  |
 * | in every one of the group added, or of one around it    | yes                  |
 * | in every one of a group within, which must be there     | yes                  |
 * | in every one of a group within, which may be missing    | no                   |
 * | under a condition                                       | no                   |
 * | met by another term as well (`or`)                      | no: which, is the user's |
 * | none                                                    | no                   |
 * | the term stands in a group within that repeats          | no: that group is added on its own |
 */
function demandedWith(group: PlacedGroup, profile: ProfileKind): PlacedTerm[] {
  const around = chainOf(group);
  const within = onceWithin(group);
  const numbers = new Set(within.map((each) => each.number));
  const mustBeThere = new Set(
    within.filter((each) => groupRequired(each.identifier, profile)).map((each) => each.identifier),
  );
  return STRUCTURE.terms.filter(
    (term) =>
      term.group !== null &&
      numbers.has(term.group) &&
      dutiesOf(term.identifier, profile).some(
        (duty) =>
          duty.or.length === 0 &&
          (duty.need === 'always' ||
            (duty.need === 'inGroup' &&
              duty.group !== null &&
              (around.includes(duty.group) || mustBeThere.has(duty.group)))),
      ),
  );
}

/**
 * What the section at a path offers to add, given every place of the draft,
 * also those a filter hides, and the profile of the draft.
 *
 * | Section                 | Draft                              | Offered                              |
 * | ----------------------- | ---------------------------------- | ------------------------------------ |
 * | the invoice             | BT-1 has a place                   | its other terms; every group without a place |
 * | BG-4                    | BT-27 has a place                  | the other terms of BG-4; BG-5 and BG-6 |
 * | BG-4                    | a place in BG-5                    | not BG-5                             |
 * | BG-25 #1                | BT-126 in BG-25 #0 only            | BT-126, at BG-25 #1                  |
 * | the invoice             | no place in BG-25                  | BG-25 at its first occurrence, with what every line needs |
 * | the invoice             | a place in BG-25 #0                | not BG-25: a further line is added at the lines |
 * | the invoice             | no place in BG-13                  | BG-13 with no place demanded: its terms to choose from |
 * | any                     | a place where its term cannot stand | counts for nothing: it has no section of its own |
 */
export function offerOf(
  path: readonly GroupStep[],
  slots: readonly DraftSlot[],
  profile: ProfileKind,
): Offer {
  const here = pathKey(path);
  const group = path.at(-1)?.group ?? null;
  const within = occurrencesOf(path);
  const placed = new Set<number>();
  const begun = new Set<number>();
  for (const slot of slots) {
    if (!slot.settable || pathKey(slot.path.slice(0, path.length)) !== here) {
      continue;
    }
    const inner = slot.path[path.length];
    if (inner === undefined) {
      placed.add(slot.number);
    } else {
      begun.add(inner.group);
    }
  }
  const offer = (term: PlacedTerm, at: readonly GroupOccurrence[]): TermOffer => ({
    term: term.number,
    identifier: term.identifier,
    within: at,
    required: requiredThere(term, profile),
  });
  return {
    terms: STRUCTURE.terms
      .filter((term) => term.group === group && !placed.has(term.number))
      .map((term) => offer(term, within)),
    groups: STRUCTURE.groups
      .filter((inner) => inner.parent === group && !begun.has(inner.number))
      .map((inner) => {
        const at = inner.repeatable
          ? [...within, { group: inner.number, index: FIRST_OCCURRENCE }]
          : within;
        return {
          identifier: inner.identifier,
          demanded: demandedWith(inner, profile).map((term) => ({
            term: term.number,
            identifier: term.identifier,
            within: at,
          })),
          terms: STRUCTURE.terms
            .filter((term) => term.group === inner.number)
            .map((term) => offer(term, at)),
        };
      }),
  };
}

/** What an entry of the menu adds: its places; the first of them takes the focus. */
export type Addition = readonly PlaceToAdd[];

/** How the menu names what it offers, in the language shown. */
export interface AdditionNames {
  readonly term: (identifier: string) => string;
  readonly group: (identifier: string) => string;
  /** The name of a term a rule demands, marked as such. */
  readonly required: (name: string) => string;
}

/**
 * The entries of the menu that adds to a section, under the name of that
 * section.
 *
 * | Offer                              | Entries                                         |
 * | ---------------------------------- | ----------------------------------------------- |
 * | nothing                            | none: there is nothing to open                  |
 * | terms                              | the name of the section, then each term by its name, its identifier beside it |
 * | a term a rule demands              | its name marked                                 |
 * | terms and groups                   | a line between them                             |
 * | groups only                        | the name of the section, then the groups        |
 * | a group with places demanded       | one entry: choosing it adds those places        |
 * | a group with none demanded         | its name over its terms, each an entry of its own |
 */
export function additionEntries(
  offer: Offer,
  section: string,
  names: AdditionNames,
): MenuEntry<Addition>[] {
  if (offer.terms.length === 0 && offer.groups.length === 0) {
    return [];
  }
  const termItem = (term: TermOffer): MenuItem<Addition> => {
    const name = names.term(term.identifier);
    return {
      kind: 'item',
      id: [term],
      label: term.required ? names.required(name) : name,
      note: term.identifier,
      disabled: false,
    };
  };
  const groups = offer.groups.map((group): MenuEntry<Addition> =>
    group.demanded.length > 0
      ? {
          kind: 'item',
          id: group.demanded,
          label: names.group(group.identifier),
          note: group.identifier,
          disabled: false,
        }
      : {
          kind: 'group',
          label: names.group(group.identifier),
          items: group.terms.map(termItem),
        },
  );
  return [
    { kind: 'heading', label: section },
    ...offer.terms.map(termItem),
    ...(offer.terms.length > 0 && groups.length > 0 ? [{ kind: 'separator' } as const] : []),
    ...groups,
  ];
}
