// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! An invoice is made from a draft, or everything that stands in the way is
//! named: the rows of the table beside `invoice_from_draft`, each as a test.

use std::str::FromStr;

use doc2einvoice_model::{
    Adjustment, AdjustmentReason, Amount, Conversion, DataType, Draft, DraftSource, Entry, Invoice,
    InvoiceProfile, LAST_TERM, Occurrence, Origin, Problem, ProblemKind, Quantity, Scheme, Subject,
    TERMS, UNASSIGNED_TERMS, UnitPriceAmount, ValueForm, VatPoint, bg, bt, invoice_from_draft,
    repeatable_groups, term_form,
};
use doc2einvoice_validation::Profile;
use rust_decimal::Decimal;

/// The specification the invoices of these tests follow, as the profile of
/// EN 16931 names it.
const SPECIFICATION: &str = Profile::En16931.specification_identifier();
/// The profile of these tests: the specification, and no business process.
const PROFILE: InvoiceProfile<'static> = InvoiceProfile {
    specification: SPECIFICATION,
    business_process: None,
};
/// A business process, as a profile or a draft may state it.
const PROCESS: &str = "urn:sample:process";

/// A number the standard assigns no term.
const UNASSIGNED: u16 = UNASSIGNED_TERMS[0];
/// The first number beyond the last term.
const BEYOND_THE_LAST: u16 = LAST_TERM + 1;

fn at(group: u16, index: usize) -> Occurrence {
    Occurrence { group, index }
}

fn entry(term: u16, within: &[Occurrence], text: &str) -> Entry {
    Entry::new(term, text, Origin::Rule).in_occurrences(within.to_vec())
}

fn scheme(identifier: &str, version: Option<&str>) -> Scheme {
    Scheme {
        identifier: identifier.to_owned(),
        version: version.map(str::to_owned),
    }
}

fn decimal(text: &str) -> Decimal {
    Decimal::from_str(text).unwrap_or_default()
}

fn amount(text: &str) -> Option<Amount> {
    Amount::new(decimal(text)).ok()
}

/// The values the standard asks of every invoice, and nothing else: one line
/// and one row of the VAT breakdown.
fn least() -> Vec<Entry> {
    let row = [at(bg::VAT_BREAKDOWN, 0)];
    let line = [at(bg::LINE, 0)];
    vec![
        entry(bt::INVOICE_NUMBER, &[], "RE-2026-001"),
        entry(bt::INVOICE_ISSUE_DATE, &[], "2026-11-21"),
        entry(bt::INVOICE_TYPE_CODE, &[], "380"),
        entry(bt::INVOICE_CURRENCY_CODE, &[], "EUR"),
        entry(bt::SELLER_NAME, &[], "Sample Seller"),
        entry(bt::SELLER_COUNTRY_CODE, &[], "DE"),
        entry(bt::BUYER_NAME, &[], "Sample Buyer"),
        entry(bt::BUYER_COUNTRY_CODE, &[], "FR"),
        entry(bt::SUM_OF_INVOICE_LINE_NET_AMOUNT, &[], "100.00"),
        entry(bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, &[], "100.00"),
        entry(bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, &[], "119.00"),
        entry(bt::AMOUNT_DUE_FOR_PAYMENT, &[], "119.00"),
        entry(bt::VAT_CATEGORY_TAXABLE_AMOUNT, &row, "100.00"),
        entry(bt::VAT_CATEGORY_TAX_AMOUNT, &row, "19.00"),
        entry(bt::VAT_CATEGORY_CODE, &row, "S"),
        entry(bt::INVOICE_LINE_IDENTIFIER, &line, "1"),
        entry(bt::INVOICED_QUANTITY, &line, "2"),
        entry(bt::INVOICED_QUANTITY_UNIT_OF_MEASURE_CODE, &line, "C62"),
        entry(bt::INVOICE_LINE_NET_AMOUNT, &line, "100.00"),
        entry(bt::ITEM_NET_PRICE, &line, "50"),
        entry(bt::INVOICED_ITEM_VAT_CATEGORY_CODE, &line, "S"),
        entry(bt::ITEM_NAME, &line, "Sample Item"),
    ]
}

/// The least draft without the entries of one term.
fn without(term: u16) -> Vec<Entry> {
    least()
        .into_iter()
        .filter(|entry| entry.term != term)
        .collect()
}

/// The least draft with further entries.
fn with(more: Vec<Entry>) -> Vec<Entry> {
    let mut entries = least();
    entries.extend(more);
    entries
}

/// The least draft with the text of one term replaced.
fn replaced(term: u16, text: &str) -> Vec<Entry> {
    least()
        .into_iter()
        .map(|mut entry| {
            if entry.term == term {
                text.clone_into(&mut entry.text);
            }
            entry
        })
        .collect()
}

#[expect(clippy::disallowed_methods, reason = "a test of the conversion itself")]
fn convert(entries: Vec<Entry>) -> Result<Conversion, Vec<Problem>> {
    invoice_from_draft(&Draft { entries }, DraftSource::Pages, &PROFILE)
}

/// What a draft made from an e-invoice becomes.
#[expect(clippy::disallowed_methods, reason = "a test of the conversion itself")]
fn convert_invoice(entries: Vec<Entry>) -> Result<Conversion, Vec<Problem>> {
    invoice_from_draft(&Draft { entries }, DraftSource::Invoice, &PROFILE)
}

fn invoice(entries: Vec<Entry>) -> Invoice {
    match convert(entries) {
        Ok(conversion) => conversion.invoice,
        Err(problems) => unreachable!("refused: {problems:?}"),
    }
}

fn problems(entries: Vec<Entry>) -> Vec<(Subject, Vec<Occurrence>, ProblemKind)> {
    match convert(entries) {
        Ok(_) => Vec::new(),
        Err(problems) => problems
            .into_iter()
            .map(|problem| (problem.subject, problem.within, problem.kind))
            .collect(),
    }
}

fn term_problem(
    term: u16,
    within: &[Occurrence],
    kind: ProblemKind,
) -> (Subject, Vec<Occurrence>, ProblemKind) {
    (Subject::Term(term), within.to_vec(), kind)
}

#[test]
fn a_draft_with_what_the_standard_asks_for_becomes_the_invoice() {
    let conversion = convert(least());

    let Ok(conversion) = conversion else {
        unreachable!("refused: {conversion:?}")
    };
    let made = conversion.invoice;
    assert_eq!(made.number.0, "RE-2026-001");
    assert_eq!(made.issue_date.to_string(), "2026-11-21");
    assert_eq!(made.type_code.0, "380");
    assert_eq!(made.currency.as_str(), "EUR");
    assert_eq!(made.process_control.specification.0, SPECIFICATION);
    assert_eq!(made.seller.name, "Sample Seller");
    assert_eq!(made.seller.address.country.as_str(), "DE");
    assert_eq!(made.buyer.address.country.as_str(), "FR");
    assert_eq!(Some(made.totals.total_with_vat), amount("119"));
    assert_eq!(made.vat_breakdown.count(), 1);
    assert_eq!(made.lines.count(), 1);
    let line = made.lines.first();
    assert_eq!(line.quantity, Quantity(decimal("2")));
    assert_eq!(line.price.net_price, UnitPriceAmount(decimal("50")));
    assert_eq!(line.item.name, "Sample Item");
    // Nothing the draft does not hold is in the invoice.
    assert_eq!(made.payee, None);
    assert_eq!(made.delivery, None);
    assert_eq!(made.payment_instructions, None);
    assert_eq!(made.seller.contact, None);
    assert_eq!(made.vat_point, None);
    assert!(made.notes.is_empty());
    assert!(conversion.adjustments.is_empty());
}

#[test]
fn every_value_the_standard_asks_for_is_missed_by_its_term() {
    let row = [at(bg::VAT_BREAKDOWN, 0)];
    let line = [at(bg::LINE, 0)];
    let top: [Occurrence; 0] = [];
    let asked_for: [(u16, &[Occurrence]); 20] = [
        (bt::INVOICE_NUMBER, &top),
        (bt::INVOICE_ISSUE_DATE, &top),
        (bt::INVOICE_TYPE_CODE, &top),
        (bt::INVOICE_CURRENCY_CODE, &top),
        (bt::SELLER_NAME, &top),
        (bt::SELLER_COUNTRY_CODE, &top),
        (bt::BUYER_NAME, &top),
        (bt::BUYER_COUNTRY_CODE, &top),
        (bt::SUM_OF_INVOICE_LINE_NET_AMOUNT, &top),
        (bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, &top),
        (bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, &top),
        (bt::AMOUNT_DUE_FOR_PAYMENT, &top),
        (bt::VAT_CATEGORY_TAXABLE_AMOUNT, &row),
        (bt::VAT_CATEGORY_TAX_AMOUNT, &row),
        (bt::INVOICE_LINE_IDENTIFIER, &line),
        (bt::INVOICED_QUANTITY, &line),
        (bt::INVOICED_QUANTITY_UNIT_OF_MEASURE_CODE, &line),
        (bt::INVOICE_LINE_NET_AMOUNT, &line),
        (bt::ITEM_NET_PRICE, &line),
        (bt::INVOICED_ITEM_VAT_CATEGORY_CODE, &line),
    ];
    for (term, within) in asked_for {
        assert_eq!(
            problems(without(term)),
            [term_problem(term, within, ProblemKind::Missing)],
            "BT-{term}"
        );
    }
}

#[test]
fn a_draft_without_a_line_or_a_row_of_the_breakdown_misses_the_group() {
    let no_lines: Vec<Entry> = least()
        .into_iter()
        .filter(|entry| {
            entry
                .within
                .first()
                .is_none_or(|place| place.group != bg::LINE)
        })
        .collect();
    let no_rows: Vec<Entry> = least()
        .into_iter()
        .filter(|entry| {
            entry
                .within
                .first()
                .is_none_or(|place| place.group != bg::VAT_BREAKDOWN)
        })
        .collect();

    assert_eq!(
        problems(no_lines),
        [(Subject::Group(bg::LINE), Vec::new(), ProblemKind::Missing)]
    );
    assert_eq!(
        problems(no_rows),
        [(
            Subject::Group(bg::VAT_BREAKDOWN),
            Vec::new(),
            ProblemKind::Missing
        )]
    );
}

