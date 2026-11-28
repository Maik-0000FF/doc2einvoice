// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Builds the invoice group by group, each from the entries of its business
//! terms.
//!
//! Every part reads all its terms before it decides whether it can be made,
//! so that one run names everything that is missing. A part that lacks a
//! value the standard asks for is not made; the problem is noted where the
//! value was asked for.

use rust_decimal::Decimal;

use super::form::{self, SchemeUse};
use super::reader::{Found, Reader};
use super::{Adjustment, AdjustmentReason, Problem, ProblemKind, Subject};
use crate::delivery::{DeliveryInformation, Period};
use crate::draft::{Entry, Occurrence};
use crate::invoice::{
    Invoice, InvoiceNote, PrecedingInvoice, ProcessControl, SupportingDocument, VatPoint,
};
use crate::line::{
    InvoiceLine, ItemAttribute, ItemInformation, LineAdjustment, LineVat, PriceDetails,
};
use crate::list::NonEmpty;
use crate::numbers::{bg, bt};
use crate::party::{Buyer, Contact, Payee, PostalAddress, Seller, TaxRepresentative};
use crate::payment::{CreditTransfer, DirectDebit, PaymentCard, PaymentInstructions};
use crate::totals::{DocumentAdjustment, DocumentTotals, VatBreakdown};
use crate::values::{
    Amount, Code, CountryCode, CurrencyCode, Date, Identifier, ItemClassification,
    OptionalSchemeIdentifier, Percentage, Quantity, RequiredSchemeIdentifier, UnitPriceAmount,
    VatCategory,
};

/// The business terms of a postal address, in the order of its parts: the
/// three lines, the city, the post code, the subdivision, the country.
struct AddressTerms {
    line_1: u16,
    line_2: u16,
    line_3: u16,
    city: u16,
    post_code: u16,
    country_subdivision: u16,
    country: u16,
}

const SELLER_ADDRESS: AddressTerms = AddressTerms {
    line_1: bt::SELLER_ADDRESS_LINE_1,
    line_2: bt::SELLER_ADDRESS_LINE_2,
    line_3: bt::SELLER_ADDRESS_LINE_3,
    city: bt::SELLER_CITY,
    post_code: bt::SELLER_POST_CODE,
    country_subdivision: bt::SELLER_COUNTRY_SUBDIVISION,
    country: bt::SELLER_COUNTRY_CODE,
};
const BUYER_ADDRESS: AddressTerms = AddressTerms {
    line_1: bt::BUYER_ADDRESS_LINE_1,
    line_2: bt::BUYER_ADDRESS_LINE_2,
    line_3: bt::BUYER_ADDRESS_LINE_3,
    city: bt::BUYER_CITY,
    post_code: bt::BUYER_POST_CODE,
    country_subdivision: bt::BUYER_COUNTRY_SUBDIVISION,
    country: bt::BUYER_COUNTRY_CODE,
};
const TAX_REPRESENTATIVE_ADDRESS: AddressTerms = AddressTerms {
    line_1: bt::TAX_REPRESENTATIVE_ADDRESS_LINE_1,
    line_2: bt::TAX_REPRESENTATIVE_ADDRESS_LINE_2,
    line_3: bt::TAX_REPRESENTATIVE_ADDRESS_LINE_3,
    city: bt::TAX_REPRESENTATIVE_CITY,
    post_code: bt::TAX_REPRESENTATIVE_POST_CODE,
    country_subdivision: bt::TAX_REPRESENTATIVE_COUNTRY_SUBDIVISION,
    country: bt::TAX_REPRESENTATIVE_COUNTRY_CODE,
};
const DELIVERY_ADDRESS: AddressTerms = AddressTerms {
    line_1: bt::DELIVER_TO_ADDRESS_LINE_1,
    line_2: bt::DELIVER_TO_ADDRESS_LINE_2,
    line_3: bt::DELIVER_TO_ADDRESS_LINE_3,
    city: bt::DELIVER_TO_CITY,
    post_code: bt::DELIVER_TO_POST_CODE,
    country_subdivision: bt::DELIVER_TO_COUNTRY_SUBDIVISION,
    country: bt::DELIVER_TO_COUNTRY_CODE,
};

/// The business terms of an allowance or a charge on the invoice as a whole.
struct DocumentAdjustmentTerms {
    amount: u16,
    base_amount: u16,
    percentage: u16,
    vat_category: u16,
    vat_rate: u16,
    reason: u16,
    reason_code: u16,
}

const ALLOWANCE: DocumentAdjustmentTerms = DocumentAdjustmentTerms {
    amount: bt::DOCUMENT_LEVEL_ALLOWANCE_AMOUNT,
    base_amount: bt::DOCUMENT_LEVEL_ALLOWANCE_BASE_AMOUNT,
    percentage: bt::DOCUMENT_LEVEL_ALLOWANCE_PERCENTAGE,
    vat_category: bt::DOCUMENT_LEVEL_ALLOWANCE_VAT_CATEGORY_CODE,
    vat_rate: bt::DOCUMENT_LEVEL_ALLOWANCE_VAT_RATE,
    reason: bt::DOCUMENT_LEVEL_ALLOWANCE_REASON,
    reason_code: bt::DOCUMENT_LEVEL_ALLOWANCE_REASON_CODE,
};
const CHARGE: DocumentAdjustmentTerms = DocumentAdjustmentTerms {
    amount: bt::DOCUMENT_LEVEL_CHARGE_AMOUNT,
    base_amount: bt::DOCUMENT_LEVEL_CHARGE_BASE_AMOUNT,
    percentage: bt::DOCUMENT_LEVEL_CHARGE_PERCENTAGE,
    vat_category: bt::DOCUMENT_LEVEL_CHARGE_VAT_CATEGORY_CODE,
    vat_rate: bt::DOCUMENT_LEVEL_CHARGE_VAT_RATE,
    reason: bt::DOCUMENT_LEVEL_CHARGE_REASON,
    reason_code: bt::DOCUMENT_LEVEL_CHARGE_REASON_CODE,
};

