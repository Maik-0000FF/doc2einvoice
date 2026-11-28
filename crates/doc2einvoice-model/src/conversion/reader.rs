// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Finds the entries of a draft by the business term and the place they
//! stand at, and keeps track of which were taken up.
//!
//! Nothing is typed here. Whether a term occurs once, whether two entries
//! contradict each other and whether the occurrences of a group are counted
//! without a gap is decided here, so that every part of the invoice is built
//! on the same answers.

use super::{Problem, ProblemKind, Subject};
use crate::draft::{Draft, Entry, Occurrence};
use crate::terms::{group_by_number, repeatable_groups, term_by_number};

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

/// Whether an entry stands where its business term can stand.
///
/// | Term                 | Occurrences it names                 | Outcome              |
/// |----------------------|--------------------------------------|----------------------|
/// | of the invoice       | none                                 | stands               |
/// | of an invoice line   | the line                             | stands               |
/// | of an item attribute | the line, then the attribute         | stands               |
/// | of the invoice       | a line                               | refused: misplaced   |
/// | of an invoice line   | none                                 | refused: misplaced   |
/// | of an invoice line   | a row of the VAT breakdown           | refused: misplaced   |
/// | of an item attribute | the attribute, then the line         | refused: misplaced   |
/// | not assigned, as 4   | any                                  | refused: unknown     |
/// | beyond the last term | any                                  | refused: unknown     |
fn stands(entry: &Entry) -> Result<(), ProblemKind> {
    let term = term_by_number(entry.term).ok_or(ProblemKind::UnknownTerm)?;
    let named = entry.within.iter().map(|occurrence| occurrence.group);
    if named.eq(repeatable_groups(term.group)) {
        Ok(())
    } else {
        Err(ProblemKind::Misplaced)
    }
}

/// Whether a business term belongs to a group, directly or through the
/// groups that group holds.
fn belongs_to(term: u16, group: u16) -> bool {
    let mut current = term_by_number(term).and_then(|term| term.group);
    while let Some(number) = current {
        if number == group {
            return true;
        }
        current = group_by_number(number).and_then(|group| group.parent);
    }
    false
}

