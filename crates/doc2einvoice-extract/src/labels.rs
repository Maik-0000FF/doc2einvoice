// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The labels invoices print in front of their values, in German, English
//! and French, and where in a line they are found.
//!
//! The table also holds labels of terms that are not read yet. They take
//! their words away from shorter labels: "Gesamtbetrag der Zuschläge" is not
//! the total "Gesamtbetrag", and "Date d'échéance" is not the issue date
//! "Date". Labels of other numbers and dates end the words a label of a term
//! read here may take its value from: in "Rechnung Kunden Nr. 4711" the
//! number belongs to the customer.

use Scope::{AfterNumber, Anywhere, LineStart};
use Word::{EndsWith, Is};
use doc2einvoice_model::bt;

/// One word of a label, compared with a printed word in lower case and
/// without a colon or point at its end.
#[derive(Debug, Clone, Copy)]
pub enum Word {
    /// The word itself.
    Is(&'static str),
    /// Any word ending so, as "Handelsrechnung" and "Teilrechnung" end in
    /// "rechnung".
    EndsWith(&'static str),
}

/// Where in a line a label counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// Anywhere.
    Anywhere,
    /// Only as the first words of a line: a title such as "Rechnung" or
    /// "Facture", which elsewhere is a word of a sentence.
    LineStart,
    /// Only after the invoice number in the same line, as "vom" in
    /// "Rechnung Nr. 17 vom 16.09.2026": a word too common to mean the issue
    /// date anywhere else.
    AfterNumber,
}

/// How much a label says about its term.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Weight {
    /// It names the term, as "Rechnungsdatum".
    Specific,
    /// It names the term only where nothing more specific is printed, as
    /// "Datum", or a title such as "Rechnung" with the number after it.
    General,
}

/// What a label names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Names {
    /// A business term, by its number.
    Term(u16),
    /// Nothing the standard has a term for, as "Druckdatum" or
    /// "Bestelldatum": the label only keeps its words from the labels read
    /// here.
    Nothing,
    /// A field of a party, whichever party the section it stands in is
    /// about: "Name", "USt-IdNr.".
    PartyField(PartyField),
}

/// A field every party has, which its section gives a business term.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartyField {
    Name,
    VatIdentifier,
    /// The account of the party: the one to transfer to, or the one a
    /// direct debit takes from.
    Account,
    /// Whose name the account runs under.
    AccountName,
    /// The bank of the account, by its identifier.
    ServiceProvider,
}

/// A label: its words, what it names, where it counts and how much it says.
#[derive(Debug, Clone, Copy)]
pub struct Label {
    pub words: &'static [Word],
    pub names: Names,
    pub scope: Scope,
    pub weight: Weight,
}

/// The terms that are totals of the invoice: their labels stand below its
/// lines.
pub const TOTALS: [u16; 8] = [
    bt::SUM_OF_INVOICE_LINE_NET_AMOUNT,
    bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL,
    bt::SUM_OF_CHARGES_ON_DOCUMENT_LEVEL,
    bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT,
    bt::INVOICE_TOTAL_VAT_AMOUNT,
    bt::INVOICE_TOTAL_AMOUNT_WITH_VAT,
    bt::PAID_AMOUNT,
    bt::AMOUNT_DUE_FOR_PAYMENT,
];

const fn label(words: &'static [Word], term: u16, scope: Scope) -> Label {
    Label {
        words,
        names: Names::Term(term),
        scope,
        weight: Weight::Specific,
    }
}

const fn general(words: &'static [Word], term: u16, scope: Scope) -> Label {
    Label {
        words,
        names: Names::Term(term),
        scope,
        weight: Weight::General,
    }
}

/// A label of a field of a party, which the section it stands in gives a
/// term.
const fn party(words: &'static [Word], field: PartyField) -> Label {
    Label {
        words,
        names: Names::PartyField(field),
        scope: Scope::Anywhere,
        weight: Weight::Specific,
    }
}

/// A label that names nothing the standard has a term for.
const fn blocking(words: &'static [Word], scope: Scope) -> Label {
    Label {
        words,
        names: Names::Nothing,
        scope,
        weight: Weight::Specific,
    }
}

