// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! What both syntaxes derive from an invoice in the same way before writing
//! it in their own elements, and the form of the payment terms, which the
//! reader tells in the same way.

use std::borrow::Cow;

use doc2einvoice_model::{
    Amount, CreditTransfer, CurrencyCode, Invoice, ItemClassification, PaymentInstructions,
    WHITE_SPACE,
};
use iban::{Iban, IbanLike};

use crate::error::Gap;
use crate::names::{LIST_ID, LIST_VERSION_ID};
use crate::xml::{Attribute, optional_attribute};

/// What the lines of the payment terms (BT-20) begin and end with that state a
/// discount for paying early, as in `#SKONTO#TAGE=14#PROZENT=2.00#`.
const TERMS_LINE_MARK: char = '#';

/// What ends a line of the payment terms, and what the rule on the lines of a
/// discount asks for behind the last one (BR-DE-18). A carriage return alone
/// ends none: it is written as a character of its own, and stays one.
pub(crate) const TERMS_BREAK: char = '\n';

/// Whether the rule on the lines of a discount (BR-DE-18) looks for a line
/// break at the end of these payment terms: once a line begins with a mark, it
/// wants one behind the last two marks of the text, whatever line they are in.
/// Whether the line is a sound one is not asked: `#a#` breaks the rule with a
/// break as without. White space around the text does not count.
///
/// | Payment terms                             | Asks for a break at the end    |
/// |-------------------------------------------|--------------------------------|
/// | `#SKONTO#TAGE=14#PROZENT=2.00#`           | yes                            |
/// | the same behind other lines, or two of    | yes                            |
/// | them                                      |                                |
/// | the same with a carriage return before    | yes                            |
/// | each line break                           |                                |
/// | such a line, then `Ref #1#`               | yes                            |
/// | two such lines, a carriage return alone   | yes, though they stay refused: |
/// | between them                              | the rule reads them as one     |
/// | `#a#`                                     | yes, though it stays refused   |
/// | such a line, then `30 Tage`               | no: a break is there already   |
/// | such a line, then `Ref #1# bis Ende`      | no: none at the end would help |
/// | `Ref #1#` alone                           | no: no line begins with a mark |
/// | `30 Tage`, a carriage return alone, such  | no: the line begins with       |
/// | a line                                    | `30 Tage`                      |
/// | such a line, a no-break space before or   | no: it is part of the line     |
/// | behind it                                 |                                |
/// | `# 1 Zahlbar`, `Los #`, `#`               | no: not two marks              |
/// | `##`                                      | no: nothing between them       |
/// | empty or blank                            | no                             |
pub(crate) fn asks_for_break(terms: &str) -> bool {
    let mut lines = terms.trim_matches(WHITE_SPACE).split(TERMS_BREAK);
    let begins = lines.clone().any(|line| {
        line.trim_start_matches(WHITE_SPACE)
            .starts_with(TERMS_LINE_MARK)
    });
    let between_marks = lines
        .next_back()
        .and_then(|last| last.strip_suffix(TERMS_LINE_MARK))
        .and_then(|last| last.split_once(TERMS_LINE_MARK))
        .is_some_and(|(_, between)| !between.is_empty());
    begins && between_marks
}

/// Whether a line break is in the white space at the end of a text.
pub(crate) fn ends_with_break(text: &str) -> bool {
    text[text.trim_end_matches(WHITE_SPACE).len()..].contains(TERMS_BREAK)
}

/// The payment terms (BT-20) as both syntaxes write them: as they are given,
/// with a line break added at the end where the rule asks for one and there is
/// none. It is white space around the value, so it is written whatever rules
/// the invoice is checked by.
///
/// | Payment terms                             | Written                        |
/// |-------------------------------------------|--------------------------------|
/// | a line of a discount at the end           | with a break behind it         |
/// | the same with spaces behind it            | the spaces kept, then a break  |
/// | the same with a break behind it, also     | as given                       |
/// | between spaces                            |                                |
/// | any other, see [`asks_for_break`]         | as given                       |
pub(crate) fn payment_terms(terms: &str) -> Cow<'_, str> {
    if asks_for_break(terms) && !ends_with_break(terms) {
        Cow::Owned(format!("{terms}{TERMS_BREAK}"))
    } else {
        Cow::Borrowed(terms)
    }
}

