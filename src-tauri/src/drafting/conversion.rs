// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Making an invoice of the draft held, for the profile it is written for.
//!
//! The conversion runs after the draft was read and after every change, on a
//! copy of the draft and outside the lock of the session: a fault of the
//! conversion ends this one conversion, never the draft the user is working
//! on.
//!
//! What the conversion makes is judged here as well, against what the profile
//! and the tax law demand ([`Judged`]): an invoice is released nowhere else.

use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind};

use doc2einvoice_model::{
    Conversion, Difference, Draft, DraftSource, Invoice, InvoiceProfile, Problem,
    invoice_from_draft, recalculate,
};
use doc2einvoice_validation::Profile;

use super::demands::{
    alternatives, asked_by_the_conversion_beside, demanded_places_beside, given_places,
};
use super::edit::Slot;
use super::legal::{Detected, LawCheck, LegalPlace, detected, law_check, legal_places};
use super::session::Held;
use super::view::ConversionKind;

/// The profile a draft is written for until the user chooses another: EN
/// 16931, the ground every electronic invoice stands on.
pub const DEFAULT_PROFILE: Profile = Profile::En16931;

/// What the conversion made of a draft. It is seen in this module and those
/// beside it alone: outside, only [`Judged`] tells what a draft becomes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Converted {
    /// The draft becomes an invoice.
    Invoice(Box<Conversion>),
    /// What keeps the draft from becoming an invoice.
    Problems(Vec<Problem>),
    /// The conversion failed for a reason that lies in the program.
    Failed,
}

/// What an invoice written for a profile states that no page prints.
#[must_use]
pub const fn invoice_profile(profile: Profile) -> InvoiceProfile<'static> {
    InvoiceProfile {
        specification: profile.specification_identifier(),
        business_process: profile.business_process(),
    }
}

/// Makes an invoice of a draft for a profile.
///
/// | Draft                                   | Result                       |
/// |-----------------------------------------|------------------------------|
/// | becomes an invoice                      | the invoice and its adjustments |
/// | does not                                | what stands in the way       |
/// | makes the conversion fail in the program | failed: the draft is untouched |
#[must_use]
#[expect(
    clippy::disallowed_methods,
    reason = "the one call of the conversion; what it makes is judged by `judge`"
)]
fn convert(draft: &Draft, source: DraftSource, profile: Profile) -> Converted {
    let converted = catch_unwind(AssertUnwindSafe(|| {
        invoice_from_draft(draft, source, &invoice_profile(profile))
    }));
    match converted {
        Ok(Ok(conversion)) => Converted::Invoice(Box::new(conversion)),
        Ok(Err(problems)) => Converted::Problems(problems),
        Err(_) => Converted::Failed,
    }
}

/// What the draft held becomes: what the conversion made of it, judged at
/// once against what the rules of its profile and the tax law checked
/// demand. It is the one release of an invoice the program has. The view
/// shows it; what exports or creates an invoice judges the draft as it is
/// held then, and takes the invoice from [`Judged::invoice`] alone: a
/// judgement given to a view earlier is never passed on, as the draft may
/// have changed since. Nothing reaches the conversion past it: `convert` is
/// seen in this module alone, and Clippy refuses the call of the model it
/// rests on (`invoice_from_draft`) everywhere else (`clippy.toml`).
///
/// | Conversion   | The profile demands, lacking | The law demands, lacking | Becomes ([`Judged::kind`]) | Invoice ([`Judged::invoice`]) |
/// |--------------|------------------------------|--------------------------|----------------------------|-------------------------------|
/// | an invoice   | nothing                      | nothing                  | complete                   | the invoice                   |
/// | an invoice   | a place                      | anything                 | incomplete: it is none of its profile yet, though the conversion made one | none |
/// | an invoice   | a place of a group added and still empty, such as a further line | anything | incomplete: the group is never left out without a word | none |
/// | an invoice   | nothing                      | a place                  | incomplete: it lacks what tax law demands, though it conforms to its profile | none |
/// | an invoice   | nothing                      | nothing: the law is switched off, or that of the country is not held | complete | the invoice |
/// | problems     | anything                     | anything                 | incomplete: no country, a country that is no code, and VAT identifiers that differ end here, as the standard demands the seller's country as a code | none |
/// | failed       | anything                     | anything                 | failed                     | none                          |
#[derive(Debug)]
pub struct Judged {
    /// What the conversion made of the draft.
    converted: Converted,
    /// What the rules of the profile demand and the draft lacks, with what the
    /// conversion alone asks for in a group added that is still empty.
    by_rules: Vec<Slot>,
    /// What the tax law checked demands and the draft lacks, each with its
    /// provisions.
    by_law: Vec<LegalPlace>,
    /// Of these, the places the user added and may delete again
    /// ([`replaceable`]).
    replaceable: BTreeSet<Slot>,
    /// The country the draft most likely owes its tax law to.
    found: Detected,
    /// Whether the tax law of a country is checked, and if not, why.
    check: LawCheck,
    /// The amounts that differ from what their parts make: hints, which
    /// never keep the draft from becoming an invoice.
    differences: Vec<Difference>,
}

