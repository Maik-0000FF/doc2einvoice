// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import type { DraftEntry } from '#lib/ipc/bindings/DraftEntry.ts';
import type { DraftSlot } from '#lib/ipc/bindings/DraftSlot.ts';
import type { GroupOccurrence } from '#lib/ipc/bindings/GroupOccurrence.ts';
import type { GroupStep } from '#lib/ipc/bindings/GroupStep.ts';
import type { PlaceAt } from '#lib/ipc/bindings/PlaceAt.ts';

import type { MenuEntry, SubmenuEntry } from '#lib/components/base/menu.ts';

import {
  addableIn,
  type Addition,
  type AdditionNames,
  additionEntries,
  areaEntries,
  type AreaNames,
  type GroupOffer,
  type Offer,
  offerOf,
  STRUCTURE,
  targetOf,
} from './additions.ts';

const INVOICE_NUMBER = 1;
const SELLER_NAME = 27;
const SELLER_COUNTRY = 40;
const LINE_IDENTIFIER = 126;
const ITEM_NAME = 153;

function step(group: number, index: number | null = null): GroupStep {
  return { group, groupIdentifier: `BG-${String(group)}`, index, id: index };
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
    hints: [],
    pageDifference: null,
    offered: false,
    demandedBy: [],
    removal: 'deletes',
    requirement: 'optional',
    requiredByLaw: [],
    ...part,
  };
}

/** A value a place holds; only that it is there counts. */
const HELD: DraftEntry = {
  number: 1,
  term: null,
  within: [],
  text: 'x',
  scheme: null,
  origin: 'user',
  location: null,
  stated: false,
};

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
  return { group: groupNumber, index, id: index };
}

