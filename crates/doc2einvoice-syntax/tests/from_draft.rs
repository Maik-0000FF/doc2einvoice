// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The way from a draft to a written document: an invoice made from a draft
//! and written as UBL or CII passes the XML Schema and the rules without a
//! single finding.

mod support;

use doc2einvoice_model::{
    Draft, Entry, Invoice, Occurrence, Origin, Scheme, bt, invoice_from_draft,
};
use doc2einvoice_syntax::{UblDocument, write_cii, write_ubl};
use doc2einvoice_validation::Profile;
use support::{BUSINESS_PROCESS, CREDIT_NOTE, EN16931, XRECHNUNG, findings};

/// The kind of invoice that is a commercial invoice (UNTDID 1001).
const INVOICE: &str = "380";
/// The two numbers of a line whose product is its net amount.
const INVOICED_QUANTITY: u16 = bt::INVOICED_QUANTITY;
const NET_PRICE: u16 = bt::ITEM_NET_PRICE;
/// The repeatable groups of the draft.
const CREDIT_TRANSFER: u16 = 17;
const BREAKDOWN: u16 = 23;
const LINE: u16 = 25;

fn entry(term: u16, within: &[Occurrence], text: &str) -> Entry {
    Entry::new(term, text, Origin::Rule).in_occurrences(within.to_vec())
}

fn email(term: u16, address: &str) -> Entry {
    entry(term, &[], address).formed_after(Scheme {
        identifier: "EM".to_owned(),
        version: None,
    })
}

/// A draft as a page would fill it: an invoice or a credit note over two
/// units at 50.00, with 19 % VAT. `sign` is the sign the page prints its
/// amounts and its quantity with.
fn draft(kind: &str, sign: &str) -> Draft {
    let transfer = [Occurrence {
        group: CREDIT_TRANSFER,
        index: 0,
    }];
    let row = [Occurrence {
        group: BREAKDOWN,
        index: 0,
    }];
    let line = [Occurrence {
        group: LINE,
        index: 0,
    }];
    let signed = |text: &str| format!("{sign}{text}");
    Draft {
        entries: vec![
            entry(1, &[], "RE-2026-001"),
            entry(2, &[], "2026-11-21"),
            entry(3, &[], kind),
            entry(5, &[], "EUR"),
            entry(9, &[], "2026-12-21"),
            entry(10, &[], "04011000-12345-06"),
            entry(27, &[], "Sample Seller GmbH"),
            entry(31, &[], "DE123456789"),
            email(34, "billing@seller.example"),
            entry(35, &[], "Sample Street 1"),
            entry(37, &[], "Sample City"),
            entry(38, &[], "12345"),
            entry(40, &[], "DE"),
            entry(41, &[], "Sample Contact"),
            entry(42, &[], "+49 30 1234567"),
            entry(43, &[], "contact@seller.example"),
            entry(44, &[], "Sample Buyer AG"),
            email(49, "invoices@buyer.example"),
            entry(50, &[], "Buyer Street 2"),
            entry(52, &[], "Buyer City"),
            entry(53, &[], "54321"),
            entry(55, &[], "DE"),
            entry(81, &[], "58"),
            entry(84, &transfer, "DE02120300000000202051"),
            entry(106, &[], &signed("100.00")),
            entry(109, &[], &signed("100.00")),
            entry(110, &[], &signed("19.00")),
            entry(112, &[], &signed("119.00")),
            entry(115, &[], &signed("119.00")),
            entry(116, &row, &signed("100.00")),
            entry(117, &row, &signed("19.00")),
            entry(118, &row, "S"),
            entry(119, &row, "19"),
            entry(126, &line, "1"),
            entry(129, &line, &signed("2")),
            entry(130, &line, "C62"),
            entry(131, &line, &signed("100.00")),
            entry(146, &line, "50"),
            entry(151, &line, "S"),
            entry(152, &line, "19"),
            entry(153, &line, "Sample Item"),
        ],
    }
}

fn made(draft: &Draft, specification: &str) -> Invoice {
    match invoice_from_draft(draft, specification) {
        Ok(conversion) => conversion.invoice,
        Err(problems) => unreachable!("no invoice: {problems:?}"),
    }
}

fn assert_clean(document: &[u8], profile: Profile) {
    let found = findings(document, profile);
    assert!(
        found.is_empty(),
        "{} findings:\n{}\n\n{}",
        found.len(),
        found.join("\n"),
        String::from_utf8_lossy(document)
    );
}

fn ubl(invoice: &Invoice, document: UblDocument) -> Vec<u8> {
    write_ubl(invoice, document).unwrap_or_else(|error| unreachable!("{error}"))
}

fn cii(invoice: &Invoice) -> Vec<u8> {
    write_cii(invoice).unwrap_or_else(|error| unreachable!("{error}"))
}

#[test]
fn an_invoice_from_a_draft_conforms_to_en16931() {
    let invoice = made(&draft(INVOICE, ""), EN16931);

    assert_clean(&ubl(&invoice, UblDocument::Invoice), Profile::En16931);
    assert_clean(&cii(&invoice), Profile::En16931);
}

/// XRechnung asks for more than a page prints: the business process the
/// invoice belongs to, and the day of the delivery. Both are entered here as
/// a user would give them.
#[test]
fn an_invoice_from_a_draft_conforms_to_xrechnung() {
    let mut draft = draft(INVOICE, "");
    draft.entries.extend([
        Entry::new(23, BUSINESS_PROCESS, Origin::User),
        Entry::new(72, "2026-11-20", Origin::User),
    ]);
    let invoice = made(&draft, XRECHNUNG);

    assert_clean(&ubl(&invoice, UblDocument::Invoice), Profile::XRechnung);
    assert_clean(&cii(&invoice), Profile::XRechnung);
}

/// A credit note printed with negative amounts is written with positive
/// ones, as the standard writes a credit note, and still adds up.
#[test]
fn a_credit_note_printed_with_negative_amounts_conforms_to_en16931() {
    let invoice = made(&draft(CREDIT_NOTE, "-"), EN16931);

    assert_clean(&ubl(&invoice, UblDocument::CreditNote), Profile::En16931);
    assert_clean(&cii(&invoice), Profile::En16931);
}

#[test]
fn a_credit_note_printed_with_positive_amounts_conforms_to_en16931() {
    let invoice = made(&draft(CREDIT_NOTE, ""), EN16931);

    assert_clean(&ubl(&invoice, UblDocument::CreditNote), Profile::En16931);
    assert_clean(&cii(&invoice), Profile::En16931);
}

/// A credit note whose page prints the price of one unit negative and the
/// quantity positive: the price takes the reversed sign, and the written
/// document holds no negative price.
#[test]
fn a_credit_note_printed_with_a_negative_price_conforms_to_en16931() {
    let mut draft = draft(CREDIT_NOTE, "-");
    for entry in &mut draft.entries {
        match entry.term {
            INVOICED_QUANTITY => "2".clone_into(&mut entry.text),
            NET_PRICE => "-50".clone_into(&mut entry.text),
            _ => {}
        }
    }
    let invoice = made(&draft, EN16931);

    assert_clean(&ubl(&invoice, UblDocument::CreditNote), Profile::En16931);
    assert_clean(&cii(&invoice), Profile::En16931);
}
