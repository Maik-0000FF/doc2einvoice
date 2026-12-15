// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Which fields of the form a user wants to see: those of a page, only those
// with a problem, only those changed. The filters hold together. What they
// hide is counted, so that a problem is never hidden unnoticed.

import type { DraftSlot } from '#lib/ipc/bindings/DraftSlot.ts';

import { marksOf } from './slots.ts';

/** Which page the fields shown stand on. */
export type PageChoice =
  | { readonly kind: 'all' }
  /** The page the view of the PDF shows, once it has come to rest. */
  | { readonly kind: 'visible' }
  /** A page, counted from zero. */
  | { readonly kind: 'page'; readonly page: number };

/** The filters of the form, all at once. */
export interface FormFilter {
  readonly page: PageChoice;
  readonly problems: boolean;
  readonly changed: boolean;
  /** Only the fields the profile or the tax law demands. */
  readonly required: boolean;
}

/** Every page: no page filter. */
export const ALL_PAGES: PageChoice = { kind: 'all' };

/** The page the view of the PDF shows. */
export const VISIBLE_PAGE: PageChoice = { kind: 'visible' };

/** No filter: every field is shown. */
export const NO_FILTER: FormFilter = {
  page: ALL_PAGES,
  problems: false,
  changed: false,
  required: false,
};

/** What a filter needs to know beyond a place itself. */
export interface FilterContext {
  /** The page the view of the PDF shows; none while it is hidden. */
  readonly visiblePage: number | undefined;
  /** Whether a place has a problem: of the core, or of what was typed into its field. */
  readonly hasProblem: (slot: DraftSlot) => boolean;
}

/** The page a choice stands for; none where every page counts. */
function pageOf(choice: PageChoice, context: FilterContext): number | undefined {
  switch (choice.kind) {
    case 'all':
      return undefined;
    case 'visible':
      return context.visiblePage;
    case 'page':
      return choice.page;
  }
}

/**
 * Whether a field stays under the filters. A place is on a page where a value
 * of it, or a value read before it was changed, stands there.
 *
 * | Filter                         | Place                               | Stays |
 * | ------------------------------ | ----------------------------------- | ----- |
 * | none                           | any                                 | yes   |
 * | page 1                         | a value read on page 1              | yes   |
 * | page 1                         | typed, read on page 1 before        | yes   |
 * | page 1                         | read on page 0 only                 | no    |
 * | page 1                         | no page: missing, or typed only     | no    |
 * | visible page, the PDF hidden   | any                                 | yes   |
 * | only problems                  | a problem of the core or the field  | yes   |
 * | only problems                  | none                                | no    |
 * | only changed                   | changed by the user                 | yes   |
 * | only changed                   | as read                             | no    |
 * | only required                  | demanded by the profile or the law  | yes   |
 * | only required                  | demanded by nothing                 | no    |
 * | page 1 and only problems       | a problem, no page                  | no    |
 * | any                            | added by the user, still empty      | yes   |
 *
 * A place the user added holds no value, no page and no problem: under a
 * filter it would go the moment it is added, so it stays until it is filled.
 */
export function keeps(slot: DraftSlot, filter: FormFilter, context: FilterContext): boolean {
  if (slot.added && slot.entries.length === 0) {
    return true;
  }
  const page = pageOf(filter.page, context);
  if (page !== undefined && !marksOf(slot).some((mark) => mark.page === page)) {
    return false;
  }
  if (filter.problems && !context.hasProblem(slot)) {
    return false;
  }
  if (filter.required && slot.requirement !== 'required') {
    return false;
  }
  return !filter.changed || slot.read !== null;
}

/**
 * How many fields a choice would show together with the other filters in
 * force: what the list of filters says beside each choice, so that the number
 * and the form agree once it is chosen.
 *
 * | Filters in force   | Choice          | Counts the places that are ...   |
 * | ------------------ | --------------- | -------------------------------- |
 * | none               | only problems   | with a problem                   |
 * | page 1             | only problems   | on page 1, with a problem        |
 * | only problems      | page 2          | on page 2, with a problem        |
 */
export function countWith(
  slots: readonly DraftSlot[],
  filter: FormFilter,
  choice: Partial<FormFilter>,
  context: FilterContext,
): number {
  const tried = { ...filter, ...choice };
  return slots.filter((slot) => keeps(slot, tried, context)).length;
}

/** How many places with a problem the filters hide. */
export function hiddenProblems(
  slots: readonly DraftSlot[],
  filter: FormFilter,
  context: FilterContext,
): number {
  return slots.filter((slot) => context.hasProblem(slot) && !keeps(slot, filter, context)).length;
}

/** How many filters are in force: what the badge of the button counts. */
export function filtersInForce(filter: FormFilter): number {
  return [filter.page.kind !== 'all', filter.problems, filter.changed, filter.required].filter(
    Boolean,
  ).length;
}