/// The business terms of an allowance or a charge on an invoice line.
struct LineAdjustmentTerms {
    amount: u16,
    base_amount: u16,
    percentage: u16,
    reason: u16,
    reason_code: u16,
}

const LINE_ALLOWANCE: LineAdjustmentTerms = LineAdjustmentTerms {
    amount: bt::INVOICE_LINE_ALLOWANCE_AMOUNT,
    base_amount: bt::INVOICE_LINE_ALLOWANCE_BASE_AMOUNT,
    percentage: bt::INVOICE_LINE_ALLOWANCE_PERCENTAGE,
    reason: bt::INVOICE_LINE_ALLOWANCE_REASON,
    reason_code: bt::INVOICE_LINE_ALLOWANCE_REASON_CODE,
};
const LINE_CHARGE: LineAdjustmentTerms = LineAdjustmentTerms {
    amount: bt::INVOICE_LINE_CHARGE_AMOUNT,
    base_amount: bt::INVOICE_LINE_CHARGE_BASE_AMOUNT,
    percentage: bt::INVOICE_LINE_CHARGE_PERCENTAGE,
    reason: bt::INVOICE_LINE_CHARGE_REASON,
    reason_code: bt::INVOICE_LINE_CHARGE_REASON_CODE,
};

/// A value that stands beside no scheme, as its text.
fn plain(entry: &Entry) -> Result<String, ProblemKind> {
    form::scheme(entry.scheme.as_ref(), SchemeUse::None)?;
    Ok(entry.text.clone())
}

fn code(entry: &Entry) -> Result<Code, ProblemKind> {
    plain(entry).map(Code)
}

fn identifier(entry: &Entry) -> Result<Identifier, ProblemKind> {
    plain(entry).map(Identifier)
}

fn currency(entry: &Entry) -> Result<CurrencyCode, ProblemKind> {
    CurrencyCode::new(&plain(entry)?).map_err(|_| ProblemKind::UnknownCode)
}

fn country(entry: &Entry) -> Result<CountryCode, ProblemKind> {
    CountryCode::new(&plain(entry)?).map_err(|_| ProblemKind::UnknownCode)
}

fn vat_category(entry: &Entry) -> Result<VatCategory, ProblemKind> {
    VatCategory::from_code(&plain(entry)?).map_err(|_| ProblemKind::UnknownCode)
}

fn day(entry: &Entry) -> Result<Date, ProblemKind> {
    form::date(&plain(entry)?)
}

fn number(entry: &Entry) -> Result<Decimal, ProblemKind> {
    form::number(&plain(entry)?)
}

fn percentage(entry: &Entry) -> Result<Percentage, ProblemKind> {
    number(entry).map(Percentage)
}

fn quantity(entry: &Entry) -> Result<Quantity, ProblemKind> {
    number(entry).map(Quantity)
}

fn amount_of(value: Decimal) -> Result<Amount, ProblemKind> {
    Amount::new(value).map_err(|_| ProblemKind::TooManyDecimals)
}

fn optional_scheme(entry: &Entry) -> Result<OptionalSchemeIdentifier, ProblemKind> {
    let scheme = form::scheme(entry.scheme.as_ref(), SchemeUse::Optional)?;
    Ok(OptionalSchemeIdentifier {
        content: entry.text.clone(),
        scheme: scheme.map(|(identifier, _)| identifier),
    })
}

fn required_scheme(entry: &Entry) -> Result<RequiredSchemeIdentifier, ProblemKind> {
    let (scheme, _) = form::scheme(entry.scheme.as_ref(), SchemeUse::Required)?
        .ok_or(ProblemKind::SchemeMissing)?;
    Ok(RequiredSchemeIdentifier {
        content: entry.text.clone(),
        scheme,
    })
}

fn classification(entry: &Entry) -> Result<ItemClassification, ProblemKind> {
    let (scheme, scheme_version) =
        form::scheme(entry.scheme.as_ref(), SchemeUse::RequiredWithVersion)?
            .ok_or(ProblemKind::SchemeMissing)?;
    Ok(ItemClassification {
        content: entry.text.clone(),
        scheme,
        scheme_version,
    })
}

/// A group the standard does not ask for was begun in the draft and lacks
/// what the group asks for. The problem is noted where the value was asked
/// for; this only says that no invoice can be made.
struct Incomplete;

/// A group the standard does not ask for: none where the draft holds none of
/// its terms, the group where it holds what the group asks for.
type Part<T> = Result<Option<T>, Incomplete>;

/// The place of an occurrence of a group inside the place given.
fn deeper(within: &[Occurrence], group: u16, index: usize) -> Vec<Occurrence> {
    let mut place = within.to_vec();
    place.push(Occurrence { group, index });
    place
}

/// The number of an invoice line that carries the reversed sign.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SignCarrier {
    /// The invoiced quantity.
    Quantity,
    /// The prices of one unit: net, gross and discount.
    Prices,
}

