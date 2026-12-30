// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The way from a draft to a written document: an invoice made from a draft
//! and written as UBL or CII passes the XML Schema and the rules without a
//! single finding.

mod support;

use doc2einvoice_model::{
    Draft, DraftSource, Entry, Invoice, InvoiceProfile, Occurrence, Origin, Scheme, bg, bt,
    invoice_from_draft,
};
use doc2einvoice_syntax::{UblDocument, write_cii, write_ubl};
use doc2einvoice_validation::{Profile, Validator};
use support::{BUSINESS_PROCESS, CREDIT_NOTE, DISCOUNT, EN16931, XRECHNUNG, findings, findings_of};

/// The kind of invoice that is a commercial invoice (UNTDID 1001).
const INVOICE: &str = "380";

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
        group: bg::CREDIT_TRANSFER,
        index: 0,
    }];
    let row = [Occurrence {
        group: bg::VAT_BREAKDOWN,
        index: 0,
    }];
    let line = [Occurrence {
        group: bg::LINE,
        index: 0,
    }];
    let signed = |text: &str| format!("{sign}{text}");
    Draft {
        entries: vec![
            entry(bt::INVOICE_NUMBER, &[], "RE-2026-001"),
            entry(bt::INVOICE_ISSUE_DATE, &[], "2026-11-21"),
            entry(bt::INVOICE_TYPE_CODE, &[], kind),
            entry(bt::INVOICE_CURRENCY_CODE, &[], "EUR"),
            entry(bt::PAYMENT_DUE_DATE, &[], "2026-12-21"),
            entry(bt::BUYER_REFERENCE, &[], "04011000-12345-06"),
            entry(bt::SELLER_NAME, &[], "Sample Seller GmbH"),
            entry(bt::SELLER_VAT_IDENTIFIER, &[], "DE123456789"),
            email(bt::SELLER_ELECTRONIC_ADDRESS, "billing@seller.example"),
            entry(bt::SELLER_ADDRESS_LINE_1, &[], "Sample Street 1"),
            entry(bt::SELLER_CITY, &[], "Sample City"),
            entry(bt::SELLER_POST_CODE, &[], "12345"),
            entry(bt::SELLER_COUNTRY_CODE, &[], "DE"),
            entry(bt::SELLER_CONTACT_POINT, &[], "Sample Contact"),
            entry(bt::SELLER_CONTACT_TELEPHONE_NUMBER, &[], "+49 30 1234567"),
            entry(
                bt::SELLER_CONTACT_EMAIL_ADDRESS,
                &[],
                "contact@seller.example",
            ),
            entry(bt::BUYER_NAME, &[], "Sample Buyer AG"),
            email(bt::BUYER_ELECTRONIC_ADDRESS, "invoices@buyer.example"),
            entry(bt::BUYER_ADDRESS_LINE_1, &[], "Buyer Street 2"),
            entry(bt::BUYER_CITY, &[], "Buyer City"),
            entry(bt::BUYER_POST_CODE, &[], "54321"),
            entry(bt::BUYER_COUNTRY_CODE, &[], "DE"),
            entry(bt::PAYMENT_MEANS_TYPE_CODE, &[], "58"),
            entry(
                bt::PAYMENT_ACCOUNT_IDENTIFIER,
                &transfer,
                "DE02120300000000202051",
            ),
            entry(bt::SUM_OF_INVOICE_LINE_NET_AMOUNT, &[], &signed("100.00")),
            entry(bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, &[], &signed("100.00")),
            entry(bt::INVOICE_TOTAL_VAT_AMOUNT, &[], &signed("19.00")),
            entry(bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, &[], &signed("119.00")),
            entry(bt::AMOUNT_DUE_FOR_PAYMENT, &[], &signed("119.00")),
            entry(bt::VAT_CATEGORY_TAXABLE_AMOUNT, &row, &signed("100.00")),
            entry(bt::VAT_CATEGORY_TAX_AMOUNT, &row, &signed("19.00")),
            entry(bt::VAT_CATEGORY_CODE, &row, "S"),
            entry(bt::VAT_CATEGORY_RATE, &row, "19"),
            entry(bt::INVOICE_LINE_IDENTIFIER, &line, "1"),
            entry(bt::INVOICED_QUANTITY, &line, &signed("2")),
            entry(bt::INVOICED_QUANTITY_UNIT_OF_MEASURE_CODE, &line, "C62"),
            entry(bt::INVOICE_LINE_NET_AMOUNT, &line, &signed("100.00")),
            entry(bt::ITEM_NET_PRICE, &line, "50"),
            entry(bt::INVOICED_ITEM_VAT_CATEGORY_CODE, &line, "S"),
            entry(bt::INVOICED_ITEM_VAT_RATE, &line, "19"),
            entry(bt::ITEM_NAME, &line, "Sample Item"),
        ],
    }
}

