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

use doc2einvoice_model::{Draft, Invoice, InvoiceProfile, Origin, bt, invoice_from_draft};
use doc2einvoice_syntax::{
    InvoiceDocument, ReadError, ReadInvoice, Syntax, UblDocument, Untaken, WriteError,
    read_invoice, write_cii, write_ubl,
};
use doc2einvoice_validation::{MAX_NESTING_DEPTH, XmlLines};
use rust_decimal::Decimal;
use support::{
    EN16931, NamedPayment, Payment, complete, exempt, minimal, named_invoice,
    named_with_vat_point_code, paid_by_card, with_vat_point_code,
};

const ORIGIN: Origin = Origin::Rule;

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
    invoice_from_draft(&read.draft, &profile)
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
            assert_eq!(read.untaken.len(), files, "{:?}", read.untaken);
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
            // Written again, each value stands where it stood before.
            let again = made(&read)
                .map(|invoice| write(&invoice, document).unwrap_or_else(|e| unreachable!("{e}")));
            if let Some(again) = again {
                let mut after = self::read(&again);
                after.untaken = read.untaken.clone();
                assert_eq!(after, read, "{document:?}");
            }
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
/// its list writes it in and an invoice states it by.
type Compared = (u16, Vec<(u16, usize)>, String, Option<String>);

fn compared(draft: &Draft) -> Vec<Compared> {
    let mut entries: Vec<Compared> = draft
        .entries
        .iter()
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

/// The words the syntaxes fix, and the places that take any.
const FIXED: [&str; 11] = [
    "VAT",
    "VA",
    "FC",
    "true",
    "false",
    "130",
    "50",
    "916",
    "102",
    "SEPA",
    "Project reference",
];
const FIXED_PLACE: &str = "/PartyTaxScheme";

/// Asserts that nothing of a document is lost without a word.
fn assert_accounted_for(name: &str, xml: &str, read: &ReadInvoice) {
    let mut taken: BTreeSet<String> = read.specification.iter().cloned().collect();
    for entry in &read.draft.entries {
        taken.insert(entry.text.clone());
        // A day of CII, and the code of a VAT point.
        taken.insert(entry.text.replace('-', ""));
        if entry.term == bt::VALUE_ADDED_TAX_POINT_DATE_CODE {
            taken.extend(["5", "29", "72"].map(str::to_owned));
        }
        if let Some(scheme) = &entry.scheme {
            taken.insert(scheme.identifier.clone());
            taken.extend(scheme.version.clone());
        }
    }
    let numbers: BTreeSet<Decimal> = taken
        .iter()
        .filter_map(|text| Decimal::from_str_exact(text).ok())
        .collect();
    let untaken: BTreeMap<&str, &Untaken> = read
        .untaken
        .iter()
        .map(|untaken| (untaken.place.as_str(), untaken))
        .collect();
    assert_eq!(untaken.len(), read.untaken.len(), "{name}: a place twice");
    let values = values(xml);
    for (place, value) in &values {
        let of_note = || {
            place.contains("/Note[")
                && value.starts_with('#')
                && value
                    .split('#')
                    .all(|part| part.trim().is_empty() || taken.contains(part.trim()))
        };
        let of_file = || {
            read.untaken.iter().any(|untaken| {
                untaken.term == Some(bt::ATTACHED_DOCUMENT) && place.starts_with(&untaken.place)
            })
        };
        let accounted = untaken.contains_key(place.as_str())
            || taken.contains(value)
            || Decimal::from_str_exact(value).is_ok_and(|number| numbers.contains(&number))
            || FIXED.contains(&value.as_str())
            || (place.contains(FIXED_PLACE) && place.contains("/TaxScheme["))
            || of_note()
            || of_file();
        assert!(accounted, "{name}: {place} = {value}");
    }
    // What is named as untaken is there, and nothing else is.
    for untaken in &read.untaken {
        let value = values.get(&untaken.place);
        assert!(
            value.is_some_and(|value| *value == untaken.text || untaken.term.is_some()),
            "{name}: {untaken:?}"
        );
    }
}

/// What came of the documents of the corpus.
#[derive(Default)]
struct Outcome {
    /// How many were read.
    documents: usize,
    /// How many of them became an invoice, which was written and read again.
    again: usize,
    /// What was not the same afterwards.
    changed: Vec<String>,
}

impl Outcome {
    fn add(&mut self, case: &corpus::Case) {
        let Ok(read) = read_invoice(&case.xml, ORIGIN) else {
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
        // What a syntax cannot express is the writer's to say.
        let Some(Ok(written)) = made(&read).map(|invoice| write(&invoice, read.document)) else {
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

#[test]
fn nothing_of_the_corpus_is_lost_and_what_is_written_reads_the_same() -> Result<(), corpus::Fault> {
    let mut cases = Vec::new();
    for syntax in doc2einvoice_validation::Syntax::ALL {
        cases.extend(corpus::cases(syntax)?);
    }
    // Over a thousand documents, shared out to the threads there are.
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let share = cases.len().div_ceil(threads).max(1);
    let outcomes: Vec<Outcome> = std::thread::scope(|scope| {
        let running: Vec<_> = cases
            .chunks(share)
            .map(|cases| {
                scope.spawn(move || {
                    let mut outcome = Outcome::default();
                    for case in cases {
                        outcome.add(case);
                    }
                    outcome
                })
            })
            .collect();
        running
            .into_iter()
            .map(|thread| {
                thread
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .collect()
    });
    let changed: Vec<&String> = outcomes
        .iter()
        .flat_map(|outcome| &outcome.changed)
        .collect();
    assert!(changed.is_empty(), "{changed:#?}");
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
        // An allowance that does not say in the words of the table whether it
        // is one is no allowance.
        (
            "<cac:AllowanceCharge><cbc:ChargeIndicator>0</cbc:ChargeIndicator>\
             <cbc:Amount>5</cbc:Amount></cac:AllowanceCharge>",
            &[
                "- /Invoice[1]/AllowanceCharge[1]/ChargeIndicator[1] = 0",
                "- /Invoice[1]/AllowanceCharge[1]/Amount[1] = 5",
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