/// Every label, one a row: the table is read by its rows, so it is kept out
/// of the formatter, which would spread a row over several lines.
#[rustfmt::skip]
pub const LABELS: &[Label] = &[
    // The invoice number (BT-1).
    label(&[Is("rechnungsnummer")], bt::INVOICE_NUMBER, Anywhere),
    label(&[Is("rechnungs-nr")], bt::INVOICE_NUMBER, Anywhere),
    label(&[Is("rechnungsnr")], bt::INVOICE_NUMBER, Anywhere),
    label(&[Is("rechnung-nr")], bt::INVOICE_NUMBER, Anywhere),
    label(&[EndsWith("rechnung"), Is("nr")], bt::INVOICE_NUMBER, Anywhere),
    label(&[EndsWith("rechnung"), Is("#")], bt::INVOICE_NUMBER, Anywhere),
    label(&[Is("rechnungskorrektur"), Is("nr")], bt::INVOICE_NUMBER, Anywhere),
    label(&[EndsWith("gutschrift"), Is("nr")], bt::INVOICE_NUMBER, Anywhere),
    label(&[Is("gutschriftsnummer")], bt::INVOICE_NUMBER, Anywhere),
    general(&[EndsWith("rechnung")], bt::INVOICE_NUMBER, LineStart),
    general(&[Is("gutschrift")], bt::INVOICE_NUMBER, LineStart),
    label(&[Is("invoice"), Is("number")], bt::INVOICE_NUMBER, Anywhere),
    label(&[Is("invoice"), Is("no")], bt::INVOICE_NUMBER, Anywhere),
    label(&[Is("invoice"), Is("nr")], bt::INVOICE_NUMBER, Anywhere),
    label(&[Is("invoice"), Is("#")], bt::INVOICE_NUMBER, Anywhere),
    general(&[Is("invoice")], bt::INVOICE_NUMBER, LineStart),
    label(&[Is("credit"), Is("note"), Is("number")], bt::INVOICE_NUMBER, Anywhere),
    general(&[Is("credit"), Is("note")], bt::INVOICE_NUMBER, LineStart),
    label(&[Is("numéro"), Is("de"), Is("facture")], bt::INVOICE_NUMBER, Anywhere),
    label(&[Is("n°"), Is("de"), Is("facture")], bt::INVOICE_NUMBER, Anywhere),
    label(&[Is("facture"), Is("n°")], bt::INVOICE_NUMBER, Anywhere),
    general(&[Is("facture")], bt::INVOICE_NUMBER, LineStart),
    label(&[Is("avoir"), Is("n°")], bt::INVOICE_NUMBER, Anywhere),
    general(&[Is("avoir")], bt::INVOICE_NUMBER, LineStart),
    // The issue date (BT-2).
    label(&[Is("rechnungsdatum")], bt::INVOICE_ISSUE_DATE, Anywhere),
    label(&[Is("gutschriftsdatum")], bt::INVOICE_ISSUE_DATE, Anywhere),
    general(&[Is("datum")], bt::INVOICE_ISSUE_DATE, Anywhere),
    label(&[Is("invoice"), Is("date")], bt::INVOICE_ISSUE_DATE, Anywhere),
    label(&[Is("date"), Is("of"), Is("issue")], bt::INVOICE_ISSUE_DATE, Anywhere),
    label(&[Is("issue"), Is("date")], bt::INVOICE_ISSUE_DATE, Anywhere),
    general(&[Is("date")], bt::INVOICE_ISSUE_DATE, Anywhere),
    label(&[Is("date"), Is("de"), Is("facture")], bt::INVOICE_ISSUE_DATE, Anywhere),
    label(&[Is("date"), Is("d'émission")], bt::INVOICE_ISSUE_DATE, Anywhere),
    label(&[Is("vom")], bt::INVOICE_ISSUE_DATE, AfterNumber),
    label(&[Is("von")], bt::INVOICE_ISSUE_DATE, AfterNumber),
    label(&[Is("issued"), Is("at")], bt::INVOICE_ISSUE_DATE, AfterNumber),
    label(&[Is("issued"), Is("on")], bt::INVOICE_ISSUE_DATE, AfterNumber),
    label(&[Is("dated")], bt::INVOICE_ISSUE_DATE, AfterNumber),
    label(&[Is("of")], bt::INVOICE_ISSUE_DATE, AfterNumber),
    label(&[Is("du")], bt::INVOICE_ISSUE_DATE, AfterNumber),
    // The invoice currency (BT-5).
    label(&[Is("währung")], bt::INVOICE_CURRENCY_CODE, Anywhere),
    label(&[Is("rechnungswährung")], bt::INVOICE_CURRENCY_CODE, Anywhere),
    label(&[Is("currency")], bt::INVOICE_CURRENCY_CODE, Anywhere),
    label(&[Is("invoice"), Is("currency")], bt::INVOICE_CURRENCY_CODE, Anywhere),
    label(&[Is("devise")], bt::INVOICE_CURRENCY_CODE, Anywhere),
    // The total without VAT (BT-109).
    label(&[Is("rechnungssumme"), Is("ohne"), Is("ust")], bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, Anywhere),
    label(&[Is("summe"), Is("netto")], bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, Anywhere),
    label(&[Is("nettosumme")], bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, Anywhere),
    label(&[Is("gesamtsumme"), Is("netto")], bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, Anywhere),
    label(&[Is("gesamtbetrag"), Is("netto")], bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, Anywhere),
    label(&[Is("nettobetrag")], bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, Anywhere),
    label(&[Is("net"), Is("total")], bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, Anywhere),
    label(&[Is("total"), Is("net")], bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, Anywhere),
    label(&[Is("total"), Is("before"), Is("tax")], bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, Anywhere),
    label(&[Is("total"), Is("excl"), Is("vat")], bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, Anywhere),
    label(&[Is("total"), Is("without"), Is("vat")], bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, Anywhere),
    label(&[Is("total"), Is("ht")], bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, Anywhere),
    // The VAT total (BT-110).
    label(&[Is("steuerbetrag")], bt::INVOICE_TOTAL_VAT_AMOUNT, Anywhere),
    label(&[Is("umsatzsteuer"), Is("gesamt")], bt::INVOICE_TOTAL_VAT_AMOUNT, Anywhere),
    label(&[Is("ust"), Is("gesamt")], bt::INVOICE_TOTAL_VAT_AMOUNT, Anywhere),
    label(&[Is("mwst"), Is("gesamt")], bt::INVOICE_TOTAL_VAT_AMOUNT, Anywhere),
    label(&[Is("summe"), Is("ust")], bt::INVOICE_TOTAL_VAT_AMOUNT, Anywhere),
    label(&[Is("summe"), Is("mwst")], bt::INVOICE_TOTAL_VAT_AMOUNT, Anywhere),
    label(&[Is("vat"), Is("total")], bt::INVOICE_TOTAL_VAT_AMOUNT, Anywhere),
    label(&[Is("total"), Is("vat")], bt::INVOICE_TOTAL_VAT_AMOUNT, Anywhere),
    label(&[Is("tax"), Is("total")], bt::INVOICE_TOTAL_VAT_AMOUNT, Anywhere),
    label(&[Is("total"), Is("taxes")], bt::INVOICE_TOTAL_VAT_AMOUNT, Anywhere),
    label(&[Is("total"), Is("tva")], bt::INVOICE_TOTAL_VAT_AMOUNT, Anywhere),
    label(&[Is("montant"), Is("tva")], bt::INVOICE_TOTAL_VAT_AMOUNT, Anywhere),
    // The total with VAT (BT-112).
    label(&[Is("bruttosumme")], bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, Anywhere),
    label(&[Is("gesamtbetrag")], bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, Anywhere),
    label(&[Is("rechnungsbetrag")], bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, Anywhere),
    label(&[Is("gesamtsumme"), Is("brutto")], bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, Anywhere),
    label(&[Is("summe"), Is("brutto")], bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, Anywhere),
    label(&[Is("rechnungssumme"), Is("mit"), Is("ust")], bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, Anywhere),
    label(&[Is("invoice"), Is("total")], bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, Anywhere),
    label(&[Is("total"), Is("amount")], bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, Anywhere),
    label(&[Is("grand"), Is("total")], bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, Anywhere),
    label(&[Is("total"), Is("incl"), Is("vat")], bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, Anywhere),
    label(&[Is("total"), Is("ttc")], bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, Anywhere),
    // The amount due (BT-115).
    label(&[Is("zahlbetrag")], bt::AMOUNT_DUE_FOR_PAYMENT, Anywhere),
    label(&[Is("zu"), Is("zahlen")], bt::AMOUNT_DUE_FOR_PAYMENT, Anywhere),
    label(&[Is("zu"), Is("zahlender"), Is("betrag")], bt::AMOUNT_DUE_FOR_PAYMENT, Anywhere),
    label(&[Is("fälliger"), Is("betrag")], bt::AMOUNT_DUE_FOR_PAYMENT, Anywhere),
    label(&[Is("offener"), Is("betrag")], bt::AMOUNT_DUE_FOR_PAYMENT, Anywhere),
    label(&[Is("amount"), Is("due")], bt::AMOUNT_DUE_FOR_PAYMENT, Anywhere),
    label(&[Is("balance"), Is("due")], bt::AMOUNT_DUE_FOR_PAYMENT, Anywhere),
    label(&[Is("due"), Is("payable")], bt::AMOUNT_DUE_FOR_PAYMENT, Anywhere),
    label(&[Is("net"), Is("à"), Is("payer")], bt::AMOUNT_DUE_FOR_PAYMENT, Anywhere),
    label(&[Is("solde"), Is("à"), Is("payer")], bt::AMOUNT_DUE_FOR_PAYMENT, Anywhere),
    label(&[Is("montant"), Is("à"), Is("payer")], bt::AMOUNT_DUE_FOR_PAYMENT, Anywhere),
    // The payment due date (BT-9).
    label(&[Is("fälligkeitsdatum")], bt::PAYMENT_DUE_DATE, Anywhere),
    label(&[Is("fälligkeit")], bt::PAYMENT_DUE_DATE, Anywhere),
    label(&[Is("netto"), Is("bis")], bt::PAYMENT_DUE_DATE, Anywhere),
    label(&[Is("ohne"), Is("abzug"), Is("bis")], bt::PAYMENT_DUE_DATE, Anywhere),
    label(&[Is("ohne"), Is("abschlag"), Is("bis")], bt::PAYMENT_DUE_DATE, Anywhere),
    label(&[Is("überweisen"), Is("sie"), Is("bis"), Is("zum")], bt::PAYMENT_DUE_DATE, Anywhere),
    label(&[Is("fällig"), Is("am")], bt::PAYMENT_DUE_DATE, Anywhere),
    label(&[Is("fällig"), Is("bis")], bt::PAYMENT_DUE_DATE, Anywhere),
    label(&[Is("zahlbar"), Is("bis")], bt::PAYMENT_DUE_DATE, Anywhere),
    label(&[Is("zahlbar"), Is("bis"), Is("zum")], bt::PAYMENT_DUE_DATE, Anywhere),
    label(&[Is("due"), Is("date")], bt::PAYMENT_DUE_DATE, Anywhere),
    label(&[Is("payment"), Is("due")], bt::PAYMENT_DUE_DATE, Anywhere),
    label(&[Is("payable"), Is("by")], bt::PAYMENT_DUE_DATE, Anywhere),
    label(&[Is("date"), Is("d'échéance")], bt::PAYMENT_DUE_DATE, Anywhere),
    label(&[Is("échéance")], bt::PAYMENT_DUE_DATE, Anywhere),
    // The actual delivery date (BT-72).
    label(&[Is("leistungsdatum")], bt::ACTUAL_DELIVERY_DATE, Anywhere),
    label(&[Is("lieferdatum")], bt::ACTUAL_DELIVERY_DATE, Anywhere),
    label(&[Is("liefer-"), Is("und"), Is("leistungsdatum")], bt::ACTUAL_DELIVERY_DATE, Anywhere),
    label(&[Is("date"), Is("of"), Is("delivery")], bt::ACTUAL_DELIVERY_DATE, Anywhere),
    label(&[Is("delivery"), Is("date")], bt::ACTUAL_DELIVERY_DATE, Anywhere),
    label(&[Is("date"), Is("de"), Is("livraison")], bt::ACTUAL_DELIVERY_DATE, Anywhere),
    // The purchase order reference (BT-13).
    label(&[Is("bestellung"), Is("nr")], bt::PURCHASE_ORDER_REFERENCE, Anywhere),
    label(&[Is("bestellung"), Is("nr"), Is("kunde")], bt::PURCHASE_ORDER_REFERENCE, Anywhere),
    label(&[Is("ihre"), Is("bestellung")], bt::PURCHASE_ORDER_REFERENCE, Anywhere),
    label(&[Is("ihre"), Is("bestellnummer")], bt::PURCHASE_ORDER_REFERENCE, Anywhere),
    label(&[Is("purchase"), Is("order")], bt::PURCHASE_ORDER_REFERENCE, Anywhere),
    label(&[Is("order"), Is("reference")], bt::PURCHASE_ORDER_REFERENCE, Anywhere),
    label(&[Is("po"), Is("number")], bt::PURCHASE_ORDER_REFERENCE, Anywhere),
    label(&[Is("votre"), Is("commande")], bt::PURCHASE_ORDER_REFERENCE, Anywhere),
    label(&[Is("n°"), Is("de"), Is("commande")], bt::PURCHASE_ORDER_REFERENCE, Anywhere),
    label(&[Is("bestellnummer")], bt::PURCHASE_ORDER_REFERENCE, Anywhere),
    label(&[Is("your"), Is("order")], bt::PURCHASE_ORDER_REFERENCE, Anywhere),
    // The account to transfer to (BT-84), or the account a direct debit
    // takes from (BT-91), by the section the label stands in.
    party(&[Is("iban")], PartyField::Account),
    label(&[Is("verkäufer-iban")], bt::PAYMENT_ACCOUNT_IDENTIFIER, Anywhere),
    label(&[Is("käufer-iban")], bt::DEBITED_ACCOUNT_IDENTIFIER, Anywhere),
    // The name the account runs under (BT-85) and the identifier of its bank
    // (BT-86), of the account to transfer to: the standard has neither for
    // the account a direct debit takes from.
    party(&[Is("kontoinhaber")], PartyField::AccountName),
    party(&[Is("kontoinhaberin")], PartyField::AccountName),
    party(&[Is("kontoname")], PartyField::AccountName),
    party(&[Is("account"), Is("holder")], PartyField::AccountName),
    party(&[Is("account"), Is("name")], PartyField::AccountName),
    party(&[Is("titulaire"), Is("du"), Is("compte")], PartyField::AccountName),
    party(&[Is("bic")], PartyField::ServiceProvider),
    party(&[Is("swift")], PartyField::ServiceProvider),
    party(&[Is("bic/swift")], PartyField::ServiceProvider),
    party(&[Is("swift/bic")], PartyField::ServiceProvider),
    party(&[Is("swift-bic")], PartyField::ServiceProvider),
    party(&[Is("bic-code")], PartyField::ServiceProvider),
    party(&[Is("swift-code")], PartyField::ServiceProvider),
    party(&[Is("bic"), Is("code")], PartyField::ServiceProvider),
    party(&[Is("swift"), Is("code")], PartyField::ServiceProvider),
    label(&[Is("verkäufer-bic")], bt::PAYMENT_SERVICE_PROVIDER_IDENTIFIER, Anywhere),
    // A term not read yet, which keeps its words from shorter labels.
    label(&[Is("facture"), Is("liée")], bt::PRECEDING_INVOICE_REFERENCE, Anywhere),
    // The sums of the lines, of the allowances and of the charges, and what
    // is paid already.
    label(&[Is("positionssumme")], bt::SUM_OF_INVOICE_LINE_NET_AMOUNT, Anywhere),
    label(&[Is("summe"), Is("positionen")], bt::SUM_OF_INVOICE_LINE_NET_AMOUNT, Anywhere),
    label(&[Is("gesamtbetrag"), Is("der"), Is("abschläge")], bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL, Anywhere),
    label(&[Is("gesamtbetrag"), Is("der"), Is("zuschläge")], bt::SUM_OF_CHARGES_ON_DOCUMENT_LEVEL, Anywhere),
    label(&[Is("erhaltene"), Is("anzahlungen")], bt::PAID_AMOUNT, Anywhere),
    label(&[Is("bereits"), Is("gezahlt")], bt::PAID_AMOUNT, Anywhere),
    label(&[Is("paid"), Is("amount")], bt::PAID_AMOUNT, Anywhere),
    // "Name" outside any section; a section gives it its term.
    party(NAME, PartyField::Name),
    // Other numbers, which keep a title such as "Rechnung" from them.
    label(&[Is("kunden"), Is("nr")], bt::BUYER_IDENTIFIER, Anywhere),
    label(&[Is("kunden-nr")], bt::BUYER_IDENTIFIER, Anywhere),
    label(&[Is("kundennr")], bt::BUYER_IDENTIFIER, Anywhere),
    label(&[Is("kundennummer")], bt::BUYER_IDENTIFIER, Anywhere),
    label(&[Is("customer"), Is("no")], bt::BUYER_IDENTIFIER, Anywhere),
    label(&[Is("customer"), Is("number")], bt::BUYER_IDENTIFIER, Anywhere),
    label(&[Is("n°"), Is("client")], bt::BUYER_IDENTIFIER, Anywhere),
    label(&[Is("bestell-nr")], bt::PURCHASE_ORDER_REFERENCE, Anywhere),
    label(&[Is("bestellnr")], bt::PURCHASE_ORDER_REFERENCE, Anywhere),
    label(&[Is("order"), Is("no")], bt::PURCHASE_ORDER_REFERENCE, Anywhere),
    label(&[Is("order"), Is("number")], bt::PURCHASE_ORDER_REFERENCE, Anywhere),
    label(&[Is("auftrags-nr")], bt::SALES_ORDER_REFERENCE, Anywhere),
    label(&[Is("auftragsnummer")], bt::SALES_ORDER_REFERENCE, Anywhere),
    label(&[Is("auftrag"), Is("nr")], bt::SALES_ORDER_REFERENCE, Anywhere),
    label(&[Is("lieferschein-nr")], bt::DESPATCH_ADVICE_REFERENCE, Anywhere),
    label(&[Is("lieferscheinnummer")], bt::DESPATCH_ADVICE_REFERENCE, Anywhere),
    label(&[Is("lieferschein"), Is("nr")], bt::DESPATCH_ADVICE_REFERENCE, Anywhere),
    label(&[Is("steuer-nr")], bt::SELLER_TAX_REGISTRATION_IDENTIFIER, Anywhere),
    label(&[Is("steuernummer")], bt::SELLER_TAX_REGISTRATION_IDENTIFIER, Anywhere),
    label(&[Is("steuer"), Is("nr")], bt::SELLER_TAX_REGISTRATION_IDENTIFIER, Anywhere),
    label(&[Is("st.-nr")], bt::SELLER_TAX_REGISTRATION_IDENTIFIER, Anywhere),
    label(&[Is("st-nr")], bt::SELLER_TAX_REGISTRATION_IDENTIFIER, Anywhere),
    label(&[Is("stnr")], bt::SELLER_TAX_REGISTRATION_IDENTIFIER, Anywhere),
    // The VAT identifier of the party whose section it stands in.
    party(&[Is("ust-idnr")], PartyField::VatIdentifier),
    party(&[Is("ustidnr")], PartyField::VatIdentifier),
    party(&[Is("ustid")], PartyField::VatIdentifier),
    party(&[Is("ust.-id")], PartyField::VatIdentifier),
    party(&[Is("vat-id")], PartyField::VatIdentifier),
    party(&[Is("vat-no")], PartyField::VatIdentifier),
    party(&[Is("ust.-id.-nr")], PartyField::VatIdentifier),
    party(&[Is("ust-id")], PartyField::VatIdentifier),
    party(&[Is("ust-id-nr")], PartyField::VatIdentifier),
    party(&[Is("ust.-idnr")], PartyField::VatIdentifier),
    party(&[Is("umsatzsteuer-identifikationsnummer")], PartyField::VatIdentifier),
    party(&[Is("vat"), Is("id")], PartyField::VatIdentifier),
    party(&[Is("vat"), Is("number")], PartyField::VatIdentifier),
    party(&[Is("vat"), Is("no")], PartyField::VatIdentifier),
    party(&[Is("vat"), Is("reg"), Is("no")], PartyField::VatIdentifier),
    party(&[Is("n°"), Is("tva")], PartyField::VatIdentifier),
    party(&[Is("numéro"), Is("de"), Is("tva")], PartyField::VatIdentifier),
    party(&[Is("tva"), Is("intracommunautaire")], PartyField::VatIdentifier),
    // VAT identifiers whose label says whose they are.
    label(&[Is("unsere"), Is("ust-idnr")], bt::SELLER_VAT_IDENTIFIER, Anywhere),
    label(&[Is("our"), Is("vat"), Is("id")], bt::SELLER_VAT_IDENTIFIER, Anywhere),
    label(&[Is("ihre"), Is("ust-idnr")], bt::BUYER_VAT_IDENTIFIER, Anywhere),
    label(&[Is("your"), Is("vat"), Is("id")], bt::BUYER_VAT_IDENTIFIER, Anywhere),
    label(&[Is("n°"), Is("tva"), Is("client")], bt::BUYER_VAT_IDENTIFIER, Anywhere),
    // Other dates, which keep "Datum" and "Date" from them.
    blocking(&[Is("bestelldatum")], Anywhere),
    blocking(&[Is("order"), Is("date")], Anywhere),
    blocking(&[Is("date"), Is("de"), Is("commande")], Anywhere),
    blocking(&[Is("auftragsdatum")], Anywhere),
    blocking(&[Is("lieferscheindatum")], Anywhere),
    label(&[Is("datum"), Is("der"), Is("lieferung")], bt::ACTUAL_DELIVERY_DATE, Anywhere),
    blocking(&[Is("druckdatum")], Anywhere),
    blocking(&[Is("print"), Is("date")], Anywhere),
];