/// Judges the draft held: converts a copy of it, given outside the lock of
/// the session, and asks what its profile and its tax law demand.
#[must_use]
pub fn judge(held: &Held) -> Judged {
    judged_as(held, convert(&held.draft, held.source.kind(), held.profile))
}

/// What the rules of the profile demand and the draft lacks, with what the
/// conversion alone asks for in the groups of the places `added`.
fn lacking_by_rules(held: &Held, added: &[&Slot]) -> Vec<Slot> {
    let entries = &held.draft.entries;
    let mut lacking = demanded_places_beside(entries, added, held.profile);
    lacking.extend(asked_by_the_conversion_beside(entries, added));
    lacking.sort();
    lacking.dedup();
    lacking
}

/// The empty places the user added that lack a value only because they were
/// added: a rule takes one of several, and without the place asks for
/// another, whether that one is marked already or not. Such a place can be
/// deleted, as the form does not lose what is demanded with it.
///
/// | Added, empty                                     | Deleted, demanded is         | Replaceable |
/// |--------------------------------------------------|------------------------------|-------------|
/// | the seller's identifier, no other of the seller  | the seller's VAT identifier  | yes         |
/// | given                                            |                              |             |
/// | the same, another rule asking for that already   | the same                     | yes         |
/// | the tax number, a tax law taking either          | the same                     | yes         |
/// | the name of a line beside its other fields       | the name again               | no          |
/// | the end of a period, alone in it                 | nothing: the period goes,    | no          |
/// |                                                  | which is deleted as a group  |             |
fn replaceable(
    held: &Held,
    check: LawCheck,
    by_rules: &[Slot],
    by_law: &[LegalPlace],
) -> BTreeSet<Slot> {
    let entries = &held.draft.entries;
    let given = given_places(entries);
    let by_law: Vec<&Slot> = by_law.iter().map(|place| &place.slot).collect();
    held.added
        .iter()
        .filter(|place| !given.contains(place))
        .filter(|place| by_rules.contains(place) || by_law.contains(place))
        .filter(|place| {
            let alike = alternatives(place.term, held.profile);
            if alike.is_empty() {
                return false;
            }
            let others: Vec<&Slot> = held.added.iter().filter(|slot| slot != place).collect();
            let mut without = lacking_by_rules(held, &others);
            let legal = legal_places(entries, &others, check);
            without.extend(legal.into_iter().map(|legal| legal.slot));
            !without.contains(place)
                && without
                    .iter()
                    .any(|slot| alike.contains(&slot.term) && slot.within == place.within)
        })
        .cloned()
        .collect()
}

/// Judges the draft held as if the conversion had made `converted` of it.
fn judged_as(held: &Held, converted: Converted) -> Judged {
    let entries = &held.draft.entries;
    let found = detected(entries);
    let check = law_check(held.tax_law, &found, held.law_kept.as_deref());
    let source = held.source.kind();
    let differences = match &converted {
        Converted::Invoice(_) => recalculate(&held.draft, source, &[]),
        Converted::Problems(problems) => recalculate(&held.draft, source, problems),
        Converted::Failed => Vec::new(),
    };
    let added: Vec<&Slot> = held.added.iter().collect();
    let by_rules = lacking_by_rules(held, &added);
    let by_law = legal_places(entries, &added, check);
    let replaceable = replaceable(held, check, &by_rules, &by_law);
    Judged {
        converted,
        by_rules,
        by_law,
        replaceable,
        found,
        check,
        differences,
    }
}

