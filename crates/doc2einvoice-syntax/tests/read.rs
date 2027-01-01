// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading an e-invoice into a draft.
//!
//! An invoice written, read and made into an invoice again is the same
//! invoice. Of every document of the conformance corpus each value is in the
//! draft or named as untaken, told by another parser; and where its draft
//! becomes an invoice, that one written and read again gives the same draft.

#[path = "../../doc2einvoice-validation/tests/support/mod.rs"]
mod corpus;
mod support;

use std::collections::{BTreeMap, BTreeSet};

use doc2einvoice_model::{
    Code, Draft, DraftSource, Invoice, InvoiceProfile, Origin, bt, invoice_from_draft,
};
use doc2einvoice_syntax::{
    Gap, InvoiceDocument, ReadError, ReadInvoice, Syntax, UblDocument, Untaken, WriteError,
    read_invoice, write_cii, write_ubl,
};
use doc2einvoice_validation::{MAX_NESTING_DEPTH, Profile, Validator, XmlLines};
use rust_decimal::Decimal;
use support::{
    CREDIT_NOTE, DISCOUNT, EN16931, NamedPayment, Payment, complete, exempt, minimal,
    named_invoice, named_with_vat_point_code, paid_by_card, with_vat_point_code,
};

const ORIGIN: Origin = Origin::Invoice;

fn read(xml: &str) -> ReadInvoice {
    read_invoice(xml, ORIGIN).unwrap_or_else(|error| unreachable!("{error}\n{xml}"))
}

fn write(invoice: &Invoice, document: InvoiceDocument) -> Result<String, WriteError> {
    let written = match document {
        InvoiceDocument::Ubl(document) => write_ubl(invoice, document),
        InvoiceDocument::Cii => write_cii(invoice),
    }?;
    Ok(String::from_utf8(written).unwrap_or_else(|error| unreachable!("{error}")))
}

/// The invoice of what was read, for the specification it names; none where
/// its draft is none yet, or where a sign was turned to make it one.
#[expect(clippy::disallowed_methods, reason = "a test of the reading itself")]
fn made(read: &ReadInvoice) -> Option<Invoice> {
    let profile = InvoiceProfile {
        specification: read.specification.as_deref().unwrap_or(EN16931),
        business_process: None,
    };
    invoice_from_draft(&read.draft, DraftSource::Invoice, &profile)
        .ok()
        .filter(|made| made.adjustments.is_empty())
        .map(|made| made.invoice)
}

const DOCUMENTS: [InvoiceDocument; 3] = [
    InvoiceDocument::Ubl(UblDocument::Invoice),
    InvoiceDocument::Ubl(UblDocument::CreditNote),
    InvoiceDocument::Cii,
];

/// What a draft does not hold of an invoice: its attached files.
fn without_files(mut invoice: Invoice) -> Invoice {
    for document in &mut invoice.supporting_documents {
        document.attachment = None;
    }
    invoice
}

#[test]
fn an_invoice_written_and_read_is_the_same_invoice() {
    let invoices = vec![
        minimal(),
        complete(Payment::CreditTransfer, EN16931),
        complete(Payment::DirectDebit, EN16931),
        with_vat_point_code(EN16931),
        paid_by_card(EN16931),
        exempt(),
    ];
    let mut compared = 0;
    for invoice in invoices {
        for document in DOCUMENTS {
            let Ok(xml) = write(&invoice, document) else {
                continue;
            };
            let read = read(&xml);
            assert_eq!(read.document, document);
            let files = invoice
                .supporting_documents
                .iter()
                .filter(|document| document.attachment.is_some())
                .count();
            // Each by its name and its kind.
            assert_eq!(read.untaken.len(), 2 * files, "{:?}", read.untaken);
            assert_eq!(
                made(&read),
                Some(without_files(invoice.clone())),
                "{document:?}\n{xml}"
            );
            compared += 1;
        }
    }
    // UBL has no place for a payment by card.
    assert_eq!(compared, 6 * DOCUMENTS.len() - 2);
}

/// Every term, each with a value that names it: none is read as another.
#[test]
fn every_term_is_read_as_itself() {
    let invoices = [
        named_invoice(NamedPayment::CreditTransfer),
        named_invoice(NamedPayment::DirectDebit),
        named_invoice(NamedPayment::Card),
        named_with_vat_point_code(),
    ];
    for document in DOCUMENTS {
        let mut terms = BTreeSet::new();
        for invoice in &invoices {
            let Ok(xml) = write(invoice, document) else {
                continue;
            };
            let read = read(&xml);
            terms.extend(read.draft.entries.iter().map(|entry| entry.term));
        }
        let missing: Vec<u16> = doc2einvoice_model::TERMS
            .iter()
            .map(|term| term.number)
            .filter(|term| !terms.contains(term))
            .collect();
        // The specification and an attached file are never in a draft, a card
        // never in UBL.
        let expected: &[u16] = match document.syntax() {
            Syntax::Ubl => &[24, 87, 88, 125],
            Syntax::Cii => &[24, 125],
        };
        assert_eq!(missing, expected, "{document:?}");
    }
}

/// An entry as it is compared: a number without the zeros at its end, an
/// account without spaces, the reason of an exemption in the capital letters
/// its list writes it in and an invoice states it by. The currency of the
/// invoice again as that of its accounting is not written, and left out.
type Compared = (u16, Vec<(u16, usize)>, String, Option<String>);

fn compared(draft: &Draft) -> Vec<Compared> {
    let currency = |term| draft.values_of(term).next().map(|entry| &entry.text);
    let same_currency =
        currency(bt::INVOICE_CURRENCY_CODE) == currency(bt::VAT_ACCOUNTING_CURRENCY_CODE);
    let mut entries: Vec<Compared> = draft
        .entries
        .iter()
        .filter(|entry| !(same_currency && entry.term == bt::VAT_ACCOUNTING_CURRENCY_CODE))
        .map(|entry| {
            let text = Decimal::from_str_exact(&entry.text).map_or_else(
                |_| entry.text.replace(' ', ""),
                |number| number.normalize().to_string(),
            );
            let text = if entry.term == bt::VAT_EXEMPTION_REASON_CODE {
                text.to_uppercase()
            } else {
                text
            };
            let within = entry
                .within
                .iter()
                .map(|occurrence| (occurrence.group, occurrence.index))
                .collect();
            let scheme = entry.scheme.as_ref().map(|scheme| format!("{scheme:?}"));
            (entry.term, within, text, scheme)
        })
        .collect();
    entries.sort();
    entries
}

/// The values of a document with their places, told by another parser.
fn values(xml: &str) -> BTreeMap<String, String> {
    let document = roxmltree::Document::parse(xml).unwrap_or_else(|e| unreachable!("{e}"));
    let mut values = BTreeMap::new();
    for element in document.descendants().filter(roxmltree::Node::is_element) {
        let mut steps: Vec<String> = element
            .ancestors()
            .filter(roxmltree::Node::is_element)
            .map(|step| {
                let position = step
                    .prev_siblings()
                    .filter(|other| other.is_element() && other.tag_name() == step.tag_name())
                    .count();
                format!("{}[{position}]", step.tag_name().name())
            })
            .collect();
        steps.reverse();
        let place = format!("/{}", steps.join("/"));
        for attribute in element.attributes() {
            if attribute.namespace().is_none() && !attribute.value().trim().is_empty() {
                values.insert(
                    format!("{place}/@{}", attribute.name()),
                    attribute.value().trim().to_owned(),
                );
            }
        }
        let text: String = element
            .children()
            .filter(roxmltree::Node::is_text)
            .filter_map(|text| text.text())
            .collect();
        if !text.trim().is_empty() {
            values.insert(place, text.trim().to_owned());
        }
    }
    values
}