/// Which number of an invoice line carries the sign when the signs of a
/// credit note are reversed.
///
/// The net amount of a line is its quantity times the price of one unit, and
/// it is reversed with every amount. One of the two has to go with it, or
/// the line no longer adds up. It is the one the page prints negative: a
/// price that was printed negative would stay negative otherwise, and the
/// quantity would get a sign the page does not print.
///
/// | Invoiced quantity as written | Net price as written | Carries the sign                   |
/// |------------------------------|----------------------|------------------------------------|
/// | negative                     | positive or zero     | the quantity                       |
/// | positive or zero             | negative             | the prices                         |
/// | positive or zero             | positive or zero     | the quantity: a line the other way round |
/// | negative                     | negative             | the quantity                       |
/// | missing, or not a number     | any                  | the quantity                       |
/// | positive or zero             | missing, or not a number | the quantity                   |
fn sign_carrier(quantity: Option<Decimal>, net_price: Option<Decimal>) -> SignCarrier {
    let negative = |value: Option<Decimal>| {
        value.is_some_and(|value| value.is_sign_negative() && !value.is_zero())
    };
    if quantity.is_some() && !negative(quantity) && negative(net_price) {
        SignCarrier::Prices
    } else {
        SignCarrier::Quantity
    }
}

/// Builds an invoice from the entries of a draft.
pub struct Builder<'a> {
    reader: Reader<'a>,
    /// Whether the sign of every amount and of every invoiced quantity is
    /// reversed.
    reverse: bool,
    adjustments: Vec<Adjustment>,
}

impl<'a> Builder<'a> {
    /// A builder that reads the given entries and reverses the signs of a
    /// credit note where that is asked for.
    pub fn new(reader: Reader<'a>, reverse: bool) -> Self {
        Self {
            reader,
            reverse,
            adjustments: Vec::new(),
        }
    }

    /// What kept the invoice from being made, and what it states otherwise
    /// than the draft. Every entry no part took up is noted first.
    pub fn finish(mut self) -> (Vec<Problem>, Vec<Adjustment>) {
        self.reader.refuse_what_is_left();
        (self.reader.problems, self.adjustments)
    }

    /// The value of a term that occurs once where it stands.
    ///
    /// | Entry                                   | Asked for by the standard | Outcome            |
    /// |-----------------------------------------|---------------------------|--------------------|
    /// | none                                    | yes                       | none, noted missing |
    /// | none                                    | no                        | none               |
    /// | entries that contradict each other      | either                    | none, noted by the reader |
    /// | empty, or only spaces                   | either                    | none, noted blank  |
    /// | a text its kind does not read           | either                    | none, noted by its kind |
    /// | a text its kind reads                   | either                    | the value          |
    fn read<T>(
        &mut self,
        term: u16,
        within: &[Occurrence],
        asked_for: bool,
        kind: impl FnOnce(&Entry) -> Result<T, ProblemKind>,
    ) -> Option<T> {
        let entry = match self.reader.value(term, within) {
            Found::One(entry) => entry,
            Found::Conflict => return None,
            Found::Nothing => {
                if asked_for {
                    self.note(term, within, ProblemKind::Missing);
                }
                return None;
            }
        };
        self.typed(term, within, entry, kind)
    }

    fn typed<T>(
        &mut self,
        term: u16,
        within: &[Occurrence],
        entry: &Entry,
        kind: impl FnOnce(&Entry) -> Result<T, ProblemKind>,
    ) -> Option<T> {
        let read = if entry.text.trim().is_empty() {
            Err(ProblemKind::Blank)
        } else {
            kind(entry)
        };
        match read {
            Ok(value) => Some(value),
            Err(problem) => {
                self.note(term, within, problem);
                None
            }
        }
    }

    fn note(&mut self, term: u16, within: &[Occurrence], kind: ProblemKind) {
        self.reader.problem(Subject::Term(term), within, kind);
    }

    /// A value the standard asks for.
    fn required<T>(
        &mut self,
        term: u16,
        within: &[Occurrence],
        kind: fn(&Entry) -> Result<T, ProblemKind>,
    ) -> Option<T> {
        self.read(term, within, true, kind)
    }

    /// A value the standard does not ask for.
    fn optional<T>(
        &mut self,
        term: u16,
        within: &[Occurrence],
        kind: fn(&Entry) -> Result<T, ProblemKind>,
    ) -> Option<T> {
        self.read(term, within, false, kind)
    }

    /// Every value of a term that may occur several times where it stands.
    fn every<T>(
        &mut self,
        term: u16,
        within: &[Occurrence],
        kind: fn(&Entry) -> Result<T, ProblemKind>,
    ) -> Vec<T> {
        let mut values = Vec::new();
        for entry in self.reader.values(term, within) {
            values.extend(self.typed(term, within, entry, kind));
        }
        values
    }

    /// A number whose sign is reversed where that is asked for, and names the
    /// reversal. A value of zero has no sign to reverse.
    fn signed(
        &mut self,
        term: u16,
        within: &[Occurrence],
        asked_for: bool,
        reverse: bool,
    ) -> Option<Decimal> {
        let mut written = None;
        let value = self.read(term, within, asked_for, |entry| {
            let value = number(entry)?;
            if reverse && !value.is_zero() {
                written = Some(entry.text.clone());
                Ok(-value)
            } else {
                Ok(value)
            }
        })?;
        if let Some(written) = written {
            self.adjustments.push(Adjustment {
                term,
                within: within.to_vec(),
                reason: AdjustmentReason::CreditNoteSign,
                written,
            });
        }
        Some(value)
    }

    /// The number a term holds at a place, without taking its entries up or
    /// noting anything. None where the draft holds no number there.
    fn peeked(&self, term: u16, within: &[Occurrence]) -> Option<Decimal> {
        self.reader
            .peek(term, within)
            .and_then(|text| form::number(text).ok())
    }

    /// An amount. Its sign is reversed with those of a credit note.
    fn amount(&mut self, term: u16, within: &[Occurrence], asked_for: bool) -> Option<Amount> {
        let value = self.signed(term, within, asked_for, self.reverse)?;
        match amount_of(value) {
            Ok(amount) => Some(amount),
            Err(problem) => {
                self.note(term, within, problem);
                None
            }
        }
    }