impl Judged {
    /// Whether the draft becomes an invoice, as the table of [`Judged`]
    /// says.
    #[must_use]
    pub fn kind(&self) -> ConversionKind {
        match &self.converted {
            Converted::Invoice(_) if self.invoice().is_some() => ConversionKind::Complete,
            Converted::Invoice(_) | Converted::Problems(_) => ConversionKind::Incomplete,
            Converted::Failed => ConversionKind::Failed,
        }
    }

    /// The invoice the draft becomes, where it becomes one, as the table of
    /// [`Judged`] says: the only way to an invoice.
    #[must_use]
    pub fn invoice(&self) -> Option<&Invoice> {
        let lacks = !self.by_rules.is_empty() || !self.by_law.is_empty();
        match &self.converted {
            Converted::Invoice(conversion) if !lacks => Some(&conversion.invoice),
            Converted::Invoice(_) | Converted::Problems(_) | Converted::Failed => None,
        }
    }

    /// What the conversion made of the draft.
    pub(super) const fn converted(&self) -> &Converted {
        &self.converted
    }

    /// The amounts of the draft that differ from what their parts make.
    pub(super) fn differences(&self) -> &[Difference] {
        &self.differences
    }

    /// What the rules of the profile demand and the draft lacks.
    pub(super) fn by_rules(&self) -> &[Slot] {
        &self.by_rules
    }

    /// What the tax law checked demands and the draft lacks.
    pub(super) fn by_law(&self) -> &[LegalPlace] {
        &self.by_law
    }

    /// The places that lack a value and can be deleted all the same.
    pub(super) const fn replaceable(&self) -> &BTreeSet<Slot> {
        &self.replaceable
    }

    /// The country the draft most likely owes its tax law to.
    pub(super) const fn found(&self) -> &Detected {
        &self.found
    }

    /// Whether the tax law of a country is checked, and if not, why.
    pub(super) const fn check(&self) -> LawCheck {
        self.check
    }

    /// A judgement of the parts given, for tests of the view: of a draft
    /// that names no country, whose law is not checked.
    #[cfg(test)]
    pub(super) const fn of_parts(
        converted: Converted,
        by_rules: Vec<Slot>,
        by_law: Vec<LegalPlace>,
    ) -> Self {
        Self {
            converted,
            by_rules,
            by_law,
            replaceable: BTreeSet::new(),
            found: Detected::Nothing,
            check: LawCheck::NoCountry,
            differences: Vec::new(),
        }
    }