/// A value as it is counted: a number without the zeros at its end, a day by
/// its digits.
fn counted(value: &str) -> String {
    let day: Vec<&str> = value.get(..10).unwrap_or_default().split('-').collect();
    if let [year, month, day] = day[..]
        && [year.len(), month.len(), day.len()] == [4, 2, 2]
    {
        return format!("{year}{month}{day}");
    }
    Decimal::from_str_exact(value.trim_start_matches('+')).map_or_else(
        |_| value.to_owned(),
        |number| number.normalize().to_string(),
    )
}

/// The words the syntaxes fix, by the end of the place they stand at.
const FIXED: [(&str, &[&str]); 11] = [
    ("/TaxScheme/ID", &["VAT", "FC"]),
    ("TradeTax/TypeCode", &["VAT"]),
    ("/ChargeIndicator", &["true", "false", "1", "0"]),
    ("/ChargeIndicator/Indicator", &["true", "false", "1", "0"]),
    ("DocumentReference/DocumentTypeCode", &["130", "50"]),
    (
        "/AdditionalReferencedDocument/TypeCode",
        &["130", "50", "916"],
    ),
    ("/PartyIdentification/ID/@schemeID", &["SEPA"]),
    (
        "/SpecifiedTaxRegistration/ID/@schemeID",
        &["VA", "VAT", "FC"],
    ),
    ("/SpecifiedProcuringProject/Name", &["Project reference"]),
    ("/DateTimeString/@format", &["102"]),
    ("/DateString/@format", &["102"]),
];

/// Where a syntax states a value of the invoice more than once: with each
/// payment, each rate of the VAT, and both prices.
const REPEATED: [&str; 4] = [
    "PaymentMeans/",
    "/ApplicableTradeTax/TaxPointDate/",
    "/ApplicableTradeTax/DueDateTypeCode",
    "TradePrice/BasisQuantity",
];

/// A place by its names alone.
fn names_of(place: &str) -> String {
    place
        .split('[')
        .map(|part| part.split_once(']').map_or(part, |(_, after)| after))
        .collect()
}

/// The values a text states at a place, given by its names, as they are counted:
/// a note of UBL may state its subject too, and CII has codes of its own for the
/// VAT point.
fn stated(names: &str, value: &str) -> Vec<String> {
    let mut parts = vec![value];
    if names.ends_with("Invoice/Note") || names.ends_with("CreditNote/Note") {
        let coded = value
            .strip_prefix('#')
            .and_then(|rest| rest.split_once('#'))
            .filter(|(code, _)| code.chars().count() == 3);
        if let Some((code, text)) = coded {
            parts = vec![code, text.trim()];
        }
    }
    if names.ends_with("/DueDateTypeCode") {
        parts = parts
            .into_iter()
            .map(|code| match code {
                "5" => "3",
                "29" => "35",
                "72" => "432",
                other => other,
            })
            .collect();
    }
    parts
        .into_iter()
        .filter(|part| !part.is_empty())
        .map(counted)
        .collect()
}

/// Asserts that nothing of a document is lost without a word: each value is
/// named as untaken at its place, or is a word the syntax fixes there, or
/// stands in the draft, as often as in the document.
fn assert_accounted_for(name: &str, xml: &str, read: &ReadInvoice) {
    let values = values(xml);
    let mut taken: BTreeMap<String, usize> = BTreeMap::new();
    // The line break behind a discount is of the value; the values of the
    // document are counted without it.
    let mut take = |text: &str| *taken.entry(counted(text.trim())).or_default() += 1;
    read.specification.iter().for_each(|text| take(text));
    for entry in &read.draft.entries {
        take(&entry.text);
        if let Some(scheme) = &entry.scheme {
            take(&scheme.identifier);
            scheme.version.iter().for_each(|version| take(version));
        }
    }
    let untaken: BTreeMap<&str, &Untaken> = read
        .untaken
        .iter()
        .map(|untaken| (untaken.place.as_str(), untaken))
        .collect();
    assert_eq!(untaken.len(), read.untaken.len(), "{name}: a place twice");
    for untaken in &read.untaken {
        let value = values.get(&untaken.place);
        assert!(
            value.is_some_and(|value| *value == untaken.text || untaken.term.is_some()),
            "{name}: {untaken:?}"
        );
    }

    // The currencies of the invoice and of its accounting.
    let currency = |ends: &[&str]| {
        values
            .iter()
            .find(|(place, _)| ends.iter().any(|end| place.ends_with(end)))
            .map(|(_, value)| value.clone())
    };
    let of_invoice = currency(&["/DocumentCurrencyCode[1]", "/InvoiceCurrencyCode[1]"]);
    let of_accounting = currency(&["/TaxCurrencyCode[1]"]);

    let mut stated: BTreeMap<String, usize> = BTreeMap::new();
    for (place, value) in &values {
        let of_file = read.untaken.iter().any(|untaken| {
            untaken.term.is_some() && place.starts_with(&format!("{}/@", untaken.place))
        });
        if untaken.contains_key(place.as_str()) || of_file {
            continue;
        }
        let names = names_of(place);
        if names.ends_with("/@currencyID") {
            let of_total = names.ends_with("/TaxTotal/TaxAmount/@currencyID")
                || names.ends_with("/TaxTotalAmount/@currencyID");
            assert!(
                Some(value) == of_invoice.as_ref()
                    || (of_total && Some(value) == of_accounting.as_ref()),
                "{name}: {place} = {value}"
            );
            continue;
        }
        let fixed = FIXED.iter().any(|(end, words)| {
            names.ends_with(end) && words.iter().any(|word| word.eq_ignore_ascii_case(value))
        });
        if fixed {
            continue;
        }
        for part in self::stated(&names, value) {
            let known = taken.get(&part).copied().unwrap_or_default();
            assert!(known > 0, "{name}: {place} = {value}");
            if !REPEATED.iter().any(|repeated| names.contains(repeated)) {
                let stated = stated.entry(part).or_default();
                *stated += 1;
                assert!(*stated <= known, "{name}: {place} = {value} once more");
            }
        }
    }
}

/// What the names of the documents have that test one rule.
const PARTS: &str = "/unit-";

/// The whole invoices of the corpus in UBL that are paid by card: UBL asks for
/// the network of the card, which no business term holds.
const PAID_BY_CARD: [&str; 3] = [
    "xrechnung/instances/standard/03.02a-INVOICE_ubl.xml",
    "xrechnung/instances/standard/03.03a-INVOICE_ubl.xml",
    "xrechnung/instances/technical-cases/cius/01.03_comprehensive_test_ubl.xml",
];

/// What came of the documents of the corpus.
#[derive(Default)]
struct Outcome {
    /// How many were read.
    documents: usize,
    /// How many of them became an invoice, which was written and read again.
    again: usize,
    /// What was not the same afterwards.
    changed: Vec<String>,
    /// The documents not read.
    unread: Vec<String>,
    /// Those whose draft is no invoice yet.
    unmade: Vec<String>,
}