/// The entries of a draft, as the conversion reads them.
#[derive(Debug)]
pub struct Reader<'a> {
    entries: &'a [Entry],
    /// Whether the entry of the same place stands where its term can stand.
    /// One that does not was refused when the draft was read and plays no
    /// further part.
    stands: Vec<bool>,
    /// Whether the entry of the same place was taken up or refused.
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
            stands: vec![true; draft.entries.len()],
            settled: vec![false; draft.entries.len()],
            problems: Vec::new(),
        };
        for (place, entry) in draft.entries.iter().enumerate() {
            if let Err(kind) = stands(entry) {
                reader.stands[place] = false;
                reader.settled[place] = true;
                reader.problem(Subject::Term(entry.term), &entry.within, kind);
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

    /// The entries that still play a part, each with its place in the draft.
    fn open(&self) -> impl Iterator<Item = (usize, &'a Entry)> + '_ {
        // An entry that was taken up may be asked for again.
        self.entries
            .iter()
            .enumerate()
            .filter(|(place, _)| self.stands[*place])
    }

    /// Every value of a term at a place, each once, in the order entered,
    /// and takes the entries up. Two entries are one value when their text
    /// and their scheme are the same.
    pub fn values(&mut self, term: u16, within: &[Occurrence]) -> Vec<&'a Entry> {
        let mut values: Vec<&'a Entry> = Vec::new();
        let mut taken = Vec::new();
        for (place, entry) in self.open() {
            if entry.term != term || entry.within != within {
                continue;
            }
            taken.push(place);
            if !values
                .iter()
                .any(|value| value.text == entry.text && value.scheme == entry.scheme)
            {
                values.push(entry);
            }
        }
        for place in taken {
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
    /// | several with the same text and scheme    | that value               |
    /// | several with different texts             | a conflict, noted        |
    /// | several that differ in the scheme only   | a conflict, noted        |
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
        let mut texts = self
            .open()
            .filter(|(_, entry)| entry.term == term && entry.within == within)
            .map(|(_, entry)| entry.text.as_str());
        let first = texts.next()?;
        texts.all(|text| text == first).then_some(first)
    }

    /// Whether the draft holds a value of a group, or of a group it holds, at
    /// a place. The place names the occurrences of the repeatable groups the
    /// group stands in, its own among them.
    pub fn holds(&self, group: u16, within: &[Occurrence]) -> bool {
        self.open()
            .any(|(_, entry)| belongs_to(entry.term, group) && entry.within.starts_with(within))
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
        let mut named: Vec<usize> = self
            .open()
            .filter(|(_, entry)| belongs_to(entry.term, group) && entry.within.starts_with(within))
            .filter_map(|(_, entry)| entry.within.get(within.len()))
            .filter(|occurrence| occurrence.group == group)
            .map(|occurrence| occurrence.index)
            .collect();
        named.sort_unstable();
        named.dedup();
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
    use super::{Found, Reader, belongs_to, stands};
    use crate::conversion::{Problem, ProblemKind, Subject};
    use crate::draft::{Draft, Entry, Occurrence, Origin, Scheme};

    const LINE: u16 = 25;
    const ATTRIBUTE: u16 = 32;
    const BREAKDOWN: u16 = 23;

    fn at(group: u16, index: usize) -> Occurrence {
        Occurrence { group, index }
    }

    fn entry(term: u16, within: &[Occurrence], text: &str) -> Entry {
        Entry::new(term, text, Origin::Rule).in_occurrences(within.to_vec())
    }

    fn draft(entries: Vec<Entry>) -> Draft {
        Draft { entries }
    }

    #[test]
    fn where_an_entry_stands_follows_its_table() {
        let table = [
            (entry(1, &[], "x"), Ok(())),
            (entry(153, &[at(LINE, 0)], "x"), Ok(())),
            (entry(160, &[at(LINE, 0), at(ATTRIBUTE, 1)], "x"), Ok(())),
            (entry(1, &[at(LINE, 0)], "x"), Err(ProblemKind::Misplaced)),
            (entry(153, &[], "x"), Err(ProblemKind::Misplaced)),
            (
                entry(153, &[at(BREAKDOWN, 0)], "x"),
                Err(ProblemKind::Misplaced),
            ),
            (
                entry(160, &[at(ATTRIBUTE, 0), at(LINE, 0)], "x"),
                Err(ProblemKind::Misplaced),
            ),
            (entry(4, &[], "x"), Err(ProblemKind::UnknownTerm)),
            (entry(166, &[], "x"), Err(ProblemKind::UnknownTerm)),
            (entry(0, &[], "x"), Err(ProblemKind::UnknownTerm)),
        ];
        for (entry, expected) in table {
            assert_eq!(stands(&entry), expected, "{entry:?}");
        }
    }

    #[test]
    fn a_term_belongs_to_its_group_and_to_the_groups_around_it() {
        // BT-160 stands in BG-32, in BG-31, in BG-25.
        assert!(belongs_to(160, 32));
        assert!(belongs_to(160, 31));
        assert!(belongs_to(160, 25));
        assert!(!belongs_to(160, 29));
        // BT-1 stands in no group.
        assert!(!belongs_to(1, 25));
        assert!(!belongs_to(999, 25));
    }

    #[test]
    fn an_entry_that_stands_nowhere_is_refused_and_plays_no_part() {
        let draft = draft(vec![entry(153, &[], "Apple"), entry(4, &[], "x")]);
        let mut reader = Reader::new(&draft);

        assert_eq!(
            reader.problems,
            [
                Problem {
                    subject: Subject::Term(153),
                    within: Vec::new(),
                    kind: ProblemKind::Misplaced,
                },
                Problem {
                    subject: Subject::Term(4),
                    within: Vec::new(),
                    kind: ProblemKind::UnknownTerm,
                },
            ]
        );
        assert_eq!(reader.value(153, &[]), Found::Nothing);
        assert!(!reader.holds(LINE, &[]));
        reader.refuse_what_is_left();
        assert_eq!(reader.problems.len(), 2);
    }

    #[test]
    fn the_value_of_a_term_follows_its_table() {
        let scheme = Scheme {
            identifier: "0088".to_owned(),
            version: None,
        };
        let draft = draft(vec![
            entry(1, &[], "RE-1"),
            entry(27, &[], "Sample"),
            entry(27, &[], "Sample"),
            entry(44, &[], "One"),
            entry(44, &[], "Another"),
            entry(46, &[], "123"),
            entry(46, &[], "123").formed_after(scheme),
        ]);
        let mut reader = Reader::new(&draft);

        assert_eq!(reader.value(2, &[]), Found::Nothing);
        assert_eq!(reader.value(1, &[]), Found::One(&draft.entries[0]));
        assert_eq!(reader.value(27, &[]), Found::One(&draft.entries[1]));
        assert_eq!(reader.value(44, &[]), Found::Conflict);
        assert_eq!(reader.value(46, &[]), Found::Conflict);
        assert_eq!(
            reader
                .problems
                .iter()
                .map(|problem| (problem.subject, problem.kind))
                .collect::<Vec<_>>(),
            [
                (Subject::Term(44), ProblemKind::Conflict),
                (Subject::Term(46), ProblemKind::Conflict),
            ]
        );
        // Every entry was taken up, the contradicting ones as well.
        reader.refuse_what_is_left();
        assert_eq!(reader.problems.len(), 2);
    }

    #[test]
    fn a_peek_takes_nothing_up_and_notes_nothing() {
        let draft = draft(vec![
            entry(3, &[], "381"),
            entry(112, &[], "-5"),
            entry(112, &[], "5"),
        ]);
        let mut reader = Reader::new(&draft);

        assert_eq!(reader.peek(3, &[]), Some("381"));
        assert_eq!(reader.peek(112, &[]), None);
        assert_eq!(reader.peek(1, &[]), None);
        assert!(reader.problems.is_empty());
        reader.refuse_what_is_left();
        assert_eq!(reader.problems.len(), 3);
    }

    #[test]
    fn the_occurrences_of_a_group_follow_their_table() {
        let lines = |indices: &[usize]| {
            draft(
                indices
                    .iter()
                    .map(|&index| entry(153, &[at(LINE, index)], "Item"))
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

            assert_eq!(reader.occurrences(LINE, &[]), expected, "{named:?}");
            assert_eq!(
                reader.problems,
                gaps.iter()
                    .map(|&index| Problem {
                        subject: Subject::Group(LINE),
                        within: vec![at(LINE, index)],
                        kind: ProblemKind::Gap,
                    })
                    .collect::<Vec<_>>(),
                "{named:?}"
            );
        }
    }

    #[test]
    fn a_group_inside_a_group_is_counted_in_its_own_occurrence() {
        let draft = draft(vec![
            entry(160, &[at(LINE, 0), at(ATTRIBUTE, 0)], "Colour"),
            entry(160, &[at(LINE, 1), at(ATTRIBUTE, 0)], "Size"),
            entry(160, &[at(LINE, 1), at(ATTRIBUTE, 1)], "Weight"),
        ]);
        let mut reader = Reader::new(&draft);

        assert_eq!(reader.occurrences(LINE, &[]), [0, 1]);
        assert_eq!(reader.occurrences(ATTRIBUTE, &[at(LINE, 0)]), [0]);
        assert_eq!(reader.occurrences(ATTRIBUTE, &[at(LINE, 1)]), [0, 1]);
        assert!(reader.holds(31, &[at(LINE, 1)]));
        assert!(!reader.holds(29, &[at(LINE, 1)]));
        assert!(!reader.holds(LINE, &[at(LINE, 2)]));
        assert!(reader.problems.is_empty());
    }
}