    /// A judgement of the draft held, as if the conversion had made
    /// `converted` of it, for tests of the view.
    #[cfg(test)]
    pub(super) fn as_if(held: &Held, converted: Converted) -> Self {
        judged_as(held, converted)
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::sync::Arc;

    use doc2einvoice_model::{
        Draft, DraftSource, Entry, Occurrence, Origin, ProblemKind, Subject, bg, bt,
    };
    use doc2einvoice_validation::Profile;

    use super::{Converted, Judged, convert, invoice_profile, judge};
    use crate::drafting::edit::Slot;
    use crate::drafting::legal::TaxLawChoice;
    use crate::drafting::session::Held;
    use crate::drafting::view::ConversionKind;

    fn entry(term: u16, within: &[Occurrence], text: &str) -> Entry {
        Entry::new(term, text, Origin::Rule).in_occurrences(within.to_vec())
    }

    /// The values EN 16931 and its rules ask of every invoice at the standard
    /// rate, and nothing else: one line and one row of the VAT breakdown, the
    /// seller in Germany.
    pub(in crate::drafting) fn least() -> Vec<Entry> {
        let row = [Occurrence {
            group: bg::VAT_BREAKDOWN,
            index: 0,
        }];
        let line = [Occurrence {
            group: bg::LINE,
            index: 0,
        }];
        vec![
            entry(bt::INVOICE_NUMBER, &[], "RE-2026-001"),
            entry(bt::INVOICE_ISSUE_DATE, &[], "2026-11-21"),
            entry(bt::INVOICE_TYPE_CODE, &[], "380"),
            entry(bt::INVOICE_CURRENCY_CODE, &[], "EUR"),
            entry(bt::SELLER_NAME, &[], "Sample Seller"),
            entry(bt::SELLER_COUNTRY_CODE, &[], "DE"),
            entry(bt::SELLER_VAT_IDENTIFIER, &[], "DE123456789"),
            entry(bt::BUYER_NAME, &[], "Sample Buyer"),
            entry(bt::BUYER_COUNTRY_CODE, &[], "FR"),
            entry(bt::SUM_OF_INVOICE_LINE_NET_AMOUNT, &[], "100.00"),
            entry(bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, &[], "100.00"),
            entry(bt::INVOICE_TOTAL_VAT_AMOUNT, &[], "19.00"),
            entry(bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, &[], "119.00"),
            entry(bt::AMOUNT_DUE_FOR_PAYMENT, &[], "119.00"),
            entry(bt::VAT_CATEGORY_TAXABLE_AMOUNT, &row, "100.00"),
            entry(bt::VAT_CATEGORY_TAX_AMOUNT, &row, "19.00"),
            entry(bt::VAT_CATEGORY_CODE, &row, "S"),
            entry(bt::VAT_CATEGORY_RATE, &row, "19"),
            entry(bt::INVOICE_LINE_IDENTIFIER, &line, "1"),
            entry(bt::INVOICED_QUANTITY, &line, "2"),
            entry(bt::INVOICED_QUANTITY_UNIT_OF_MEASURE_CODE, &line, "C62"),
            entry(bt::INVOICE_LINE_NET_AMOUNT, &line, "100.00"),
            entry(bt::ITEM_NET_PRICE, &line, "50"),
            entry(bt::INVOICED_ITEM_VAT_CATEGORY_CODE, &line, "S"),
            entry(bt::INVOICED_ITEM_VAT_RATE, &line, "19"),
            entry(bt::ITEM_NAME, &line, "Sample Item"),
        ]
    }

    /// The draft of `entries` held, its tax law chosen as `law`.
    fn held(entries: Vec<Entry>, law: TaxLawChoice) -> Held {
        let mut held = Held::read_from(
            "invoice.pdf".to_owned(),
            Arc::default(),
            Vec::new(),
            Draft { entries },
        );
        held.tax_law = law;
        held
    }

    /// The least draft with the text of one term replaced, or left out where
    /// the text is none.
    fn least_with(term: u16, text: Option<&str>) -> Vec<Entry> {
        least()
            .into_iter()
            .filter_map(|mut entry| {
                if entry.term != term {
                    return Some(entry);
                }
                text.map(|text| {
                    text.clone_into(&mut entry.text);
                    entry
                })
            })
            .collect()
    }

    /// A draft that named Germany and names no country any more is checked
    /// by German law on, as the country found last; one chosen otherwise
    /// is not.
    #[test]
    fn a_draft_that_lost_its_country_keeps_the_law_found_last() {
        // Found as the draft is read, without a change before.
        let mut held = held(least(), TaxLawChoice::Automatic);
        assert_eq!(held.law_kept.as_deref(), Some("DE"));
        held.draft.entries.clear();
        held.keep_law();
        assert_eq!(held.law_kept.as_deref(), Some("DE"));
        assert!(matches!(judge(&held).check(), super::LawCheck::Kept(law) if law.country == "DE"));
        held.tax_law = TaxLawChoice::Unchecked;
        assert_eq!(judge(&held).check(), super::LawCheck::Unchecked);
    }

    // The table of Judged, row by row.
    #[test]
    fn a_draft_is_released_only_as_its_table_says() {
        let judged = |entries: Vec<Entry>, law: TaxLawChoice| {
            let judged = judge(&held(entries, law));
            (judged.kind(), judged.invoice().is_some())
        };
        let complete = (ConversionKind::Complete, true);
        let incomplete = (ConversionKind::Incomplete, false);
        assert_eq!(judged(least(), TaxLawChoice::Unchecked), complete);
        assert_eq!(
            judged(
                least_with(bt::SELLER_COUNTRY_CODE, Some("FR")),
                TaxLawChoice::Automatic
            ),
            complete,
            "the law of France is not held",
        );
        assert_eq!(
            judged(least(), TaxLawChoice::Automatic),
            incomplete,
            "German tax law demands more than the standard",
        );
        assert_eq!(judged(least(), TaxLawChoice::Country("DE")), incomplete);
        for seller_country in [None, Some("Deutschland"), Some(" de ")] {
            assert_eq!(
                judged(
                    least_with(bt::SELLER_COUNTRY_CODE, seller_country),
                    TaxLawChoice::Unchecked
                ),
                incomplete,
                "{seller_country:?}: the standard demands the country as a code",
            );
        }
        assert_eq!(judged(Vec::new(), TaxLawChoice::Unchecked), incomplete);

        let Converted::Invoice(conversion) = convert(
            &Draft { entries: least() },
            DraftSource::Pages,
            Profile::En16931,
        ) else {
            unreachable!("the least draft becomes an invoice")
        };
        let made = || Converted::Invoice(conversion.clone());
        let place = Slot {
            term: bt::BUYER_REFERENCE,
            within: Vec::new(),
        };
        let by_law = judge(&held(least(), TaxLawChoice::Country("DE"))).by_law;
        assert!(!by_law.is_empty());
        let rows = [
            (Judged::of_parts(made(), Vec::new(), Vec::new()), complete),
            (
                Judged::of_parts(made(), vec![place.clone()], Vec::new()),
                incomplete,
            ),
            (
                Judged::of_parts(made(), Vec::new(), by_law.clone()),
                incomplete,
            ),
            (Judged::of_parts(made(), vec![place], by_law), incomplete),
            (
                Judged::of_parts(Converted::Failed, Vec::new(), Vec::new()),
                (ConversionKind::Failed, false),
            ),
        ];
        for (judged, expected) in rows {
            assert_eq!(
                (judged.kind(), judged.invoice().is_some()),
                expected,
                "{judged:?}"
            );
        }
    }

    /// A group just added stands though all its places are empty: it is never
    /// left out of the invoice without a word. Once it is gone, or filled,
    /// the draft becomes an invoice again.
    #[test]
    fn an_empty_line_added_keeps_the_draft_from_becoming_an_invoice() {
        let mut held = held(least(), TaxLawChoice::Unchecked);
        assert!(judge(&held).invoice().is_some());
        let place = |term: u16| Slot {
            term,
            within: vec![Occurrence {
                group: bg::LINE,
                index: 1,
            }],
        };
        held.added.insert(place(bt::ITEM_NAME));
        let judged = judge(&held);
        assert_eq!(judged.kind(), ConversionKind::Incomplete);
        assert!(judged.by_rules().contains(&place(bt::ITEM_NAME)));
        assert!(judged.by_rules().contains(&place(bt::INVOICED_QUANTITY)));
        held.added.clear();
        assert!(judge(&held).invoice().is_some());

        // A field nothing demands stays without a problem.
        held.added.insert(Slot {
            term: bt::BUYER_REFERENCE,
            within: Vec::new(),
        });
        assert!(judge(&held).invoice().is_some());

        // A note added is asked for its text, which no rule demands.
        let text = Slot {
            term: bt::INVOICE_NOTE,
            within: vec![Occurrence {
                group: bg::NOTE,
                index: 0,
            }],
        };
        held.added.insert(text.clone());
        assert_eq!(judge(&held).by_rules(), [text]);
    }

    #[test]
    fn the_profile_gives_what_no_page_prints() {
        for profile in Profile::ALL {
            let given = invoice_profile(profile);

            assert_eq!(given.specification, profile.specification_identifier());
            assert_eq!(given.business_process, profile.business_process());
        }
    }

    #[test]
    fn an_empty_draft_misses_what_the_standard_asks_for() {
        let Converted::Problems(problems) =
            convert(&Draft::default(), DraftSource::Pages, Profile::En16931)
        else {
            unreachable!("an empty draft is no invoice")
        };

        assert!(problems.iter().any(|problem| {
            problem.subject == Subject::Term(bt::INVOICE_NUMBER)
                && problem.kind == ProblemKind::Missing
        }));
    }

    /// That of the draft goes before that of the profile, so that the one an
    /// e-invoice names is kept, whatever profile is chosen.
    #[test]
    fn a_business_process_of_the_draft_goes_before_that_of_the_profile() {
        let process_of = |entries: Vec<Entry>, profile| {
            let draft = Draft { entries };
            match convert(&draft, DraftSource::Invoice, profile) {
                Converted::Invoice(conversion) => {
                    conversion.invoice.process_control.business_process
                }
                other => unreachable!("no invoice: {other:?}"),
            }
        };
        for profile in Profile::ALL {
            let mut named = least();
            named.push(Entry::new(
                bt::BUSINESS_PROCESS_TYPE,
                "process",
                Origin::Invoice,
            ));
            assert_eq!(process_of(named, profile).as_deref(), Some("process"));
            assert_eq!(
                process_of(least(), profile).as_deref(),
                profile.business_process()
            );
        }
    }
}