    /// The whole invoice, or nothing where a part the standard asks for
    /// could not be made.
    pub fn invoice(&mut self, specification: &str) -> Option<Invoice> {
        let top: &[Occurrence] = &[];
        let number = self.required(bt::INVOICE_NUMBER, top, identifier);
        let issue_date = self.required(bt::INVOICE_ISSUE_DATE, top, day);
        let type_code = self.required(bt::INVOICE_TYPE_CODE, top, code);
        let currency_code = self.required(bt::INVOICE_CURRENCY_CODE, top, currency);
        let vat_accounting_currency =
            self.optional(bt::VAT_ACCOUNTING_CURRENCY_CODE, top, currency);
        let vat_point = self.vat_point();
        let payment_due_date = self.optional(bt::PAYMENT_DUE_DATE, top, day);
        let buyer_reference = self.optional(bt::BUYER_REFERENCE, top, plain);
        let project_reference = self.optional(bt::PROJECT_REFERENCE, top, plain);
        let contract_reference = self.optional(bt::CONTRACT_REFERENCE, top, plain);
        let purchase_order_reference = self.optional(bt::PURCHASE_ORDER_REFERENCE, top, plain);
        let sales_order_reference = self.optional(bt::SALES_ORDER_REFERENCE, top, plain);
        let receiving_advice_reference = self.optional(bt::RECEIVING_ADVICE_REFERENCE, top, plain);
        let despatch_advice_reference = self.optional(bt::DESPATCH_ADVICE_REFERENCE, top, plain);
        let tender_or_lot_reference = self.optional(bt::TENDER_OR_LOT_REFERENCE, top, plain);
        let invoiced_object = self.optional(bt::INVOICED_OBJECT_IDENTIFIER, top, optional_scheme);
        let buyer_accounting_reference = self.optional(bt::BUYER_ACCOUNTING_REFERENCE, top, plain);
        let payment_terms = self.optional(bt::PAYMENT_TERMS, top, plain);
        let notes = self.notes();
        let process_control = self.process_control(specification);
        let preceding_invoices = self.preceding_invoices();
        let seller = self.seller();
        let buyer = self.buyer();
        let payee = self.payee();
        let tax_representative = self.tax_representative();
        let delivery = self.delivery();
        let payment_instructions = self.payment_instructions();
        let allowances = self.document_adjustments(bg::ALLOWANCE, &ALLOWANCE);
        let charges = self.document_adjustments(bg::CHARGE, &CHARGE);
        let totals = self.totals();
        let vat_breakdown = self.vat_breakdown();
        let supporting_documents = self.supporting_documents();
        let lines = self.lines();

        Some(Invoice {
            number: number?,
            issue_date: issue_date?,
            type_code: type_code?,
            currency: currency_code?,
            vat_accounting_currency,
            vat_point,
            payment_due_date,
            buyer_reference,
            project_reference,
            contract_reference,
            purchase_order_reference,
            sales_order_reference,
            receiving_advice_reference,
            despatch_advice_reference,
            tender_or_lot_reference,
            invoiced_object,
            buyer_accounting_reference,
            payment_terms,
            notes,
            process_control: process_control?,
            preceding_invoices,
            seller: seller?,
            buyer: buyer?,
            payee: payee.ok()?,
            tax_representative: tax_representative.ok()?,
            delivery: delivery.ok()?,
            payment_instructions: payment_instructions.ok()?,
            allowances,
            charges,
            totals: totals?,
            vat_breakdown: vat_breakdown?,
            supporting_documents,
            lines: lines?,
        })
    }

    /// When VAT becomes accountable: the day or its code, never both.
    fn vat_point(&mut self) -> Option<VatPoint> {
        let date = self.optional(bt::VALUE_ADDED_TAX_POINT_DATE, &[], day);
        let code = self.optional(bt::VALUE_ADDED_TAX_POINT_DATE_CODE, &[], code);
        match (date, code) {
            (Some(_), Some(_)) => {
                self.note(
                    bt::VALUE_ADDED_TAX_POINT_DATE_CODE,
                    &[],
                    ProblemKind::BothVatPoints,
                );
                None
            }
            (Some(date), None) => Some(VatPoint::Date(date)),
            (None, Some(code)) => Some(VatPoint::Code(code)),
            (None, None) => None,
        }
    }

    fn notes(&mut self) -> Vec<InvoiceNote> {
        let mut notes = Vec::new();
        for index in self.reader.occurrences(bg::NOTE, &[]) {
            let within = deeper(&[], bg::NOTE, index);
            let subject_code = self.optional(bt::INVOICE_NOTE_SUBJECT_CODE, &within, code);
            let text = self.required(bt::INVOICE_NOTE, &within, plain);
            notes.extend(text.map(|text| InvoiceNote { subject_code, text }));
        }
        notes
    }

    /// The business process and the specification. The specification comes
    /// with the profile; an entry for it in the draft is refused.
    fn process_control(&mut self, specification: &str) -> Option<ProcessControl> {
        let business_process = self.optional(bt::BUSINESS_PROCESS_TYPE, &[], plain);
        if !self
            .reader
            .values(bt::SPECIFICATION_IDENTIFIER, &[])
            .is_empty()
        {
            self.note(
                bt::SPECIFICATION_IDENTIFIER,
                &[],
                ProblemKind::GivenByProfile,
            );
        }
        if specification.trim().is_empty() {
            self.note(bt::SPECIFICATION_IDENTIFIER, &[], ProblemKind::Missing);
            return None;
        }
        Some(ProcessControl {
            business_process,
            specification: Identifier(specification.to_owned()),
        })
    }

