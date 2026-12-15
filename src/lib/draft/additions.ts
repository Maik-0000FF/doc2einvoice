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
import type { KeptPlace } from '#lib/ipc/bindings/KeptPlace.ts';
import type { PlacedGroup } from '#lib/ipc/bindings/PlacedGroup.ts';
import type { PlacedTerm } from '#lib/ipc/bindings/PlacedTerm.ts';
import type { ProfileKind } from '#lib/ipc/bindings/ProfileKind.ts';
import structure from '#lib/ipc/bindings/structure.json';
import type { StructureView } from '#lib/ipc/bindings/StructureView.ts';

import { demandedThere, dutiesOf, groupRequired } from './duties.ts';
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
  /**
   * Whether what was read at the place is kept: the user removed it, and
   * added again it brings back what was read.
   */
  readonly kept: boolean;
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
  /** Whether what was read at a place within it, at these occurrences, is kept. */
  readonly kept: boolean;
}

/** A further occurrence of a group that has one, as a section offers it. */
export interface FurtherOffer extends GroupOffer {
  /**
   * The count of the occurrence where it fills a gap, counted from zero:
   * the menu then names it as the one missing, not as a further one. None
   * where it follows the last.
   */
  readonly fills: number | undefined;
}

/** What a section offers to add. */
export interface Offer {
  readonly terms: readonly TermOffer[];
  readonly groups: readonly GroupOffer[];
  /**
   * A further occurrence of each group that repeats and has one: of the
   * group of the section itself, where the section is an occurrence, then of
   * the groups within it.
   */
  readonly further: readonly FurtherOffer[];
}