/// The profile of a specification that states no business process.
const fn plain(specification: &'static str) -> InvoiceProfile<'static> {
    InvoiceProfile {
        specification,
        business_process: None,
    }
}

#[expect(clippy::disallowed_methods, reason = "a test of the conversion itself")]
fn made(draft: &Draft, profile: &InvoiceProfile<'_>) -> Invoice {
    match invoice_from_draft(draft, DraftSource::Pages, profile) {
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
    let invoice = made(&draft(INVOICE, ""), &plain(EN16931));

    assert_clean(&ubl(&invoice, UblDocument::Invoice), Profile::En16931);
    assert_clean(&cii(&invoice), Profile::En16931);
}

/// XRechnung asks for more than a page prints: the business process the
/// invoice belongs to, and the day of the delivery. The business process
/// comes with the profile; the day is entered here as a user would give it.
#[test]
fn an_invoice_from_a_draft_conforms_to_xrechnung() {
    let mut draft = draft(INVOICE, "");
    draft.entries.push(Entry::new(
        bt::ACTUAL_DELIVERY_DATE,
        "2026-11-20",
        Origin::User,
    ));
    let profile = InvoiceProfile {
        specification: XRECHNUNG,
        business_process: Some(BUSINESS_PROCESS),
    };
    let invoice = made(&draft, &profile);

    assert_clean(&ubl(&invoice, UblDocument::Invoice), Profile::XRechnung);
    assert_clean(&cii(&invoice), Profile::XRechnung);
}

/// Payment terms with a line of a discount, typed without the line break the
/// rule asks for behind it (BR-DE-18). What no break at the end would heal is
/// written as it was typed, and refused.
#[test]
fn the_line_of_a_discount_passes_the_rule_as_it_is_typed() {
    const RULE: &str = "BR-DE-18";
    let profile = InvoiceProfile {
        specification: XRECHNUNG,
        business_process: Some(BUSINESS_PROCESS),
    };
    let table = [
        (DISCOUNT.to_owned(), true),
        (format!("{DISCOUNT}\n"), true),
        (format!("{DISCOUNT}  "), true),
        (format!("{DISCOUNT}  \n"), true),
        (format!("{DISCOUNT}\r"), true),
        (format!("30 Tage\n{DISCOUNT}"), true),
        (format!("30 Tage\r{DISCOUNT}"), true),
        (format!("30 Tage\r\n{DISCOUNT}"), true),
        (format!("{DISCOUNT}\n{DISCOUNT}"), true),
        (format!("{DISCOUNT}\nRef #1#"), true),
        (format!("{DISCOUNT}\n30 Tage"), true),
        (format!("{DISCOUNT}\n30 Tage\n"), true),
        (format!("\u{A0}{DISCOUNT}"), true),
        ("Ref #1#".to_owned(), true),
        ("Ref #1#\n".to_owned(), true),
        ("30 Tage".to_owned(), true),
        (format!("{DISCOUNT}\nRef #1# bis Ende"), false),
        (format!("{DISCOUNT}\r{DISCOUNT}"), false),
        ("#a#".to_owned(), false),
        ("# 1 Zahlbar".to_owned(), false),
    ];
    let mut validator = Validator::new();
    for (terms, passes) in table {
        for (kind, document) in [
            (INVOICE, UblDocument::Invoice),
            (CREDIT_NOTE, UblDocument::CreditNote),
        ] {
            let mut draft = draft(kind, "");
            draft.entries.extend([
                entry(bt::ACTUAL_DELIVERY_DATE, &[], "2026-11-20"),
                entry(bt::PAYMENT_TERMS, &[], &terms),
            ]);
            let invoice = made(&draft, &profile);
            for written in [ubl(&invoice, document), cii(&invoice)] {
                let found = findings_of(&mut validator, &written, Profile::XRechnung);
                assert_eq!(found.is_empty(), passes, "{terms:?}: {found:?}");
                assert!(
                    found.iter().all(|finding| finding.contains(RULE)),
                    "{terms:?}: {found:?}"
                );
            }
        }
    }
}

/// A credit note printed with negative amounts is written with positive
/// ones, as the standard writes a credit note, and still adds up.
#[test]
fn a_credit_note_printed_with_negative_amounts_conforms_to_en16931() {
    let invoice = made(&draft(CREDIT_NOTE, "-"), &plain(EN16931));

    assert_clean(&ubl(&invoice, UblDocument::CreditNote), Profile::En16931);
    assert_clean(&cii(&invoice), Profile::En16931);
}

#[test]
fn a_credit_note_printed_with_positive_amounts_conforms_to_en16931() {
    let invoice = made(&draft(CREDIT_NOTE, ""), &plain(EN16931));

    assert_clean(&ubl(&invoice, UblDocument::CreditNote), Profile::En16931);
    assert_clean(&cii(&invoice), Profile::En16931);
}

/// A page that prints what it takes off with a minus: an allowance of 10.00
/// on the lines, as the allowance and as the sum of allowances, and 7.10
/// already paid. The invoice states all three without the minus, and adds
/// up.
#[test]
fn allowances_and_a_paid_amount_printed_with_a_minus_conform_to_en16931() {
    let allowance = [Occurrence {
        group: bg::ALLOWANCE,
        index: 0,
    }];
    let mut draft = draft(INVOICE, "");
    let reprinted = [
        (bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, "90.00"),
        (bt::INVOICE_TOTAL_VAT_AMOUNT, "17.10"),
        (bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, "107.10"),
        (bt::AMOUNT_DUE_FOR_PAYMENT, "100.00"),
        (bt::VAT_CATEGORY_TAXABLE_AMOUNT, "90.00"),
        (bt::VAT_CATEGORY_TAX_AMOUNT, "17.10"),
    ];
    for entry in &mut draft.entries {
        if let Some((_, text)) = reprinted.iter().find(|(term, _)| *term == entry.term) {
            (*text).clone_into(&mut entry.text);
        }
    }
    draft.entries.extend([
        entry(bt::DOCUMENT_LEVEL_ALLOWANCE_AMOUNT, &allowance, "-10.00"),
        entry(
            bt::DOCUMENT_LEVEL_ALLOWANCE_VAT_CATEGORY_CODE,
            &allowance,
            "S",
        ),
        entry(bt::DOCUMENT_LEVEL_ALLOWANCE_VAT_RATE, &allowance, "19"),
        entry(bt::DOCUMENT_LEVEL_ALLOWANCE_REASON, &allowance, "Discount"),
        entry(bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL, &[], "-10.00"),
        entry(bt::PAID_AMOUNT, &[], "-7.10"),
    ]);
    let invoice = made(&draft, &plain(EN16931));

    assert_clean(&ubl(&invoice, UblDocument::Invoice), Profile::En16931);
    assert_clean(&cii(&invoice), Profile::En16931);
}