impl Outcome {
    fn add(&mut self, case: &corpus::Case) {
        let Ok(read) = read_invoice(&case.xml, ORIGIN) else {
            self.unread.push(case.name.clone());
            return;
        };
        self.documents += 1;
        assert_accounted_for(&case.name, &case.xml, &read);
        // The places are those a check leads to.
        let lines = XmlLines::of(case.xml.as_str())
            .unwrap_or_else(|error| unreachable!("{}: {error:?}", case.name));
        for untaken in &read.untaken {
            let place = lines.place(&untaken.place);
            assert!(place.is_some_and(|place| place.exact), "{untaken:?}");
        }
        let Some(invoice) = made(&read) else {
            self.unmade.push(case.name.clone());
            return;
        };
        // What a syntax cannot express is the writer's to say.
        let Ok(written) = write(&invoice, read.document) else {
            return;
        };
        self.again += 1;
        let after = self::read(&written);
        assert!(
            after.untaken.is_empty(),
            "{}: {:?}",
            case.name,
            after.untaken
        );
        let (before, after) = (compared(&read.draft), compared(&after.draft));
        for (when, some, others) in [("before", &before, &after), ("after", &after, &before)] {
            for entry in some.iter().filter(|entry| !others.contains(entry)) {
                self.changed
                    .push(format!("{}, only {when}: {entry:?}", case.name));
            }
        }
    }
}

/// Every document of the corpus, in either syntax.
fn every_case() -> Result<Vec<corpus::Case>, corpus::Fault> {
    let mut cases = Vec::new();
    for syntax in doc2einvoice_validation::Syntax::ALL {
        cases.extend(corpus::cases(syntax)?);
    }
    Ok(cases)
}

/// What `work` makes of the documents, shared out to the threads there are.
fn in_shares<Done: Send>(
    cases: &[corpus::Case],
    work: impl Fn(&[corpus::Case]) -> Done + Sync,
) -> Vec<Done> {
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let share = cases.len().div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        let running: Vec<_> = cases
            .chunks(share)
            .map(|cases| scope.spawn(|| work(cases)))
            .collect();
        running
            .into_iter()
            .map(|thread| {
                thread
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .collect()
    })
}

#[test]
fn nothing_of_the_corpus_is_lost_and_what_is_written_reads_the_same() -> Result<(), corpus::Fault> {
    let cases = every_case()?;
    let outcomes = in_shares(&cases, |cases| {
        let mut outcome = Outcome::default();
        for case in cases {
            outcome.add(case);
        }
        outcome
    });
    let changed: Vec<&String> = outcomes
        .iter()
        .flat_map(|outcome| &outcome.changed)
        .collect();
    assert!(changed.is_empty(), "{changed:#?}");
    let unread: Vec<&String> = outcomes
        .iter()
        .flat_map(|outcome| &outcome.unread)
        .collect();
    assert!(unread.is_empty(), "{unread:?}");
    // The documents that test one rule are parts of an invoice; the others are
    // whole ones, and each becomes one again.
    let unmade: BTreeSet<&str> = outcomes
        .iter()
        .flat_map(|outcome| &outcome.unmade)
        .map(String::as_str)
        .filter(|name| !name.contains(PARTS))
        .collect();
    assert!(unmade.is_empty(), "{unmade:?}");
    assert!(
        outcomes
            .iter()
            .map(|outcome| outcome.documents)
            .sum::<usize>()
            > 0
    );
    assert!(outcomes.iter().map(|outcome| outcome.again).sum::<usize>() > 0);
    Ok(())
}

/// The ends of the names of elements whose values tell what others are: the
/// table finds values by them, and they are left as they are.
const TELLING: [&str; 3] = ["Code", "Indicator", "TaxScheme/ID"];

/// What a text of its own begins with.
const OWN: &str = "value ";

/// A document with a text of its own in every element, and as the unit of every
/// quantity, so that a value tells where it was read: told and written by another
/// parser than the one of the reader. What tells of other values is left.
fn told_apart(xml: &str) -> String {
    let document = roxmltree::Document::parse(xml).unwrap_or_else(|e| unreachable!("{e}"));
    let mut told = String::with_capacity(xml.len());
    let mut after = 0;
    let mut count = 0;
    for element in document.descendants().filter(roxmltree::Node::is_element) {
        let mut ranges: Vec<std::ops::Range<usize>> = element
            .attributes()
            .filter(|attribute| attribute.name() == "unitCode" && !attribute.value().is_empty())
            .map(|attribute| attribute.range_value())
            .collect();
        let name = element.tag_name().name();
        let around = element
            .parent_element()
            .map_or("", |around| around.tag_name().name());
        let names = format!("{around}/{name}");
        let children: Vec<_> = element.children().collect();
        if let [text] = children[..]
            && text.is_text()
            && text.text().is_some_and(|text| !text.trim().is_empty())
            && !xml[element.range()].contains("<![CDATA[")
            && !TELLING.iter().any(|end| names.ends_with(end))
        {
            ranges.push(text.range());
        }
        for range in ranges {
            count += 1;
            told.push_str(&xml[after..range.start]);
            told.push_str(OWN);
            told.push_str(&count.to_string());
            after = range.end;
        }
    }
    told.push_str(&xml[after..]);
    told
}

/// Each value of the draft names the element or attribute it was read from, told
/// by another parser, and states what stands there. Each text of its own is named
/// so, or as untaken. Gives back how many of them the draft states.
fn assert_stated_where_read(name: &str, xml: &str) -> usize {
    let xml = told_apart(xml);
    let read = read(&xml);
    let values = values(&xml);
    let lines =
        XmlLines::of(xml.as_str()).unwrap_or_else(|error| unreachable!("{name}: {error:?}"));
    let untaken = read.untaken.iter().map(|untaken| untaken.place.as_str());
    let mut named: BTreeSet<&str> = untaken.collect();
    let mut own = 0;
    for entry in &read.draft.entries {
        let Some(place) = entry.stated_at.as_deref() else {
            unreachable!("{name}: nowhere: {entry:?}")
        };
        let Some(value) = values.get(place) else {
            unreachable!("{name}: nothing there: {entry:?}")
        };
        assert!(
            stated(&names_of(place), value).contains(&counted(entry.text.trim())),
            "{name}: {value} at the place of {entry:?}"
        );
        assert!(
            lines.place(place).is_some_and(|place| place.exact),
            "{name}: {entry:?}"
        );
        named.insert(place);
        own += usize::from(entry.text.starts_with(OWN));
    }
    for (place, value) in values.iter().filter(|(_, value)| value.starts_with(OWN)) {
        assert!(
            named.contains(place.as_str()) || read.specification.as_ref() == Some(value),
            "{name}: {value} is lost at {place}"
        );
    }
    own
}

#[test]
fn every_value_of_the_corpus_is_stated_where_it_was_read() -> Result<(), corpus::Fault> {
    let cases = every_case()?;
    let own = in_shares(&cases, |cases| {
        cases
            .iter()
            .map(|case| assert_stated_where_read(&case.name, &case.xml))
            .sum::<usize>()
    });
    assert!(own.iter().sum::<usize>() > 0);
    Ok(())
}