#[test]
fn everything_that_stands_in_the_way_is_named_in_one_run() {
    let entries: Vec<Entry> = least()
        .into_iter()
        .filter(|entry| {
            ![
                bt::INVOICE_NUMBER,
                bt::SELLER_NAME,
                bt::INVOICE_LINE_NET_AMOUNT,
            ]
            .contains(&entry.term)
        })
        .map(|mut entry| {
            if entry.term == bt::INVOICE_ISSUE_DATE {
                "21.11.2026".clone_into(&mut entry.text);
            }
            entry
        })
        .collect();

    assert_eq!(
        problems(entries),
        [
            term_problem(bt::INVOICE_NUMBER, &[], ProblemKind::Missing),
            term_problem(bt::INVOICE_ISSUE_DATE, &[], ProblemKind::NotADate),
            term_problem(bt::SELLER_NAME, &[], ProblemKind::Missing),
            term_problem(
                bt::INVOICE_LINE_NET_AMOUNT,
                &[at(bg::LINE, 0)],
                ProblemKind::Missing
            ),
        ]
    );
}

/// A text every kind of value reads, for a term of the given number.
fn readable(term: u16, data_type: DataType) -> &'static str {
    match (term, data_type) {
        (bt::INVOICE_CURRENCY_CODE | bt::VAT_ACCOUNTING_CURRENCY_CODE, _) => "EUR",
        (
            bt::SELLER_COUNTRY_CODE
            | bt::BUYER_COUNTRY_CODE
            | bt::TAX_REPRESENTATIVE_COUNTRY_CODE
            | bt::DELIVER_TO_COUNTRY_CODE
            | bt::ITEM_COUNTRY_OF_ORIGIN,
            _,
        ) => "DE",
        (
            bt::DOCUMENT_LEVEL_ALLOWANCE_VAT_CATEGORY_CODE
            | bt::DOCUMENT_LEVEL_CHARGE_VAT_CATEGORY_CODE
            | bt::VAT_CATEGORY_CODE
            | bt::INVOICED_ITEM_VAT_CATEGORY_CODE,
            _,
        ) => "S",
        // Zero takes its sign from no total, whatever the totals of the draft.
        (bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL | bt::PAID_AMOUNT, _) => "0.00",
        (_, DataType::Amount) => "10.00",
        (_, DataType::Date) => "2026-11-21",
        (_, DataType::Percentage) => "19",
        (_, DataType::Quantity) => "1",
        (_, DataType::UnitPriceAmount) => "10",
        // A code of a closed list: the example the model gives for the list.
        (_, _) => match term_form(term) {
            Some(ValueForm::Listed(list)) => list.example(),
            _ => "Value",
        },
    }
}

/// The scheme a term has to state, if the standard asks for one.
fn asked_scheme(term: u16) -> Option<Scheme> {
    match term {
        bt::SELLER_ELECTRONIC_ADDRESS | bt::BUYER_ELECTRONIC_ADDRESS => Some(scheme("EM", None)),
        bt::ITEM_STANDARD_IDENTIFIER => Some(scheme("0160", None)),
        bt::ITEM_CLASSIFICATION_IDENTIFIER => Some(scheme("STI", Some("2.0"))),
        _ => None,
    }
}

/// An entry for a term at the first occurrence of every repeatable group it
/// stands in.
fn entry_of(term: u16) -> Option<Entry> {
    let term = TERMS.iter().find(|known| known.number == term)?;
    let within: Vec<Occurrence> = repeatable_groups(term.group)
        .into_iter()
        .map(|group| at(group, 0))
        .collect();
    let made = entry(term.number, &within, readable(term.number, term.data_type));
    Some(match asked_scheme(term.number) {
        Some(scheme) => made.formed_after(scheme),
        None => made,
    })
}

/// The terms a draft cannot hold a value for: the specification the profile
/// gives, and the attached file.
const NOT_FROM_A_DRAFT: [u16; 2] = [bt::SPECIFICATION_IDENTIFIER, bt::ATTACHED_DOCUMENT];
/// The code of the day VAT becomes accountable, which the day itself
/// excludes.
const VAT_POINT_CODE: u16 = bt::VALUE_ADDED_TAX_POINT_DATE_CODE;

#[test]
fn a_draft_that_holds_every_business_term_becomes_an_invoice() {
    let entries: Vec<Entry> = TERMS
        .iter()
        .filter(|term| !NOT_FROM_A_DRAFT.contains(&term.number) && term.number != VAT_POINT_CODE)
        .filter_map(|term| entry_of(term.number))
        .collect();
    let held = entries.len();

    let made = invoice(entries);

    assert_eq!(held, TERMS.len() - NOT_FROM_A_DRAFT.len() - 1);
    // A value of the deepest places, one of each kind of group.
    let line = made.lines.first();
    assert_eq!(line.item.attributes.len(), 1);
    assert_eq!(line.item.attributes[0].name, "Value");
    assert_eq!(line.item.classifications.len(), 1);
    assert_eq!(
        line.item.classifications[0].scheme_version.as_deref(),
        Some("2.0")
    );
    assert_eq!(line.allowances.len(), 1);
    assert_eq!(line.charges.len(), 1);
    assert!(line.period.is_some());
    assert_eq!(made.allowances.len(), 1);
    assert_eq!(made.charges.len(), 1);
    assert_eq!(made.notes.len(), 1);
    assert_eq!(made.preceding_invoices.len(), 1);
    assert_eq!(made.supporting_documents.len(), 1);
    assert_eq!(made.seller.identifiers.len(), 1);
    assert!(made.seller.contact.is_some());
    assert!(made.buyer.contact.is_some());
    assert!(made.payee.is_some());
    assert!(made.tax_representative.is_some());
    assert!(
        made.delivery.as_ref().is_some_and(
            |delivery| delivery.address.is_some() && delivery.invoicing_period.is_some()
        )
    );
    assert!(made.payment_instructions.as_ref().is_some_and(|payment| {
        payment.credit_transfers.len() == 1
            && payment.card.is_some()
            && payment.direct_debit.is_some()
    }));
    assert!(matches!(made.vat_point, Some(VatPoint::Date(_))));
}

#[test]
fn every_business_term_is_taken_up_where_it_stands() {
    for term in TERMS
        .iter()
        .filter(|term| !NOT_FROM_A_DRAFT.contains(&term.number))
    {
        let Some(added) = entry_of(term.number) else {
            unreachable!("no entry for BT-{}", term.number)
        };
        // The entry replaces the one the least draft holds for the term.
        let mut entries = without(term.number);
        entries.push(added);

        let left: Vec<_> = problems(entries)
            .into_iter()
            .filter(|(subject, _, kind)| {
                *subject == Subject::Term(term.number)
                    || matches!(
                        kind,
                        ProblemKind::NotTakenUp | ProblemKind::UnknownTerm | ProblemKind::Misplaced
                    )
            })
            .collect();
        assert_eq!(left, [], "BT-{}", term.number);
    }
}

#[test]
fn two_entries_that_say_different_things_are_a_conflict() {
    assert_eq!(
        problems(with(vec![entry(bt::INVOICE_NUMBER, &[], "RE-2026-002")])),
        [term_problem(bt::INVOICE_NUMBER, &[], ProblemKind::Conflict)]
    );
    // The same value entered twice is one value.
    assert!(convert(with(vec![entry(bt::INVOICE_NUMBER, &[], "RE-2026-001")])).is_ok());
    // So is one number written in two ways; a text is not a number.
    let twice = invoice(with(vec![
        entry(bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, &[], "119"),
        entry(bt::ITEM_NET_PRICE, &[at(bg::LINE, 0)], "50.0"),
    ]));
    assert_eq!(Some(twice.totals.total_with_vat), amount("119"));
    assert_eq!(
        problems(with(vec![entry(bt::INVOICE_NUMBER, &[], "RE-2026-001.0")])),
        [term_problem(bt::INVOICE_NUMBER, &[], ProblemKind::Conflict)]
    );
    // The scheme belongs to the value.
    assert_eq!(
        problems(with(vec![
            entry(bt::BUYER_IDENTIFIER, &[], "4711"),
            entry(bt::BUYER_IDENTIFIER, &[], "4711").formed_after(scheme("0088", None)),
        ])),
        [term_problem(
            bt::BUYER_IDENTIFIER,
            &[],
            ProblemKind::Conflict
        )]
    );
}

#[test]
fn a_term_that_may_occur_several_times_takes_every_value_once() {
    let made = invoice(with(vec![
        entry(bt::SELLER_IDENTIFIER, &[], "4711"),
        entry(bt::SELLER_IDENTIFIER, &[], "4712").formed_after(scheme("0088", None)),
        entry(bt::SELLER_IDENTIFIER, &[], "4711"),
    ]));

    let identifiers: Vec<(&str, Option<&str>)> = made
        .seller
        .identifiers
        .iter()
        .map(|identifier| (identifier.content.as_str(), identifier.scheme.as_deref()))
        .collect();
    assert_eq!(identifiers, [("4711", None), ("4712", Some("0088"))]);
}

/// The texts a term refuses, each with what it is refused as.
type Refusals = &'static [(&'static str, ProblemKind)];

/// The rows of the table of texts that are not in their form.
const ROWS_OF_ILL_FORMED_TEXTS: usize = 19;