/// The party a section of an invoice is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Party {
    Seller,
    Buyer,
    /// The party the goods are delivered to (BG-13).
    DeliverTo,
    /// A payee other than the seller (BG-10).
    Payee,
    /// The tax representative of the seller (BG-11).
    TaxRepresentative,
    /// Whoever pays by direct debit (BG-19): a section that says the amount
    /// is taken from an account.
    Debited,
}

pub const SELLER_ADDRESS_LINES: [u16; 3] = [
    bt::SELLER_ADDRESS_LINE_1,
    bt::SELLER_ADDRESS_LINE_2,
    bt::SELLER_ADDRESS_LINE_3,
];
pub const BUYER_ADDRESS_LINES: [u16; 3] = [
    bt::BUYER_ADDRESS_LINE_1,
    bt::BUYER_ADDRESS_LINE_2,
    bt::BUYER_ADDRESS_LINE_3,
];

/// The label "Name", which names the name of the party whose section it
/// stands in.
const NAME: &[Word] = &[Is("name")];

/// What a section of an invoice is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    /// A party, whose fields the labels in the section name.
    Party(Party),
    /// Something else, as the bank account: it ends the section of a party,
    /// so that the name of the bank is not the name of the seller.
    Other,
}

/// The headings of sections that are not about a party, each a line of its
/// own.
const OTHER_HEADINGS: &[&[Word]] = &[
    &[Is("bankverbindung")],
    &[Is("zahlungsinformationen")],
    &[Is("zahlungsart")],
    &[Is("zahlungsbedingungen")],
    &[Is("bemerkungen")],
    &[Is("positionen")],
    &[Is("rechnungspositionen")],
    &[Is("belegsummen")],
    &[Is("umsatzsteueraufschlüsselung")],
    &[Is("bank"), Is("details")],
    &[Is("payment"), Is("details")],
    &[Is("payment"), Is("information")],
    &[Is("payment"), Is("terms")],
    &[Is("notes")],
    &[Is("remarks")],
    &[Is("coordonnées"), Is("bancaires")],
];