/** The occurrences a path names: those of its groups that repeat. */
export function occurrencesAlong(path: readonly GroupStep[]): GroupOccurrence[] {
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

/** Items by a key of theirs, each list in the order given. */
function byKey<Item, Key>(items: readonly Item[], key: (item: Item) => Key): Map<Key, Item[]> {
  const by = new Map<Key, Item[]>();
  for (const item of items) {
    by.set(key(item), [...(by.get(key(item)) ?? []), item]);
  }
  return by;
}

/**
 * What stands in each group, the invoice itself for none, worked out once
 * from the structure: its own terms and its groups, in the order of the
 * structure, and the terms of it and of every group within it, at any
 * depth. Every section asks for its own each time the draft changes.
 */
const TERMS_OF = byKey(STRUCTURE.terms, (term) => term.group);
const GROUPS_OF = byKey(STRUCTURE.groups, (group) => group.parent);
const TERMS_INSIDE = new Map(
  STRUCTURE.groups.map((group) => [
    group.number,
    new Set(
      STRUCTURE.terms
        .filter((term) => {
          const own = term.group === null ? undefined : groupOf(term.group);
          return own !== undefined && chainOf(own).includes(group.identifier);
        })
        .map((term) => term.number),
    ),
  ]),
);

/** A group and the groups within it that stand once, at every depth. */
function onceWithin(group: PlacedGroup): PlacedGroup[] {
  return [
    group,
    ...STRUCTURE.groups
      .filter((inner) => inner.parent === group.number && !inner.repeatable)
      .flatMap(onceWithin),
  ];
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
 * | any                     | a place removed, what was read kept | its term, and the group it stands in where that has no place, named as keeping it |
 * | the invoice             | places in BG-25 #0 and #1          | a further BG-25 (the table of `furtherOf`) |
 * | BG-25 #0                | places in BG-25 #0 and #1          | a further BG-25 as well: one of its own group |
 * | BG-25 #0                | a place in BG-27 #0 of that line   | a further BG-27 in that line         |
 */
export function offerOf(
  path: readonly GroupStep[],
  slots: readonly DraftSlot[],
  profile: ProfileKind,
  kept: readonly KeptPlace[] = [],
): Offer {
  return offersIn(slots, profile, kept)(path);
}

/**
 * What each section of a draft offers to add, as `offerOf` says it: the
 * places are sorted by section once, so that asking every section of a draft
 * costs each only its own places rather than every place of the draft.
 */
export function offersIn(
  slots: readonly DraftSlot[],
  profile: ProfileKind,
  kept: readonly KeptPlace[] = [],
): (path: readonly GroupStep[]) => Offer {
  const held = heldBySection(slots);
  const drawn: Drawn = { profile, kept };
  const heldAt = (path: readonly GroupStep[]): HeldAt => held.get(pathKey(path)) ?? NOTHING_HELD;
  return (path) => {
    const group = path.at(-1)?.group ?? null;
    const within = occurrencesAlong(path);
    const { placed, begun, counted } = heldAt(path);
    const last = path.at(-1);
    const around = path.slice(0, -1);
    return {
      terms: (TERMS_OF.get(group) ?? [])
        .filter((term) => !placed.has(term.number))
        .map((term) => termOffer(term, within, drawn)),
      groups: (GROUPS_OF.get(group) ?? [])
        .filter((inner) => !begun.has(inner.number))
        .map((inner) =>
          groupOffer(
            inner,
            inner.repeatable
              ? [...within, { group: inner.number, index: FIRST_OCCURRENCE }]
              : within,
            drawn,
          ),
        ),
      further: [
        // The section is an occurrence itself: a further one of its own group.
        ...(last === undefined || last.index === null
          ? []
          : furtherOf(heldAt(around).counted, occurrencesAlong(around), drawn).filter(
              (offer) => offer.identifier === last.groupIdentifier,
            )),
        ...furtherOf(counted, within, drawn),
      ],
    };
  };
}

/** What the draft holds at a section: its terms, its groups, and their occurrences. */
interface HeldAt {
  /** The terms of the section that have a place. */
  readonly placed: ReadonlySet<number>;
  /** The groups within it that have a place. */
  readonly begun: ReadonlySet<number>;
  /**
   * The occurrences of the groups within it that repeat, by the number of the
   * group: each index with whether a place of it holds a value.
   */
  readonly counted: ReadonlyMap<number, ReadonlyMap<number, boolean>>;
}

/** What a section without a place holds. */
const NOTHING_HELD: HeldAt = { placed: new Set(), begun: new Set(), counted: new Map() };

/**
 * What the draft holds at each section that has a place, by the key of its
 * path (`pathKey`), in one pass over the places: a place counts at every
 * section along its path, as its term at the last and as the group it goes
 * on in at each before. A place that cannot be set counts nowhere.
 */
function heldBySection(slots: readonly DraftSlot[]): Map<string, HeldAt> {
  // What a section holds while the pass fills it.
  interface Filling {
    readonly placed: Set<number>;
    readonly begun: Set<number>;
    readonly counted: Map<number, Map<number, boolean>>;
  }
  const held = new Map<string, Filling>();
  for (const slot of slots) {
    if (!slot.settable) {
      continue;
    }
    for (let depth = 0; depth <= slot.path.length; depth++) {
      const key = pathKey(slot.path.slice(0, depth));
      const here: Filling = held.get(key) ?? {
        placed: new Set<number>(),
        begun: new Set<number>(),
        counted: new Map<number, Map<number, boolean>>(),
      };
      held.set(key, here);
      const inner = slot.path[depth];
      if (inner === undefined) {
        here.placed.add(slot.number);
        continue;
      }
      here.begun.add(inner.group);
      if (inner.index !== null) {
        const indices = here.counted.get(inner.group) ?? new Map<number, boolean>();
        const holds = indices.get(inner.index) === true || slot.entries.length > 0;
        indices.set(inner.index, holds);
        here.counted.set(inner.group, indices);
      }
    }
  }
  return held;
}

/** What an offer depends on beside the places shown: the profile, and the places kept. */
interface Drawn {
  readonly profile: ProfileKind;
  readonly kept: readonly KeptPlace[];
}

/** Whether the occurrences of a place begin with those named. */
function standsWithin(place: KeptPlace, within: readonly GroupOccurrence[]): boolean {
  return within.every((occurrence, index) => {
    const named = place.within[index];
    return named?.group === occurrence.group && named.index === occurrence.index;
  });
}

function termOffer(term: PlacedTerm, within: readonly GroupOccurrence[], drawn: Drawn): TermOffer {
  return {
    term: term.number,
    identifier: term.identifier,
    within,
    required: demandedThere(term.identifier, drawn.profile),
    kept: drawn.kept.some(
      (place) =>
        place.number === term.number &&
        place.within.length === within.length &&
        standsWithin(place, within),
    ),
  };
}

/** A group offered at the occurrences named: what is demanded with it, and its own terms. */
function groupOffer(
  group: PlacedGroup,
  within: readonly GroupOccurrence[],
  drawn: Drawn,
): GroupOffer {
  // A place kept in the group or in a group within it, at these
  // occurrences, is kept in the group.
  const inside = TERMS_INSIDE.get(group.number) ?? new Set<number>();
  return {
    identifier: group.identifier,
    demanded: demandedWith(group, drawn.profile).map((term) => ({
      term: term.number,
      identifier: term.identifier,
      within,
    })),
    terms: (TERMS_OF.get(group.number) ?? []).map((term) => termOffer(term, within, drawn)),
    kept: drawn.kept.some((place) => inside.has(place.number) && standsWithin(place, within)),
  };
}

/**
 * A further occurrence of each group that repeats and has one, within the
 * occurrences named. A gap in their count is filled before another is added
 * behind the last: the conversion names a gap, and where the fields of an
 * occurrence were all deleted, what was read in it is brought back only in
 * that occurrence.
 *
 * | Occurrences of the group                 | Offered at                              |
 * | ---------------------------------------- | --------------------------------------- |
 * | #0 and #1, the last holds a value        | #2                                      |
 * | #0 and #1, the last holds no value       | #1 again: it is filled before another   |
 * |                                          | is added                                |
 * | #0 and #2 (a gap)                        | #1: the gap first                       |
 * | #1 and #3 (two gaps)                     | #0: the lowest                          |
 * | #0 and #2, the last holds no value       | #1: the gap goes before the empty one   |
 * | none                                     | nothing here: the group is offered as   |
 * |                                          | one without a place                     |
 */
function furtherOf(
  counted: HeldAt['counted'],
  within: readonly GroupOccurrence[],
  drawn: Drawn,
): FurtherOffer[] {
  return STRUCTURE.groups.flatMap((group) => {
    const indices = counted.get(group.number);
    if (indices === undefined) {
      return [];
    }
    const last = Math.max(...indices.keys());
    // The first count below the last that no occurrence has: the search ends
    // there, however high the last one is.
    let gap = 0;
    while (gap < last && indices.has(gap)) {
      gap += 1;
    }
    const fills = gap < last ? gap : undefined;
    const index = fills ?? (indices.get(last) === true ? last + 1 : last);
    return [{ ...groupOffer(group, [...within, { group: group.number, index }], drawn), fills }];
  });
}

/**
 * What is added to: the section worked in last while the draft still has it,
 * else the invoice itself. A section is named by the groups it stands in.
 *
 * | Section worked in last                    | Added to      |
 * | ----------------------------------------- | ------------- |
 * | none yet                                  | the invoice   |
 * | one that holds a place, also in a group   | that section  |
 * | within it                                 |               |
 * | one whose last place was removed          | the invoice   |
 * | one of a draft read before, not in this   | the invoice   |
 */
export function targetOf(
  worksIn: readonly GroupStep[] | undefined,
  slots: readonly DraftSlot[],
): readonly GroupStep[] {
  const chosen = worksIn ?? [];
  const key = pathKey(chosen);
  return slots.some((slot) => pathKey(slot.path.slice(0, chosen.length)) === key) ? chosen : [];
}

/** What an entry of the menu adds: its places; the first of them takes the focus. */
export type Addition = readonly PlaceToAdd[];

/** How the menu names what it offers, in the language shown. */
export interface AdditionNames {
  readonly term: (identifier: string) => string;
  readonly group: (identifier: string) => string;
  /** The name of a term a rule demands, marked as such. */
  readonly required: (name: string) => string;
  /** The name of a group, said as a further one of it. */
  readonly further: (group: string) => string;
  /** The name of a group, said as the one missing at a count from zero. */
  readonly missing: (group: string, index: number) => string;
  /** The name of an entry, marked as bringing back what was read. */
  readonly kept: (name: string) => string;
  /** The name of a term a rule demands and that brings back what was read: both marks as one. */
  readonly requiredKept: (name: string) => string;
}

/**
 * The entries of the menu that adds to a section, under a heading: the name
 * of the section, or what the entries do where the section is named
 * already, as by its row in the outline.
 *
 * | Offer                              | Entries                                         |
 * | ---------------------------------- | ----------------------------------------------- |
 * | nothing                            | none: there is nothing to open                  |
 * | terms                              | the heading, then each term by its name, its identifier beside it |
 * | a term a rule demands              | its name marked                                 |
 * | terms and groups                   | a line between them                             |
 * | groups only                        | the heading, then the groups                    |
 * | a group with places demanded       | one entry: choosing it adds those places        |
 * | a group with none demanded         | its name over its terms, each an entry of its own |
 * | a further occurrence of a group    | first, named as a further one; with places demanded one entry, else its terms |
 * | one that fills a gap in the count  | named as the one missing, with its count        |
 * | a term or a group that keeps what  | its name marked                                 |
 * | was read                           |                                                 |
 * | a term a rule demands that keeps   | its name with both marks as one                 |
 * | what was read                      |                                                 |
 * | further occurrences and more       | a line after them                               |
 */
export function additionEntries(
  offer: Offer,
  heading: string,
  names: AdditionNames,
): MenuEntry<Addition>[] {
  if (offer.terms.length === 0 && offer.groups.length === 0 && offer.further.length === 0) {
    return [];
  }
  const marked = (name: string, kept: boolean): string => (kept ? names.kept(name) : name);
  const termItem = (term: TermOffer): MenuItem<Addition> => {
    const name = names.term(term.identifier);
    return {
      kind: 'item',
      id: [term],
      label:
        term.required && term.kept
          ? names.requiredKept(name)
          : marked(term.required ? names.required(name) : name, term.kept),
      note: term.identifier,
      disabled: false,
    };
  };
  const groupEntry = (group: GroupOffer, name: string): MenuEntry<Addition> => {
    const label = marked(name, group.kept);
    return group.demanded.length > 0
      ? { kind: 'item', id: group.demanded, label, note: group.identifier, disabled: false }
      : { kind: 'group', label, items: group.terms.map(termItem) };
  };
  // The parts that have entries, a line between each two.
  const parts = [
    offer.further.map((group) => {
      const name = names.group(group.identifier);
      return groupEntry(
        group,
        group.fills === undefined ? names.further(name) : names.missing(name, group.fills),
      );
    }),
    offer.terms.map(termItem),
    offer.groups.map((group) => groupEntry(group, names.group(group.identifier))),
  ].filter((part) => part.length > 0);
  return [
    { kind: 'heading', label: heading },
    ...parts.flatMap((part, index) =>
      index === 0 ? part : [{ kind: 'separator' } as const, ...part],
    ),
  ];
}