/// The attributes of the code of a classification of an item (BT-158): its
/// scheme and the version of the scheme, as both syntaxes name them. A blank
/// one is left out, as every blank attribute is.
///
/// | Scheme | Version            | Attributes                        |
/// |--------|--------------------|-----------------------------------|
/// | `STI`  | `2.0`              | `listID`, `listVersionID`         |
/// | `STI`  | none, empty, blank | `listID`                          |
/// | blank  | `2.0`              | `listVersionID`: the rules ask for the scheme |
pub(crate) fn classification_attributes(classification: &ItemClassification) -> Vec<Attribute<'_>> {
    let mut attributes = optional_attribute(LIST_ID, Some(&classification.scheme));
    attributes.extend(optional_attribute(
        LIST_VERSION_ID,
        classification.scheme_version.as_deref(),
    ));
    attributes
}

/// One payment means as both syntaxes write it: one for each account to
/// transfer to, or a single one if there is none. The card and the direct
/// debit belong to the first.
pub(crate) struct PaymentMeans<'a> {
    /// The account to transfer to, if any.
    pub(crate) account: Option<&'a CreditTransfer>,
    /// Whether this is the first payment means.
    pub(crate) first: bool,
}

/// The payment means of `payment`, in order.
///
/// | Accounts to transfer to | Payment means                       |
/// |-------------------------|-------------------------------------|
/// | none                    | one, without an account, first      |
/// | one                     | one, with that account, first       |
/// | two                     | two, one per account, the first first |
pub(crate) fn payment_means(payment: &PaymentInstructions) -> Vec<PaymentMeans<'_>> {
    if payment.credit_transfers.is_empty() {
        return vec![PaymentMeans {
            account: None,
            first: true,
        }];
    }
    payment
        .credit_transfers
        .iter()
        .enumerate()
        .map(|(index, account)| PaymentMeans {
            account: Some(account),
            first: index == 0,
        })
        .collect()
}

/// The currency the VAT is accounted in (BT-6), where it is another than that of
/// the invoice: the same one again is refused by the rules (BR-53 of CII,
/// PEPPOL-EN16931-R005 of XRechnung), and says nothing the invoice does not.
pub(crate) fn accounting_currency(invoice: &Invoice) -> Option<&CurrencyCode> {
    invoice
        .vat_accounting_currency
        .as_ref()
        .filter(|currency| **currency != invoice.currency)
}

/// What the VAT total in the accounting currency (BT-111) lacks to be written.
///
/// | Total in it | Accounting currency (BT-6) | VAT total (BT-110) | Result      |
/// |-------------|----------------------------|--------------------|-------------|
/// | none        | any                        | any                | nothing     |
/// | given       | none                       | any                | the currency |
/// | given       | another than the invoice's | any                | nothing     |
/// | given       | that of the invoice        | the same amount    | nothing: it is written once |
/// | given       | that of the invoice        | another amount     | the totals differ |
/// | given       | that of the invoice        | none               | it stands alone |
pub(crate) fn vat_total_gap(invoice: &Invoice) -> Option<Gap> {
    let in_it = invoice.totals.vat_total_in_accounting_currency?;
    if invoice.vat_accounting_currency.is_none() {
        return Some(Gap::AccountingCurrencyMissing);
    }
    if accounting_currency(invoice).is_some() {
        return None;
    }
    match invoice.totals.vat_total {
        Some(total) if total == in_it => None,
        Some(_) => Some(Gap::VatTotalsDiffer),
        None => Some(Gap::AccountingTotalAlone),
    }
}

/// The VAT totals with the currency each is stated in: the total in the
/// invoice currency (BT-110), and the total in the VAT accounting currency
/// (BT-111) where both it and its currency (BT-6) are given, and that is
/// another one ([`accounting_currency`]). That nothing is left out this way is
/// seen to before ([`vat_total_gap`]).
///
/// | Invoice currency | Accounting currency | Total in it | Written          |
/// |------------------|---------------------|-------------|------------------|
/// | EUR              | none                | any         | the one in EUR   |
/// | EUR              | SEK                 | none        | the one in EUR   |
/// | EUR              | SEK                 | given       | both             |
/// | EUR              | EUR                 | given       | the one in EUR   |
pub(crate) fn vat_totals(invoice: &Invoice) -> Vec<(Amount, &str)> {
    let totals = &invoice.totals;
    let in_invoice_currency = totals
        .vat_total
        .map(|total| (total, invoice.currency.as_str()));
    let in_accounting_currency = totals
        .vat_total_in_accounting_currency
        .zip(accounting_currency(invoice))
        .map(|(total, currency)| (total, currency.as_str()));
    in_invoice_currency
        .into_iter()
        .chain(in_accounting_currency)
        .collect()
}

/// An account, to transfer to (BT-84) or debited (BT-91), as both syntaxes
/// write it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Account<'a> {
    /// An IBAN, in its electronic form: no spaces, capital letters.
    Iban(String),
    /// Any other identifier of an account, as given.
    Other(&'a str),
}