/// The headings of the sections of the parties, each a line of its own.
const HEADINGS: &[(&[Word], Party)] = &[
    (&[Is("verkäufer")], Party::Seller),
    (&[Is("lieferant")], Party::Seller),
    (&[Is("rechnungssteller")], Party::Seller),
    (&[Is("seller")], Party::Seller),
    (&[Is("supplier")], Party::Seller),
    (&[Is("vendeur")], Party::Seller),
    (&[Is("fournisseur")], Party::Seller),
    (&[Is("käufer")], Party::Buyer),
    (&[Is("käufer/leistungsempfänger")], Party::Buyer),
    (&[Is("leistungsempfänger")], Party::Buyer),
    (&[Is("rechnungsempfänger")], Party::Buyer),
    (&[Is("buyer")], Party::Buyer),
    (&[Is("bill"), Is("to")], Party::Buyer),
    (&[Is("acheteur")], Party::Buyer),
    (&[Is("warenempfänger")], Party::DeliverTo),
    (
        &[Is("abweichender"), Is("warenempfänger")],
        Party::DeliverTo,
    ),
    (&[Is("lieferanschrift")], Party::DeliverTo),
    (&[Is("lieferadresse")], Party::DeliverTo),
    (&[Is("ship"), Is("to")], Party::DeliverTo),
    (&[Is("deliver"), Is("to")], Party::DeliverTo),
    (
        &[Is("adresse"), Is("de"), Is("livraison")],
        Party::DeliverTo,
    ),
    (&[Is("zahlungsempfänger")], Party::Payee),
    (&[Is("abweichender"), Is("zahlungsempfänger")], Party::Payee),
    (&[Is("payee")], Party::Payee),
    (&[Is("steuervertreter")], Party::TaxRepresentative),
    (&[Is("tax"), Is("representative")], Party::TaxRepresentative),
];