#[test]
fn a_text_that_is_not_in_its_form_is_refused_by_its_kind() {
    let line = [at(bg::LINE, 0)];
    let top: [Occurrence; 0] = [];
    // Each term with the texts it refuses, and what it refuses them as.
    let table: [(u16, &[Occurrence], Refusals); 9] = [
        (bt::INVOICE_NUMBER, &top, &[("", ProblemKind::Blank)]),
        (bt::SELLER_NAME, &top, &[("  ", ProblemKind::Blank)]),
        (
            bt::INVOICE_ISSUE_DATE,
            &top,
            &[
                ("21.11.2026", ProblemKind::NotADate),
                ("2026-02-30", ProblemKind::NotADate),
                ("0000-01-01", ProblemKind::NotADate),
                ("-0001-01-01", ProblemKind::NotADate),
                ("+10000-01-01", ProblemKind::NotADate),
            ],
        ),
        (
            bt::INVOICE_TOTAL_AMOUNT_WITH_VAT,
            &top,
            &[
                ("119,00", ProblemKind::NotANumber),
                ("+119", ProblemKind::NotANumber),
                ("1_190", ProblemKind::NotANumber),
                ("1.19e2", ProblemKind::NotANumber),
                ("119.001", ProblemKind::TooManyDecimals),
            ],
        ),
        (
            bt::INVOICED_QUANTITY,
            &line,
            &[("two", ProblemKind::NotANumber)],
        ),
        (
            bt::ITEM_NET_PRICE,
            &line,
            &[(".5", ProblemKind::NotANumber)],
        ),
        (
            bt::INVOICE_CURRENCY_CODE,
            &top,
            &[
                ("EURO", ProblemKind::UnknownCode),
                ("XXA", ProblemKind::UnknownCode),
            ],
        ),
        (
            bt::SELLER_COUNTRY_CODE,
            &top,
            &[
                ("de", ProblemKind::UnknownCode),
                ("DEU", ProblemKind::UnknownCode),
            ],
        ),
        (
            bt::INVOICED_ITEM_VAT_CATEGORY_CODE,
            &line,
            &[("Q", ProblemKind::UnknownCode)],
        ),
    ];
    let mut rows = 0;
    for (term, within, refused) in table {
        for (text, kind) in refused {
            assert_eq!(
                problems(replaced(term, text)),
                [term_problem(term, within, *kind)],
                "BT-{term} {text:?}"
            );
            rows += 1;
        }
    }
    assert_eq!(rows, ROWS_OF_ILL_FORMED_TEXTS);
    // A price of one unit and a quantity may have any number of decimals.
    let made = invoice(replaced(bt::ITEM_NET_PRICE, "0.12345"));
    assert_eq!(
        made.lines.first().price.net_price,
        UnitPriceAmount(decimal("0.12345"))
    );
}

#[test]
fn the_occurrences_of_a_group_are_counted_without_a_gap() {
    let third: Vec<Entry> = least()
        .into_iter()
        .filter(|entry| {
            entry
                .within
                .first()
                .is_some_and(|place| place.group == bg::LINE)
        })
        .map(|mut entry| {
            entry.within = vec![at(bg::LINE, 2)];
            entry
        })
        .collect();

    assert_eq!(
        problems(with(third)),
        [(
            Subject::Group(bg::LINE),
            vec![at(bg::LINE, 1)],
            ProblemKind::Gap
        )]
    );
}

/// What is named does not grow with the number a draft counts an occurrence
/// with: one entry with the highest number there is names one gap.
#[test]
fn a_line_counted_far_beyond_any_count_is_one_gap() {
    let far = [at(bg::LINE, usize::MAX)];

    let found = problems(with(vec![entry(bt::ITEM_NAME, &far, "Far Item")]));

    // The gap, and what the line that is there lacks.
    assert_eq!(
        found.first(),
        Some(&(
            Subject::Group(bg::LINE),
            vec![at(bg::LINE, 1)],
            ProblemKind::Gap
        ))
    );
    assert!(found.len() < 10, "{}", found.len());
    assert!(
        found[1..].iter().all(
            |(subject, within, kind)| matches!(subject, Subject::Term(_))
                && *within == far
                && *kind == ProblemKind::Missing
        ),
        "{found:?}"
    );
}

#[test]
fn an_entry_where_its_term_cannot_stand_is_refused() {
    assert_eq!(
        problems(with(vec![entry(bt::ITEM_NAME, &[], "Loose Item")])),
        [term_problem(bt::ITEM_NAME, &[], ProblemKind::Misplaced)]
    );
    assert_eq!(
        problems(with(vec![entry(
            bt::BUYER_REFERENCE,
            &[at(bg::LINE, 0)],
            "Reference"
        )])),
        [term_problem(
            bt::BUYER_REFERENCE,
            &[at(bg::LINE, 0)],
            ProblemKind::Misplaced
        )]
    );
    assert_eq!(
        problems(with(vec![
            entry(UNASSIGNED, &[], "x"),
            entry(BEYOND_THE_LAST, &[], "y")
        ])),
        [
            term_problem(UNASSIGNED, &[], ProblemKind::UnknownTerm),
            term_problem(BEYOND_THE_LAST, &[], ProblemKind::UnknownTerm),
        ]
    );
}

#[test]
fn the_specification_comes_with_the_profile_and_not_from_the_draft() {
    assert_eq!(
        problems(with(vec![entry(
            bt::SPECIFICATION_IDENTIFIER,
            &[],
            SPECIFICATION
        )])),
        [term_problem(
            bt::SPECIFICATION_IDENTIFIER,
            &[],
            ProblemKind::GivenByProfile
        )]
    );
    let blank = InvoiceProfile {
        specification: " ",
        ..PROFILE
    };
    assert_eq!(
        kinds_for(least(), &blank),
        Err(vec![(bt::SPECIFICATION_IDENTIFIER, ProblemKind::Missing)])
    );
    // A draft that holds it as well is told both.
    assert_eq!(
        kinds_for(
            with(vec![entry(
                bt::SPECIFICATION_IDENTIFIER,
                &[],
                SPECIFICATION
            )]),
            &blank
        ),
        Err(vec![
            (bt::SPECIFICATION_IDENTIFIER, ProblemKind::GivenByProfile),
            (bt::SPECIFICATION_IDENTIFIER, ProblemKind::Missing),
        ])
    );
}

/// What a conversion for a profile states as the business process, or the
/// terms it refuses with their kinds.
#[expect(clippy::disallowed_methods, reason = "a test of the conversion itself")]
fn kinds_for(
    entries: Vec<Entry>,
    profile: &InvoiceProfile<'_>,
) -> Result<Option<String>, Vec<(u16, ProblemKind)>> {
    match invoice_from_draft(&Draft { entries }, DraftSource::Pages, profile) {
        Ok(conversion) => Ok(conversion.invoice.process_control.business_process),
        Err(problems) => Err(problems
            .into_iter()
            .filter_map(|problem| match problem.subject {
                Subject::Term(term) => Some((term, problem.kind)),
                Subject::Group(_) => None,
            })
            .collect()),
    }
}

/// Every row of the table of the business process.
#[test]
fn the_business_process_comes_with_the_profile_where_it_states_one() {
    let with_process = |stated: &'static str| InvoiceProfile {
        business_process: Some(stated),
        ..PROFILE
    };
    let in_draft = |text: &str| with(vec![entry(bt::BUSINESS_PROCESS_TYPE, &[], text)]);
    let blank = (bt::BUSINESS_PROCESS_TYPE, ProblemKind::Blank);

    // Without one in the profile it is a value of the draft like any other.
    assert_eq!(kinds_for(least(), &PROFILE), Ok(None));
    assert_eq!(
        kinds_for(in_draft(PROCESS), &PROFILE),
        Ok(Some(PROCESS.to_owned()))
    );
    // The profile states it: that of the draft goes before it.
    assert_eq!(
        kinds_for(least(), &with_process(PROCESS)),
        Ok(Some(PROCESS.to_owned()))
    );
    assert_eq!(
        kinds_for(in_draft("urn:sample:other"), &with_process(PROCESS)),
        Ok(Some("urn:sample:other".to_owned()))
    );
    assert_eq!(
        kinds_for(in_draft(" "), &with_process(PROCESS)),
        Err(vec![blank])
    );
    // A profile that states an empty one states none that can be written.
    assert_eq!(kinds_for(least(), &with_process("")), Err(vec![blank]));
    assert_eq!(kinds_for(least(), &with_process("  ")), Err(vec![blank]));
    assert_eq!(
        kinds_for(in_draft(PROCESS), &with_process(" ")),
        Ok(Some(PROCESS.to_owned()))
    );
}

#[test]
fn an_attached_file_is_not_converted_yet() {
    let document = [at(bg::SUPPORTING_DOCUMENT, 0)];

    assert_eq!(
        problems(with(vec![
            entry(bt::SUPPORTING_DOCUMENT_REFERENCE, &document, "ATT-1"),
            entry(bt::ATTACHED_DOCUMENT, &document, "file content"),
        ])),
        [term_problem(
            bt::ATTACHED_DOCUMENT,
            &document,
            ProblemKind::NotSupported
        )]
    );
    let made = invoice(with(vec![entry(
        bt::SUPPORTING_DOCUMENT_REFERENCE,
        &document,
        "ATT-1",
    )]));
    assert_eq!(made.supporting_documents[0].attachment, None);
}

#[test]
fn the_day_and_the_code_of_the_vat_point_exclude_each_other() {
    assert_eq!(
        problems(with(vec![
            entry(bt::VALUE_ADDED_TAX_POINT_DATE, &[], "2026-11-30"),
            entry(bt::VALUE_ADDED_TAX_POINT_DATE_CODE, &[], "35")
        ])),
        [term_problem(
            bt::VALUE_ADDED_TAX_POINT_DATE_CODE,
            &[],
            ProblemKind::BothVatPoints
        )]
    );
    let coded = invoice(with(vec![entry(
        bt::VALUE_ADDED_TAX_POINT_DATE_CODE,
        &[],
        "35",
    )]));
    assert!(matches!(coded.vat_point, Some(VatPoint::Code(code)) if code.0 == "35"));
}

