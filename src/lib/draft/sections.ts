// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The form of a draft by the groups of the standard: each place goes into the
// section of the groups it stands in (`DraftSlot.path`), nested as they are.
// The sections are built as a tree from the paths, not from the order of the
// places: a group whose places come in two runs is still one section. Each
// section stands where its first place came. The places of the invoice
// itself, in no group, make the first section.

import type { DraftSlot } from '#lib/ipc/bindings/DraftSlot.ts';
import type { GroupStep } from '#lib/ipc/bindings/GroupStep.ts';
import type { OriginKind } from '#lib/ipc/bindings/OriginKind.ts';

import { occurrenceMark, valueOriginOf } from './slots.ts';

/** A section of the form: the group it is for, its places and its sections. */
export interface FormSection {
  /** What tells the section from every other: its path, written out. */
  readonly key: string;
  /** The group of the section; none for the invoice itself. */
  readonly step: GroupStep | undefined;
  /** The groups it stands in, itself last; none for the invoice itself. */
  readonly path: readonly GroupStep[];
  /** How deep it stands: 1 for the invoice and its groups, 2 for a group in one. */
  readonly depth: number;
  readonly slots: readonly DraftSlot[];
  readonly sections: readonly FormSection[];
  /**
   * Its places and its sections mixed, in the order the core gives the
   * places: a section stands where its first place came. The form shows
   * them, and walks them, in this order.
   */
  readonly parts: readonly SectionPart[];
  /** The places within it, its sections included, that hold a value. */
  readonly values: number;
  /** The places within it, its sections included, that have a problem. */
  readonly problems: number;
  /**
   * Whether it is the row that holds every occurrence of its group
   * (`gathered`), not an occurrence itself.
   */
  readonly gathers?: boolean;
}

/** A part of a section: a place of its own, or a section within it. */
export type SectionPart =
  | { readonly kind: 'slot'; readonly slot: DraftSlot }
  | { readonly kind: 'section'; readonly section: FormSection };

/** Every place of a section in the order of the form: its parts, each section with its own. */
export function placesOf(section: FormSection): DraftSlot[] {
  return section.parts.flatMap((part) =>
    part.kind === 'slot' ? [part.slot] : placesOf(part.section),
  );
}

/** The groups whose occurrences stand together under one row: the lines. */
export const GATHERED_GROUPS: readonly string[] = ['BG-25'];

/** The key of the root, the invoice itself. */
const ROOT_KEY = 'invoice';
/** What stands between the steps of a key. */
const STEP_SEPARATOR = '/';

/** The part of a key one step adds: the group, and its occurrence if it repeats. */
function stepKey(step: GroupStep): string {
  return step.index === null
    ? step.groupIdentifier
    : `${step.groupIdentifier}#${occurrenceMark({ id: step.id, index: step.index })}`;
}

/**
 * The key of the section at a path: that of the invoice itself for no step.
 * A place stands in the section whose key is that of its own path.
 */
export function pathKey(path: readonly GroupStep[]): string {
  return [ROOT_KEY, ...path.map(stepKey)].join(STEP_SEPARATOR);
}

/** What stands between a name and the sections it stands in, the innermost first. */
export const PLACE_SEPARATOR = ', ';

/**
 * The name of a section told apart from its like in other occurrences: its
 * own, then those of the occurrences around it, the innermost first.
 *
 * | Path                  | Name                                  |
 * | --------------------- | ------------------------------------- |
 * | none                  | the invoice                           |
 * | BG-4, BG-5            | BG-5: nothing around it repeats       |
 * | BG-25 #1              | BG-25 #1                              |
 * | BG-25 #1, BG-31       | BG-31, BG-25 #1                       |
 * | BG-25 #1, BG-27 #0    | BG-27 #0, BG-25 #1                    |
 */
export function sectionPlace(
  path: readonly GroupStep[],
  section: (path: readonly GroupStep[]) => string,
): string {
  const around = path
    .slice(0, -1)
    .flatMap((step, at) => (step.index === null ? [] : [section(path.slice(0, at + 1))]));
  return [section(path), ...around.reverse()].join(PLACE_SEPARATOR);
}

/** The step of the row that holds every occurrence of a group (`gathered`). */
function gatheringStep(step: GroupStep): GroupStep {
  return { ...step, index: null, id: null };
}

/**
 * What ends the key of such a row: no path writes it, so the row is never
 * taken for a section of a place, also not for an occurrence of the group a
 * place names none of.
 */
const GATHERING_MARK = '*';

/** The key of the row that holds every occurrence of a group (`gathered`). */
function gatheringKey(step: GroupStep): string {
  return `${pathKey([gatheringStep(step)])}${GATHERING_MARK}`;
}