/// Whether the words of a line, as compared, are `pattern` and nothing else.
fn is_whole_line(pattern: &[Word], normal: &[String]) -> bool {
    pattern.len() == normal.len() && starts_line(pattern, normal)
}

/// Whether the words of a line, as compared, start with `pattern`.
fn starts_line(pattern: &[Word], normal: &[String]) -> bool {
    pattern.len() <= normal.len()
        && pattern
            .iter()
            .zip(normal)
            .all(|(word, printed)| matches(*word, printed))
}

/// The section a line heads, if the line is nothing but the heading of it.
///
/// | Words                              | Section    |
/// |------------------------------------|------------|
/// | `Verkäufer`                        | seller     |
/// | `Käufer/Leistungsempfänger:`       | buyer      |
/// | `Abweichender` `Warenempfänger`    | deliver to |
/// | `Bankverbindung`                   | other      |
/// | `Bank` `details:`                  | other      |
/// | `Verkäufer` `Muster` `GmbH`        | none (more than a heading) |
/// | `Name:`                            | none       |
pub fn heading(words: &[&str]) -> Option<Section> {
    let normal: Vec<String> = words.iter().map(|word| normalized(word)).collect();
    let is = |pattern: &[Word]| is_whole_line(pattern, &normal);
    let party = HEADINGS
        .iter()
        .find(|(pattern, _)| is(pattern))
        .map(|(_, party)| Section::Party(*party));
    party.or_else(|| {
        OTHER_HEADINGS
            .iter()
            .any(|pattern| is(pattern))
            .then_some(Section::Other)
    })
}