#[test]
fn a_group_that_is_begun_asks_for_what_the_group_asks_for() {
    let transfer = [at(bg::CREDIT_TRANSFER, 0)];
    let table: [(Entry, u16, &[Occurrence]); 8] = [
        // A payee with an identifier and no name.
        (
            entry(bt::PAYEE_IDENTIFIER, &[], "4711"),
            bt::PAYEE_NAME,
            &[],
        ),
        // A tax representative with a name: its VAT identifier and country.
        (
            entry(
                bt::SELLER_TAX_REPRESENTATIVE_VAT_IDENTIFIER,
                &[],
                "DE123456789",
            ),
            bt::SELLER_TAX_REPRESENTATIVE_NAME,
            &[],
        ),
        // A place of delivery with a city and no country.
        (
            entry(bt::DELIVER_TO_CITY, &[], "Sample City"),
            bt::DELIVER_TO_COUNTRY_CODE,
            &[],
        ),
        // Payment instructions with a text and no code.
        (
            entry(bt::PAYMENT_MEANS_TEXT, &[], "Transfer"),
            bt::PAYMENT_MEANS_TYPE_CODE,
            &[],
        ),
        // A credit transfer with the name of the account and no account.
        (
            entry(bt::PAYMENT_ACCOUNT_NAME, &transfer, "Sample Seller"),
            bt::PAYMENT_ACCOUNT_IDENTIFIER,
            &transfer,
        ),
        // A card with the name of its holder and no number.
        (
            entry(bt::PAYMENT_CARD_HOLDER_NAME, &[], "Sample Holder"),
            bt::PAYMENT_CARD_PRIMARY_ACCOUNT_NUMBER,
            &[],
        ),
        // A note with a subject and no text.
        (
            entry(bt::INVOICE_NOTE_SUBJECT_CODE, &[at(bg::NOTE, 0)], "AAI"),
            bt::INVOICE_NOTE,
            &[at(bg::NOTE, 0)],
        ),
        // An attribute of an item with a name and no value.
        (
            entry(
                bt::ITEM_ATTRIBUTE_NAME,
                &[at(bg::LINE, 0), at(bg::ITEM_ATTRIBUTE, 0)],
                "Colour",
            ),
            bt::ITEM_ATTRIBUTE_VALUE,
            &[at(bg::LINE, 0), at(bg::ITEM_ATTRIBUTE, 0)],
        ),
    ];
    for (begun, missed, within) in table {
        let first_term = begun.term;
        let found = problems(with(vec![begun]));
        assert!(
            found.contains(&term_problem(missed, within, ProblemKind::Missing)),
            "BT-{first_term} without BT-{missed}: {found:?}"
        );
    }
    // The tax representative also lacks its country.
    assert_eq!(
        problems(with(vec![
            entry(
                bt::SELLER_TAX_REPRESENTATIVE_NAME,
                &[],
                "Sample Representative"
            ),
            entry(
                bt::SELLER_TAX_REPRESENTATIVE_VAT_IDENTIFIER,
                &[],
                "DE123456789"
            ),
        ])),
        [term_problem(
            bt::TAX_REPRESENTATIVE_COUNTRY_CODE,
            &[],
            ProblemKind::Missing
        )]
    );
}

#[test]
fn a_scheme_stands_only_where_the_standard_knows_one() {
    let line = [at(bg::LINE, 0)];
    let plain = || scheme("0088", None);
    let versioned = || scheme("STI", Some("2.0"));
    let top: [Occurrence; 0] = [];
    let refused: [(Entry, &[Occurrence], ProblemKind); 7] = [
        (
            entry(bt::SELLER_ELECTRONIC_ADDRESS, &[], "seller@example.org"),
            &top,
            ProblemKind::SchemeMissing,
        ),
        (
            entry(bt::BUYER_ELECTRONIC_ADDRESS, &[], "buyer@example.org"),
            &top,
            ProblemKind::SchemeMissing,
        ),
        (
            entry(bt::ITEM_STANDARD_IDENTIFIER, &line, "4012345000009"),
            &line,
            ProblemKind::SchemeMissing,
        ),
        (
            entry(bt::ITEM_CLASSIFICATION_IDENTIFIER, &line, "43211503"),
            &line,
            ProblemKind::SchemeMissing,
        ),
        (
            entry(bt::BUYER_REFERENCE, &[], "Reference").formed_after(plain()),
            &top,
            ProblemKind::SchemeNotAllowed,
        ),
        (
            entry(bt::SELLER_IDENTIFIER, &[], "4711").formed_after(versioned()),
            &top,
            ProblemKind::SchemeVersionNotAllowed,
        ),
        (
            entry(bt::SELLER_IDENTIFIER, &[], "4711").formed_after(scheme(" ", None)),
            &top,
            ProblemKind::SchemeBlank,
        ),
    ];
    for (added, within, kind) in refused {
        let term = added.term;
        assert_eq!(
            problems(with(vec![added])),
            [term_problem(term, within, kind)],
            "BT-{term}"
        );
    }

    let made = invoice(with(vec![
        entry(bt::SELLER_ELECTRONIC_ADDRESS, &[], "seller@example.org")
            .formed_after(scheme("EM", None)),
        entry(bt::BUYER_IDENTIFIER, &[], "4711"),
        entry(bt::ITEM_CLASSIFICATION_IDENTIFIER, &line, "43211503").formed_after(versioned()),
    ]));
    assert_eq!(
        made.seller
            .electronic_address
            .map(|address| (address.content, address.scheme)),
        Some(("seller@example.org".to_owned(), "EM".to_owned()))
    );
    assert_eq!(
        made.buyer.identifier.map(|identifier| identifier.scheme),
        Some(None)
    );
    assert_eq!(made.lines.first().item.classifications[0].scheme, "STI");
}

/// A credit note with two lines of different signs: 20 credited, 5 charged.
fn credit_note(kind: &str, sign: &str) -> Vec<Entry> {
    let row = [at(bg::VAT_BREAKDOWN, 0)];
    let first = [at(bg::LINE, 0)];
    let second = [at(bg::LINE, 1)];
    let other = if sign == "-" { "" } else { "-" };
    let signed = |text: &str| format!("{sign}{text}");
    let opposite = |text: &str| format!("{other}{text}");
    let mut entries: Vec<Entry> = least()
        .into_iter()
        .filter(|entry| {
            entry.within.is_empty()
                && ![
                    bt::INVOICE_TYPE_CODE,
                    bt::SUM_OF_INVOICE_LINE_NET_AMOUNT,
                    bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT,
                    bt::INVOICE_TOTAL_AMOUNT_WITH_VAT,
                    bt::AMOUNT_DUE_FOR_PAYMENT,
                ]
                .contains(&entry.term)
        })
        .collect();
    entries.extend([
        entry(bt::INVOICE_TYPE_CODE, &[], kind),
        entry(bt::SUM_OF_INVOICE_LINE_NET_AMOUNT, &[], &signed("15.00")),
        entry(bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, &[], &signed("15.00")),
        entry(bt::INVOICE_TOTAL_VAT_AMOUNT, &[], "0"),
        entry(bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, &[], &signed("15.00")),
        entry(bt::AMOUNT_DUE_FOR_PAYMENT, &[], &signed("15.00")),
        entry(bt::VAT_CATEGORY_TAXABLE_AMOUNT, &row, &signed("15.00")),
        entry(bt::VAT_CATEGORY_TAX_AMOUNT, &row, "0.00"),
        entry(bt::VAT_CATEGORY_CODE, &row, "E"),
        entry(bt::INVOICE_LINE_IDENTIFIER, &first, "1"),
        entry(bt::INVOICED_QUANTITY, &first, &signed("2")),
        entry(bt::INVOICED_QUANTITY_UNIT_OF_MEASURE_CODE, &first, "C62"),
        entry(bt::INVOICE_LINE_NET_AMOUNT, &first, &signed("20.00")),
        entry(bt::ITEM_NET_PRICE, &first, "10"),
        entry(bt::ITEM_PRICE_BASE_QUANTITY, &first, "1"),
        entry(bt::INVOICED_ITEM_VAT_CATEGORY_CODE, &first, "E"),
        entry(bt::ITEM_NAME, &first, "Returned Item"),
        entry(bt::INVOICE_LINE_IDENTIFIER, &second, "2"),
        entry(bt::INVOICED_QUANTITY, &second, &opposite("1")),
        entry(bt::INVOICED_QUANTITY_UNIT_OF_MEASURE_CODE, &second, "C62"),
        entry(bt::INVOICE_LINE_NET_AMOUNT, &second, &opposite("5.00")),
        entry(bt::ITEM_NET_PRICE, &second, "5"),
        entry(bt::INVOICED_ITEM_VAT_CATEGORY_CODE, &second, "E"),
        entry(bt::ITEM_NAME, &second, "Handling"),
    ]);
    entries
}

