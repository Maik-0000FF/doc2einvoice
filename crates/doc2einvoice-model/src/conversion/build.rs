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
use crate::party::{Buyer, Contact, Payee, PostalAddress, Seller, TaxRepresentative};
use crate::payment::{CreditTransfer, DirectDebit, PaymentCard, PaymentInstructions};
use crate::totals::{DocumentAdjustment, DocumentTotals, VatBreakdown};
use crate::values::{
    Amount, Code, CountryCode, CurrencyCode, Date, Identifier, ItemClassification,
    OptionalSchemeIdentifier, Percentage, Quantity, RequiredSchemeIdentifier, UnitPriceAmount,
    VatCategory,
};

/// The identifier of the specification (BT-24), which the profile gives.
const SPECIFICATION: u16 = 24;
/// The code of the day VAT becomes accountable (BT-8), which excludes the day
/// itself (BT-7).
const VAT_POINT_DATE: u16 = 7;
const VAT_POINT_CODE: u16 = 8;
/// The attached file (BT-125), which a draft cannot hold.
const ATTACHMENT: u16 = 125;

/// The business groups that are read by their number here.
mod groups {
    pub const NOTE: u16 = 1;
    pub const PRECEDING_INVOICE: u16 = 3;
    pub const SELLER_CONTACT: u16 = 6;
    pub const BUYER_CONTACT: u16 = 9;
    pub const PAYEE: u16 = 10;
    pub const TAX_REPRESENTATIVE: u16 = 11;
    pub const DELIVERY: u16 = 13;
    pub const INVOICING_PERIOD: u16 = 14;
    pub const DELIVERY_ADDRESS: u16 = 15;
    pub const PAYMENT: u16 = 16;
    pub const CREDIT_TRANSFER: u16 = 17;
    pub const PAYMENT_CARD: u16 = 18;
    pub const DIRECT_DEBIT: u16 = 19;
    pub const ALLOWANCE: u16 = 20;
    pub const CHARGE: u16 = 21;
    pub const VAT_BREAKDOWN: u16 = 23;
    pub const SUPPORTING_DOCUMENT: u16 = 24;
    pub const LINE: u16 = 25;
    pub const LINE_PERIOD: u16 = 26;
    pub const LINE_ALLOWANCE: u16 = 27;
    pub const LINE_CHARGE: u16 = 28;
    pub const ITEM_ATTRIBUTE: u16 = 32;
}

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
    line_1: 35,
    line_2: 36,
    line_3: 162,
    city: 37,
    post_code: 38,
    country_subdivision: 39,
    country: 40,
};
const BUYER_ADDRESS: AddressTerms = AddressTerms {
    line_1: 50,
    line_2: 51,
    line_3: 163,
    city: 52,
    post_code: 53,
    country_subdivision: 54,
    country: 55,
};
const TAX_REPRESENTATIVE_ADDRESS: AddressTerms = AddressTerms {
    line_1: 64,
    line_2: 65,
    line_3: 164,
    city: 66,
    post_code: 67,
    country_subdivision: 68,
    country: 69,
};
const DELIVERY_ADDRESS: AddressTerms = AddressTerms {
    line_1: 75,
    line_2: 76,
    line_3: 165,
    city: 77,
    post_code: 78,
    country_subdivision: 79,
    country: 80,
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
    amount: 92,
    base_amount: 93,
    percentage: 94,
    vat_category: 95,
    vat_rate: 96,
    reason: 97,
    reason_code: 98,
};
const CHARGE: DocumentAdjustmentTerms = DocumentAdjustmentTerms {
    amount: 99,
    base_amount: 100,
    percentage: 101,
    vat_category: 102,
    vat_rate: 103,
    reason: 104,
    reason_code: 105,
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
    amount: 136,
    base_amount: 137,
    percentage: 138,
    reason: 139,
    reason_code: 140,
};
const LINE_CHARGE: LineAdjustmentTerms = LineAdjustmentTerms {
    amount: 141,
    base_amount: 142,
    percentage: 143,
    reason: 144,
    reason_code: 145,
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

fn unit_price(entry: &Entry) -> Result<UnitPriceAmount, ProblemKind> {
    number(entry).map(UnitPriceAmount)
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

    /// A number whose sign is reversed with those of a credit note, and
    /// names the reversal. A value of zero has no sign to reverse.
    fn signed(&mut self, term: u16, within: &[Occurrence], asked_for: bool) -> Option<Decimal> {
        let reverse = self.reverse;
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

    /// An amount. Its sign is reversed with those of a credit note.
    fn amount(&mut self, term: u16, within: &[Occurrence], asked_for: bool) -> Option<Amount> {
        let value = self.signed(term, within, asked_for)?;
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
        let number = self.required(1, top, identifier);
        let issue_date = self.required(2, top, day);
        let type_code = self.required(3, top, code);
        let currency_code = self.required(5, top, currency);
        let vat_accounting_currency = self.optional(6, top, currency);
        let vat_point = self.vat_point();
        let payment_due_date = self.optional(9, top, day);
        let buyer_reference = self.optional(10, top, plain);
        let project_reference = self.optional(11, top, plain);
        let contract_reference = self.optional(12, top, plain);
        let purchase_order_reference = self.optional(13, top, plain);
        let sales_order_reference = self.optional(14, top, plain);
        let receiving_advice_reference = self.optional(15, top, plain);
        let despatch_advice_reference = self.optional(16, top, plain);
        let tender_or_lot_reference = self.optional(17, top, plain);
        let invoiced_object = self.optional(18, top, optional_scheme);
        let buyer_accounting_reference = self.optional(19, top, plain);
        let payment_terms = self.optional(20, top, plain);
        let notes = self.notes();
        let process_control = self.process_control(specification);
        let preceding_invoices = self.preceding_invoices();
        let seller = self.seller();
        let buyer = self.buyer();
        let payee = self.payee();
        let tax_representative = self.tax_representative();
        let delivery = self.delivery();
        let payment_instructions = self.payment_instructions();
        let allowances = self.document_adjustments(groups::ALLOWANCE, &ALLOWANCE);
        let charges = self.document_adjustments(groups::CHARGE, &CHARGE);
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
        let date = self.optional(VAT_POINT_DATE, &[], day);
        let code = self.optional(VAT_POINT_CODE, &[], code);
        match (date, code) {
            (Some(_), Some(_)) => {
                self.note(VAT_POINT_CODE, &[], ProblemKind::BothVatPoints);
                None
            }
            (Some(date), None) => Some(VatPoint::Date(date)),
            (None, Some(code)) => Some(VatPoint::Code(code)),
            (None, None) => None,
        }
    }

    fn notes(&mut self) -> Vec<InvoiceNote> {
        let mut notes = Vec::new();
        for index in self.reader.occurrences(groups::NOTE, &[]) {
            let within = deeper(&[], groups::NOTE, index);
            let subject_code = self.optional(21, &within, code);
            let text = self.required(22, &within, plain);
            notes.extend(text.map(|text| InvoiceNote { subject_code, text }));
        }
        notes
    }

    /// The business process and the specification. The specification comes
    /// with the profile; an entry for it in the draft is refused.
    fn process_control(&mut self, specification: &str) -> Option<ProcessControl> {
        let business_process = self.optional(23, &[], plain);
        if !self.reader.values(SPECIFICATION, &[]).is_empty() {
            self.note(SPECIFICATION, &[], ProblemKind::GivenByProfile);
        }
        if specification.trim().is_empty() {
            self.note(SPECIFICATION, &[], ProblemKind::Missing);
            return None;
        }
        Some(ProcessControl {
            business_process,
            specification: Identifier(specification.to_owned()),
        })
    }

    fn preceding_invoices(&mut self) -> Vec<PrecedingInvoice> {
        let mut invoices = Vec::new();
        for index in self.reader.occurrences(groups::PRECEDING_INVOICE, &[]) {
            let within = deeper(&[], groups::PRECEDING_INVOICE, index);
            let reference = self.required(25, &within, plain);
            let issue_date = self.optional(26, &within, day);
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
        let name = self.required(27, top, plain);
        let trading_name = self.optional(28, top, plain);
        let identifiers = self.every(29, top, optional_scheme);
        let legal_registration = self.optional(30, top, optional_scheme);
        let vat_identifier = self.optional(31, top, identifier);
        let tax_registration = self.optional(32, top, identifier);
        let additional_legal_information = self.optional(33, top, plain);
        let electronic_address = self.optional(34, top, required_scheme);
        let address = self.address(&SELLER_ADDRESS, top);
        let contact = self.contact(groups::SELLER_CONTACT, [41, 42, 43]);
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
        let name = self.required(44, top, plain);
        let trading_name = self.optional(45, top, plain);
        let buyer_identifier = self.optional(46, top, optional_scheme);
        let legal_registration = self.optional(47, top, optional_scheme);
        let vat_identifier = self.optional(48, top, identifier);
        let electronic_address = self.optional(49, top, required_scheme);
        let address = self.address(&BUYER_ADDRESS, top);
        let contact = self.contact(groups::BUYER_CONTACT, [56, 57, 58]);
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
        self.group(groups::PAYEE, &[], |builder| {
            let name = builder.required(59, &[], plain);
            let payee_identifier = builder.optional(60, &[], optional_scheme);
            let legal_registration = builder.optional(61, &[], optional_scheme);
            Some(Payee {
                name: name?,
                identifier: payee_identifier,
                legal_registration,
            })
        })
    }

    fn tax_representative(&mut self) -> Part<TaxRepresentative> {
        self.group(groups::TAX_REPRESENTATIVE, &[], |builder| {
            let name = builder.required(62, &[], plain);
            let vat_identifier = builder.required(63, &[], identifier);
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
        self.group(groups::DELIVERY, &[], |builder| {
            let party_name = builder.optional(70, &[], plain);
            let location = builder.optional(71, &[], optional_scheme);
            let actual_date = builder.optional(72, &[], day);
            let invoicing_period = builder.period(groups::INVOICING_PERIOD, &[], [73, 74]);
            let address = builder.group(groups::DELIVERY_ADDRESS, &[], |builder| {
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
        self.group(groups::PAYMENT, &[], |builder| {
            let means_code = builder.required(81, &[], code);
            let means_text = builder.optional(82, &[], plain);
            let remittance_information = builder.optional(83, &[], plain);
            let credit_transfers = builder.credit_transfers();
            let card = builder.group(groups::PAYMENT_CARD, &[], |builder| {
                let primary_account_number = builder.required(87, &[], plain);
                let holder_name = builder.optional(88, &[], plain);
                Some(PaymentCard {
                    primary_account_number: primary_account_number?,
                    holder_name,
                })
            });
            let direct_debit = builder.group(groups::DIRECT_DEBIT, &[], |builder| {
                Some(DirectDebit {
                    mandate_reference: builder.optional(89, &[], identifier),
                    creditor_identifier: builder.optional(90, &[], identifier),
                    debited_account: builder.optional(91, &[], identifier),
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
        for index in self.reader.occurrences(groups::CREDIT_TRANSFER, &[]) {
            let within = deeper(&[], groups::CREDIT_TRANSFER, index);
            let account = self.required(84, &within, identifier);
            let account_name = self.optional(85, &within, plain);
            let service_provider = self.optional(86, &within, identifier);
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
        let line_net_total = self.amount(106, top, true);
        let allowance_total = self.amount(107, top, false);
        let charge_total = self.amount(108, top, false);
        let total_without_vat = self.amount(109, top, true);
        let vat_total = self.amount(110, top, false);
        let vat_total_in_accounting_currency = self.amount(111, top, false);
        let total_with_vat = self.amount(112, top, true);
        let paid = self.amount(113, top, false);
        let rounding = self.amount(114, top, false);
        let due_for_payment = self.amount(115, top, true);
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
        for index in self.reader.occurrences(groups::VAT_BREAKDOWN, &[]) {
            let within = deeper(&[], groups::VAT_BREAKDOWN, index);
            let taxable_amount = self.amount(116, &within, true);
            let tax_amount = self.amount(117, &within, true);
            let category = self.required(118, &within, vat_category);
            let rate = self.optional(119, &within, percentage);
            let exemption_reason = self.optional(120, &within, plain);
            let exemption_reason_code = self.optional(121, &within, code);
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
        self.at_least_one(groups::VAT_BREAKDOWN, rows)
    }

    /// The supporting documents, without their attached files: a draft holds
    /// text, and a file is none.
    fn supporting_documents(&mut self) -> Vec<SupportingDocument> {
        let mut documents = Vec::new();
        for index in self.reader.occurrences(groups::SUPPORTING_DOCUMENT, &[]) {
            let within = deeper(&[], groups::SUPPORTING_DOCUMENT, index);
            let reference = self.required(122, &within, plain);
            let description = self.optional(123, &within, plain);
            let external_location = self.optional(124, &within, plain);
            if !self.reader.values(ATTACHMENT, &within).is_empty() {
                self.note(ATTACHMENT, &within, ProblemKind::NotSupported);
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
        let name = self.required(153, line, plain);
        let description = self.optional(154, line, plain);
        let seller_identifier = self.optional(155, line, identifier);
        let buyer_identifier = self.optional(156, line, identifier);
        let standard_identifier = self.optional(157, line, required_scheme);
        let classifications = self.every(158, line, classification);
        let country_of_origin = self.optional(159, line, country);
        let mut attributes = Vec::new();
        for index in self.reader.occurrences(groups::ITEM_ATTRIBUTE, line) {
            let within = deeper(line, groups::ITEM_ATTRIBUTE, index);
            let attribute = self.required(160, &within, plain);
            let value = self.required(161, &within, plain);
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
        let line_identifier = self.required(126, line, identifier);
        let note = self.optional(127, line, plain);
        let object_identifier = self.optional(128, line, optional_scheme);
        // The invoiced quantity goes with the amounts: a credit note printed
        // with negative amounts counts its lines the same way.
        let invoiced = self.signed(129, line, true).map(Quantity);
        let unit = self.required(130, line, code);
        let net_amount = self.amount(131, line, true);
        let purchase_order_line = self.optional(132, line, plain);
        let buyer_accounting_reference = self.optional(133, line, plain);
        let period = self.period(groups::LINE_PERIOD, line, [134, 135]);
        let allowances = self.line_adjustments(groups::LINE_ALLOWANCE, &LINE_ALLOWANCE, line);
        let charges = self.line_adjustments(groups::LINE_CHARGE, &LINE_CHARGE, line);
        // The price of one unit and the quantity it is the price of keep
        // their signs: they say what one unit costs, not what was invoiced.
        let net_price = self.required(146, line, unit_price);
        let discount = self.optional(147, line, unit_price);
        let gross_price = self.optional(148, line, unit_price);
        let base_quantity = self.optional(149, line, quantity);
        let base_quantity_unit = self.optional(150, line, code);
        let category = self.required(151, line, vat_category);
        let rate = self.optional(152, line, percentage);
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
        for index in self.reader.occurrences(groups::LINE, &[]) {
            let within = deeper(&[], groups::LINE, index);
            lines.push(self.line(&within));
        }
        self.at_least_one(groups::LINE, lines)
    }
}