    fn preceding_invoices(&mut self) -> Vec<PrecedingInvoice> {
        let mut invoices = Vec::new();
        for index in self.reader.occurrences(bg::PRECEDING_INVOICE, &[]) {
            let within = deeper(&[], bg::PRECEDING_INVOICE, index);
            let reference = self.required(bt::PRECEDING_INVOICE_REFERENCE, &within, plain);
            let issue_date = self.optional(bt::PRECEDING_INVOICE_ISSUE_DATE, &within, day);
            invoices.extend(reference.map(|reference| PrecedingInvoice {
                reference,
                issue_date,
            }));
        }
        invoices
    }

    /// A postal address. Only its country is asked for.
    fn address(&mut self, terms: &AddressTerms, within: &[Occurrence]) -> Option<PostalAddress> {
        let line_1 = self.optional(terms.line_1, within, plain);
        let line_2 = self.optional(terms.line_2, within, plain);
        let line_3 = self.optional(terms.line_3, within, plain);
        let city = self.optional(terms.city, within, plain);
        let post_code = self.optional(terms.post_code, within, plain);
        let country_subdivision = self.optional(terms.country_subdivision, within, plain);
        let country = self.required(terms.country, within, country);
        Some(PostalAddress {
            line_1,
            line_2,
            line_3,
            city,
            post_code,
            country_subdivision,
            country: country?,
        })
    }

    /// A contact, where the draft holds one of its three terms.
    fn contact(&mut self, group: u16, terms: [u16; 3]) -> Option<Contact> {
        if !self.reader.holds(group, &[]) {
            return None;
        }
        let [point, telephone, email] = terms;
        Some(Contact {
            point: self.optional(point, &[], plain),
            telephone: self.optional(telephone, &[], plain),
            email: self.optional(email, &[], plain),
        })
    }

    fn seller(&mut self) -> Option<Seller> {
        let top: &[Occurrence] = &[];
        let name = self.required(bt::SELLER_NAME, top, plain);
        let trading_name = self.optional(bt::SELLER_TRADING_NAME, top, plain);
        let identifiers = self.every(bt::SELLER_IDENTIFIER, top, optional_scheme);
        let legal_registration = self.optional(
            bt::SELLER_LEGAL_REGISTRATION_IDENTIFIER,
            top,
            optional_scheme,
        );
        let vat_identifier = self.optional(bt::SELLER_VAT_IDENTIFIER, top, identifier);
        let tax_registration =
            self.optional(bt::SELLER_TAX_REGISTRATION_IDENTIFIER, top, identifier);
        let additional_legal_information =
            self.optional(bt::SELLER_ADDITIONAL_LEGAL_INFORMATION, top, plain);
        let electronic_address = self.optional(bt::SELLER_ELECTRONIC_ADDRESS, top, required_scheme);
        let address = self.address(&SELLER_ADDRESS, top);
        let contact = self.contact(
            bg::SELLER_CONTACT,
            [
                bt::SELLER_CONTACT_POINT,
                bt::SELLER_CONTACT_TELEPHONE_NUMBER,
                bt::SELLER_CONTACT_EMAIL_ADDRESS,
            ],
        );
        Some(Seller {
            name: name?,
            trading_name,
            identifiers,
            legal_registration,
            vat_identifier,
            tax_registration,
            additional_legal_information,
            electronic_address,
            address: address?,
            contact,
        })
    }

    fn buyer(&mut self) -> Option<Buyer> {
        let top: &[Occurrence] = &[];
        let name = self.required(bt::BUYER_NAME, top, plain);
        let trading_name = self.optional(bt::BUYER_TRADING_NAME, top, plain);
        let buyer_identifier = self.optional(bt::BUYER_IDENTIFIER, top, optional_scheme);
        let legal_registration = self.optional(
            bt::BUYER_LEGAL_REGISTRATION_IDENTIFIER,
            top,
            optional_scheme,
        );
        let vat_identifier = self.optional(bt::BUYER_VAT_IDENTIFIER, top, identifier);
        let electronic_address = self.optional(bt::BUYER_ELECTRONIC_ADDRESS, top, required_scheme);
        let address = self.address(&BUYER_ADDRESS, top);
        let contact = self.contact(
            bg::BUYER_CONTACT,
            [
                bt::BUYER_CONTACT_POINT,
                bt::BUYER_CONTACT_TELEPHONE_NUMBER,
                bt::BUYER_CONTACT_EMAIL_ADDRESS,
            ],
        );
        Some(Buyer {
            name: name?,
            trading_name,
            identifier: buyer_identifier,
            legal_registration,
            vat_identifier,
            electronic_address,
            address: address?,
            contact,
        })
    }

    /// A group the standard does not ask for: nothing where the draft holds
    /// none of its terms, the group where it holds what the group asks for,
    /// and no invoice where it holds the group in part.
    ///
    fn group<T>(
        &mut self,
        number: u16,
        within: &[Occurrence],
        build: impl FnOnce(&mut Self) -> Option<T>,
    ) -> Part<T> {
        if self.reader.holds(number, within) {
            build(self).map(Some).ok_or(Incomplete)
        } else {
            Ok(None)
        }
    }

    fn payee(&mut self) -> Part<Payee> {
        self.group(bg::PAYEE, &[], |builder| {
            let name = builder.required(bt::PAYEE_NAME, &[], plain);
            let payee_identifier = builder.optional(bt::PAYEE_IDENTIFIER, &[], optional_scheme);
            let legal_registration = builder.optional(
                bt::PAYEE_LEGAL_REGISTRATION_IDENTIFIER,
                &[],
                optional_scheme,
            );
            Some(Payee {
                name: name?,
                identifier: payee_identifier,
                legal_registration,
            })
        })
    }

