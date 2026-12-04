// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import type { DraftSlot } from '#lib/ipc/bindings/DraftSlot.ts';
import type { GroupOccurrence } from '#lib/ipc/bindings/GroupOccurrence.ts';
import type { GroupStep } from '#lib/ipc/bindings/GroupStep.ts';

import {
  type AdditionNames,
  additionEntries,
  type GroupOffer,
  type Offer,
  offerOf,
  STRUCTURE,
} from './additions.ts';

const INVOICE_NUMBER = 1;
const SELLER_NAME = 27;
const SELLER_COUNTRY = 40;
const LINE_IDENTIFIER = 126;
const ITEM_NAME = 153;

function step(group: number, index: number | null = null): GroupStep {
  return { group, groupIdentifier: `BG-${String(group)}`, index };
}

const SELLER = step(4);
const SELLER_ADDRESS = step(5);
const LINE_0 = step(25, 0);
const LINE_1 = step(25, 1);
const ITEM = step(31);

function slot(number: number, path: GroupStep[], part: Partial<DraftSlot> = {}): DraftSlot {
  return {
    number,
    term: { identifier: `BT-${String(number)}`, dataType: 'text' },
    within: [],
    path,
    settable: true,
    entries: [],
    read: null,
    added: false,
    problems: [],
    adjustment: null,
    ...part,
  };
}

const numbers = (offer: Offer): number[] => offer.terms.map((term) => term.term);
const groups = (offer: Offer): string[] => offer.groups.map((group) => group.identifier);

function group(offer: Offer, identifier: string): GroupOffer {
  const found = offer.groups.find((each) => each.identifier === identifier);
  if (found === undefined) {
    throw new Error(`${identifier} is not offered`);
  }
  return found;
}

const demanded = (offer: GroupOffer): number[] => offer.demanded.map((place) => place.term);

function at(groupNumber: number, index: number): GroupOccurrence {
  return { group: groupNumber, index };
}

// The table of offerOf (additions.ts), row by row.
describe('offerOf', () => {
  it('offers the invoice its other terms and every group without a place', () => {
    const offer = offerOf([], [slot(INVOICE_NUMBER, [])], 'en16931');

    const own = STRUCTURE.terms.filter((term) => term.group === null).map((term) => term.number);
    expect(numbers(offer)).toEqual(own.filter((number) => number !== INVOICE_NUMBER));
    expect(groups(offer)).toEqual(
      STRUCTURE.groups.filter((each) => each.parent === null).map((each) => each.identifier),
    );
    expect(offer.terms.every((term) => term.within.length === 0)).toBe(true);
  });

  it('offers a group its other terms and the groups within it', () => {
    const offer = offerOf([SELLER], [slot(SELLER_NAME, [SELLER])], 'en16931');

    expect(numbers(offer)).not.toContain(SELLER_NAME);
    expect(numbers(offer)).toContain(SELLER_NAME + 1);
    expect(groups(offer)).toEqual(['BG-5', 'BG-6']);
  });

  it('does not offer a group that has a place', () => {
    const slots = [slot(SELLER_NAME, [SELLER]), slot(SELLER_COUNTRY, [SELLER, SELLER_ADDRESS])];

    expect(groups(offerOf([SELLER], slots, 'en16931'))).toEqual(['BG-6']);
    expect(groups(offerOf([], slots, 'en16931'))).not.toContain('BG-4');
  });

  it('offers a term at the occurrence of its section, whatever another holds', () => {
    const slots = [slot(LINE_IDENTIFIER, [LINE_0]), slot(ITEM_NAME, [LINE_1, ITEM])];

    const second = offerOf([LINE_1], slots, 'en16931');

    expect(second.terms[0]).toEqual({
      term: LINE_IDENTIFIER,
      identifier: 'BT-126',
      within: [at(25, 1)],
      required: true,
    });
    expect(numbers(offerOf([LINE_0], slots, 'en16931'))).not.toContain(LINE_IDENTIFIER);
    // The item of the second line has a place, that of the first has none.
    expect(groups(second)).not.toContain('BG-31');
    expect(groups(offerOf([LINE_0], slots, 'en16931'))).toContain('BG-31');
  });

  it('offers the first line with what every line needs', () => {
    const lines = group(offerOf([], [], 'en16931'), 'BG-25');

    expect(demanded(lines)).toEqual([126, 129, 130, 131, 146, 151, 153]);
    expect(lines.demanded.every((place) => place.within.length === 1)).toBe(true);
    expect(lines.demanded[0]?.within).toEqual([at(25, 0)]);
  });

  it('does not offer a further line where the invoice has one', () => {
    const offer = offerOf([], [slot(ITEM_NAME, [LINE_0, ITEM])], 'en16931');

    expect(groups(offer)).not.toContain('BG-25');
  });

  it('offers a group nothing is demanded in by its terms', () => {
    const delivery = group(offerOf([], [], 'en16931'), 'BG-13');

    expect(delivery.demanded).toEqual([]);
    expect(delivery.terms.map((term) => term.term)).toEqual(
      STRUCTURE.terms.filter((term) => term.group === 13).map((term) => term.number),
    );
  });

  it('counts a place where its term cannot stand for nothing', () => {
    const misplaced = slot(SELLER_NAME, [], { settable: false });

    expect(numbers(offerOf([SELLER], [misplaced], 'en16931'))).toContain(SELLER_NAME);
    expect(groups(offerOf([], [misplaced], 'en16931'))).toContain('BG-4');
  });
});