/**
 * The keys of the sections to open so that the section at a path is seen:
 * the row that gathers it (`gathered`), then each group on the way, itself
 * last. The invoice itself holds no group, so it is opened only for its own
 * places.
 *
 * | Path                 | Opened                                      |
 * | -------------------- | ------------------------------------------- |
 * | none                 | `invoice`                                   |
 * | `BG-4`               | `invoice/BG-4`                              |
 * | `BG-4`, `BG-5`       | `invoice/BG-4`, `invoice/BG-4/BG-5`         |
 * | `BG-25 #0`, `BG-31`  | `invoice/BG-25*`, `invoice/BG-25#…`,        |
 * |                      | `invoice/BG-25#…/BG-31`                     |
 */
export function sectionsAlong(path: readonly GroupStep[]): string[] {
  const [first] = path;
  if (first === undefined) {
    return [pathKey(path)];
  }
  const gathering = GATHERED_GROUPS.includes(first.groupIdentifier) ? [gatheringKey(first)] : [];
  return [...gathering, ...path.map((_step, index) => pathKey(path.slice(0, index + 1)))];
}

interface Building {
  readonly key: string;
  readonly step: GroupStep | undefined;
  readonly path: readonly GroupStep[];
  readonly depth: number;
  readonly slots: DraftSlot[];
  readonly sections: Map<string, Building>;
  /** Its places and the keys of its sections, in the order they came. */
  readonly parts: (DraftSlot | string)[];
}

function finish(building: Building): FormSection {
  const finished = new Map(
    [...building.sections].map(([key, inner]) => [key, finish(inner)] as const),
  );
  const sections = [...finished.values()];
  const parts = building.parts.flatMap((part): SectionPart[] => {
    if (typeof part !== 'string') {
      return [{ kind: 'slot', slot: part }];
    }
    const section = finished.get(part);
    return section === undefined ? [] : [{ kind: 'section', section }];
  });
  const own = (count: (slot: DraftSlot) => boolean): number => building.slots.filter(count).length;
  return {
    key: building.key,
    step: building.step,
    path: building.path,
    depth: building.depth,
    slots: building.slots,
    sections,
    parts,
    values:
      own((slot) => slot.entries.length > 0) +
      sections.reduce((sum, section) => sum + section.values, 0),
    problems:
      own((slot) => slot.problems.length > 0) +
      sections.reduce((sum, section) => sum + section.problems, 0),
  };
}

/**
 * The sections of the places of a draft, the first that of the invoice
 * itself, then those of its groups, each with its own. The invoice is formed
 * also without a place, so that fields can be added to it, unless a filter
 * acts: then it goes like any other section left empty.
 *
 * | Places (path)                                  | Sections                        |
 * | ---------------------------------------------- | ------------------------------- |
 * | none                                           | the invoice, empty              |
 * | BT-1 (none)                                    | the invoice: BT-1               |
 * | BT-27 (BG-4), BT-28 (BG-4)                     | invoice; BG-4: BT-27, BT-28     |
 * | BT-27 (BG-4), BT-1 (none), BT-28 (BG-4)        | invoice: BT-1; BG-4: BT-27,     |
 * |                                                | BT-28: the group interrupted is |
 * |                                                | one section                     |
 * | BT-153 (BG-25 #0, BG-31), BT-153 (BG-25 #1,    | invoice; BG-25 #0 > BG-31;      |
 * | BG-31)                                         | BG-25 #1 > BG-31                |
 * | BT-131 (BG-25 #0), BT-153 (BG-25 #0, BG-31)    | BG-25 #0: BT-131 > BG-31: BT-153 |
 * | BT-1 with a value and a problem                | the invoice counts 1 value,     |
 * |                                                | 1 problem; a group its own and  |
 * |                                                | those of its sections           |
 * | none, filtered                                 | none                            |
 * | BT-27 (BG-4), filtered                         | BG-4: BT-27                     |
 * | BT-1 (none), filtered                          | the invoice: BT-1               |
 */
export function formSections(slots: readonly DraftSlot[], filtered = false): FormSection[] {
  const root: Building = {
    key: ROOT_KEY,
    step: undefined,
    path: [],
    depth: 0,
    slots: [],
    sections: new Map(),
    parts: [],
  };
  for (const slot of slots) {
    let at = root;
    for (const [index, step] of slot.path.entries()) {
      const key = `${at.key}${STEP_SEPARATOR}${stepKey(step)}`;
      let next = at.sections.get(key);
      if (next === undefined) {
        next = {
          key,
          step,
          path: slot.path.slice(0, index + 1),
          depth: at.depth + 1,
          slots: [],
          sections: new Map(),
          parts: [],
        };
        at.sections.set(key, next);
        at.parts.push(key);
      }
      at = next;
    }
    at.slots.push(slot);
    at.parts.push(slot);
  }
  const { sections, ...invoice } = finish(root);
  // The invoice counts only its own places: its groups are sections beside it.
  const own = finish({ ...root, sections: new Map() });
  return filtered && own.slots.length === 0
    ? [...sections]
    : [{ ...invoice, ...own, depth: 1 }, ...sections];
}

