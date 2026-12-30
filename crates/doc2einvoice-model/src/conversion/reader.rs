// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Finds the entries of a draft by the business term and the place they
//! stand at, and keeps track of which were taken up.
//!
//! Whether a term occurs once, whether two entries contradict each other and
//! whether the occurrences of a group are counted without a gap is decided
//! here, so that every part of the invoice is built on the same answers. No
//! value is given its type here; a number is read only to tell whether two
//! entries write the same one.
//!
//! The entries are sorted once, when the draft is read: by term and place, by
//! the groups a value is held of, and by the occurrences each group is
//! counted with. Every question after that is answered from what was sorted,
//! so that reading an invoice of many lines takes time in proportion to its
//! entries.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use rust_decimal::Decimal;

use super::{Problem, ProblemKind, Subject, form};
use crate::draft::{Draft, Entry, Occurrence, Scheme};
use crate::terms::{
    DataType, Misplacement, group_by_number, repeatable_groups, stands_at, term_by_number,
};

/// What a draft holds for a business term that occurs once where it stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Found<'a> {
    /// No entry.
    Nothing,
    /// One value, though it may be entered more than once.
    One(&'a Entry),
    /// Entries that say different things.
    Conflict,
}

/// Whether an entry stands where its business term can stand, as
/// [`stands_at`] decides it.
fn stands(entry: &Entry) -> Result<(), ProblemKind> {
    stands_at(entry.term, &entry.within).map_err(|misplacement| match misplacement {
        Misplacement::UnknownTerm => ProblemKind::UnknownTerm,
        Misplacement::Misplaced => ProblemKind::Misplaced,
    })
}

/// The groups a business term belongs to: its own, and each group around
/// that one, innermost first.
fn groups_of(term: u16) -> Vec<u16> {
    let mut groups = Vec::new();
    let mut current = term_by_number(term).and_then(|term| term.group);
    while let Some(number) = current {
        groups.push(number);
        current = group_by_number(number).and_then(|group| group.parent);
    }
    groups
}

/// What an entry of a business term says, in the one form two entries that
/// say the same thing share: its scheme, and its number where it is one, its
/// text otherwise.
///
/// A number may be written in more than one way, and two ways of writing one
/// number are one value. Every other kind of value has one form in a draft:
/// there the text decides.
///
/// | Kind of the term       | First          | Second         | The same |
/// |------------------------|----------------|----------------|----------|
/// | any                    | a text         | the same text  | yes      |
/// | a number               | `19`           | `19.00`        | yes      |
/// | a number               | `19`           | `20`           | no       |
/// | a number               | `19`           | `x`            | no       |
/// | a number               | `x`            | `y`            | no       |
/// | not a number           | `19`           | `19.00`        | no       |
/// | a day                  | `2026-11-21`   | `2026-11-22`   | no       |
/// | any, schemes differ    | a text         | the same text  | no       |
///
/// Entries are held against this form, not against each other: a term with
/// tens of thousands of different entries would otherwise be compared in
/// pairs, and the time would grow with the square of their number.
#[derive(PartialEq, Eq, Hash)]
struct Said<'a> {
    /// The scheme the value is formed after, whole: whatever a scheme
    /// holds belongs to what the entry says.
    scheme: Option<&'a Scheme>,
    value: SaidValue<'a>,
}

/// The value an entry says: see [`Said`].
#[derive(PartialEq, Eq, Hash)]
enum SaidValue<'a> {
    /// A number, without the zeros that end it: `19` and `19.00` are one.
    Number(Decimal),
    /// Any other value, and what stands for a number without being one.
    Text(&'a str),
}

impl<'a> Said<'a> {
    fn of(kind: DataType, entry: &'a Entry) -> Self {
        let is_number = matches!(
            kind,
            DataType::Amount
                | DataType::Percentage
                | DataType::Quantity
                | DataType::UnitPriceAmount
        );
        let number = is_number.then(|| form::number(&entry.text).ok()).flatten();
        Self {
            scheme: entry.scheme.as_ref(),
            value: number.map_or(SaidValue::Text(&entry.text), |number| {
                SaidValue::Number(number.normalize())
            }),
        }
    }
}