/// The quantity of a price and its unit are named at the net price, also where the
/// gross price before it states the same; at the gross price where it alone does.
#[test]
fn the_quantity_of_a_price_is_stated_at_the_net_price() {
    let with = "<ram:BasisQuantity unitCode='C62'>5</ram:BasisQuantity>";
    for (gross, net, price) in [
        (with, with, "NetPriceProductTradePrice"),
        ("", with, "NetPriceProductTradePrice"),
        (with, "", "GrossPriceProductTradePrice"),
    ] {
        let read = cii_line(&format!(
            "<ram:GrossPriceProductTradePrice>{gross}</ram:GrossPriceProductTradePrice>\
             <ram:NetPriceProductTradePrice>{net}</ram:NetPriceProductTradePrice>"
        ));
        let quantity = format!("/{price}[1]/BasisQuantity[1]");
        let places = [quantity.clone(), format!("{quantity}/@unitCode")];
        assert_eq!(read.draft.entries.len(), places.len());
        for (entry, place) in read.draft.entries.iter().zip(&places) {
            let stated = entry.stated_at.as_deref().unwrap_or_default();
            assert!(stated.ends_with(place), "{stated}");
        }
    }
}

/// Of a value stated more than once the first place is named, of an attribute
/// its own, and the two values of a note name the same one.
#[test]
fn a_value_names_the_place_it_is_stated_at() {
    let read = ubl("<cbc:Note>#AAI#Text</cbc:Note>\
         <cac:PaymentMeans/>\
         <cac:PaymentMeans><cbc:PaymentMeansCode>58</cbc:PaymentMeansCode></cac:PaymentMeans>\
         <cac:PaymentMeans><cbc:PaymentMeansCode>58</cbc:PaymentMeansCode></cac:PaymentMeans>\
         <cac:InvoiceLine/><cac:InvoiceLine>\
         <cbc:InvoicedQuantity unitCode='C62'>2</cbc:InvoicedQuantity></cac:InvoiceLine>");
    let mut stated: Vec<(u16, Option<&str>)> = read
        .draft
        .entries
        .iter()
        .map(|entry| (entry.term, entry.stated_at.as_deref()))
        .collect();
    stated.sort_unstable();
    let quantity = "/Invoice[1]/InvoiceLine[2]/InvoicedQuantity[1]";
    let unit = format!("{quantity}/@unitCode");
    assert_eq!(
        stated,
        [
            (bt::INVOICE_NOTE_SUBJECT_CODE, Some("/Invoice[1]/Note[1]")),
            (bt::INVOICE_NOTE, Some("/Invoice[1]/Note[1]")),
            (
                bt::PAYMENT_MEANS_TYPE_CODE,
                Some("/Invoice[1]/PaymentMeans[2]/PaymentMeansCode[1]")
            ),
            (bt::INVOICED_QUANTITY, Some(quantity)),
            (bt::INVOICED_QUANTITY_UNIT_OF_MEASURE_CODE, Some(&unit)),
        ]
    );
}

/// What was read, one line for each entry and each value left out.
fn shown(read: &ReadInvoice) -> Vec<String> {
    let entries = read.draft.entries.iter().map(|entry| {
        let mut place = vec![entry.term.to_string()];
        for occurrence in &entry.within {
            place.push(format!("{}.{}", occurrence.group, occurrence.index));
        }
        let scheme = entry.scheme.as_ref().map_or_else(String::new, |scheme| {
            let version = scheme.version.as_deref().unwrap_or_default();
            format!(" ({}{version})", scheme.identifier)
        });
        format!("{}: {}{scheme}", place.join(" "), entry.text)
    });
    let untaken = read.untaken.iter().map(|untaken| {
        let term = untaken
            .term
            .map_or_else(String::new, |term| format!("{term} "));
        format!("- {term}{} = {}", untaken.place, untaken.text)
    });
    entries.chain(untaken).collect()
}

fn ubl(content: &str) -> ReadInvoice {
    read(&format!(
        "<Invoice xmlns='urn:oasis:names:specification:ubl:schema:xsd:Invoice-2' \
         xmlns:cac='urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2' \
         xmlns:cbc='urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2'>\
         {content}</Invoice>"
    ))
}

fn cii(agreement: &str, settlement: &str) -> ReadInvoice {
    read(&format!(
        "<rsm:CrossIndustryInvoice \
         xmlns:rsm='urn:un:unece:uncefact:data:standard:CrossIndustryInvoice:100' \
         xmlns:ram='urn:un:unece:uncefact:data:standard:ReusableAggregateBusinessInformationEntity:100' \
         xmlns:udt='urn:un:unece:uncefact:data:standard:UnqualifiedDataType:100'>\
         <rsm:SupplyChainTradeTransaction>\
         <ram:ApplicableHeaderTradeAgreement>{agreement}</ram:ApplicableHeaderTradeAgreement>\
         <ram:ApplicableHeaderTradeSettlement>{settlement}</ram:ApplicableHeaderTradeSettlement>\
         </rsm:SupplyChainTradeTransaction></rsm:CrossIndustryInvoice>"
    ))
}