    fn tax_representative(&mut self) -> Part<TaxRepresentative> {
        self.group(bg::TAX_REPRESENTATIVE, &[], |builder| {
            let name = builder.required(bt::SELLER_TAX_REPRESENTATIVE_NAME, &[], plain);
            let vat_identifier = builder.required(
                bt::SELLER_TAX_REPRESENTATIVE_VAT_IDENTIFIER,
                &[],
                identifier,
            );
            let address = builder.address(&TAX_REPRESENTATIVE_ADDRESS, &[]);
            Some(TaxRepresentative {
                name: name?,
                vat_identifier: vat_identifier?,
                address: address?,
            })
        })
    }

    /// A period, where the draft holds one of its two days.
    fn period(&mut self, group: u16, within: &[Occurrence], terms: [u16; 2]) -> Option<Period> {
        if !self.reader.holds(group, within) {
            return None;
        }
        let [start, end] = terms;
        Some(Period {
            start: self.optional(start, within, day),
            end: self.optional(end, within, day),
        })
    }

    fn delivery(&mut self) -> Part<DeliveryInformation> {
        self.group(bg::DELIVERY, &[], |builder| {
            let party_name = builder.optional(bt::DELIVER_TO_PARTY_NAME, &[], plain);
            let location =
                builder.optional(bt::DELIVER_TO_LOCATION_IDENTIFIER, &[], optional_scheme);
            let actual_date = builder.optional(bt::ACTUAL_DELIVERY_DATE, &[], day);
            let invoicing_period = builder.period(
                bg::INVOICING_PERIOD,
                &[],
                [
                    bt::INVOICING_PERIOD_START_DATE,
                    bt::INVOICING_PERIOD_END_DATE,
                ],
            );
            let address = builder.group(bg::DELIVERY_ADDRESS, &[], |builder| {
                builder.address(&DELIVERY_ADDRESS, &[])
            });
            Some(DeliveryInformation {
                party_name,
                location,
                actual_date,
                invoicing_period,
                address: address.ok()?,
            })
        })
    }

    fn payment_instructions(&mut self) -> Part<PaymentInstructions> {
        self.group(bg::PAYMENT, &[], |builder| {
            let means_code = builder.required(bt::PAYMENT_MEANS_TYPE_CODE, &[], code);
            let means_text = builder.optional(bt::PAYMENT_MEANS_TEXT, &[], plain);
            let remittance_information = builder.optional(bt::REMITTANCE_INFORMATION, &[], plain);
            let credit_transfers = builder.credit_transfers();
            let card = builder.group(bg::PAYMENT_CARD, &[], |builder| {
                let primary_account_number =
                    builder.required(bt::PAYMENT_CARD_PRIMARY_ACCOUNT_NUMBER, &[], plain);
                let holder_name = builder.optional(bt::PAYMENT_CARD_HOLDER_NAME, &[], plain);
                Some(PaymentCard {
                    primary_account_number: primary_account_number?,
                    holder_name,
                })
            });
            let direct_debit = builder.group(bg::DIRECT_DEBIT, &[], |builder| {
                Some(DirectDebit {
                    mandate_reference: builder.optional(
                        bt::MANDATE_REFERENCE_IDENTIFIER,
                        &[],
                        identifier,
                    ),
                    creditor_identifier: builder.optional(
                        bt::BANK_ASSIGNED_CREDITOR_IDENTIFIER,
                        &[],
                        identifier,
                    ),
                    debited_account: builder.optional(
                        bt::DEBITED_ACCOUNT_IDENTIFIER,
                        &[],
                        identifier,
                    ),
                })
            });
            Some(PaymentInstructions {
                means_code: means_code?,
                means_text,
                remittance_information,
                credit_transfers,
                card: card.ok()?,
                direct_debit: direct_debit.ok()?,
            })
        })
    }

    fn credit_transfers(&mut self) -> Vec<CreditTransfer> {
        let mut transfers = Vec::new();
        for index in self.reader.occurrences(bg::CREDIT_TRANSFER, &[]) {
            let within = deeper(&[], bg::CREDIT_TRANSFER, index);
            let account = self.required(bt::PAYMENT_ACCOUNT_IDENTIFIER, &within, identifier);
            let account_name = self.optional(bt::PAYMENT_ACCOUNT_NAME, &within, plain);
            let service_provider =
                self.optional(bt::PAYMENT_SERVICE_PROVIDER_IDENTIFIER, &within, identifier);
            transfers.extend(account.map(|account| CreditTransfer {
                account,
                account_name,
                service_provider,
            }));
        }
        transfers
    }

    fn document_adjustments(
        &mut self,
        group: u16,
        terms: &DocumentAdjustmentTerms,
    ) -> Vec<DocumentAdjustment> {
        let mut adjustments = Vec::new();
        for index in self.reader.occurrences(group, &[]) {
            let within = deeper(&[], group, index);
            let amount = self.amount(terms.amount, &within, true);
            let base_amount = self.amount(terms.base_amount, &within, false);
            let rate = self.optional(terms.percentage, &within, percentage);
            let category = self.required(terms.vat_category, &within, vat_category);
            let vat_rate = self.optional(terms.vat_rate, &within, percentage);
            let reason = self.optional(terms.reason, &within, plain);
            let reason_code = self.optional(terms.reason_code, &within, code);
            if let (Some(amount), Some(vat_category)) = (amount, category) {
                adjustments.push(DocumentAdjustment {
                    amount,
                    base_amount,
                    percentage: rate,
                    vat_category,
                    vat_rate,
                    reason,
                    reason_code,
                });
            }
        }
        adjustments
    }