/// The business term `field` is in the section of `party`, if the standard
/// has one: the party delivered to has a name but no VAT identifier.
///
/// | Field            | Seller | Buyer | Deliver to | Payee | Tax representative | Debited |
/// |------------------|--------|-------|------------|-------|--------------------|---------|
/// | name             | BT-27  | BT-44 | BT-70      | BT-59 | BT-62              | none    |
/// | VAT identifier   | BT-31  | BT-48 | none       | none  | BT-63              | none    |
/// | account          | BT-84  | BT-91 | none       | BT-84 | none               | BT-91   |
/// | account name     | BT-85  | none  | none       | BT-85 | none               | none    |
/// | service provider | BT-86  | none  | none       | BT-86 | none               | none    |
pub fn party_term(field: PartyField, party: Party) -> Option<u16> {
    match (field, party) {
        (PartyField::Name, Party::Seller) => Some(bt::SELLER_NAME),
        (PartyField::Name, Party::Buyer) => Some(bt::BUYER_NAME),
        (PartyField::Name, Party::DeliverTo) => Some(bt::DELIVER_TO_PARTY_NAME),
        (PartyField::Name, Party::Payee) => Some(bt::PAYEE_NAME),
        (PartyField::Name, Party::TaxRepresentative) => Some(bt::SELLER_TAX_REPRESENTATIVE_NAME),
        (PartyField::VatIdentifier, Party::Seller) => Some(bt::SELLER_VAT_IDENTIFIER),
        (PartyField::VatIdentifier, Party::Buyer) => Some(bt::BUYER_VAT_IDENTIFIER),
        (PartyField::VatIdentifier, Party::TaxRepresentative) => {
            Some(bt::SELLER_TAX_REPRESENTATIVE_VAT_IDENTIFIER)
        }
        (PartyField::Account, Party::Seller | Party::Payee) => Some(bt::PAYMENT_ACCOUNT_IDENTIFIER),
        (PartyField::Account, Party::Buyer | Party::Debited) => {
            Some(bt::DEBITED_ACCOUNT_IDENTIFIER)
        }
        (PartyField::AccountName, Party::Seller | Party::Payee) => Some(bt::PAYMENT_ACCOUNT_NAME),
        (PartyField::ServiceProvider, Party::Seller | Party::Payee) => {
            Some(bt::PAYMENT_SERVICE_PROVIDER_IDENTIFIER)
        }
        (PartyField::Name | PartyField::VatIdentifier, Party::Debited)
        | (PartyField::VatIdentifier, Party::DeliverTo | Party::Payee)
        | (PartyField::Account, Party::DeliverTo | Party::TaxRepresentative)
        | (
            PartyField::AccountName | PartyField::ServiceProvider,
            Party::Buyer | Party::DeliverTo | Party::TaxRepresentative | Party::Debited,
        ) => None,
    }
}

/// The business term a field of a party stands for outside any section,
/// if any: an account is the one to transfer to, and so are its name and its
/// bank; a name or a VAT identifier could be anyone's.
pub fn unsectioned_term(field: PartyField) -> Option<u16> {
    match field {
        PartyField::Account => Some(bt::PAYMENT_ACCOUNT_IDENTIFIER),
        PartyField::AccountName => Some(bt::PAYMENT_ACCOUNT_NAME),
        PartyField::ServiceProvider => Some(bt::PAYMENT_SERVICE_PROVIDER_IDENTIFIER),
        PartyField::Name | PartyField::VatIdentifier => None,
    }
}

/// Words that say the amount is taken from an account: the taking itself,
/// or the mandate it is taken under. The mere name of the means, as
/// "Lastschrift", is not among them: "Zahlbar per Überweisung oder
/// SEPA-Lastschrift" offers it, and the IBAN after it is the seller's.
///
/// A mandate reference counts wherever it is printed, also where a footer
/// mentions it above the account of the seller. Nothing on the page tells
/// that from a mandate printed above the account debited, and an account
/// left out is the lesser fault than the buyer's account taken for the one
/// to transfer to. That is decided, not left open.
const DIRECT_DEBIT_WORDS: &[Word] = &[
    Is("abgebucht"),
    Is("abbuchen"),
    Is("eingezogen"),
    Is("mandatsreferenz"),
    Is("debited"),
    Is("prélevé"),
];

/// Words that say something is not so, in German, English and French, as
/// [`normalized`] gives them.
const NEGATIONS: [&str; 7] = ["nicht", "kein", "keine", "keinen", "not", "no", "pas"];

/// How many words before a word a negation of it may stand: directly
/// before it, or with one word between, as in "not be debited" and "kein
/// Betrag abgebucht". A negation further away denies something else, as in
/// "Bitte nicht überweisen, der Betrag wird abgebucht".
const NEGATION_REACH: usize = 2;

/// What a word ends with that closes a clause or a sentence: a negation
/// before it denies what stands there, not what comes after.
const CLAUSE_ENDINGS: [char; 6] = [',', '.', ';', ':', '!', '?'];

/// Whether the word at `at` is denied: a negation stands within reach
/// before it, in its own clause, and is not a marker of a number, as the
/// "No" before an invoice number.
///
/// | Words before the word, and the word          | Denied |
/// |----------------------------------------------|--------|
/// | `wird` `nicht` `abgebucht`                   | yes    |
/// | `kein` `Betrag` `eingezogen`                 | yes    |
/// | `not` `be` `debited`                         | yes    |
/// | `nicht` `überweisen,` `abgebucht`            | no (the clause ends before the word) |
/// | `Keine` `Sorge,` `abgebucht`                 | no (the same) |
/// | `No.` `4711` `debited`                       | no (the point ends it, and it marks a number) |
/// | `No` `4711` `debited`                        | no (a marker of a number) |
/// | `nicht` `überweisen,` `der` `Betrag` `wird` `abgebucht` | no (out of reach) |
/// | `abgebucht` alone                            | no     |
fn is_denied(words: &[&str], at: usize) -> bool {
    let reach = at.saturating_sub(NEGATION_REACH)..at;
    words[reach.clone()]
        .iter()
        .enumerate()
        .rev()
        .take_while(|(_, word)| !word.ends_with(CLAUSE_ENDINGS))
        .any(|(offset, word)| {
            let normal = normalized(word);
            let numbers = NUMBER_MARKERS.contains(&normal.as_str())
                && words
                    .get(reach.start + offset + 1)
                    .is_some_and(|next| next.chars().any(|c| c.is_ascii_digit()));
            NEGATIONS.contains(&normal.as_str()) && !numbers
        })
}

/// Whether a line says that the amount is taken by direct debit, which
/// opens a section of the account debited. A line that denies it says the
/// opposite: the account after it is the one to transfer to. Only a denial
/// that is certain counts: taking a debit for denied would give the account
/// of the buyer out as the one to transfer to.
///
/// | Words                                               | Direct debit |
/// |-----------------------------------------------------|--------------|
/// | `Der` `Betrag` `wird` `abgebucht` `von:`           | yes          |
/// | `Mandatsreferenz:` `M-17`                          | yes          |
/// | `The` `amount` `will` `be` `debited`               | yes          |
/// | `Der` `Betrag` `wird` `nicht` `abgebucht.`         | no (denied)  |
/// | `Es` `wird` `kein` `Betrag` `eingezogen`           | no (denied)  |
/// | `The` `amount` `will` `not` `be` `debited`         | no (denied)  |
/// | `Le` `montant` `n'est` `pas` `prélevé`             | no (denied)  |
/// | `Bitte` `nicht` `überweisen,` `der` `Betrag` `wird` `abgebucht` | yes (the transfer is denied, not the debit) |
/// | `Bitte` `nicht` `überweisen,` `abgebucht` `wird` `am` `1.` | yes (the same, the clause ends before the debit) |
/// | `Keine` `Sorge,` `abgebucht` `wird` `erst` `am` `15.` | yes       |
/// | `Invoice` `No.` `4711` `debited` `on` `1` `May`    | yes ("No." marks a number) |
/// | `Nicht` `vergessen:` `der` `Betrag` `wird` `am` `1.` `abgebucht` | yes |
/// | `abgebucht` `wird` `der` `Betrag` `nicht`          | yes (a denial after the word is not read: the account is left out, the lesser fault) |
/// | `Zahlbar` `per` `Überweisung` `oder` `SEPA-Lastschrift` | no (offered, not taken) |
/// | `Eine` `Lastschrift` `ist` `nicht` `möglich.`      | no           |
/// | `Payment` `by` `direct` `debit`                    | no (the means only) |
/// | `Bitte` `überweisen` `Sie`                         | no           |
pub fn says_direct_debit(words: &[&str]) -> bool {
    words.iter().enumerate().any(|(at, word)| {
        let normal = normalized(word);
        let taken = DIRECT_DEBIT_WORDS
            .iter()
            .any(|pattern| matches(*pattern, &normal));
        taken && !is_denied(words, at)
    })
}