impl Account<'_> {
    /// The identifier as it is written.
    pub(crate) fn value(&self) -> &str {
        match self {
            Self::Iban(iban) => iban,
            Self::Other(other) => other,
        }
    }
}

/// The account of `transfer`, by its form and check digits.
///
/// | Account                         | Form                                 |
/// |---------------------------------|--------------------------------------|
/// | `DE75512108001245126199`        | IBAN DE75512108001245126199          |
/// | `DE75 5121 0800 1245 1261 99`   | IBAN DE75512108001245126199          |
/// | `DE75512108001245126198`        | other, as given: the check digits fail |
/// | `0123456789`                    | other, as given                      |
pub(crate) fn account(transfer: &CreditTransfer) -> Account<'_> {
    account_of(transfer.account.0.as_str())
}

/// An identifier of an account, by its form and check digits: an IBAN in
/// its electronic form wherever it is written, so that the account to
/// transfer to and the debited one are written alike.
pub(crate) fn account_of(given: &str) -> Account<'_> {
    match given.parse::<Iban>() {
        Ok(iban) => Account::Iban(iban.electronic_str().to_owned()),
        Err(_) => Account::Other(given),
    }
}

/// The first business term that the invoice requires and gives only as a
/// blank value, if any. Written, it would be left out and the document
/// incomplete.
///
/// Required is what the standard requires of the invoice, and what it
/// requires within a group or an identifier that is given at all: an
/// electronic address that is given needs its scheme, an attached file its
/// content.
///
/// | Value                                                 | Result   |
/// |-------------------------------------------------------|----------|
/// | the seller name (BT-27) is `Muster`                   | none     |
/// | the seller name is empty or only spaces               | `BT-27`  |
/// | the seller has no electronic address (BT-34)          | none     |
/// | the electronic address is given, its scheme is blank  | `BT-34`  |
/// | a file is attached (BT-125), its content is empty     | `BT-125` |
/// | an optional value is blank                            | none: it is left out, which it may be |
pub(crate) fn blank_required_value(invoice: &Invoice) -> Option<&'static str> {
    if invoice
        .supporting_documents
        .iter()
        .filter_map(|document| document.attachment.as_ref())
        .any(|file| file.content.is_empty())
    {
        return Some(ATTACHED_DOCUMENT);
    }
    required_texts(invoice)
        .into_iter()
        .find(|(_, text)| text.trim().is_empty())
        .map(|(term, _)| term)
}

/// The business term of an attached document, whose file content is checked
/// apart from the texts.
const ATTACHED_DOCUMENT: &str = "BT-125";