// The table of `read`, row by row.
#[test]
fn values_are_taken_as_they_are_written() {
    let table: [(&str, &[&str]); 9] = [
        ("<cbc:ID> RE-1\n</cbc:ID>", &["1: RE-1"]),
        // Neither a day nor a number, and kept.
        (
            "<cbc:IssueDate>21.11.2026</cbc:IssueDate>\
             <cac:LegalMonetaryTotal><cbc:PayableAmount>1.234,5</cbc:PayableAmount>\
             </cac:LegalMonetaryTotal>",
            &["2: 21.11.2026", "115: 1.234,5"],
        ),
        // The same means of payment twice, and another one.
        (
            "<cac:PaymentMeans><cbc:PaymentMeansCode>58</cbc:PaymentMeansCode></cac:PaymentMeans>\
             <cac:PaymentMeans><cbc:PaymentMeansCode>58</cbc:PaymentMeansCode></cac:PaymentMeans>\
             <cac:PaymentMeans><cbc:PaymentMeansCode>30</cbc:PaymentMeansCode></cac:PaymentMeans>",
            &["81: 58", "81: 30"],
        ),
        // A line without any value is not counted.
        (
            "<cac:InvoiceLine/><cac:InvoiceLine><cbc:ID>1</cbc:ID></cac:InvoiceLine>",
            &["126 25.0: 1"],
        ),
        // Occurrences are counted within the one around them.
        (
            "<cac:InvoiceLine><cbc:ID>1</cbc:ID><cac:Item>\
             <cac:AdditionalItemProperty><cbc:Name>a</cbc:Name></cac:AdditionalItemProperty>\
             <cac:AdditionalItemProperty><cbc:Name>b</cbc:Name></cac:AdditionalItemProperty>\
             </cac:Item></cac:InvoiceLine><cac:InvoiceLine><cac:Item>\
             <cac:AdditionalItemProperty><cbc:Name>c</cbc:Name></cac:AdditionalItemProperty>\
             </cac:Item></cac:InvoiceLine>",
            &[
                "126 25.0: 1",
                "160 25.0 32.0: a",
                "160 25.0 32.1: b",
                "160 25.1 32.0: c",
            ],
        ),
        (
            "<cbc:Note>#AAI# Text</cbc:Note><cbc:Note>#1 of 2</cbc:Note>",
            &["21 1.0: AAI", "22 1.0: Text", "22 1.1: #1 of 2"],
        ),
        // An allowance in the other words of XML for true and false, and one
        // that does not say whether it is one.
        (
            "<cac:AllowanceCharge><cbc:ChargeIndicator> 0 </cbc:ChargeIndicator>\
             <cbc:Amount>5</cbc:Amount></cac:AllowanceCharge>\
             <cac:AllowanceCharge><cbc:ChargeIndicator>1</cbc:ChargeIndicator>\
             <cbc:Amount>6</cbc:Amount></cac:AllowanceCharge>\
             <cac:AllowanceCharge><cbc:ChargeIndicator>no</cbc:ChargeIndicator>\
             <cbc:Amount>7</cbc:Amount></cac:AllowanceCharge>",
            &[
                "92 20.0: 5",
                "99 21.0: 6",
                "- /Invoice[1]/AllowanceCharge[3]/ChargeIndicator[1] = no",
                "- /Invoice[1]/AllowanceCharge[3]/Amount[1] = 7",
            ],
        ),
        // A reference to an object is no supporting document; a file is named.
        (
            "<cac:AdditionalDocumentReference><cbc:ID schemeID='ABZ'>Z-1</cbc:ID>\
             <cbc:DocumentTypeCode>130</cbc:DocumentTypeCode></cac:AdditionalDocumentReference>\
             <cac:AdditionalDocumentReference><cbc:ID>D-1</cbc:ID><cac:Attachment>\
             <cbc:EmbeddedDocumentBinaryObject mimeCode='application/pdf' filename='d.pdf'>\
             YQ==</cbc:EmbeddedDocumentBinaryObject></cac:Attachment>\
             </cac:AdditionalDocumentReference>",
            &[
                "18: Z-1 (ABZ)",
                "122 24.0: D-1",
                "- /Invoice[1]/AdditionalDocumentReference[2]/Attachment[1]\
                 /EmbeddedDocumentBinaryObject[1]/@mimeCode = application/pdf",
                "- 125 /Invoice[1]/AdditionalDocumentReference[2]/Attachment[1]\
                 /EmbeddedDocumentBinaryObject[1] = d.pdf",
            ],
        ),
        // What the standard does not know, attributes included.
        (
            "<cbc:DocumentCurrencyCode listID='x'>EUR</cbc:DocumentCurrencyCode>\
             <cbc:UUID/><cbc:CopyIndicator>true</cbc:CopyIndicator>\
             <cac:LegalMonetaryTotal><cbc:PayableAmount currencyID='EUR'>1</cbc:PayableAmount>\
             <cbc:PrepaidAmount currencyID='USD'>2</cbc:PrepaidAmount></cac:LegalMonetaryTotal>",
            &[
                "5: EUR",
                "113: 2",
                "115: 1",
                "- /Invoice[1]/DocumentCurrencyCode[1]/@listID = x",
                "- /Invoice[1]/CopyIndicator[1] = true",
                "- /Invoice[1]/LegalMonetaryTotal[1]/PrepaidAmount[1]/@currencyID = USD",
            ],
        ),
    ];
    for (content, expected) in table {
        assert_eq!(shown(&ubl(content)), expected, "{content}");
    }
}

/// What a value is told by, written in another way than usual or missing.
#[test]
fn words_that_tell_a_value_are_read_however_they_are_written() {
    let seller = |id: &str, scheme: &str| {
        format!(
            "<cac:AccountingSupplierParty><cac:Party><cac:PartyTaxScheme>\
             <cbc:CompanyID>{id}</cbc:CompanyID><cac:TaxScheme><cbc:ID>{scheme}</cbc:ID>\
             </cac:TaxScheme></cac:PartyTaxScheme></cac:Party></cac:AccountingSupplierParty>"
        )
    };
    let terms =
        |text: &str| format!("<cac:PaymentTerms><cbc:Note>{text}</cbc:Note></cac:PaymentTerms>");
    let table: [(String, &[&str]); 16] = [
        // The line break behind the line of a discount is kept, see
        // a_line_break_is_kept_in_the_payment_terms_alone; none behind another.
        (terms("Los #\n"), &["20: Los #"]),
        (terms("#\n"), &["20: #"]),
        // In no other field.
        ("<cbc:ID>#1#\n</cbc:ID>".to_owned(), &["1: #1#"]),
        // The identifier of a creditor, however its scheme is written.
        (
            "<cac:AccountingSupplierParty><cac:Party><cac:PartyIdentification>\
             <cbc:ID schemeID='sepa'>DE98</cbc:ID></cac:PartyIdentification></cac:Party>\
             </cac:AccountingSupplierParty>"
                .to_owned(),
            &["90: DE98"],
        ),
        // The buyer is no creditor: the scheme stays as it is written.
        (
            "<cac:AccountingCustomerParty><cac:Party><cac:PartyIdentification>\
             <cbc:ID schemeID='sepa'>DE98</cbc:ID></cac:PartyIdentification></cac:Party>\
             </cac:AccountingCustomerParty>"
                .to_owned(),
            &["46: DE98 (sepa)"],
        ),
        (
            "<cbc:Note>#   #Text</cbc:Note>".to_owned(),
            &["22 1.0: #   #Text"],
        ),
        // A no-break space is part of the text, which begins with no subject.
        (
            "<cbc:Note>\u{a0}#AAI#Text</cbc:Note>".to_owned(),
            &["22 1.0: \u{a0}#AAI#Text"],
        ),
        (seller("DE1", "VAT"), &["31: DE1"]),
        (seller("DE1", "\n vat "), &["31: DE1"]),
        (seller("12/3", "FC"), &["32: 12/3"]),
        // Another tax is not one of the words of the syntax.
        (
            seller("12/3", "GST"),
            &[
                "32: 12/3",
                "- /Invoice[1]/AccountingSupplierParty[1]/Party[1]/PartyTaxScheme[1]\
                 /TaxScheme[1]/ID[1] = GST",
            ],
        ),
        (
            "<cbc:Note>\n  #AAI#Text</cbc:Note>".to_owned(),
            &["21 1.0: AAI", "22 1.0: Text"],
        ),
        // A code has three letters.
        (
            "<cbc:Note>#1 of 2, see order #4711</cbc:Note>".to_owned(),
            &["22 1.0: #1 of 2, see order #4711"],
        ),
        (
            "<cac:AdditionalDocumentReference><cbc:ID>Z-1</cbc:ID>\
             <cbc:DocumentTypeCode> 130 </cbc:DocumentTypeCode>\
             </cac:AdditionalDocumentReference>"
                .to_owned(),
            &["18: Z-1"],
        ),
        (
            "<cac:LegalMonetaryTotal><cbc:PayableAmount>+64.</cbc:PayableAmount>\
             </cac:LegalMonetaryTotal><cbc:IssueDate>2026-11-21Z</cbc:IssueDate>"
                .to_owned(),
            &["2: 2026-11-21", "115: 64"],
        ),
        // A price has a discount, no charge: with it goes what tells the two.
        (
            "<cac:InvoiceLine><cac:Price><cbc:PriceAmount>5</cbc:PriceAmount>\
             <cac:AllowanceCharge><cbc:ChargeIndicator>true</cbc:ChargeIndicator>\
             <cbc:Amount>1</cbc:Amount></cac:AllowanceCharge></cac:Price></cac:InvoiceLine>"
                .to_owned(),
            &[
                "146 25.0: 5",
                "- /Invoice[1]/InvoiceLine[1]/Price[1]/AllowanceCharge[1]\
                 /ChargeIndicator[1] = true",
                "- /Invoice[1]/InvoiceLine[1]/Price[1]/AllowanceCharge[1]/Amount[1] = 1",
            ],
        ),
    ];
    for (content, expected) in table {
        assert_eq!(shown(&ubl(&content)), expected, "{content}");
    }
}