#[test]
fn a_credit_note_printed_with_a_negative_total_has_all_its_signs_reversed() {
    let conversion = convert(credit_note("381", "-"));

    let Ok(conversion) = conversion else {
        unreachable!("refused: {conversion:?}")
    };
    let made = &conversion.invoice;
    assert_eq!(Some(made.totals.total_with_vat), amount("15"));
    assert_eq!(Some(made.totals.line_net_total), amount("15"));
    assert_eq!(made.totals.vat_total, amount("0"));
    let lines: Vec<_> = made
        .lines
        .iter()
        .map(|line| {
            (
                line.quantity.0,
                line.net_amount.value(),
                line.price.net_price.0,
            )
        })
        .collect();
    // The line of the other sign stays the other way round, so that the
    // lines still add up to the total; the price of one unit keeps its sign.
    assert_eq!(
        lines,
        [
            (decimal("2"), decimal("20"), decimal("10")),
            (decimal("-1"), decimal("-5"), decimal("5")),
        ]
    );
    assert_eq!(
        made.lines.first().price.base_quantity,
        Some(Quantity(decimal("1")))
    );

    let reversed: Vec<(u16, Vec<Occurrence>, &str)> = conversion
        .adjustments
        .iter()
        .map(|adjustment| {
            (
                adjustment.term,
                adjustment.within.clone(),
                adjustment.written.as_str(),
            )
        })
        .collect();
    // Every amount and every invoiced quantity that is not zero, each with
    // the value as the draft holds it.
    assert_eq!(
        reversed,
        [
            (bt::SUM_OF_INVOICE_LINE_NET_AMOUNT, vec![], "-15.00"),
            (bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, vec![], "-15.00"),
            (bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, vec![], "-15.00"),
            (bt::AMOUNT_DUE_FOR_PAYMENT, vec![], "-15.00"),
            (
                bt::VAT_CATEGORY_TAXABLE_AMOUNT,
                vec![at(bg::VAT_BREAKDOWN, 0)],
                "-15.00"
            ),
            (bt::INVOICED_QUANTITY, vec![at(bg::LINE, 0)], "-2"),
            (bt::INVOICE_LINE_NET_AMOUNT, vec![at(bg::LINE, 0)], "-20.00"),
            (bt::INVOICED_QUANTITY, vec![at(bg::LINE, 1)], "1"),
            (bt::INVOICE_LINE_NET_AMOUNT, vec![at(bg::LINE, 1)], "5.00"),
        ]
    );
    assert!(
        conversion
            .adjustments
            .iter()
            .all(|adjustment: &Adjustment| {
                adjustment.reason == AdjustmentReason::CreditNoteSign
            })
    );
}

#[test]
fn signs_are_reversed_for_nothing_but_a_credit_note_with_a_negative_total() {
    // A credit note printed with positive amounts stays as it is.
    let positive = convert(credit_note("381", ""));
    // An invoice and a correction keep the signs of the page.
    let invoice_kind = convert(credit_note("380", "-"));
    let correction = convert(credit_note("384", "-"));

    for (conversion, total) in [(positive, "15"), (invoice_kind, "-15"), (correction, "-15")] {
        let Ok(conversion) = conversion else {
            unreachable!("refused: {conversion:?}")
        };
        assert!(conversion.adjustments.is_empty());
        assert_eq!(
            Some(conversion.invoice.totals.total_with_vat),
            amount(total)
        );
    }
}

/// The three prices of one unit: net, discount, gross.
const PRICES: [u16; 3] = [
    bt::ITEM_NET_PRICE,
    bt::ITEM_PRICE_DISCOUNT,
    bt::ITEM_GROSS_PRICE,
];

/// The least draft, or a credit note printed with a negative total, with
/// one price of its first line given the text and the scheme named.
fn priced(
    credit_note_printed_negative: bool,
    term: u16,
    text: &str,
    formed: Option<Scheme>,
) -> Vec<Entry> {
    let line = [at(bg::LINE, 0)];
    let base = if credit_note_printed_negative {
        credit_note("381", "-")
    } else {
        least()
    };
    let mut entries: Vec<Entry> = base
        .into_iter()
        .filter(|entry| !(entry.term == term && entry.within == line))
        .collect();
    let added = entry(term, &line, text);
    entries.push(match formed {
        Some(scheme) => added.formed_after(scheme),
        None => added,
    });
    entries
}

/// Every row of the table of a price, for each of the three prices, on an
/// invoice and on a credit note whose signs are reversed.
#[test]
fn a_price_of_one_unit_follows_its_table_on_every_invoice() {
    let line = [at(bg::LINE, 0)];
    let refused: [(&str, Option<Scheme>, ProblemKind); 6] = [
        ("-50", None, ProblemKind::NegativePrice),
        ("-0.01", None, ProblemKind::NegativePrice),
        ("-fifty", None, ProblemKind::NotANumber),
        (
            "50",
            Some(scheme("0088", None)),
            ProblemKind::SchemeNotAllowed,
        ),
        (" ", None, ProblemKind::Blank),
        ("", None, ProblemKind::Blank),
    ];
    let taken = [
        ("50", "50"),
        ("0", "0"),
        ("-0", "0"),
        ("0.12345", "0.12345"),
    ];
    for term in PRICES {
        for reversed in [false, true] {
            for (text, formed, kind) in &refused {
                assert_eq!(
                    problems(priced(reversed, term, text, formed.clone())),
                    [term_problem(term, &line, *kind)],
                    "BT-{term} {text:?}, signs reversed: {reversed}"
                );
            }
            for (text, expected) in taken {
                let made = invoice(priced(reversed, term, text, None));
                let price = &made.lines.first().price;
                let read = match term {
                    bt::ITEM_NET_PRICE => Some(price.net_price),
                    bt::ITEM_PRICE_DISCOUNT => price.discount,
                    _ => price.gross_price,
                };
                // A price keeps its sign also where the signs of the credit
                // note are reversed.
                assert_eq!(
                    read,
                    Some(UnitPriceAmount(decimal(expected))),
                    "BT-{term} {text:?}, signs reversed: {reversed}"
                );
            }
        }
    }
    // The discount and the gross price may be missing; the net price may not.
    let least_invoice = invoice(least());
    let line_prices = &least_invoice.lines.first().price;
    assert_eq!(
        (line_prices.discount, line_prices.gross_price),
        (None, None)
    );
    assert_eq!(
        problems(without(bt::ITEM_NET_PRICE)),
        [term_problem(
            bt::ITEM_NET_PRICE,
            &line,
            ProblemKind::Missing
        )]
    );
}

/// The entries given, with the text of each term named set: replaced where
/// the invoice as a whole holds the term, added where it does not.
fn set(mut entries: Vec<Entry>, texts: &[(u16, &str)]) -> Vec<Entry> {
    for (term, text) in texts {
        entries.retain(|entry| !(entry.term == *term && entry.within.is_empty()));
        entries.push(entry(*term, &[], text));
    }
    entries
}

/// The value a conversion states for a total, and the reversals it names for
/// it, each with the text of the draft and its reason.
type Settled = Result<(Option<Amount>, Vec<(String, AdjustmentReason)>), Vec<ProblemKind>>;

fn settled(entries: Vec<Entry>, term: u16) -> Settled {
    match convert(entries) {
        Ok(conversion) => {
            let totals = &conversion.invoice.totals;
            let stated = if term == bt::PAID_AMOUNT {
                totals.paid
            } else {
                totals.allowance_total
            };
            let named = conversion
                .adjustments
                .into_iter()
                .filter(|adjustment| adjustment.term == term)
                .map(|adjustment| (adjustment.written, adjustment.reason))
                .collect();
            Ok((stated, named))
        }
        Err(problems) => Err(problems
            .into_iter()
            .filter(|problem| problem.subject == Subject::Term(term))
            .map(|problem| problem.kind)
            .collect()),
    }
}

fn by_totals(written: &str) -> Vec<(String, AdjustmentReason)> {
    vec![(written.to_owned(), AdjustmentReason::SignByTotals)]
}

/// The rows of the table of a sign settled by the totals, for the sum of
/// allowances: the least draft sums its lines to 100.00.
#[test]
fn the_sum_of_allowances_takes_its_sign_from_the_total_without_vat() {
    let table: [(&[(u16, &str)], Settled); 12] = [
        // As the standard states it.
        (
            &[
                (bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL, "10.00"),
                (bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, "90.00"),
            ],
            Ok((amount("10"), Vec::new())),
        ),
        // Printed with a minus because it is taken off.
        (
            &[
                (bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL, "-10.00"),
                (bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, "90.00"),
            ],
            Ok((amount("10"), by_totals("-10.00"))),
        ),
        // A negative sum of allowances the totals bear out stays negative.
        (
            &[
                (bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL, "-10.00"),
                (bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, "110.00"),
            ],
            Ok((amount("-10"), Vec::new())),
        ),
        (
            &[
                (bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL, "10.00"),
                (bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, "110.00"),
            ],
            Ok((amount("-10"), by_totals("10.00"))),
        ),
        // The charges belong to the sum.
        (
            &[
                (bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL, "-10.00"),
                (bt::SUM_OF_CHARGES_ON_DOCUMENT_LEVEL, "5.00"),
                (bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, "95.00"),
            ],
            Ok((amount("10"), by_totals("-10.00"))),
        ),
        (
            &[(bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL, "-0.00")],
            Ok((amount("0"), Vec::new())),
        ),
        // The totals are asked only for a sign: without a sum of allowances,
        // or with zero for it, totals that do not add up are left to the
        // rules.
        (
            &[
                (bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL, "0"),
                (bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, "95.00"),
            ],
            Ok((amount("0"), Vec::new())),
        ),
        (
            &[(bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, "95.00")],
            Ok((None, Vec::new())),
        ),
        // Neither sign makes the totals add up.
        (
            &[
                (bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL, "-10.00"),
                (bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, "95.00"),
            ],
            Err(vec![ProblemKind::TotalsDoNotAddUp]),
        ),
        (
            &[(bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL, "10.00")],
            Err(vec![ProblemKind::TotalsDoNotAddUp]),
        ),
        // Without a total that is a number nothing is settled; the total is
        // what is named.
        (
            &[
                (bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL, "-10.00"),
                (bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, "ninety"),
            ],
            Err(Vec::new()),
        ),
        // A value that is no amount is named as that, and settles nothing.
        (
            &[
                (bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL, "10.001"),
                (bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, "90.00"),
            ],
            Err(vec![ProblemKind::TooManyDecimals]),
        ),
    ];
    for (texts, expected) in table {
        assert_eq!(
            settled(set(least(), texts), bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL),
            expected,
            "{texts:?}"
        );
    }
}