/// Every required text of `invoice`, with the business term it belongs to,
/// group by group in the order of the standard.
fn required_texts(invoice: &Invoice) -> Vec<(&'static str, &str)> {
    let mut required: Vec<(&'static str, &str)> =
        vec![("BT-1", &invoice.number.0), ("BT-3", &invoice.type_code.0)];
    for note in &invoice.notes {
        required.push(("BT-22", &note.text));
    }
    required.push(("BT-24", &invoice.process_control.specification.0));
    for preceding in &invoice.preceding_invoices {
        required.push(("BT-25", &preceding.reference));
    }
    required.push(("BT-27", &invoice.seller.name));
    if let Some(address) = &invoice.seller.electronic_address {
        required.push(("BT-34", &address.content));
        required.push(("BT-34", &address.scheme));
    }
    required.push(("BT-44", &invoice.buyer.name));
    if let Some(address) = &invoice.buyer.electronic_address {
        required.push(("BT-49", &address.content));
        required.push(("BT-49", &address.scheme));
    }
    if let Some(payee) = &invoice.payee {
        required.push(("BT-59", &payee.name));
    }
    if let Some(representative) = &invoice.tax_representative {
        required.push(("BT-62", &representative.name));
        required.push(("BT-63", &representative.vat_identifier.0));
    }
    if let Some(payment) = &invoice.payment_instructions {
        required.push(("BT-81", &payment.means_code.0));
        for transfer in &payment.credit_transfers {
            required.push(("BT-84", &transfer.account.0));
        }
        if let Some(card) = &payment.card {
            required.push(("BT-87", &card.primary_account_number));
        }
    }
    for document in &invoice.supporting_documents {
        required.push(("BT-122", &document.reference));
        if let Some(file) = &document.attachment {
            required.push((ATTACHED_DOCUMENT, &file.mime_code));
            required.push((ATTACHED_DOCUMENT, &file.filename));
        }
    }
    for line in invoice.lines.iter() {
        required.push(("BT-126", &line.identifier.0));
        required.push(("BT-130", &line.unit.0));
        let item = &line.item;
        required.push(("BT-153", &item.name));
        if let Some(standard) = &item.standard_identifier {
            required.push(("BT-157", &standard.content));
            required.push(("BT-157", &standard.scheme));
        }
        for classification in &item.classifications {
            required.push(("BT-158", &classification.content));
            required.push(("BT-158", &classification.scheme));
        }
        for attribute in &item.attributes {
            required.push(("BT-160", &attribute.name));
            required.push(("BT-161", &attribute.value));
        }
    }
    required
}

#[cfg(test)]
mod tests {
    use doc2einvoice_model::{CreditTransfer, Identifier};

    use doc2einvoice_model::ItemClassification;

    use super::{Account, account, asks_for_break, classification_attributes, payment_terms};

    const DISCOUNT: &str = "#SKONTO#TAGE=14#PROZENT=2.00#";

    // The table of asks_for_break, row by row.
    #[test]
    fn a_line_of_a_discount_asks_for_a_break() {
        for (terms, asks) in [
            (DISCOUNT.to_owned(), true),
            (format!("\n {DISCOUNT}  \n "), true),
            (format!("30 Tage\n{DISCOUNT}"), true),
            (format!("{DISCOUNT}\n{DISCOUNT}"), true),
            (format!("30 Tage\r\n{DISCOUNT}\r\n"), true),
            (format!("{DISCOUNT}\nRef #1#"), true),
            (format!("{DISCOUNT}\r{DISCOUNT}"), true),
            ("#a#".to_owned(), true),
            (format!("{DISCOUNT}\n30 Tage"), false),
            (format!("{DISCOUNT}\nRef #1# bis Ende"), false),
            ("Ref #1#".to_owned(), false),
            (format!("30 Tage\r{DISCOUNT}"), false),
            (format!("\u{A0}{DISCOUNT}"), false),
            (format!("{DISCOUNT}\u{A0}"), false),
            ("# 1 Zahlbar".to_owned(), false),
            ("Los #".to_owned(), false),
            ("#".to_owned(), false),
            ("##".to_owned(), false),
            (String::new(), false),
            (" \n".to_owned(), false),
        ] {
            assert_eq!(asks_for_break(&terms), asks, "{terms:?}");
        }
    }

    // The table of payment_terms, row by row.
    #[test]
    fn payment_terms_are_written_with_the_break_they_ask_for() {
        for terms in [
            DISCOUNT.to_owned(),
            format!("{DISCOUNT}  "),
            format!("{DISCOUNT}\r"),
        ] {
            assert_eq!(payment_terms(&terms), format!("{terms}\n"));
        }
        for terms in [
            format!("{DISCOUNT}\n"),
            format!("{DISCOUNT}\r\n"),
            format!("{DISCOUNT}  \n "),
            format!("{DISCOUNT}\n30 Tage"),
            "30 Tage".to_owned(),
            String::new(),
        ] {
            assert_eq!(payment_terms(&terms), terms);
        }
    }

    #[test]
    fn the_attributes_of_a_classification_follow_their_table() {
        let of = |scheme: &str, version: Option<&str>| ItemClassification {
            content: "0721-880X".to_owned(),
            scheme: scheme.to_owned(),
            scheme_version: version.map(str::to_owned),
        };
        let names = |classification: &ItemClassification| -> Vec<String> {
            classification_attributes(classification)
                .iter()
                .map(|(name, value)| format!("{name}={value}"))
                .collect()
        };
        assert_eq!(
            names(&of("STI", Some("2.0"))),
            ["listID=STI", "listVersionID=2.0"]
        );
        for blank in [None, Some(""), Some("  ")] {
            assert_eq!(names(&of("STI", blank)), ["listID=STI"], "{blank:?}");
        }
        assert_eq!(names(&of(" ", Some("2.0"))), ["listVersionID=2.0"]);
    }

    fn of(given: &str) -> CreditTransfer {
        CreditTransfer {
            account: Identifier(given.to_owned()),
            account_name: None,
            service_provider: None,
        }
    }

    #[test]
    fn accounts_follow_their_table() {
        let iban = "DE75512108001245126199";
        assert_eq!(account(&of(iban)), Account::Iban(iban.to_owned()));
        assert_eq!(
            account(&of("DE75 5121 0800 1245 1261 99")),
            Account::Iban(iban.to_owned())
        );
        assert_eq!(
            account(&of("DE75512108001245126198")).value(),
            "DE75512108001245126198"
        );
        assert_eq!(account(&of("0123456789")), Account::Other("0123456789"));
    }
}