    fn totals(&mut self) -> Option<DocumentTotals> {
        let top: &[Occurrence] = &[];
        let line_net_total = self.amount(bt::SUM_OF_INVOICE_LINE_NET_AMOUNT, top, true);
        let allowance_total = self.amount(bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL, top, false);
        let charge_total = self.amount(bt::SUM_OF_CHARGES_ON_DOCUMENT_LEVEL, top, false);
        let total_without_vat = self.amount(bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, top, true);
        let vat_total = self.amount(bt::INVOICE_TOTAL_VAT_AMOUNT, top, false);
        let vat_total_in_accounting_currency = self.amount(
            bt::INVOICE_TOTAL_VAT_AMOUNT_IN_ACCOUNTING_CURRENCY,
            top,
            false,
        );
        let total_with_vat = self.amount(bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, top, true);
        let paid = self.amount(bt::PAID_AMOUNT, top, false);
        let rounding = self.amount(bt::ROUNDING_AMOUNT, top, false);
        let due_for_payment = self.amount(bt::AMOUNT_DUE_FOR_PAYMENT, top, true);
        Some(DocumentTotals {
            line_net_total: line_net_total?,
            allowance_total,
            charge_total,
            total_without_vat: total_without_vat?,
            vat_total,
            vat_total_in_accounting_currency,
            total_with_vat: total_with_vat?,
            paid,
            rounding,
            due_for_payment: due_for_payment?,
        })
    }

    /// A list the standard asks at least one occurrence of.
    fn at_least_one<T>(&mut self, group: u16, occurrences: Vec<Option<T>>) -> Option<NonEmpty<T>> {
        if occurrences.is_empty() {
            self.reader
                .problem(Subject::Group(group), &[], ProblemKind::Missing);
        }
        NonEmpty::from_vec(occurrences.into_iter().collect::<Option<Vec<T>>>()?)
    }

    fn vat_breakdown(&mut self) -> Option<NonEmpty<VatBreakdown>> {
        let mut rows = Vec::new();
        for index in self.reader.occurrences(bg::VAT_BREAKDOWN, &[]) {
            let within = deeper(&[], bg::VAT_BREAKDOWN, index);
            let taxable_amount = self.amount(bt::VAT_CATEGORY_TAXABLE_AMOUNT, &within, true);
            let tax_amount = self.amount(bt::VAT_CATEGORY_TAX_AMOUNT, &within, true);
            let category = self.required(bt::VAT_CATEGORY_CODE, &within, vat_category);
            let rate = self.optional(bt::VAT_CATEGORY_RATE, &within, percentage);
            let exemption_reason = self.optional(bt::VAT_EXEMPTION_REASON_TEXT, &within, plain);
            let exemption_reason_code = self.optional(bt::VAT_EXEMPTION_REASON_CODE, &within, code);
            rows.push(match (taxable_amount, tax_amount, category) {
                (Some(taxable_amount), Some(tax_amount), Some(category)) => Some(VatBreakdown {
                    taxable_amount,
                    tax_amount,
                    category,
                    rate,
                    exemption_reason,
                    exemption_reason_code,
                }),
                _ => None,
            });
        }
        self.at_least_one(bg::VAT_BREAKDOWN, rows)
    }

    /// The supporting documents, without their attached files: a draft holds
    /// text, and a file is none.
    fn supporting_documents(&mut self) -> Vec<SupportingDocument> {
        let mut documents = Vec::new();
        for index in self.reader.occurrences(bg::SUPPORTING_DOCUMENT, &[]) {
            let within = deeper(&[], bg::SUPPORTING_DOCUMENT, index);
            let reference = self.required(bt::SUPPORTING_DOCUMENT_REFERENCE, &within, plain);
            let description = self.optional(bt::SUPPORTING_DOCUMENT_DESCRIPTION, &within, plain);
            let external_location = self.optional(bt::EXTERNAL_DOCUMENT_LOCATION, &within, plain);
            if !self
                .reader
                .values(bt::ATTACHED_DOCUMENT, &within)
                .is_empty()
            {
                self.note(bt::ATTACHED_DOCUMENT, &within, ProblemKind::NotSupported);
            }
            documents.extend(reference.map(|reference| SupportingDocument {
                reference,
                description,
                external_location,
                attachment: None,
            }));
        }
        documents
    }

    fn line_adjustments(
        &mut self,
        group: u16,
        terms: &LineAdjustmentTerms,
        line: &[Occurrence],
    ) -> Vec<LineAdjustment> {
        let mut adjustments = Vec::new();
        for index in self.reader.occurrences(group, line) {
            let within = deeper(line, group, index);
            let amount = self.amount(terms.amount, &within, true);
            let base_amount = self.amount(terms.base_amount, &within, false);
            let rate = self.optional(terms.percentage, &within, percentage);
            let reason = self.optional(terms.reason, &within, plain);
            let reason_code = self.optional(terms.reason_code, &within, code);
            adjustments.extend(amount.map(|amount| LineAdjustment {
                amount,
                base_amount,
                percentage: rate,
                reason,
                reason_code,
            }));
        }
        adjustments
    }