/// The same table for the paid amount: the least draft totals 119.00 with
/// VAT.
#[test]
fn the_paid_amount_takes_its_sign_from_the_amount_due() {
    let table: [(&[(u16, &str)], Settled); 8] = [
        (
            &[
                (bt::PAID_AMOUNT, "19.00"),
                (bt::AMOUNT_DUE_FOR_PAYMENT, "100.00"),
            ],
            Ok((amount("19"), Vec::new())),
        ),
        (
            &[
                (bt::PAID_AMOUNT, "-19.00"),
                (bt::AMOUNT_DUE_FOR_PAYMENT, "100.00"),
            ],
            Ok((amount("19"), by_totals("-19.00"))),
        ),
        // The rounding amount belongs to the sum.
        (
            &[
                (bt::PAID_AMOUNT, "-18.99"),
                (bt::ROUNDING_AMOUNT, "-0.01"),
                (bt::AMOUNT_DUE_FOR_PAYMENT, "100.00"),
            ],
            Ok((amount("18.99"), by_totals("-18.99"))),
        ),
        (
            &[
                (bt::PAID_AMOUNT, "-18.99"),
                (bt::AMOUNT_DUE_FOR_PAYMENT, "100.00"),
            ],
            Err(vec![ProblemKind::TotalsDoNotAddUp]),
        ),
        (
            &[(bt::PAID_AMOUNT, "19.00")],
            Err(vec![ProblemKind::TotalsDoNotAddUp]),
        ),
        (&[(bt::PAID_AMOUNT, "0")], Ok((amount("0"), Vec::new()))),
        // Without a paid amount, or with zero for it, an amount due that
        // does not add up is left to the rules.
        (
            &[
                (bt::PAID_AMOUNT, "0"),
                (bt::AMOUNT_DUE_FOR_PAYMENT, "100.00"),
            ],
            Ok((amount("0"), Vec::new())),
        ),
        (
            &[(bt::AMOUNT_DUE_FOR_PAYMENT, "100.00")],
            Ok((None, Vec::new())),
        ),
    ];
    for (texts, expected) in table {
        assert_eq!(
            settled(set(least(), texts), bt::PAID_AMOUNT),
            expected,
            "{texts:?}"
        );
    }
}

/// Totals that add up with neither sign are refused together: every total
/// of the sum the draft holds is named, because nothing says which of them
/// is not what the page prints.
#[test]
fn totals_that_do_not_add_up_are_named_together() {
    let refused = |terms: &[u16]| -> Vec<(Subject, Vec<Occurrence>, ProblemKind)> {
        terms
            .iter()
            .map(|term| term_problem(*term, &[], ProblemKind::TotalsDoNotAddUp))
            .collect()
    };

    // The least draft holds no sum of charges and no rounding amount.
    assert_eq!(
        problems(set(
            least(),
            &[(bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL, "10.00")]
        )),
        refused(&[
            bt::SUM_OF_INVOICE_LINE_NET_AMOUNT,
            bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL,
            bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT,
        ])
    );
    assert_eq!(
        problems(set(
            least(),
            &[(bt::PAID_AMOUNT, "19.00"), (bt::ROUNDING_AMOUNT, "0.01"),]
        )),
        refused(&[
            bt::INVOICE_TOTAL_AMOUNT_WITH_VAT,
            bt::PAID_AMOUNT,
            bt::ROUNDING_AMOUNT,
            bt::AMOUNT_DUE_FOR_PAYMENT,
        ])
    );
}

/// The table of a draft made from an e-invoice, row by row: no value is
/// stated with another sign than the e-invoice has it.
#[test]
fn no_sign_of_an_e_invoice_is_reversed() {
    let made = |entries: Vec<Entry>| match convert_invoice(entries) {
        Ok(conversion) => {
            assert!(conversion.adjustments.is_empty());
            conversion.invoice
        }
        Err(problems) => unreachable!("refused: {problems:?}"),
    };
    let credited = made(credit_note("381", "-"));
    assert_eq!(Some(credited.totals.total_with_vat), amount("-15"));

    let allowed = |sum: &str, without_vat: &str| {
        set(
            least(),
            &[
                (bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL, sum),
                (bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, without_vat),
            ],
        )
    };
    let refused: Vec<_> = [
        bt::SUM_OF_INVOICE_LINE_NET_AMOUNT,
        bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL,
        bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT,
    ]
    .iter()
    .map(|term| term_problem(*term, &[], ProblemKind::TotalsDoNotAddUp))
    .collect();
    // Of a page the same is taken with the other sign.
    assert!(convert(allowed("-10.00", "90.00")).is_ok());
    let kinds = convert_invoice(allowed("-10.00", "90.00"))
        .err()
        .unwrap_or_default();
    let named: Vec<_> = kinds
        .into_iter()
        .map(|problem| (problem.subject, problem.within, problem.kind))
        .collect();
    assert_eq!(named, refused);
    let kept = made(allowed("10.00", "90.00"));
    assert_eq!(kept.totals.allowance_total, amount("10"));

    let turned = replaced(bt::INVOICED_QUANTITY, "-2");
    assert!(convert(turned.clone()).is_err());
    let quantity = made(turned).lines.first().quantity;
    assert_eq!(quantity, Quantity(decimal("-2")));
}

/// On a credit note printed with negative amounts every sign is reversed,
/// and what the totals say about the sum of allowances comes on top: printed
/// the other way round than the totals, it stays as it is printed.
#[test]
fn a_sign_settled_by_the_totals_meets_the_signs_of_a_credit_note() {
    let printed_negative = |allowances: &str| {
        set(
            credit_note("381", "-"),
            &[
                (bt::SUM_OF_INVOICE_LINE_NET_AMOUNT, "-20.00"),
                (bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL, allowances),
            ],
        )
    };

    // -15.00 = -20.00 - (-5.00): the page takes its negative sum off.
    assert_eq!(
        settled(
            printed_negative("-5.00"),
            bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL
        ),
        Ok((
            amount("5"),
            vec![("-5.00".to_owned(), AdjustmentReason::CreditNoteSign)]
        ))
    );
    // -15.00 = -20.00 + 5.00: the two reversals undo each other.
    assert_eq!(
        settled(
            printed_negative("5.00"),
            bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL
        ),
        Ok((amount("5"), Vec::new()))
    );
    assert_eq!(
        settled(
            printed_negative("4.00"),
            bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL
        ),
        Err(vec![ProblemKind::TotalsDoNotAddUp])
    );
}

/// The least draft with allowances of the amounts given, a sum of allowances
/// and the total without VAT that goes with 10.00 taken off.
fn with_allowances(amounts: &[&str], sum: &str) -> Vec<Entry> {
    let mut entries = set(
        least(),
        &[
            (bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL, sum),
            (bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, "90.00"),
        ],
    );
    for (index, amount) in amounts.iter().enumerate() {
        let within = [at(bg::ALLOWANCE, index)];
        entries.extend([
            entry(bt::DOCUMENT_LEVEL_ALLOWANCE_AMOUNT, &within, amount),
            entry(bt::DOCUMENT_LEVEL_ALLOWANCE_VAT_CATEGORY_CODE, &within, "S"),
        ]);
    }
    entries
}

/// The amounts of the allowances an invoice states, and the texts of those
/// whose sign was settled by the totals.
fn allowance_amounts(entries: Vec<Entry>) -> (Vec<Decimal>, Vec<String>) {
    let Ok(conversion) = convert(entries) else {
        unreachable!("refused")
    };
    let amounts = conversion
        .invoice
        .allowances
        .iter()
        .map(|allowance| allowance.amount.value())
        .collect();
    let reversed = conversion
        .adjustments
        .into_iter()
        .filter(|adjustment| {
            adjustment.term == bt::DOCUMENT_LEVEL_ALLOWANCE_AMOUNT
                && adjustment.reason == AdjustmentReason::SignByTotals
        })
        .map(|adjustment| adjustment.written)
        .collect();
    (amounts, reversed)
}

/// The rows of the table of the single allowances, which follow their sum.
#[test]
fn the_allowances_take_their_sign_from_their_sum() {
    let texts = |written: &[&str]| -> Vec<String> {
        written.iter().map(|text| (*text).to_owned()).collect()
    };
    // A page that prints the sum and each allowance with a minus.
    assert_eq!(
        allowance_amounts(with_allowances(&["-10.00"], "-10.00")),
        (vec![decimal("10")], texts(&["-10.00"]))
    );
    assert_eq!(
        allowance_amounts(with_allowances(&["-4.00", "-6.00"], "-10.00")),
        (vec![decimal("4"), decimal("6")], texts(&["-4.00", "-6.00"]))
    );
    // Only the sum, or only the allowance, is printed with a minus.
    assert_eq!(
        allowance_amounts(with_allowances(&["10.00"], "-10.00")),
        (vec![decimal("10")], texts(&[]))
    );
    assert_eq!(
        allowance_amounts(with_allowances(&["-10.00"], "10.00")),
        (vec![decimal("10")], texts(&["-10.00"]))
    );
    // Allowances that give their sum with neither sign are left to the rule.
    assert_eq!(
        allowance_amounts(with_allowances(&["-4.00"], "-10.00")),
        (vec![decimal("-4")], texts(&[]))
    );
    // Without a sum there is nothing to hold them against.
    let no_sum: Vec<Entry> = with_allowances(&["-10.00"], "0")
        .into_iter()
        .filter(|entry| entry.term != bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL)
        .collect();
    assert_eq!(
        allowance_amounts(set(
            no_sum,
            &[(bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, "100.00")]
        )),
        (vec![decimal("-10")], texts(&[]))
    );
    // The amount an allowance is taken of goes with it.
    let mut with_base = with_allowances(&["-10.00"], "-10.00");
    with_base.push(entry(
        bt::DOCUMENT_LEVEL_ALLOWANCE_BASE_AMOUNT,
        &[at(bg::ALLOWANCE, 0)],
        "-100.00",
    ));
    assert_eq!(invoice(with_base).allowances[0].base_amount, amount("100"));
}