// The table of what is added with a group (additions.ts), by its rows.
describe('what a profile demands with a group', () => {
  it.each([
    // In every invoice, and in a group within that must be there (BG-5).
    ['en16931', 'BG-4', [27, 40]],
    // XRechnung demands the contact (BG-6) and more of the address.
    ['xrechnung', 'BG-4', [27, 34, 37, 38, 40, 41, 42, 43]],
    // In every one of the group added.
    ['en16931', 'BG-16', [81]],
    // Nothing is demanded.
    ['en16931', 'BG-13', []],
  ] as const)('%s, %s', (profile, identifier, terms) => {
    expect(demanded(group(offerOf([], [], profile), identifier))).toEqual(terms);
  });

  it('leaves the choice between terms that meet a rule alike to the user', () => {
    // BG-14 stands in BG-13; BT-73 and BT-74 meet BR-CO-19 for each other.
    const period = group(offerOf([step(13)], [], 'en16931'), 'BG-14');

    expect(period.demanded).toEqual([]);
    expect(period.terms.map((term) => [term.term, term.required])).toEqual([
      [73, false],
      [74, false],
    ]);
  });

  it('leaves out a group within that may be missing or repeats', () => {
    const lines = group(offerOf([], [], 'en16931'), 'BG-25');

    // BG-26 may be missing, BG-27 and BG-32 repeat.
    const left = STRUCTURE.terms
      .filter((term) => [26, 27, 28, 32].includes(term.group ?? 0))
      .map((term) => term.number);
    expect(demanded(lines).filter((term) => left.includes(term))).toEqual([]);
  });

  it('marks a term a rule demands wherever its group is', () => {
    const offer = offerOf([SELLER], [], 'xrechnung');
    const required = offer.terms.filter((term) => term.required).map((term) => term.term);

    // BT-29 to BT-31 are met by each other and not marked.
    expect(required).toEqual([27, 34]);
  });
});

// The table of additionEntries (additions.ts), row by row.
describe('additionEntries', () => {
  const NAMES: AdditionNames = {
    term: (identifier) => `term ${identifier}`,
    group: (identifier) => `group ${identifier}`,
    required: (name) => `${name}!`,
  };
  const within = [at(25, 0)];
  const name = { term: 153, identifier: 'BT-153', within, required: true };
  const note = { term: 127, identifier: 'BT-127', within, required: false };
  const demanding: GroupOffer = {
    identifier: 'BG-29',
    demanded: [{ term: 146, identifier: 'BT-146', within }],
    terms: [],
  };
  const free: GroupOffer = { identifier: 'BG-26', demanded: [], terms: [note] };

  it('is empty where nothing is offered', () => {
    expect(additionEntries({ terms: [], groups: [] }, 'Line 1', NAMES)).toEqual([]);
  });

  it('names the section, then each term with its identifier, a demanded one marked', () => {
    expect(additionEntries({ terms: [name, note], groups: [] }, 'Line 1', NAMES)).toEqual([
      { kind: 'heading', label: 'Line 1' },
      { kind: 'item', id: [name], label: 'term BT-153!', note: 'BT-153', disabled: false },
      { kind: 'item', id: [note], label: 'term BT-127', note: 'BT-127', disabled: false },
    ]);
  });

  it('parts terms and groups by a line, and only then', () => {
    const kinds = (offer: Offer): string[] =>
      additionEntries(offer, 'Line 1', NAMES).map((entry) => entry.kind);

    expect(kinds({ terms: [note], groups: [demanding] })).toEqual([
      'heading',
      'item',
      'separator',
      'item',
    ]);
    expect(kinds({ terms: [], groups: [demanding] })).toEqual(['heading', 'item']);
  });

  it('adds a group by the places demanded in it, or offers its terms to choose from', () => {
    const [, withDemand, withChoice] = additionEntries(
      { terms: [], groups: [demanding, free] },
      'Line 1',
      NAMES,
    );

    expect(withDemand).toEqual({
      kind: 'item',
      id: demanding.demanded,
      label: 'group BG-29',
      note: 'BG-29',
      disabled: false,
    });
    expect(withChoice).toEqual({
      kind: 'group',
      label: 'group BG-26',
      items: [{ kind: 'item', id: [note], label: 'term BT-127', note: 'BT-127', disabled: false }],
    });
  });
});