/// Notes the zone for additions of a letter window prints above the
/// address. A note of one word is the whole of its line: as the first word
/// of a line, "Personal" may as well begin the name of a firm. A note of
/// several words may start a line with more after it.
const WINDOW_NOTE_WORDS: &[&[Word]] = &[
    &[Is("persönlich")],
    &[Is("vertraulich")],
    &[Is("einschreiben")],
    &[Is("eilzustellung")],
    &[Is("personal")],
    &[Is("confidential")],
    &[Is("registered")],
    &[Is("personnel")],
    &[Is("confidentiel")],
    &[Is("recommandé")],
];
const WINDOW_NOTE_STARTS: &[&[Word]] = &[
    &[Is("bei"), Is("unzustellbarkeit")],
    &[Is("einschreiben"), Is("rückschein")],
    &[Is("einschreiben"), Is("einwurf")],
];

/// Whether a line is a note of the zone for additions of a letter window,
/// which is no line of the address below it.
///
/// | Words                                 | Note |
/// |---------------------------------------|------|
/// | `Persönlich`                          | yes  |
/// | `PERSONAL`                            | yes  |
/// | `Einschreiben` `Rückschein`           | yes  |
/// | `Bei` `Unzustellbarkeit` `zurück`     | yes  |
/// | `Personal` `Partner` `GmbH`           | no (a note of one word is a line alone) |
/// | `Persönliche` `Beratung` `GmbH`       | no   |
/// | `Kunden` `AG`                         | no   |
pub fn is_window_note(words: &[&str]) -> bool {
    let normal: Vec<String> = words.iter().map(|word| normalized(word)).collect();
    let whole = WINDOW_NOTE_WORDS
        .iter()
        .any(|pattern| is_whole_line(pattern, &normal));
    let starts = WINDOW_NOTE_STARTS
        .iter()
        .any(|pattern| starts_line(pattern, &normal));
    whole || starts
}

/// Labels printed beside the lines of an address, which belong to it.
const ADDRESS_LABELS: &[&[Word]] = &[
    &[Is("anschrift")],
    &[Is("adresse")],
    &[Is("address")],
    &[Is("postanschrift")],
];

/// Whether `words` are a label of an address, as "Anschrift:".
///
/// | Words          | Address |
/// |----------------|---------|
/// | `Anschrift:`   | yes     |
/// | `Address`      | yes     |
/// | `Nummer`       | no      |
/// | `:` `549910`   | no      |
pub fn names_address(words: &[&str]) -> bool {
    let normal: Vec<String> = words.iter().map(|word| normalized(word)).collect();
    ADDRESS_LABELS
        .iter()
        .any(|pattern| is_whole_line(pattern, &normal))
}

/// Characters a printed word may end in that do not belong to the word of
/// a label.
pub const LABEL_ENDINGS: [char; 2] = [':', '.'];

/// Words that say a number follows, as "Nr." in "Bau (877) Nr. 210113",
/// written as [`normalized`] gives them.
pub const NUMBER_MARKERS: [&str; 5] = ["nr", "no", "#", "n°", "nummer"];

/// A printed word as it is compared with the words of labels: in lower case,
/// without a colon or point at its end.
pub fn normalized(word: &str) -> String {
    word.trim_end_matches(LABEL_ENDINGS).to_lowercase()
}

/// The brackets a printed word may stand in, as the code in `(380)` or the
/// rate in `(19 %)`.
pub const OPENING_BRACKET: char = '(';
pub const CLOSING_BRACKET: char = ')';

/// What a word in brackets holds, as `380` in `(380)`.
///
/// | Word            | Held  |
/// |-----------------|-------|
/// | `(380)`, `(S)`  | `380`, `S` |
/// | `()`            | nothing, but in brackets |
/// | `(380`, `380)`  | none  |
/// | `(`, `380`      | none  |
pub fn bracketed(word: &str) -> Option<&str> {
    word.strip_prefix(OPENING_BRACKET)?
        .strip_suffix(CLOSING_BRACKET)
}

/// Whether a printed word is a code in brackets, as the `(380)` in
/// "Handelsrechnung (380) Nr.", which a label passes over.
fn is_bracketed_code(word: &str) -> bool {
    bracketed(word).is_some_and(|code| !code.is_empty() && code.chars().all(|c| c.is_ascii_digit()))
}

fn matches(pattern: Word, word: &str) -> bool {
    match pattern {
        Is(expected) => word == expected,
        EndsWith(ending) => word.ends_with(ending),
    }
}

/// A label found in a line: which one, and the words it covers.
#[derive(Debug, Clone, Copy)]
pub struct Found {
    pub label: &'static Label,
    /// What the label names where it stands: what the label itself names,
    /// or the term of the field of the party whose section it stands in.
    pub names: Names,
    /// The first word of the label.
    pub first: usize,
    /// The word after the label.
    pub end: usize,
}

/// The labels in a line of `words`, from left to right. At each word the
/// longest label that fits is taken, and the words it covers are not looked
/// at again. Codes in brackets inside a label are passed over.
///
/// | Words                                  | Found                          |
/// |----------------------------------------|--------------------------------|
/// | `Rechnungsnummer:` `RE-1`              | BT-1 over word 0               |
/// | `Handelsrechnung` `(380)` `Nr.` `17`   | BT-1 over words 0 to 2         |
/// | `Gesamtbetrag` `der` `Zuschläge` `5,00`| BT-108 (not the total, BT-112) |
/// | `Gesamtbetrag:` `571,04`               | BT-112                         |
/// | `Rechnung` `RE-1` (first in the line)  | BT-1                           |
/// | `zur` `Rechnung` `RE-1`                | nothing (a title only at the start) |
/// | `Nr.` `17` `vom` `16.09.2026`          | BT-2 over word 2 (scope checked later) |
pub fn find(words: &[&str]) -> Vec<Found> {
    let normal: Vec<String> = words.iter().map(|word| normalized(word)).collect();
    let mut found = Vec::new();
    let mut at = 0;
    while at < words.len() {
        let best = LABELS
            .iter()
            .filter(|label| label.scope != Scope::LineStart || at == 0)
            .filter_map(|label| covered(label, words, &normal, at).map(|end| (label, end)))
            .max_by_key(|(label, end)| (*end, label.words.len()));
        match best {
            Some((label, end)) => {
                found.push(Found {
                    label,
                    names: label.names,
                    first: at,
                    end,
                });
                at = end;
            }
            None => at += 1,
        }
    }
    found
}