/// The entries given, with the text of a term of the first line set.
fn set_in_first_line(mut entries: Vec<Entry>, term: u16, text: &str) -> Vec<Entry> {
    let line = [at(bg::LINE, 0)];
    entries.retain(|entry| !(entry.term == term && entry.within == line));
    entries.push(entry(term, &line, text));
    entries
}

/// Every row of the table of the quantity a price is for.
#[test]
fn the_quantity_a_price_is_for_follows_its_table() {
    let line = [at(bg::LINE, 0)];
    let refused = [
        ("0", ProblemKind::BaseQuantityNotPositive),
        ("-0", ProblemKind::BaseQuantityNotPositive),
        ("0.00", ProblemKind::BaseQuantityNotPositive),
        ("-1", ProblemKind::BaseQuantityNotPositive),
        ("-0.5", ProblemKind::BaseQuantityNotPositive),
        ("one", ProblemKind::NotANumber),
        (" ", ProblemKind::Blank),
    ];
    for (text, kind) in refused {
        assert_eq!(
            problems(set_in_first_line(
                least(),
                bt::ITEM_PRICE_BASE_QUANTITY,
                text
            )),
            [term_problem(bt::ITEM_PRICE_BASE_QUANTITY, &line, kind)],
            "{text:?}"
        );
    }
    assert_eq!(
        problems(with(vec![
            entry(bt::ITEM_PRICE_BASE_QUANTITY, &line, "1").formed_after(scheme("0088", None))
        ])),
        [term_problem(
            bt::ITEM_PRICE_BASE_QUANTITY,
            &line,
            ProblemKind::SchemeNotAllowed
        )]
    );
    // The least draft invoices two units at 50 for 100.00; a price of 5000
    // for a hundred units makes the same.
    let per_hundred = set_in_first_line(
        set_in_first_line(least(), bt::ITEM_NET_PRICE, "5000"),
        bt::ITEM_PRICE_BASE_QUANTITY,
        "100",
    );
    assert_eq!(
        invoice(per_hundred).lines.first().price.base_quantity,
        Some(Quantity(decimal("100")))
    );
    assert_eq!(invoice(least()).lines.first().price.base_quantity, None);
}

/// A line whose quantity and price make its net amount with the other sign
/// is refused, with the quantity and the net amount named.
#[test]
fn a_line_that_makes_its_net_amount_with_the_other_sign_is_refused() {
    let line = [at(bg::LINE, 0)];
    let disagree = [
        term_problem(bt::INVOICED_QUANTITY, &line, ProblemKind::LineSignsDisagree),
        term_problem(
            bt::INVOICE_LINE_NET_AMOUNT,
            &line,
            ProblemKind::LineSignsDisagree,
        ),
    ];

    // Two units at 50 for 100.00, with the sign of one of the two changed.
    assert_eq!(
        problems(set_in_first_line(least(), bt::INVOICED_QUANTITY, "-2")),
        disagree
    );
    assert_eq!(
        problems(set_in_first_line(
            least(),
            bt::INVOICE_LINE_NET_AMOUNT,
            "-100.00"
        )),
        disagree
    );
    // Both changed, the line adds up again.
    assert!(
        convert(set_in_first_line(
            set_in_first_line(least(), bt::INVOICED_QUANTITY, "-2"),
            bt::INVOICE_LINE_NET_AMOUNT,
            "-100.00"
        ))
        .is_ok()
    );
    // A credit note line printed as two units at -10.00 for -20.00, whose
    // price alone was set right: its signs are reversed with the credit note,
    // and the quantity then says the opposite of the net amount.
    assert_eq!(
        problems(set_in_first_line(
            credit_note("381", "-"),
            bt::INVOICED_QUANTITY,
            "2"
        )),
        disagree
    );
    // Another amount than the net amount is left to the rules of the profile.
    assert!(convert(set_in_first_line(least(), bt::ITEM_NET_PRICE, "49")).is_ok());
    assert!(
        convert(set_in_first_line(
            set_in_first_line(least(), bt::INVOICED_QUANTITY, "-2"),
            bt::ITEM_NET_PRICE,
            "49"
        ))
        .is_ok()
    );
    // A rounded price: three units at 0.33 are printed as 1.00, and the
    // sign of the quantity alone says the opposite.
    let rounded = |quantity: &str| {
        let mut entries = least();
        for (term, text) in [
            (bt::INVOICED_QUANTITY, quantity),
            (bt::ITEM_NET_PRICE, "0.33"),
            (bt::INVOICE_LINE_NET_AMOUNT, "1.00"),
        ] {
            entries = set_in_first_line(entries, term, text);
        }
        entries
    };
    assert!(convert(rounded("3")).is_ok());
    assert_eq!(problems(rounded("-3")), disagree);
    // Numbers too large to be multiplied are held against nothing.
    assert!(
        convert(set_in_first_line(
            set_in_first_line(least(), bt::INVOICED_QUANTITY, "10000000000000000"),
            bt::ITEM_NET_PRICE,
            "10000000000000000"
        ))
        .is_ok()
    );
    // What else is wrong with the line is named in the same run.
    let mut both = problems(set_in_first_line(
        set_in_first_line(least(), bt::INVOICED_QUANTITY, "-2"),
        bt::INVOICED_ITEM_VAT_CATEGORY_CODE,
        "Q",
    ));
    both.sort_by_key(|(subject, _, _)| match subject {
        Subject::Term(term) | Subject::Group(term) => *term,
    });
    assert_eq!(
        both,
        [
            disagree[0].clone(),
            disagree[1].clone(),
            term_problem(
                bt::INVOICED_ITEM_VAT_CATEGORY_CODE,
                &line,
                ProblemKind::UnknownCode
            ),
        ]
    );
    // A line whose amount cannot be reckoned is not held against it.
    assert_eq!(
        problems(set_in_first_line(
            set_in_first_line(least(), bt::INVOICED_QUANTITY, "-2"),
            bt::ITEM_PRICE_BASE_QUANTITY,
            "0"
        )),
        [term_problem(
            bt::ITEM_PRICE_BASE_QUANTITY,
            &line,
            ProblemKind::BaseQuantityNotPositive
        )]
    );
}

/// An amount so large that two of it are beyond what a number holds.
const HUGE: &str = "70000000000000000000000000000";

/// A draft may hold any number. Totals too large to be reckoned with settle
/// no sign: the values stay as they are written, and nothing breaks.
#[test]
fn totals_too_large_to_be_reckoned_with_settle_no_sign() {
    // The sum of the lines and the charges.
    assert_eq!(
        settled(
            set(
                least(),
                &[
                    (bt::SUM_OF_INVOICE_LINE_NET_AMOUNT, HUGE),
                    (bt::SUM_OF_CHARGES_ON_DOCUMENT_LEVEL, HUGE),
                    (bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL, "-10.00"),
                ]
            ),
            bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL
        ),
        Ok((amount("-10"), Vec::new()))
    );
    // The sum of the lines plus the allowances, and less them.
    for lines in [HUGE, "-70000000000000000000000000000"] {
        assert_eq!(
            settled(
                set(
                    least(),
                    &[
                        (bt::SUM_OF_INVOICE_LINE_NET_AMOUNT, lines),
                        (bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL, HUGE),
                    ]
                ),
                bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL
            ),
            Ok((amount(HUGE), Vec::new())),
            "{lines}"
        );
    }
    // The total with VAT and the rounding amount.
    assert_eq!(
        settled(
            set(
                least(),
                &[
                    (bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, HUGE),
                    (bt::ROUNDING_AMOUNT, HUGE),
                    (bt::PAID_AMOUNT, "-19.00"),
                ]
            ),
            bt::PAID_AMOUNT
        ),
        Ok((amount("-19"), Vec::new()))
    );
    // The total with VAT plus what is paid.
    assert_eq!(
        settled(
            set(
                least(),
                &[
                    (bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, HUGE),
                    (bt::PAID_AMOUNT, HUGE),
                ]
            ),
            bt::PAID_AMOUNT
        ),
        Ok((amount(HUGE), Vec::new()))
    );
    // The single allowances, whose sum no number holds.
    assert_eq!(
        allowance_amounts(with_allowances(&[HUGE, HUGE], "10.00")),
        (vec![decimal(HUGE), decimal(HUGE)], Vec::new())
    );
}

/// A draft that holds every business term at a place it can stand, with its
/// example where the model has one: every place the conversion reads a term
/// runs, so that a term read in another form than its own fails here.
fn every_term(text_of: impl Fn(u16) -> String) -> Vec<Entry> {
    TERMS
        .iter()
        .map(|term| {
            let within: Vec<Occurrence> = doc2einvoice_model::repeatable_groups(term.group)
                .into_iter()
                .map(|group| at(group, 0))
                .collect();
            entry(term.number, &within, &text_of(term.number))
        })
        .collect()
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "the form of a reading is checked only with debug assertions"
)]
fn every_term_is_read_in_its_form() {
    let example = |number| {
        doc2einvoice_model::example_of(number)
            .unwrap_or("1")
            .to_owned()
    };
    // All terms in one draft, and each term alone in a draft of its own:
    // some terms are read only beside others, some only without them.
    let _ = convert(every_term(example));
    for term in &TERMS {
        let alone: Vec<Entry> = every_term(example)
            .into_iter()
            .filter(|entry| entry.term == term.number)
            .collect();
        let _ = convert(alone);
    }
}

/// What a single value can be refused for, whatever the other values say.
const VALUE_PROBLEMS: [ProblemKind; 14] = [
    ProblemKind::Blank,
    ProblemKind::ForbiddenCharacter,
    ProblemKind::NotADate,
    ProblemKind::NotANumber,
    ProblemKind::TooManyDecimals,
    ProblemKind::NegativePrice,
    ProblemKind::BaseQuantityNotPositive,
    ProblemKind::UnknownCode,
    ProblemKind::SchemeMissing,
    ProblemKind::SchemeNotAllowed,
    ProblemKind::SchemeBlank,
    ProblemKind::SchemeVersionNotAllowed,
    ProblemKind::GivenByProfile,
    ProblemKind::NotSupported,
];