/// The entries of a draft, as the conversion reads them.
#[derive(Debug)]
pub struct Reader<'a> {
    entries: &'a [Entry],
    /// The places in the draft of the entries of a term at a place.
    by_place: BTreeMap<u16, BTreeMap<&'a [Occurrence], Vec<usize>>>,
    /// The places at which the draft holds a value of a group, or of a group
    /// that group holds. A place names the occurrences of the repeatable
    /// groups the group stands in, its own among them.
    held: BTreeMap<u16, BTreeSet<&'a [Occurrence]>>,
    /// The occurrences a repeatable group is counted with inside a place.
    counted: BTreeMap<u16, BTreeMap<&'a [Occurrence], BTreeSet<usize>>>,
    /// Whether the entry of the same place in the draft was taken up or
    /// refused.
    settled: Vec<bool>,
    /// What keeps the draft from becoming an invoice, in the order found.
    pub problems: Vec<Problem>,
}

impl<'a> Reader<'a> {
    /// Reads a draft. An entry that stands where its term cannot stand is
    /// refused at once and plays no further part.
    pub fn new(draft: &'a Draft) -> Self {
        let mut reader = Self {
            entries: &draft.entries,
            by_place: BTreeMap::new(),
            held: BTreeMap::new(),
            counted: BTreeMap::new(),
            settled: vec![false; draft.entries.len()],
            problems: Vec::new(),
        };
        for (place, entry) in draft.entries.iter().enumerate() {
            if let Err(kind) = stands(entry) {
                reader.settled[place] = true;
                reader.problem(Subject::Term(entry.term), &entry.within, kind);
                continue;
            }
            let within = entry.within.as_slice();
            reader
                .by_place
                .entry(entry.term)
                .or_default()
                .entry(within)
                .or_default()
                .push(place);
            for (depth, occurrence) in within.iter().enumerate() {
                reader
                    .counted
                    .entry(occurrence.group)
                    .or_default()
                    .entry(&within[..depth])
                    .or_default()
                    .insert(occurrence.index);
            }
            for group in groups_of(entry.term) {
                // The place of a group names as many occurrences as there
                // are repeatable groups it stands in, and those are the
                // outermost ones of the entry.
                let depth = repeatable_groups(Some(group)).len().min(within.len());
                reader
                    .held
                    .entry(group)
                    .or_default()
                    .insert(&within[..depth]);
            }
        }
        reader
    }

    /// Notes what keeps the draft from becoming an invoice.
    pub fn problem(&mut self, subject: Subject, within: &[Occurrence], kind: ProblemKind) {
        self.problems.push(Problem {
            subject,
            within: within.to_vec(),
            kind,
        });
    }

    /// The places in the draft of the entries of a term at a place.
    fn places(&self, term: u16, within: &[Occurrence]) -> &[usize] {
        self.by_place
            .get(&term)
            .and_then(|places| places.get(within))
            .map_or(&[], Vec::as_slice)
    }