/// A total of the VAT in the accounting currency has no breakdown, and no other
/// amount is in that currency.
#[test]
fn an_amount_in_another_currency_is_told() {
    let read = |accounting: &str| {
        let row = |amount: &str, currency: &str| {
            format!(
                "<cac:TaxTotal><cbc:TaxAmount currencyID='{currency}'>{amount}</cbc:TaxAmount>\
                 <cac:TaxSubtotal><cbc:TaxAmount currencyID='{currency}'>{amount}</cbc:TaxAmount>\
                 </cac:TaxSubtotal></cac:TaxTotal>"
            )
        };
        shown(&ubl(&format!(
            "<cbc:DocumentCurrencyCode>EUR</cbc:DocumentCurrencyCode>\
             <cbc:TaxCurrencyCode>{accounting}</cbc:TaxCurrencyCode>{}{}\
             <cac:LegalMonetaryTotal><cbc:PayableAmount currencyID='USD'>119</cbc:PayableAmount>\
             </cac:LegalMonetaryTotal>",
            row("19", "EUR"),
            row("20", accounting)
        )))
    };
    let row = "- /Invoice[1]/TaxTotal[2]/TaxSubtotal[1]/TaxAmount[1]";
    let due = "- /Invoice[1]/LegalMonetaryTotal[1]/PayableAmount[1]/@currencyID = USD";
    assert_eq!(
        read("USD"),
        [
            "5: EUR",
            "6: USD",
            "110: 19",
            "111: 20",
            "115: 119",
            "117 23.0: 19",
            &format!("{row}/@currencyID = USD"),
            &format!("{row} = 20"),
            due,
        ]
    );
    // The same currency twice: both totals are of the invoice, and differ.
    assert_eq!(
        read("EUR"),
        [
            "5: EUR",
            "6: EUR",
            "110: 19",
            "110: 20",
            "115: 119",
            "117 23.0: 19",
            "117 23.1: 20",
            due,
        ]
    );
}

/// A credit note, whose kinds of documents need not be numbers.
#[test]
fn a_credit_note_is_read_beside_an_unknown_kind_of_document() {
    let reference = |id: &str, kind: &str| {
        format!(
            "<cac:AdditionalDocumentReference><cbc:ID>{id}</cbc:ID>{kind}\
             </cac:AdditionalDocumentReference>"
        )
    };
    let kind = |code: &str| format!("<cbc:DocumentTypeCode>{code}</cbc:DocumentTypeCode>");
    let read = read(&format!(
        "<CreditNote xmlns='urn:oasis:names:specification:ubl:schema:xsd:CreditNote-2' \
         xmlns:cac='urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2' \
         xmlns:cbc='urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2'>\
         {}{}{}{}</CreditNote>",
        reference("P-1", &kind("50")),
        reference("D-1", &kind("ABC")),
        reference("D-2", ""),
        reference(
            "D-3",
            "<cac:Attachment><cbc:EmbeddedDocumentBinaryObject>YQ==\
             </cbc:EmbeddedDocumentBinaryObject></cac:Attachment>"
        ),
    ));
    assert_eq!(
        shown(&read),
        [
            "11: P-1",
            "122 24.0: D-1",
            "122 24.1: D-2",
            "122 24.2: D-3",
            "- /CreditNote[1]/AdditionalDocumentReference[2]/DocumentTypeCode[1] = ABC",
            // Neither a name nor a kind: named by its element.
            "- 125 /CreditNote[1]/AdditionalDocumentReference[4]/Attachment[1]\
             /EmbeddedDocumentBinaryObject[1] = EmbeddedDocumentBinaryObject",
        ]
    );
}

/// A line in CII with the prices given.
fn cii_line(prices: &str) -> ReadInvoice {
    read(&format!(
        "<rsm:CrossIndustryInvoice \
         xmlns:rsm='urn:un:unece:uncefact:data:standard:CrossIndustryInvoice:100' \
         xmlns:ram='urn:un:unece:uncefact:data:standard:ReusableAggregateBusinessInformationEntity:100' \
         xmlns:udt='urn:un:unece:uncefact:data:standard:UnqualifiedDataType:100'>\
         <rsm:SupplyChainTradeTransaction><ram:IncludedSupplyChainTradeLineItem>\
         <ram:SpecifiedLineTradeAgreement>{prices}\
         </ram:SpecifiedLineTradeAgreement></ram:IncludedSupplyChainTradeLineItem>\
         </rsm:SupplyChainTradeTransaction></rsm:CrossIndustryInvoice>"
    ))
}

/// A gross price stated for another quantity than the net price is no price of
/// the draft, which holds one quantity.
#[test]
fn a_gross_price_for_another_quantity_is_not_taken() {
    let prices = |gross: &str, net: &str| {
        let quantity = |text: &str| match text.split_once(' ') {
            _ if text.is_empty() => String::new(),
            Some((text, "")) => format!("<ram:BasisQuantity>{text}</ram:BasisQuantity>"),
            Some((text, unit)) => {
                format!("<ram:BasisQuantity unitCode='{unit}'>{text}</ram:BasisQuantity>")
            }
            None => format!("<ram:BasisQuantity unitCode='C62'>{text}</ram:BasisQuantity>"),
        };
        shown(&cii_line(&format!(
            "<ram:GrossPriceProductTradePrice><ram:ChargeAmount>12</ram:ChargeAmount>{}\
             <ram:AppliedTradeAllowanceCharge><ram:ActualAmount>2</ram:ActualAmount>\
             </ram:AppliedTradeAllowanceCharge></ram:GrossPriceProductTradePrice>\
             <ram:NetPriceProductTradePrice><ram:ChargeAmount>10</ram:ChargeAmount>{}\
             </ram:NetPriceProductTradePrice>",
            quantity(gross),
            quantity(net)
        )))
    };
    let taken = |quantity: &str| {
        [
            "146 25.0: 10".to_owned(),
            "147 25.0: 2".to_owned(),
            "148 25.0: 12".to_owned(),
            format!("149 25.0: {quantity}"),
            "150 25.0: C62".to_owned(),
        ]
    };
    assert_eq!(prices("5", "5.00"), taken("5.00"));
    assert_eq!(prices("5", ""), taken("5"));
    assert_eq!(prices("", "5"), taken("5"));
    // One of the two names no unit: nothing says that it means another.
    assert_eq!(prices("5 ", "5"), taken("5"));
    let gross = "- /CrossIndustryInvoice[1]/SupplyChainTradeTransaction[1]\
                 /IncludedSupplyChainTradeLineItem[1]/SpecifiedLineTradeAgreement[1]\
                 /GrossPriceProductTradePrice[1]";
    assert_eq!(
        prices("1.1", "1"),
        [
            "146 25.0: 10".to_owned(),
            "149 25.0: 1".to_owned(),
            "150 25.0: C62".to_owned(),
            format!("{gross}/ChargeAmount[1] = 12"),
            format!("{gross}/BasisQuantity[1]/@unitCode = C62"),
            format!("{gross}/BasisQuantity[1] = 1.1"),
            format!("{gross}/AppliedTradeAllowanceCharge[1]/ActualAmount[1] = 2"),
        ]
    );
    // As many, but of another unit.
    assert_eq!(
        prices("1 DZN", "1"),
        [
            "146 25.0: 10".to_owned(),
            "149 25.0: 1".to_owned(),
            "150 25.0: C62".to_owned(),
            format!("{gross}/ChargeAmount[1] = 12"),
            format!("{gross}/BasisQuantity[1]/@unitCode = DZN"),
            format!("{gross}/BasisQuantity[1] = 1"),
            format!("{gross}/AppliedTradeAllowanceCharge[1]/ActualAmount[1] = 2"),
        ]
    );
}