/** An occurrence the draft does not have yet. */
function next(groupNumber: number, index: number): GroupOccurrence {
  return { ...at(groupNumber, index), id: null };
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
      kept: false,
    });
    expect(numbers(offerOf([LINE_0], slots, 'en16931'))).not.toContain(LINE_IDENTIFIER);
    // The item of the second line has a place, that of the first has none.
    expect(groups(second)).not.toContain('BG-31');
    expect(groups(offerOf([LINE_0], slots, 'en16931'))).toContain('BG-31');
  });

  it('offers the first line with what every line needs', () => {
    const lines = group(offerOf([], [], 'en16931'), 'BG-25');

    expect(demanded(lines)).toEqual([126, 153, 129, 130, 146, 151, 131]);
    expect(lines.demanded.every((place) => place.within.length === 1)).toBe(true);
    expect(lines.demanded[0]?.within).toEqual([next(25, 0)]);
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
    ['xrechnung', 'BG-4', [27, 38, 37, 40, 41, 42, 43, 34]],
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

// The rows of offerOf on further occurrences, and the table of furtherOf.
describe('a further occurrence', () => {
  const value = { entries: [HELD] };
  const further = (offer: Offer): [string, GroupOccurrence[]][] =>
    offer.further.map((each) => [each.identifier, [...(each.terms[0]?.within ?? [])]]);
  const fills = (offer: Offer): (number | undefined)[] => offer.further.map((each) => each.fills);

  it('is offered after the last one that holds a value', () => {
    const slots = [slot(ITEM_NAME, [LINE_0, ITEM], value), slot(ITEM_NAME, [LINE_1, ITEM], value)];

    expect(further(offerOf([], slots, 'en16931'))).toEqual([['BG-25', [next(25, 2)]]]);
    // A line offers a further one of its own group as well.
    expect(further(offerOf([LINE_0], slots, 'en16931'))).toEqual([['BG-25', [next(25, 2)]]]);
  });

  it('is the last one again while that holds no value', () => {
    const slots = [slot(ITEM_NAME, [LINE_0, ITEM], value), slot(ITEM_NAME, [LINE_1, ITEM])];

    expect(further(offerOf([], slots, 'en16931'))).toEqual([['BG-25', [at(25, 1)]]]);
  });

  it('fills a gap in the count before it adds behind the last, the lowest first', () => {
    const lines = (...counts: number[]): DraftSlot[] =>
      counts.map((count) => slot(ITEM_NAME, [step(25, count), ITEM], value));

    expect(further(offerOf([], lines(0, 2), 'en16931'))).toEqual([['BG-25', [next(25, 1)]]]);
    expect(further(offerOf([], lines(1, 3), 'en16931'))).toEqual([['BG-25', [next(25, 0)]]]);
    // It is named as the one that fills the gap; one behind the last is not.
    expect(fills(offerOf([], lines(0, 2), 'en16931'))).toEqual([1]);
    expect(fills(offerOf([], lines(0, 1), 'en16931'))).toEqual([undefined]);
    // The gap goes before a last occurrence that is still empty.
    const emptyLast = [...lines(0), slot(ITEM_NAME, [step(25, 2), ITEM])];
    expect(further(offerOf([], emptyLast, 'en16931'))).toEqual([['BG-25', [next(25, 1)]]]);
  });

  it('is none of a group without a place: that is offered among the groups', () => {
    const offer = offerOf([], [slot(INVOICE_NUMBER, [], value)], 'en16931');

    expect(offer.further).toEqual([]);
    expect(groups(offer)).toContain('BG-25');
  });

  it('is counted within the occurrence around it', () => {
    const allowance = (line: GroupStep, index: number): DraftSlot =>
      slot(136, [line, step(27, index)], value);
    const slots = [allowance(LINE_0, 0), allowance(LINE_1, 0), allowance(LINE_1, 1)];

    expect(further(offerOf([LINE_0], slots, 'en16931'))).toEqual([
      ['BG-25', [next(25, 2)]],
      ['BG-27', [at(25, 0), next(27, 1)]],
    ]);
  });
});

// The row of offerOf on places kept, and that of additionEntries.
describe('a place whose value read is kept', () => {
  const NAMES: AdditionNames = {
    term: (identifier) => identifier,
    group: (identifier) => identifier,
    required: (name) => `${name}!`,
    further: (group) => `more ${group}`,
    missing: (group, index) => `missing ${group} #${String(index)}`,
    kept: (name) => `${name} [kept]`,
    requiredKept: (name) => `${name} [demanded, kept]`,
  };
  const labels = (offer: Offer): string[] =>
    additionEntries(offer, 'x', NAMES).flatMap((entry) =>
      entry.kind === 'separator' ? [] : [entry.label],
    );

  it('names its term as keeping it, at its own occurrence only', () => {
    const kept = [{ number: LINE_IDENTIFIER, within: [at(25, 1)] }];
    const slots = [slot(ITEM_NAME, [LINE_0, ITEM]), slot(ITEM_NAME, [LINE_1, ITEM])];
    const marks = (line: GroupStep): boolean | undefined =>
      offerOf([line], slots, 'en16931', kept).terms.find((term) => term.term === LINE_IDENTIFIER)
        ?.kept;

    expect(marks(LINE_1)).toBe(true);
    expect(marks(LINE_0)).toBe(false);
    // A rule demands the identifier of a line: both marks stand as one.
    expect(labels(offerOf([LINE_1], slots, 'en16931', kept))).toContain('BT-126 [demanded, kept]');
    // The note of a line is demanded by no rule: the one mark alone.
    const note = [{ number: 127, within: [at(25, 1)] }];
    expect(labels(offerOf([LINE_1], slots, 'en16931', note))).toContain('BT-127 [kept]');
  });

  it('names the group it stands in, where that has no place, also from a group within', () => {
    // The country of the seller stands in BG-5, within BG-4.
    const kept = [{ number: SELLER_COUNTRY, within: [] }];

    const invoice = offerOf([], [], 'en16931', kept);
    expect(group(invoice, 'BG-4').kept).toBe(true);
    expect(group(invoice, 'BG-7').kept).toBe(false);
    expect(labels(invoice)).toContain('BG-4 [kept]');
    expect(group(offerOf([SELLER], [], 'en16931', kept), 'BG-5').kept).toBe(true);
  });

  it('names the occurrence that fills a gap, where the place was kept in it', () => {
    const kept = [{ number: ITEM_NAME, within: [at(25, 1)] }];
    const value = { entries: [HELD] };
    const slots = [
      slot(ITEM_NAME, [LINE_0, ITEM], value),
      slot(ITEM_NAME, [step(25, 2), ITEM], value),
    ];

    expect(labels(offerOf([], slots, 'en16931', kept))).toContain('missing BG-25 #1 [kept]');
    expect(offerOf([], slots, 'en16931').further[0]?.kept).toBe(false);
  });
});

// The table of targetOf (additions.ts), row by row.
describe('targetOf', () => {
  const slots = [slot(INVOICE_NUMBER, []), slot(ITEM_NAME, [LINE_0, ITEM])];

  it.each([
    ['none yet', undefined, []],
    ['one that holds a place', [LINE_0, ITEM], [LINE_0, ITEM]],
    ['one that holds a place in a group within it', [LINE_0], [LINE_0]],
    ['one whose last place was removed', [SELLER], []],
    ['an occurrence the draft does not have', [LINE_1], []],
    ['the invoice itself', [], []],
  ] as const)('%s', (_name, worksIn, target) => {
    expect(targetOf(worksIn, slots)).toEqual(target);
  });

  it('names an occurrence that moved up by the count it has now', () => {
    const third = step(25, 2);
    const moved = { ...third, index: 1 };
    expect(targetOf([third, ITEM], [slot(ITEM_NAME, [moved, ITEM])])).toEqual([moved, ITEM]);
  });

  it('is the invoice in a draft without a place', () => {
    expect(targetOf([SELLER], [])).toEqual([]);
  });
});

// The table of additionEntries (additions.ts), row by row.
describe('additionEntries', () => {
  const NAMES: AdditionNames = {
    term: (identifier) => `term ${identifier}`,
    group: (identifier) => `group ${identifier}`,
    required: (name) => `${name}!`,
    further: (group) => `more ${group}`,
    missing: (group, index) => `missing ${group} #${String(index)}`,
    kept: (name) => `${name} [kept]`,
    requiredKept: (name) => `${name} [demanded, kept]`,
  };
  const within = [at(25, 0)];
  const name = { term: 153, identifier: 'BT-153', within, required: true, kept: false };
  const note = { term: 127, identifier: 'BT-127', within, required: false, kept: false };
  const demanding: GroupOffer = {
    identifier: 'BG-29',
    demanded: [{ term: 146, identifier: 'BT-146', within }],
    terms: [],
    kept: false,
  };
  const free: GroupOffer = { identifier: 'BG-26', demanded: [], terms: [note], kept: false };

  it('is empty where nothing is offered', () => {
    expect(additionEntries({ terms: [], groups: [], further: [] }, 'Line 1', NAMES)).toEqual([]);
  });

  it('names the section, then each term with its identifier, a demanded one marked', () => {
    expect(
      additionEntries({ terms: [name, note], groups: [], further: [] }, 'Line 1', NAMES),
    ).toEqual([
      { kind: 'heading', label: 'Line 1' },
      { kind: 'item', id: [name], label: 'term BT-153!', note: 'BT-153', disabled: false },
      { kind: 'item', id: [note], label: 'term BT-127', note: 'BT-127', disabled: false },
    ]);
  });

  it('parts terms and groups by a line, and only then', () => {
    const kinds = (offer: Offer): string[] =>
      additionEntries(offer, 'Line 1', NAMES).map((entry) => entry.kind);

    expect(kinds({ terms: [note], groups: [demanding], further: [] })).toEqual([
      'heading',
      'item',
      'separator',
      'item',
    ]);
    expect(kinds({ terms: [], groups: [demanding], further: [] })).toEqual(['heading', 'item']);
  });

  it('names a further occurrence first, one that fills a gap as missing, with a line after', () => {
    const entries = additionEntries(
      {
        terms: [note],
        groups: [],
        further: [
          { ...demanding, fills: undefined },
          { ...free, fills: 1 },
        ],
      },
      'Line 1',
      NAMES,
    );

    expect(entries.map((entry) => (entry.kind === 'separator' ? '-' : entry.label))).toEqual([
      'Line 1',
      'more group BG-29',
      'missing group BG-26 #1',
      '-',
      'term BT-127',
    ]);
    const alone = { terms: [], groups: [], further: [{ ...demanding, fills: undefined }] };
    expect(additionEntries(alone, 'x', NAMES)).toHaveLength(2);
  });

  it('adds a group by the places demanded in it, or offers its terms to choose from', () => {
    const [, withDemand, withChoice] = additionEntries(
      { terms: [], groups: [demanding, free], further: [] },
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

// The tables of areaEntries (additions.ts), row by row. A name is its
// identifier here; what is added along with an entry is written behind it.
describe('areaEntries', () => {
  const NAMES: AreaNames = {
    term: (identifier) => identifier,
    group: (identifier) => identifier,
    required: (name) => `${name}*`,
    further: (group) => `another ${group}`,
    missing: (group, index) => `missing ${group} ${String(index + 1)}`,
    kept: (name) => `${name} kept`,
    requiredKept: (name) => `${name}* kept`,
    section: (path) => {
      const last = path.at(-1);
      return last === undefined
        ? 'Invoice'
        : last.index === null
          ? last.groupIdentifier
          : `${last.groupIdentifier} ${String(last.index + 1)}`;
    },
    whole: (group) => `whole ${group}`,
    removed: 'Removed',
    workedIn: 'Worked in',
  };
  type Entry = MenuEntry<Addition> | SubmenuEntry<Addition>;
  const written = (entry: Entry): string => {
    switch (entry.kind) {
      case 'separator':
        return '-';
      case 'heading':
        return `[${entry.label}]`;
      case 'item': {
        const along = entry.id.slice(1).map((place) => place.identifier);
        return along.length === 0 ? entry.label : `${entry.label} with ${along.join(', ')}`;
      }
      default:
        return `${entry.label} >`;
    }
  };
  const entriesFor = (
    slots: readonly DraftSlot[],
    kept: readonly PlaceAt[] = [],
    workedIn: readonly GroupStep[] = [],
  ): MenuEntry<Addition>[] =>
    areaEntries(addableIn(slots, 'xrechnung', kept), kept, 'xrechnung', workedIn, NAMES);
  const within = (entries: readonly Entry[], ...labels: readonly string[]): readonly Entry[] =>
    labels.reduce<readonly Entry[]>((list, label) => {
      const found = list.find((entry) => entry.kind === 'submenu' && entry.label === label);
      if (found?.kind !== 'submenu') {
        throw new Error(`no submenu ${label}`);
      }
      return found.items;
    }, entries);
  const read = (entries: readonly Entry[], ...labels: readonly string[]): string[] =>
    within(entries, ...labels).map(written);

  it('lists the invoice and every group that stands in no other, wherever was worked', () => {
    const areas = STRUCTURE.groups.filter((each) => each.parent === null);
    expect(entriesFor([]).map(written)).toEqual([
      'Invoice >',
      ...areas.map((each) => `${each.identifier} >`),
    ]);
  });

  it('puts the section worked in last on top, with a further one of its own group', () => {
    const entries = entriesFor([slot(LINE_IDENTIFIER, [LINE_0])], [], [LINE_0]);
    expect(entries.slice(0, 4).map(written)).toEqual([
      '[Worked in]',
      'BG-25 1 >',
      '-',
      'Invoice >',
    ]);
    expect(read(entries, 'BG-25 1')[0]).toMatch(/^another BG-25 with /);
    expect(read(entries, 'BG-25 1')).not.toContain('BT-126*');
  });

  it('puts the fields removed first, under their sections, their groups along', () => {
    const entries = entriesFor(
      [slot(SELLER_NAME, [SELLER])],
      [
        { number: INVOICE_NUMBER, within: [] },
        { number: ITEM_NAME, within: [at(25, 0)] },
      ],
    );
    expect(entries[0]).toMatchObject({ kind: 'submenu', label: 'Removed', count: '2' });
    const removed = read(entries, 'Removed');
    expect(removed.slice(0, 3)).toEqual(['[Invoice]', 'BT-1*', '[BG-31, BG-25 1]']);
    // The line went: what every line needs comes back with the name.
    expect(removed[3]).toMatch(/^BT-153\* with .*BT-129/);
  });

  it('names a place kept whose count does not fit nowhere', () => {
    const entries = entriesFor([], [{ number: ITEM_NAME, within: [] }]);
    expect(entries.map(written)).not.toContain('Removed >');
  });

  it('puts a group within another under its name, and leaves one with nothing to add out', () => {
    const seller = read(entriesFor([slot(SELLER_NAME, [SELLER])]), 'BG-4');
    expect(seller).not.toContain('BT-27*');
    expect(seller).toContain('[BG-5]');
    expect(seller.indexOf('[BG-5]')).toBeGreaterThan(seller.indexOf('BT-28'));

    const address = STRUCTURE.terms
      .filter((term) => term.group === SELLER_ADDRESS.group)
      .map((term) => slot(term.number, [SELLER, SELLER_ADDRESS]));
    expect(read(entriesFor(address), 'BG-4')).not.toContain('[BG-5]');
  });

  it('adds the groups on the way with a field, each place once', () => {
    const delivery = within(entriesFor([]), 'BG-13');
    const country = delivery.find((entry) => entry.kind === 'item' && entry.label === 'BT-80*');
    if (country?.kind !== 'item') {
      throw new Error('no country of delivery');
    }
    const identifiers = country.id.map((place) => place.identifier);
    expect(identifiers[0]).toBe('BT-80');
    expect(new Set(identifiers).size).toBe(identifiers.length);
    // A field of a group that has a place comes alone.
    expect(read(entriesFor([slot(SELLER_NAME, [SELLER])]), 'BG-4')).toContain('BT-28');
  });

  it('offers a group without a place whole where its rules demand more than one field', () => {
    const [whole] = within(entriesFor([]), 'BG-25');
    expect(whole).toMatchObject({ kind: 'item', label: 'whole BG-25' });
    expect(read(entriesFor([]), 'BG-13')[0]).toBe('BT-72');
  });

  it('offers a group whole only where it demands a field of its own', () => {
    const wholes = (group: string, slots: readonly DraftSlot[] = []): string[] =>
      read(entriesFor(slots), group).filter((name) => name.startsWith('whole'));
    const names = (group: string): (string | undefined)[] =>
      wholes(group).map((name) => name.split(' with ')[0]);
    // The contact of the buyer demands nothing, and its address comes with
    // the buyer; address and contact of the seller both come with it.
    expect(names('BG-7')).toEqual(['whole BG-7']);
    expect(names('BG-4')).toEqual(['whole BG-4']);
    // The credit transfer and the direct debit have fields of their own: an
    // entry begins with these, what the payment around it demands comes along.
    expect(names('BG-16')).toEqual(['whole BG-17', 'whole BG-19']);
    const transfer = within(entriesFor([]), 'BG-16').find(
      (entry) => entry.kind === 'item' && entry.label === 'whole BG-17',
    );
    const added = transfer?.kind === 'item' ? transfer.id.map((place) => place.identifier) : [];
    expect(added).toEqual(['BT-84', 'BT-81']);
  });

  it('names the line of a section of it that stands alone', () => {
    const inLine = (index: number): PlaceAt => ({ number: ITEM_NAME, within: [at(25, index)] });
    const slots = [slot(LINE_IDENTIFIER, [LINE_0]), slot(LINE_IDENTIFIER, [LINE_1])];
    const entries = entriesFor(
      [...slots, slot(154, [LINE_1, ITEM])],
      [inLine(0), inLine(1)],
      [LINE_1, ITEM],
    );
    const headings = read(entries, 'Removed').filter((name) => name.startsWith('['));
    expect(headings).toEqual(['[BG-31, BG-25 1]', '[BG-31, BG-25 2]']);
    expect(entries.map(written)).toContain('BG-31, BG-25 2 >');
  });

  it('gives each occurrence of a group that repeats a submenu, after a further one', () => {
    const entries = entriesFor([
      slot(LINE_IDENTIFIER, [LINE_0], { entries: [HELD] }),
      slot(LINE_IDENTIFIER, [LINE_1], { entries: [HELD] }),
    ]);
    const lines = read(entries, 'BG-25');
    expect(lines[0]).toMatch(/^another BG-25 with /);
    expect(lines.slice(1)).toEqual(['-', 'BG-25 1 >', 'BG-25 2 >']);
    const [field] = within(entries, 'BG-25', 'BG-25 2');
    expect(field?.kind === 'item' ? field.id[0]?.within : []).toEqual([at(25, 1)]);
  });

  it('goes no deeper than a submenu in a submenu', () => {
    const entries = entriesFor([
      slot(ITEM_NAME, [LINE_0, ITEM]),
      slot(160, [LINE_0, ITEM, step(32, 0)], { entries: [HELD] }),
    ]);
    const line = within(entries, 'BG-25', 'BG-25 1');
    expect(line.some((entry) => entry.kind === 'submenu')).toBe(false);
    const names = line.map(written);
    expect(names).toContain('[BG-32 1]');
    expect(names.some((name) => name.startsWith('another BG-32'))).toBe(true);
  });

  it('leaves an area empty where nothing is left to add', () => {
    const entries = entriesFor(
      STRUCTURE.terms
        .filter((term) => term.group === 2)
        .map((term) => slot(term.number, [step(2)])),
    );
    expect(read(entries, 'BG-2')).toEqual([]);
  });
});