    /// The values among the entries of a term at a place, each once, in the
    /// order entered.
    fn distinct(&self, term: u16, within: &[Occurrence]) -> Vec<&'a Entry> {
        let kind = term_by_number(term).map_or(DataType::Text, |term| term.data_type);
        let mut said = HashSet::new();
        self.places(term, within)
            .iter()
            .map(|&place| &self.entries[place])
            .filter(|entry| said.insert(Said::of(kind, entry)))
            .collect()
    }

    /// Every value of a term at a place, each once, in the order entered,
    /// and takes the entries up. Of two entries that say the same thing the
    /// first is the value.
    pub fn values(&mut self, term: u16, within: &[Occurrence]) -> Vec<&'a Entry> {
        let values = self.distinct(term, within);
        for place in self.places(term, within).to_vec() {
            self.settled[place] = true;
        }
        values
    }

    /// The value of a term that occurs once where it stands, and takes its
    /// entries up.
    ///
    /// | Entries for the term at the place        | Found                    |
    /// |------------------------------------------|--------------------------|
    /// | none                                     | nothing                  |
    /// | one                                      | that value               |
    /// | several that say the same thing          | the first of them        |
    /// | several that say different things        | a conflict, noted        |
    pub fn value(&mut self, term: u16, within: &[Occurrence]) -> Found<'a> {
        match self.values(term, within).as_slice() {
            [] => Found::Nothing,
            [entry] => Found::One(entry),
            _ => {
                self.problem(Subject::Term(term), within, ProblemKind::Conflict);
                Found::Conflict
            }
        }
    }

    /// The text of a term that occurs once where it stands, without taking
    /// its entries up or noting anything. None where the draft holds no
    /// value or contradicts itself.
    pub fn peek(&self, term: u16, within: &[Occurrence]) -> Option<&'a str> {
        match self.distinct(term, within).as_slice() {
            [entry] => Some(entry.text.as_str()),
            _ => None,
        }
    }

    /// Whether the draft holds a value of a term at a place, one or several.
    pub fn has(&self, term: u16, within: &[Occurrence]) -> bool {
        !self.places(term, within).is_empty()
    }

    /// Whether the draft holds a value of a group, or of a group it holds, at
    /// a place. The place names the occurrences of the repeatable groups the
    /// group stands in, its own among them.
    pub fn holds(&self, group: u16, within: &[Occurrence]) -> bool {
        self.held
            .get(&group)
            .is_some_and(|places| places.contains(within))
    }

    /// The occurrences of a repeatable group at a place, in order. The place
    /// names the occurrences of the repeatable groups around it.
    ///
    /// A gap is noted once, at the first occurrence that is missing, however
    /// many are missing: the number a draft counts an occurrence with is a
    /// value of the draft, and what is noted must not grow with it.
    ///
    /// | Occurrences the draft names   | Given back   | Noted                       |
    /// |-------------------------------|--------------|-----------------------------|
    /// | none                          | none         | nothing                     |
    /// | 0, 1, 2                       | 0, 1, 2      | nothing                     |
    /// | 0, 2                          | 0, 2         | a gap at 1                  |
    /// | 2                             | 2            | a gap at 0                  |
    /// | 0, 5, 9                       | 0, 5, 9      | a gap at 1, a gap at 6      |
    /// | 1, 0, 1                       | 0, 1         | nothing                     |
    /// | 0 and the highest number      | both         | a gap at 1                  |
    /// | the highest number alone      | that one     | a gap at 0                  |
    pub fn occurrences(&mut self, group: u16, within: &[Occurrence]) -> Vec<usize> {
        let named: Vec<usize> = self
            .counted
            .get(&group)
            .and_then(|places| places.get(within))
            .map(|indices| indices.iter().copied().collect())
            .unwrap_or_default();
        let mut expected = Some(0);
        for index in &named {
            // After the highest number there is no next one, and nothing
            // sorted after it either.
            if let Some(first_missing) = expected.filter(|expected| expected < index) {
                let mut place = within.to_vec();
                place.push(Occurrence {
                    group,
                    index: first_missing,
                });
                self.problem(Subject::Group(group), &place, ProblemKind::Gap);
            }
            expected = index.checked_add(1);
        }
        named
    }

    /// Notes every entry that no part of the invoice took up. There is none
    /// as long as every business term is read where it can stand; an entry
    /// left over is refused all the same, so that nothing is lost silently.
    pub fn refuse_what_is_left(&mut self) {
        let left: Vec<&Entry> = self
            .entries
            .iter()
            .zip(&self.settled)
            .filter(|(_, settled)| !**settled)
            .map(|(entry, _)| entry)
            .collect();
        for entry in left {
            self.problem(
                Subject::Term(entry.term),
                &entry.within,
                ProblemKind::NotTakenUp,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Found, Reader, Said, groups_of, stands};
    use crate::conversion::{Problem, ProblemKind, Subject};
    use crate::draft::{Draft, Entry, Occurrence, Origin, Scheme};
    use crate::numbers::{LAST_TERM, UNASSIGNED_TERMS, bg, bt};
    use crate::terms::DataType;

    /// Whether two entries of one business term say the same thing.
    fn same_value(kind: DataType, first: &Entry, second: &Entry) -> bool {
        Said::of(kind, first) == Said::of(kind, second)
    }

    fn at(group: u16, index: usize) -> Occurrence {
        Occurrence { group, index }
    }

    fn entry(term: u16, within: &[Occurrence], text: &str) -> Entry {
        Entry::new(term, text, Origin::Rule).in_occurrences(within.to_vec())
    }

    fn draft(entries: Vec<Entry>) -> Draft {
        Draft { entries }
    }

    fn scheme() -> Scheme {
        Scheme {
            identifier: "0088".to_owned(),
            version: None,
        }
    }

    #[test]
    fn where_an_entry_stands_follows_its_table() {
        let line = at(bg::LINE, 0);
        let attribute = at(bg::ITEM_ATTRIBUTE, 1);
        let table = [
            (entry(bt::INVOICE_NUMBER, &[], "x"), Ok(())),
            (entry(bt::ITEM_NAME, &[line], "x"), Ok(())),
            (
                entry(bt::ITEM_ATTRIBUTE_NAME, &[line, attribute], "x"),
                Ok(()),
            ),
            (
                entry(bt::INVOICE_NUMBER, &[line], "x"),
                Err(ProblemKind::Misplaced),
            ),
            (entry(bt::ITEM_NAME, &[], "x"), Err(ProblemKind::Misplaced)),
            (
                entry(bt::ITEM_NAME, &[at(bg::VAT_BREAKDOWN, 0)], "x"),
                Err(ProblemKind::Misplaced),
            ),
            (
                entry(bt::ITEM_ATTRIBUTE_NAME, &[attribute, line], "x"),
                Err(ProblemKind::Misplaced),
            ),
            (
                entry(UNASSIGNED_TERMS[0], &[], "x"),
                Err(ProblemKind::UnknownTerm),
            ),
            (
                entry(LAST_TERM + 1, &[], "x"),
                Err(ProblemKind::UnknownTerm),
            ),
            (entry(0, &[], "x"), Err(ProblemKind::UnknownTerm)),
        ];
        for (entry, expected) in table {
            assert_eq!(stands(&entry), expected, "{entry:?}");
        }
    }

    #[test]
    fn a_term_belongs_to_its_group_and_to_the_groups_around_it() {
        assert_eq!(
            groups_of(bt::ITEM_ATTRIBUTE_NAME),
            [bg::ITEM_ATTRIBUTE, bg::ITEM, bg::LINE]
        );
        assert_eq!(groups_of(bt::SELLER_CITY), [bg::SELLER_ADDRESS, bg::SELLER]);
        // The number of the invoice stands in no group.
        assert_eq!(groups_of(bt::INVOICE_NUMBER), []);
        assert_eq!(groups_of(999), []);
    }

    #[test]
    fn whether_two_entries_say_the_same_follows_its_table() {
        let plain = |text: &str| entry(bt::SELLER_NAME, &[], text);
        let table = [
            (DataType::Text, "Sample", "Sample", true),
            (DataType::Amount, "19", "19.00", true),
            (DataType::Percentage, "19", "19.0", true),
            (DataType::Quantity, "-2", "-2.000", true),
            (DataType::UnitPriceAmount, "0.5", "0.50", true),
            (DataType::Amount, "19", "20", false),
            (DataType::Amount, "19", "x", false),
            (DataType::Amount, "x", "y", false),
            (DataType::Text, "19", "19.00", false),
            (DataType::Identifier, "19", "19.00", false),
            (DataType::Date, "2026-11-21", "2026-11-22", false),
        ];
        for (kind, first, second, expected) in table {
            assert_eq!(
                same_value(kind, &plain(first), &plain(second)),
                expected,
                "{kind:?} {first} {second}"
            );
        }
        // The scheme belongs to the value.
        let formed = plain("4711").formed_after(scheme());
        assert!(!same_value(DataType::Identifier, &plain("4711"), &formed));
        assert!(same_value(DataType::Identifier, &formed, &formed.clone()));
    }

    #[test]
    fn an_entry_that_stands_nowhere_is_refused_and_plays_no_part() {
        let draft = draft(vec![
            entry(bt::ITEM_NAME, &[], "Apple"),
            entry(UNASSIGNED_TERMS[0], &[], "x"),
        ]);
        let mut reader = Reader::new(&draft);

        assert_eq!(
            reader.problems,
            [
                Problem {
                    subject: Subject::Term(bt::ITEM_NAME),
                    within: Vec::new(),
                    kind: ProblemKind::Misplaced,
                },
                Problem {
                    subject: Subject::Term(UNASSIGNED_TERMS[0]),
                    within: Vec::new(),
                    kind: ProblemKind::UnknownTerm,
                },
            ]
        );
        assert_eq!(reader.value(bt::ITEM_NAME, &[]), Found::Nothing);
        assert!(!reader.holds(bg::LINE, &[at(bg::LINE, 0)]));
        assert!(reader.occurrences(bg::LINE, &[]).is_empty());
        reader.refuse_what_is_left();
        assert_eq!(reader.problems.len(), 2);
    }

    #[test]
    fn the_value_of_a_term_follows_its_table() {
        let draft = draft(vec![
            entry(bt::INVOICE_NUMBER, &[], "RE-1"),
            entry(bt::SELLER_NAME, &[], "Sample"),
            entry(bt::SELLER_NAME, &[], "Sample"),
            entry(bt::BUYER_NAME, &[], "One"),
            entry(bt::BUYER_NAME, &[], "Another"),
            entry(bt::BUYER_IDENTIFIER, &[], "123"),
            entry(bt::BUYER_IDENTIFIER, &[], "123").formed_after(scheme()),
            entry(bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, &[], "119.00"),
            entry(bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, &[], "119"),
        ]);
        let mut reader = Reader::new(&draft);

        assert_eq!(reader.value(bt::INVOICE_ISSUE_DATE, &[]), Found::Nothing);
        assert_eq!(
            reader.value(bt::INVOICE_NUMBER, &[]),
            Found::One(&draft.entries[0])
        );
        assert_eq!(
            reader.value(bt::SELLER_NAME, &[]),
            Found::One(&draft.entries[1])
        );
        assert_eq!(reader.value(bt::BUYER_NAME, &[]), Found::Conflict);
        assert_eq!(reader.value(bt::BUYER_IDENTIFIER, &[]), Found::Conflict);
        // One number written in two ways is one value: the first entered.
        assert_eq!(
            reader.value(bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, &[]),
            Found::One(&draft.entries[7])
        );
        assert_eq!(
            reader
                .problems
                .iter()
                .map(|problem| (problem.subject, problem.kind))
                .collect::<Vec<_>>(),
            [
                (Subject::Term(bt::BUYER_NAME), ProblemKind::Conflict),
                (Subject::Term(bt::BUYER_IDENTIFIER), ProblemKind::Conflict),
            ]
        );
        // Every entry was taken up, the contradicting ones as well.
        reader.refuse_what_is_left();
        assert_eq!(reader.problems.len(), 2);
    }

    #[test]
    fn a_peek_takes_nothing_up_and_notes_nothing() {
        let total = bt::INVOICE_TOTAL_AMOUNT_WITH_VAT;
        let draft = draft(vec![
            entry(bt::INVOICE_TYPE_CODE, &[], "381"),
            entry(total, &[], "-5"),
            entry(total, &[], "5"),
            entry(bt::PAID_AMOUNT, &[], "5"),
            entry(bt::PAID_AMOUNT, &[], "5.00"),
        ]);
        let mut reader = Reader::new(&draft);

        assert_eq!(reader.peek(bt::INVOICE_TYPE_CODE, &[]), Some("381"));
        assert_eq!(reader.peek(total, &[]), None);
        assert_eq!(reader.peek(bt::PAID_AMOUNT, &[]), Some("5"));
        assert_eq!(reader.peek(bt::INVOICE_NUMBER, &[]), None);
        assert!(reader.problems.is_empty());
        reader.refuse_what_is_left();
        assert_eq!(reader.problems.len(), 5);
    }

    #[test]
    fn the_occurrences_of_a_group_follow_their_table() {
        let lines = |indices: &[usize]| {
            draft(
                indices
                    .iter()
                    .map(|&index| entry(bt::ITEM_NAME, &[at(bg::LINE, index)], "Item"))
                    .collect(),
            )
        };
        let table: [(&[usize], &[usize], &[usize]); 8] = [
            (&[], &[], &[]),
            (&[0, 1, 2], &[0, 1, 2], &[]),
            (&[0, 2], &[0, 2], &[1]),
            (&[2], &[2], &[0]),
            (&[0, 5, 9], &[0, 5, 9], &[1, 6]),
            (&[1, 0, 1], &[0, 1], &[]),
            (&[0, usize::MAX], &[0, usize::MAX], &[1]),
            (&[usize::MAX], &[usize::MAX], &[0]),
        ];
        for (named, expected, gaps) in table {
            let draft = lines(named);
            let mut reader = Reader::new(&draft);

            assert_eq!(reader.occurrences(bg::LINE, &[]), expected, "{named:?}");
            assert_eq!(
                reader.problems,
                gaps.iter()
                    .map(|&index| Problem {
                        subject: Subject::Group(bg::LINE),
                        within: vec![at(bg::LINE, index)],
                        kind: ProblemKind::Gap,
                    })
                    .collect::<Vec<_>>(),
                "{named:?}"
            );
        }
    }

    #[test]
    fn a_group_inside_a_group_is_counted_and_held_in_its_own_occurrence() {
        let name = bt::ITEM_ATTRIBUTE_NAME;
        let attribute = |line, index| [at(bg::LINE, line), at(bg::ITEM_ATTRIBUTE, index)];
        let draft = draft(vec![
            entry(name, &attribute(0, 0), "Colour"),
            entry(name, &attribute(1, 0), "Size"),
            entry(name, &attribute(1, 1), "Weight"),
            entry(bt::SELLER_CITY, &[], "Sample City"),
        ]);
        let mut reader = Reader::new(&draft);
        let second = [at(bg::LINE, 1)];

        assert_eq!(reader.occurrences(bg::LINE, &[]), [0, 1]);
        assert_eq!(
            reader.occurrences(bg::ITEM_ATTRIBUTE, &[at(bg::LINE, 0)]),
            [0]
        );
        assert_eq!(reader.occurrences(bg::ITEM_ATTRIBUTE, &second), [0, 1]);
        // A value of an attribute is a value of the item and of the line.
        assert!(reader.holds(bg::ITEM_ATTRIBUTE, &attribute(1, 1)));
        assert!(reader.holds(bg::ITEM, &second));
        assert!(reader.holds(bg::LINE, &second));
        assert!(!reader.holds(bg::PRICE, &second));
        assert!(!reader.holds(bg::LINE, &[at(bg::LINE, 2)]));
        assert!(!reader.holds(bg::ITEM_ATTRIBUTE, &attribute(0, 1)));
        // A value of the address of the seller is a value of the seller.
        assert!(reader.holds(bg::SELLER_ADDRESS, &[]));
        assert!(reader.holds(bg::SELLER, &[]));
        assert!(!reader.holds(bg::BUYER, &[]));
        assert!(reader.problems.is_empty());
    }
}