/// The word after `label` if it starts at `at`.
fn covered(label: &Label, words: &[&str], normal: &[String], at: usize) -> Option<usize> {
    let mut index = at;
    for (place, pattern) in label.words.iter().enumerate() {
        while place > 0 && words.get(index).is_some_and(|word| is_bracketed_code(word)) {
            index += 1;
        }
        if !matches(*pattern, normal.get(index)?) {
            return None;
        }
        index += 1;
    }
    Some(index)
}

#[cfg(test)]
mod tests {
    use doc2einvoice_model::bt;

    use super::{
        Names, Party, Section, bracketed, find, heading, is_window_note, says_direct_debit,
    };

    #[test]
    fn words_in_brackets_follow_their_table() {
        let table = [
            ("(380)", Some("380")),
            ("(S)", Some("S")),
            ("()", Some("")),
            ("(380", None),
            ("380)", None),
            ("(", None),
            ("380", None),
        ];
        for (word, held) in table {
            assert_eq!(bracketed(word), held, "{word}");
        }
    }

    fn found(words: &[&str]) -> Vec<(u16, usize, usize)> {
        find(words)
            .iter()
            .filter_map(|found| match found.label.names {
                Names::Term(term) => Some((term, found.first, found.end)),
                Names::Nothing | Names::PartyField(_) => None,
            })
            .collect()
    }

    #[test]
    fn labels_are_found_after_their_table() {
        assert_eq!(
            found(&["Rechnungsnummer:", "RE-1"]),
            [(bt::INVOICE_NUMBER, 0, 1)]
        );
        assert_eq!(
            found(&["Handelsrechnung", "(380)", "Nr.", "17"]),
            [(bt::INVOICE_NUMBER, 0, 3)]
        );
        assert_eq!(
            found(&["Gesamtbetrag", "der", "Zuschläge", "5,00"]),
            [(bt::SUM_OF_CHARGES_ON_DOCUMENT_LEVEL, 0, 3)]
        );
        assert_eq!(
            found(&["Gesamtbetrag:", "571,04"]),
            [(bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, 0, 1)]
        );
        assert_eq!(found(&["Rechnung", "RE-1"]), [(bt::INVOICE_NUMBER, 0, 1)]);
        assert!(found(&["zur", "Rechnung", "RE-1"]).is_empty());
        assert_eq!(
            found(&["Nr.", "17", "vom", "16.09.2026"]),
            [(bt::INVOICE_ISSUE_DATE, 2, 3)]
        );
    }

    #[test]
    fn headings_follow_their_table() {
        let rows: [(&[&str], Option<Section>); 7] = [
            (&["Verkäufer"], Some(Section::Party(Party::Seller))),
            (
                &["Käufer/Leistungsempfänger:"],
                Some(Section::Party(Party::Buyer)),
            ),
            (
                &["Abweichender", "Warenempfänger"],
                Some(Section::Party(Party::DeliverTo)),
            ),
            (&["Bankverbindung"], Some(Section::Other)),
            (&["Bank", "details:"], Some(Section::Other)),
            (&["Verkäufer", "Muster", "GmbH"], None),
            (&["Name:"], None),
        ];
        for (words, expected) in rows {
            assert_eq!(heading(words), expected, "{words:?}");
        }
    }

    #[test]
    fn direct_debit_is_said_after_its_table() {
        let rows: [(&[&str], bool); 18] = [
            (
                &[
                    "Bitte",
                    "nicht",
                    "überweisen,",
                    "abgebucht",
                    "wird",
                    "am",
                    "1.",
                ],
                true,
            ),
            (
                &["Keine", "Sorge,", "abgebucht", "wird", "erst", "am", "15."],
                true,
            ),
            (
                &["Invoice", "No.", "4711", "debited", "on", "1", "May"],
                true,
            ),
            (&["Invoice", "No", "4711", "debited"], true),
            (&["abgebucht", "wird", "der", "Betrag", "nicht"], true),
            (&["Der", "Betrag", "wird", "nicht", "abgebucht."], false),
            (&["Es", "wird", "kein", "Betrag", "eingezogen"], false),
            (&["The", "amount", "will", "not", "be", "debited"], false),
            (&["Le", "montant", "n'est", "pas", "prélevé"], false),
            (
                &[
                    "Bitte",
                    "nicht",
                    "überweisen,",
                    "der",
                    "Betrag",
                    "wird",
                    "abgebucht",
                ],
                true,
            ),
            (
                &[
                    "Nicht",
                    "vergessen:",
                    "der",
                    "Betrag",
                    "wird",
                    "am",
                    "1.",
                    "abgebucht",
                ],
                true,
            ),
            (&["Der", "Betrag", "wird", "abgebucht", "von:"], true),
            (&["Mandatsreferenz:", "M-17"], true),
            (&["The", "amount", "will", "be", "debited"], true),
            (
                &["Zahlbar", "per", "Überweisung", "oder", "SEPA-Lastschrift"],
                false,
            ),
            (&["Eine", "Lastschrift", "ist", "nicht", "möglich."], false),
            (&["Payment", "by", "direct", "debit"], false),
            (&["Bitte", "überweisen", "Sie"], false),
        ];
        for (words, expected) in rows {
            assert_eq!(says_direct_debit(words), expected, "{words:?}");
        }
    }

    #[test]
    fn window_notes_follow_their_table() {
        let rows: [(&[&str], bool); 7] = [
            (&["Persönlich"], true),
            (&["PERSONAL"], true),
            (&["Einschreiben", "Rückschein"], true),
            (&["Bei", "Unzustellbarkeit", "zurück"], true),
            (&["Personal", "Partner", "GmbH"], false),
            (&["Persönliche", "Beratung", "GmbH"], false),
            (&["Kunden", "AG"], false),
        ];
        for (words, expected) in rows {
            assert_eq!(is_window_note(words), expected, "{words:?}");
        }
    }
}