    fn item(&mut self, line: &[Occurrence]) -> Option<ItemInformation> {
        let name = self.required(bt::ITEM_NAME, line, plain);
        let description = self.optional(bt::ITEM_DESCRIPTION, line, plain);
        let seller_identifier = self.optional(bt::ITEM_SELLERS_IDENTIFIER, line, identifier);
        let buyer_identifier = self.optional(bt::ITEM_BUYERS_IDENTIFIER, line, identifier);
        let standard_identifier =
            self.optional(bt::ITEM_STANDARD_IDENTIFIER, line, required_scheme);
        let classifications = self.every(bt::ITEM_CLASSIFICATION_IDENTIFIER, line, classification);
        let country_of_origin = self.optional(bt::ITEM_COUNTRY_OF_ORIGIN, line, country);
        let mut attributes = Vec::new();
        for index in self.reader.occurrences(bg::ITEM_ATTRIBUTE, line) {
            let within = deeper(line, bg::ITEM_ATTRIBUTE, index);
            let attribute = self.required(bt::ITEM_ATTRIBUTE_NAME, &within, plain);
            let value = self.required(bt::ITEM_ATTRIBUTE_VALUE, &within, plain);
            if let (Some(name), Some(value)) = (attribute, value) {
                attributes.push(ItemAttribute { name, value });
            }
        }
        Some(ItemInformation {
            name: name?,
            description,
            seller_identifier,
            buyer_identifier,
            standard_identifier,
            classifications,
            country_of_origin,
            attributes,
        })
    }

    fn line(&mut self, line: &[Occurrence]) -> Option<InvoiceLine> {
        let line_identifier = self.required(bt::INVOICE_LINE_IDENTIFIER, line, identifier);
        let note = self.optional(bt::INVOICE_LINE_NOTE, line, plain);
        let object_identifier =
            self.optional(bt::INVOICE_LINE_OBJECT_IDENTIFIER, line, optional_scheme);
        // The net amount of the line is reversed with every amount. One of the
        // two numbers it is the product of goes with it.
        let carrier = sign_carrier(
            self.peeked(bt::INVOICED_QUANTITY, line),
            self.peeked(bt::ITEM_NET_PRICE, line),
        );
        let reverse_quantity = self.reverse && carrier == SignCarrier::Quantity;
        let reverse_prices = self.reverse && carrier == SignCarrier::Prices;
        let invoiced = self
            .signed(bt::INVOICED_QUANTITY, line, true, reverse_quantity)
            .map(Quantity);
        let unit = self.required(bt::INVOICED_QUANTITY_UNIT_OF_MEASURE_CODE, line, code);
        let net_amount = self.amount(bt::INVOICE_LINE_NET_AMOUNT, line, true);
        let purchase_order_line =
            self.optional(bt::REFERENCED_PURCHASE_ORDER_LINE_REFERENCE, line, plain);
        let buyer_accounting_reference =
            self.optional(bt::INVOICE_LINE_BUYER_ACCOUNTING_REFERENCE, line, plain);
        let period = self.period(
            bg::LINE_PERIOD,
            line,
            [
                bt::INVOICE_LINE_PERIOD_START_DATE,
                bt::INVOICE_LINE_PERIOD_END_DATE,
            ],
        );
        let allowances = self.line_adjustments(bg::LINE_ALLOWANCE, &LINE_ALLOWANCE, line);
        let charges = self.line_adjustments(bg::LINE_CHARGE, &LINE_CHARGE, line);
        // The three prices of one unit go together: the net price is the
        // gross price less the discount. The quantity they are the prices of
        // keeps its sign.
        let net_price = self
            .signed(bt::ITEM_NET_PRICE, line, true, reverse_prices)
            .map(UnitPriceAmount);
        let discount = self
            .signed(bt::ITEM_PRICE_DISCOUNT, line, false, reverse_prices)
            .map(UnitPriceAmount);
        let gross_price = self
            .signed(bt::ITEM_GROSS_PRICE, line, false, reverse_prices)
            .map(UnitPriceAmount);
        let base_quantity = self.optional(bt::ITEM_PRICE_BASE_QUANTITY, line, quantity);
        let base_quantity_unit = self.optional(
            bt::ITEM_PRICE_BASE_QUANTITY_UNIT_OF_MEASURE_CODE,
            line,
            code,
        );
        let category = self.required(bt::INVOICED_ITEM_VAT_CATEGORY_CODE, line, vat_category);
        let rate = self.optional(bt::INVOICED_ITEM_VAT_RATE, line, percentage);
        let item = self.item(line);
        Some(InvoiceLine {
            identifier: line_identifier?,
            note,
            object_identifier,
            quantity: invoiced?,
            unit: unit?,
            net_amount: net_amount?,
            purchase_order_line,
            buyer_accounting_reference,
            period,
            allowances,
            charges,
            price: PriceDetails {
                net_price: net_price?,
                discount,
                gross_price,
                base_quantity,
                base_quantity_unit,
            },
            vat: LineVat {
                category: category?,
                rate,
            },
            item: item?,
        })
    }

    fn lines(&mut self) -> Option<NonEmpty<InvoiceLine>> {
        let mut lines = Vec::new();
        for index in self.reader.occurrences(bg::LINE, &[]) {
            let within = deeper(&[], bg::LINE, index);
            lines.push(self.line(&within));
        }
        self.at_least_one(bg::LINE, lines)
    }
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use rust_decimal::Decimal;

    use super::{SignCarrier, sign_carrier};

    #[test]
    fn the_number_that_carries_the_sign_follows_its_table() {
        let number = |text: &str| Decimal::from_str(text).ok();
        let table = [
            (number("-2"), number("50"), SignCarrier::Quantity),
            (number("-2"), number("0"), SignCarrier::Quantity),
            (number("2"), number("-50"), SignCarrier::Prices),
            (number("0"), number("-50"), SignCarrier::Prices),
            (number("2"), number("50"), SignCarrier::Quantity),
            (number("0"), number("0"), SignCarrier::Quantity),
            (number("-2"), number("-50"), SignCarrier::Quantity),
            (None, number("-50"), SignCarrier::Quantity),
            (None, None, SignCarrier::Quantity),
            (number("2"), None, SignCarrier::Quantity),
        ];
        for (quantity, net_price, expected) in table {
            assert_eq!(
                sign_carrier(quantity, net_price),
                expected,
                "{quantity:?} {net_price:?}"
            );
        }
    }
}