#[test]
fn cii_tells_a_discount_from_a_charge_and_one_tax_from_another() {
    let line = |indicator: &str| {
        cii_line(&format!(
            "<ram:GrossPriceProductTradePrice><ram:AppliedTradeAllowanceCharge>{indicator}\
             <ram:ActualAmount>1</ram:ActualAmount></ram:AppliedTradeAllowanceCharge>\
             </ram:GrossPriceProductTradePrice>"
        ))
    };
    let indicator = |word: &str| {
        format!("<ram:ChargeIndicator><udt:Indicator>{word}</udt:Indicator></ram:ChargeIndicator>")
    };
    assert_eq!(shown(&line("")), ["147 25.0: 1"]);
    assert_eq!(shown(&line(&indicator("false"))), ["147 25.0: 1"]);
    let price = "- /CrossIndustryInvoice[1]/SupplyChainTradeTransaction[1]\
                 /IncludedSupplyChainTradeLineItem[1]/SpecifiedLineTradeAgreement[1]\
                 /GrossPriceProductTradePrice[1]/AppliedTradeAllowanceCharge[1]";
    for word in ["true", "1"] {
        assert_eq!(
            shown(&line(&indicator(word))),
            [
                format!("{price}/ChargeIndicator[1]/Indicator[1] = {word}"),
                format!("{price}/ActualAmount[1] = 1"),
            ]
        );
    }

    let party = |scheme: &str| {
        shown(&cii(
            &format!(
                "<ram:SellerTaxRepresentativeTradeParty><ram:SpecifiedTaxRegistration>\
                 <ram:ID schemeID='{scheme}'>T-1</ram:ID></ram:SpecifiedTaxRegistration>\
                 </ram:SellerTaxRepresentativeTradeParty>"
            ),
            "",
        ))
    };
    assert_eq!(party("VA"), ["63: T-1"]);
    for scheme in ["VA", "VAT"] {
        let seller = cii(
            &format!(
                "<ram:SellerTradeParty><ram:SpecifiedTaxRegistration>\
                 <ram:ID schemeID='{scheme}'>DE1</ram:ID></ram:SpecifiedTaxRegistration>\
                 </ram:SellerTradeParty>"
            ),
            "",
        );
        assert_eq!(shown(&seller), ["31: DE1"], "{scheme}");
    }
    let place = "- /CrossIndustryInvoice[1]/SupplyChainTradeTransaction[1]\
                 /ApplicableHeaderTradeAgreement[1]/SellerTaxRepresentativeTradeParty[1]\
                 /SpecifiedTaxRegistration[1]/ID[1]";
    assert_eq!(
        party("FC"),
        [format!("{place}/@schemeID = FC"), format!("{place} = T-1")]
    );
}

/// An invoice whose accounting is in its own currency states that currency and
/// its total once.
#[test]
fn a_currency_has_one_total() {
    let mut invoice = complete(Payment::CreditTransfer, EN16931);
    invoice.vat_accounting_currency = Some(invoice.currency.clone());
    invoice.totals.vat_total_in_accounting_currency = invoice.totals.vat_total;
    for document in DOCUMENTS {
        if document == InvoiceDocument::Ubl(UblDocument::CreditNote) {
            invoice.type_code = Code(CREDIT_NOTE.to_owned());
        }
        let xml = write(&invoice, document).unwrap_or_else(|error| unreachable!("{error}"));
        let read = read(&xml);
        let totals: Vec<u16> = read
            .draft
            .entries
            .iter()
            .map(|entry| entry.term)
            .filter(|term| {
                [
                    bt::VAT_ACCOUNTING_CURRENCY_CODE,
                    bt::INVOICE_TOTAL_VAT_AMOUNT,
                    bt::INVOICE_TOTAL_VAT_AMOUNT_IN_ACCOUNTING_CURRENCY,
                ]
                .contains(term)
            })
            .collect();
        assert_eq!(totals, [bt::INVOICE_TOTAL_VAT_AMOUNT], "{document:?}");
        let findings = support::findings(xml.as_bytes(), Profile::En16931);
        assert!(findings.is_empty(), "{findings:?}");

        // Two totals in it that differ, or the second alone, are not written.
        let of_accounting = invoice.totals.vat_total_in_accounting_currency;
        for (total, expected) in [
            (Some(support::amount("95.00")), Gap::VatTotalsDiffer),
            (
                None,
                match document.syntax() {
                    // UBL asks for the total of every invoice.
                    Syntax::Ubl => Gap::VatTotalMissing,
                    Syntax::Cii => Gap::AccountingTotalAlone,
                },
            ),
        ] {
            let mut invoice = invoice.clone();
            invoice.totals.vat_total = total;
            assert_eq!(
                invoice.totals.vat_total_in_accounting_currency,
                of_accounting
            );
            assert!(
                matches!(
                    write(&invoice, document),
                    Err(WriteError::NotExpressible { gap, .. }) if gap == expected
                ),
                "{document:?} {expected:?}"
            );
        }
    }
}

/// A whole invoice that keeps the rules keeps them once read and written again.
#[test]
fn what_keeps_the_rules_does_so_when_written_again() -> Result<(), corpus::Fault> {
    let mut cases = every_case()?;
    cases.retain(|case| !case.name.contains(PARTS));
    let outcomes = in_shares(&cases, |cases| {
        let mut validator = Validator::new();
        let mut kept = 0;
        let mut broken = Vec::new();
        let mut refused = Vec::new();
        for case in cases {
            let Ok(read) = read_invoice(&case.xml, ORIGIN) else {
                continue;
            };
            let profile = Profile::suggested_for(read.specification.as_deref());
            let mut keeps = |xml: &str| {
                validator
                    .validate(xml, profile)
                    .is_ok_and(|report| report.satisfies_rules())
            };
            // One that is no invoice yet is named by the test above.
            let Some(invoice) = made(&read) else {
                continue;
            };
            let written = match write(&invoice, read.document) {
                Ok(written) => written,
                Err(WriteError::NotExpressible {
                    gap: Gap::CardNetworkMissing,
                    ..
                }) => {
                    refused.push(case.name.clone());
                    continue;
                }
                Err(error) => unreachable!("{}: {error}", case.name),
            };
            if keeps(&case.xml) {
                kept += 1;
                if !keeps(&written) {
                    broken.push(case.name.clone());
                }
            }
        }
        (kept, broken, refused)
    });
    assert!(outcomes.iter().map(|(kept, ..)| kept).sum::<usize>() > 0);
    let broken: Vec<&String> = outcomes.iter().flat_map(|(_, broken, _)| broken).collect();
    assert!(broken.is_empty(), "{broken:#?}");
    let refused: BTreeSet<&str> = outcomes
        .iter()
        .flat_map(|(.., refused)| refused)
        .map(String::as_str)
        .collect();
    assert_eq!(refused, BTreeSet::from(PAID_BY_CARD));
    Ok(())
}