/// The form of every term judges a value as the conversion does: for each
/// term alone in a draft, with a text of several kinds and beside a scheme or
/// none, the form refuses a value for the problem the conversion notes at
/// it, and takes it where the conversion notes none of its own.
#[test]
fn the_form_of_every_term_judges_a_value_as_the_conversion() {
    let texts = [
        "1",
        "2026-11-21",
        "EUR",
        "DE",
        "S",
        "?",
        "-1",
        "0",
        "1.234",
        "12.5",
    ];
    let schemes = [
        None,
        Some(scheme("0088", None)),
        Some(scheme(" ", None)),
        Some(scheme("X", Some("1"))),
    ];
    for term in &TERMS {
        let within: Vec<Occurrence> = doc2einvoice_model::repeatable_groups(term.group)
            .into_iter()
            .map(|group| at(group, 0))
            .collect();
        let examples = doc2einvoice_model::example_of(term.number).into_iter();
        for text in texts.into_iter().chain(examples) {
            for given_scheme in &schemes {
                let mut given = entry(term.number, &within, text);
                given.scheme.clone_from(given_scheme);
                let noted = convert(vec![given.clone()]).err().and_then(|problems| {
                    problems
                        .into_iter()
                        .filter(|problem| problem.subject == Subject::Term(term.number))
                        .map(|problem| problem.kind)
                        .find(|kind| VALUE_PROBLEMS.contains(kind))
                });
                assert_eq!(
                    term.form.check(&given).err(),
                    noted,
                    "{} {text:?} {:?}",
                    term.id(),
                    given.scheme
                );
            }
        }
    }
}

/// What `check_value` says of a text, beside a scheme or none, for a term.
fn checked(number: u16, text: &str, given: Option<Scheme>) -> Option<ProblemKind> {
    let Some(term) = doc2einvoice_model::term_by_number(number) else {
        unreachable!("BT-{number} is a term")
    };
    let entry = Entry {
        scheme: given,
        ..Entry::new(number, text, Origin::User)
    };
    doc2einvoice_model::check_value(term, &entry).err()
}

/// A character no e-invoice can hold is named at its value, in the text and
/// in the scheme, and no invoice is made.
#[test]
fn a_character_no_invoice_can_hold_is_named_at_its_value() {
    assert_eq!(
        problems(replaced(bt::BUYER_NAME, "Sample\u{0}Buyer")),
        [term_problem(
            bt::BUYER_NAME,
            &[],
            ProblemKind::ForbiddenCharacter
        )]
    );
    let mut identifier = entry(bt::BUYER_ELECTRONIC_ADDRESS, &[], "buyer@example.com");
    identifier.scheme = Some(scheme("E\u{FFFF}M", None));
    assert_eq!(
        problems(with(vec![identifier])),
        [term_problem(
            bt::BUYER_ELECTRONIC_ADDRESS,
            &[],
            ProblemKind::ForbiddenCharacter
        )]
    );
}

// The table of `check_value`, row by row: what the profile gives, and blank.
#[test]
fn a_value_the_profile_gives_or_of_spaces_is_refused() {
    let process = "urn:fdc:peppol.eu:2017:poacc:billing:01:1.0";
    let rows = [
        (bt::INVOICE_NOTE, "   ", Some(ProblemKind::Blank)),
        (
            bt::INVOICE_NOTE,
            "Thank\u{1}you",
            Some(ProblemKind::ForbiddenCharacter),
        ),
        (bt::INVOICE_NOTE, "Thank\tyou\n", None),
        (
            bt::SPECIFICATION_IDENTIFIER,
            "urn:x",
            Some(ProblemKind::GivenByProfile),
        ),
        (bt::BUSINESS_PROCESS_TYPE, process, None),
        (
            bt::ATTACHED_DOCUMENT,
            "file",
            Some(ProblemKind::NotSupported),
        ),
    ];
    for (number, text, expected) in rows {
        assert_eq!(
            checked(number, text, None),
            expected,
            "BT-{number} {text:?}"
        );
    }
}

// The table of `check_value`, row by row: days, numbers and codes.
#[test]
fn a_day_a_number_and_a_code_are_checked_as_the_conversion_reads_them() {
    let rows = [
        (bt::INVOICE_ISSUE_DATE, "2026-11-21", None),
        (
            bt::INVOICE_ISSUE_DATE,
            "21.11.2026",
            Some(ProblemKind::NotADate),
        ),
        (
            bt::INVOICE_ISSUE_DATE,
            "2026-02-30",
            Some(ProblemKind::NotADate),
        ),
        (bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, "100", None),
        (bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, "-100", None),
        (bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, "100.50", None),
        (
            bt::INVOICE_TOTAL_AMOUNT_WITH_VAT,
            "1,50",
            Some(ProblemKind::NotANumber),
        ),
        (
            bt::INVOICE_TOTAL_AMOUNT_WITH_VAT,
            "abc",
            Some(ProblemKind::NotANumber),
        ),
        (
            bt::INVOICE_TOTAL_AMOUNT_WITH_VAT,
            "1.234",
            Some(ProblemKind::TooManyDecimals),
        ),
        (bt::INVOICED_QUANTITY, "-2", None),
        (bt::INVOICED_QUANTITY, "2.5", None),
        (bt::ITEM_NET_PRICE, "0", None),
        (bt::ITEM_NET_PRICE, "-0", None),
        (bt::ITEM_NET_PRICE, "12.5", None),
        (bt::ITEM_NET_PRICE, "-1", Some(ProblemKind::NegativePrice)),
        (
            bt::ITEM_PRICE_BASE_QUANTITY,
            "0",
            Some(ProblemKind::BaseQuantityNotPositive),
        ),
        (
            bt::ITEM_PRICE_BASE_QUANTITY,
            "-1",
            Some(ProblemKind::BaseQuantityNotPositive),
        ),
        (bt::VAT_CATEGORY_RATE, "19", None),
        (bt::VAT_CATEGORY_RATE, "7.5", None),
        (bt::INVOICE_CURRENCY_CODE, "EUR", None),
        (bt::SELLER_COUNTRY_CODE, "DE", None),
        (bt::VAT_CATEGORY_CODE, "S", None),
        (
            bt::INVOICE_CURRENCY_CODE,
            "EURO",
            Some(ProblemKind::UnknownCode),
        ),
        (
            bt::SELLER_COUNTRY_CODE,
            "Deutschland",
            Some(ProblemKind::UnknownCode),
        ),
        (bt::VAT_CATEGORY_CODE, "X", Some(ProblemKind::UnknownCode)),
        (bt::INVOICE_TYPE_CODE, "999", None),
        (bt::PAYMENT_MEANS_TYPE_CODE, "58", None),
        (bt::PAYMENT_MEANS_TYPE_CODE, " 58 ", None),
        (
            bt::PAYMENT_MEANS_TYPE_CODE,
            "999",
            Some(ProblemKind::UnknownCode),
        ),
        (
            bt::PAYMENT_MEANS_TYPE_CODE,
            "5 8",
            Some(ProblemKind::UnknownCode),
        ),
        (bt::VAT_EXEMPTION_REASON_CODE, "vatex-eu-ae", None),
        (
            bt::DOCUMENT_LEVEL_CHARGE_REASON_CODE,
            "fc",
            Some(ProblemKind::UnknownCode),
        ),
        (bt::VALUE_ADDED_TAX_POINT_DATE_CODE, "3", None),
        (
            bt::VALUE_ADDED_TAX_POINT_DATE_CODE,
            "29",
            Some(ProblemKind::UnknownCode),
        ),
    ];
    for (number, text, expected) in rows {
        assert_eq!(
            checked(number, text, None),
            expected,
            "BT-{number} {text:?}"
        );
    }
}

// The table of `check_value`, row by row: identifiers and their schemes.
#[test]
fn an_identifier_is_checked_with_its_scheme() {
    let rows = [
        (
            bt::INVOICE_NUMBER,
            Some(scheme("0088", None)),
            Some(ProblemKind::SchemeNotAllowed),
        ),
        (
            bt::SELLER_ELECTRONIC_ADDRESS,
            None,
            Some(ProblemKind::SchemeMissing),
        ),
        (
            bt::SELLER_ELECTRONIC_ADDRESS,
            Some(scheme("EM", Some("1"))),
            Some(ProblemKind::SchemeVersionNotAllowed),
        ),
        (
            bt::SELLER_IDENTIFIER,
            Some(scheme(" ", None)),
            Some(ProblemKind::SchemeBlank),
        ),
        (
            bt::ITEM_CLASSIFICATION_IDENTIFIER,
            Some(scheme("STI", None)),
            None,
        ),
        (
            bt::ITEM_CLASSIFICATION_IDENTIFIER,
            None,
            Some(ProblemKind::SchemeMissing),
        ),
    ];
    for (number, given, expected) in rows {
        assert_eq!(
            checked(number, "12345678", given.clone()),
            expected,
            "BT-{number} {given:?}"
        );
    }
}

/// The table of `amount_value`, row by row.
#[test]
fn an_amount_is_read_as_the_conversion_reads_it() {
    let rows = [
        ("100", Some(Decimal::from(100))),
        ("100.0", Some(Decimal::from(100))),
        ("100.00", Some(Decimal::from(100))),
        ("-100", Some(Decimal::from(-100))),
        (" 100 ", None),
        ("1,50", None),
        ("abc", None),
        ("", None),
        ("1.234", None),
    ];
    for (text, expected) in rows {
        assert_eq!(doc2einvoice_model::amount_value(text), expected, "{text:?}");
    }
}