/** The places of a section a menu of the status bar leads to. */
export interface SectionPlaces {
  readonly section: FormSection;
  readonly slots: readonly DraftSlot[];
}

/**
 * The sections of a draft that hold places a choice keeps, in the order of
 * the form, each with those places in their order; a place in a group within
 * a section counts with that section, as the form shows it there.
 *
 * | Places (path), kept                            | Sections                        |
 * | ---------------------------------------------- | ------------------------------- |
 * | none                                           | none                            |
 * | BT-1 (none) kept, BT-2 (none) not              | the invoice: BT-1               |
 * | BT-27 (BG-4), BT-1 (none), both kept           | the invoice: BT-1; BG-4: BT-27  |
 * | BT-131 (BG-25 #0), BT-153 (BG-25 #0, BG-31),   | BG-25 #0: BT-131, BT-153        |
 * | both kept                                      |                                 |
 * | BT-131 (BG-25 #1), BT-131 (BG-25 #0), both     | BG-25 #1: BT-131; BG-25 #0:     |
 * | kept                                           | BT-131: as the form orders them |
 * | BT-1 (none), not kept                          | none                            |
 */
export function sectionsHolding(
  slots: readonly DraftSlot[],
  keeps: (slot: DraftSlot) => boolean,
): SectionPlaces[] {
  return formSections(slots).flatMap((section) => {
    const own = placesOf(section).filter(keeps);
    return own.length === 0 ? [] : [{ section, slots: own }];
  });
}

/**
 * The sections of a draft that hold places of an origin, as `sectionsHolding`
 * finds them; a place counts by the origin its field marks (`valueOriginOf`).
 */
export function originSections(slots: readonly DraftSlot[], origin: OriginKind): SectionPlaces[] {
  return sectionsHolding(slots, (slot) => valueOriginOf(slot) === origin);
}

/** A section and those within it one step deeper, as they stand in a row around them. */
function deeper(section: FormSection): FormSection {
  const parts = section.parts.map((part): SectionPart =>
    part.kind === 'slot' ? part : { kind: 'section', section: deeper(part.section) },
  );
  return {
    ...section,
    depth: section.depth + 1,
    sections: parts.flatMap((part) => (part.kind === 'section' ? [part.section] : [])),
    parts,
  };
}

/**
 * The sections with the occurrences of each group of `GATHERED_GROUPS` under
 * one row of their own, where the first of them stood. The row has a key
 * of its own (`gatheringKey`), counts what its occurrences count, and holds
 * no field of its own.
 *
 * | Sections                                | Rows                                  |
 * | --------------------------------------- | ------------------------------------- |
 * | invoice, BG-4                           | invoice, BG-4: no line, no row        |
 * | invoice, BG-25 #0, BG-25 #1, BG-22      | invoice, lines (BG-25 #0, BG-25 #1),  |
 * |                                         | BG-22                                 |
 * | BG-25 #0 with BG-31 within              | lines (BG-25 #0 (BG-31)), each one    |
 * |                                         | step deeper                           |
 * | BG-25 #0 with 2 values, BG-25 #1 with 1 | lines with 3 values                   |
 */
export function gathered(sections: readonly FormSection[]): FormSection[] {
  const rows: FormSection[] = [];
  for (const section of sections) {
    const own = section.step;
    if (own === undefined || !GATHERED_GROUPS.includes(own.groupIdentifier)) {
      rows.push(section);
      continue;
    }
    const step = gatheringStep(own);
    const key = gatheringKey(own);
    const at = rows.findIndex((row) => row.key === key);
    const row = rows[at];
    const lines = [...(row?.sections ?? []), deeper(section)];
    const gathering: FormSection = {
      key,
      step,
      path: [step],
      depth: section.depth,
      slots: [],
      sections: lines,
      parts: lines.map((line) => ({ kind: 'section', section: line })),
      values: lines.reduce((sum, line) => sum + line.values, 0),
      problems: lines.reduce((sum, line) => sum + line.problems, 0),
      gathers: true,
    };
    if (row === undefined) {
      rows.push(gathering);
    } else {
      rows[at] = gathering;
    }
  }
  return rows;
}