#[test]
fn what_cii_writes_otherwise_is_read_as_the_standard_says() {
    let document = "<ram:AdditionalReferencedDocument><ram:IssuerAssignedID>{id}\
                    </ram:IssuerAssignedID><ram:TypeCode>{code}</ram:TypeCode>{more}\
                    </ram:AdditionalReferencedDocument>";
    let reference = |id: &str, code: &str, more: &str| {
        document
            .replace("{id}", id)
            .replace("{code}", code)
            .replace("{more}", more)
    };
    let agreement = [
        reference("T-1", "50", ""),
        reference(
            "Z-1",
            "130",
            "<ram:ReferenceTypeCode>ABZ</ram:ReferenceTypeCode>",
        ),
        reference("D-1", "916", "<ram:Name>Plan</ram:Name>"),
        // A file at a kind of document the table does not know.
        reference(
            "F-1",
            "758",
            "<ram:AttachmentBinaryObject filename='f.pdf'>YQ==</ram:AttachmentBinaryObject>",
        ),
    ]
    .concat();
    let settlement = "<ram:SpecifiedTradeSettlementPaymentMeans><ram:TypeCode>10</ram:TypeCode>\
         </ram:SpecifiedTradeSettlementPaymentMeans><ram:SpecifiedTradeSettlementPaymentMeans>\
         <ram:PayeePartyCreditorFinancialAccount><ram:IBANID>DE1</ram:IBANID>\
         </ram:PayeePartyCreditorFinancialAccount><ram:PayeeSpecifiedCreditorFinancialInstitution>\
         <ram:BICID>BIC</ram:BICID></ram:PayeeSpecifiedCreditorFinancialInstitution>\
         </ram:SpecifiedTradeSettlementPaymentMeans><ram:ApplicableTradeTax>\
         <ram:TypeCode>VAT</ram:TypeCode><ram:DueDateTypeCode>29</ram:DueDateTypeCode>\
         </ram:ApplicableTradeTax><ram:SpecifiedTradePaymentTerms><ram:DueDateDateTime>\
         <udt:DateTimeString format='102'>20261221</udt:DateTimeString></ram:DueDateDateTime>\
         </ram:SpecifiedTradePaymentTerms>";
    let place = "/CrossIndustryInvoice[1]/SupplyChainTradeTransaction[1]\
                 /ApplicableHeaderTradeAgreement[1]/AdditionalReferencedDocument[4]";
    assert_eq!(
        shown(&cii(&agreement, settlement)),
        [
            "8: 35".to_owned(),
            "9: 2026-12-21".to_owned(),
            "17: T-1".to_owned(),
            "18: Z-1 (ABZ)".to_owned(),
            "81: 10".to_owned(),
            "84 17.0: DE1".to_owned(),
            "86 17.0: BIC".to_owned(),
            "122 24.0: D-1".to_owned(),
            "123 24.0: Plan".to_owned(),
            format!("- {place}/IssuerAssignedID[1] = F-1"),
            format!("- {place}/TypeCode[1] = 758"),
            format!("- 125 {place}/AttachmentBinaryObject[1] = f.pdf"),
        ]
    );
}

/// The reference of a mandate stands beside the terms of the payment in CII, and
/// has no line of its own.
#[test]
fn a_line_break_is_kept_in_the_payment_terms_alone() {
    // As the rules ask for it, and none where the document has none.
    for (written, expected) in [
        (
            format!("\n  30 Tage\n{DISCOUNT}\n  "),
            format!("30 Tage\n{DISCOUNT}\n"),
        ),
        (DISCOUNT.to_owned(), DISCOUNT.to_owned()),
    ] {
        let read = ubl(&format!(
            "<cac:PaymentTerms><cbc:Note>{written}</cbc:Note></cac:PaymentTerms>"
        ));
        assert_eq!(shown(&read), [format!("20: {expected}")], "{written:?}");
    }
    let read = cii(
        "",
        &format!(
            "<ram:SpecifiedTradePaymentTerms><ram:Description>{DISCOUNT}\n</ram:Description>\
             <ram:DirectDebitMandateID>#M-1#\n</ram:DirectDebitMandateID>\
             </ram:SpecifiedTradePaymentTerms>"
        ),
    );
    assert_eq!(
        shown(&read),
        [format!("20: {DISCOUNT}\n"), "89: #M-1#".to_owned()]
    );
}

/// The break added behind the line of a discount is read again as part of the
/// terms, and none is added to it. The white space around a text is not read,
/// so the first document may differ from the second, never that from a third.
#[test]
fn the_break_behind_a_discount_is_added_once() {
    let table = [
        (DISCOUNT.to_owned(), format!("{DISCOUNT}\n")),
        (format!(" {DISCOUNT}  "), format!("{DISCOUNT}\n")),
        (format!("{DISCOUNT}\n\n"), format!("{DISCOUNT}\n")),
        (
            format!("{DISCOUNT}\nRef #1#"),
            format!("{DISCOUNT}\nRef #1#\n"),
        ),
        (
            format!("{DISCOUNT}\n30 Tage"),
            format!("{DISCOUNT}\n30 Tage"),
        ),
    ];
    for (terms, expected) in table {
        for document in DOCUMENTS {
            let again = |invoice: &Invoice| {
                let xml = write(invoice, document).unwrap_or_else(|error| unreachable!("{error}"));
                let made = made(&read(&xml));
                (
                    xml,
                    made.unwrap_or_else(|| unreachable!("no invoice: {terms:?}")),
                )
            };
            let given = Invoice {
                payment_terms: Some(terms.clone()),
                ..minimal()
            };
            let (_, first) = again(&given);
            assert_eq!(first.payment_terms.as_ref(), Some(&expected), "{terms:?}");
            let (second_xml, second) = again(&first);
            let (third_xml, _) = again(&second);
            assert_eq!(second_xml, third_xml, "{terms:?}");
        }
    }
}

#[test]
fn what_is_no_invoice_is_not_read() {
    for (xml, malformed) in [
        ("", true),
        ("<Invoice>", true),
        ("<Invoice/>", false),
        (
            "<Order xmlns='urn:oasis:names:specification:ubl:schema:xsd:Order-2'/>",
            false,
        ),
    ] {
        match read_invoice(xml, ORIGIN) {
            Err(ReadError::Malformed(_)) => assert!(malformed, "{xml}"),
            Err(ReadError::NotAnInvoice(_)) => assert!(!malformed, "{xml}"),
            Ok(read) => unreachable!("{xml}: {read:?}"),
        }
    }
}

/// A document as deep as a check lets through is read without end of the stack.
#[test]
fn a_deep_document_is_read() {
    let within = MAX_NESTING_DEPTH - 1;
    let deep = format!(
        "{}x{}",
        "<cbc:Note>".repeat(within),
        "</cbc:Note>".repeat(within)
    );
    assert_eq!(ubl(&deep).untaken.len(), 1);
}
