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
use super::{Adjustment, AdjustmentReason, InvoiceProfile, Problem, ProblemKind, Subject};
use crate::delivery::{DeliveryInformation, Period};
use crate::draft::{Entry, Occurrence};
use crate::examples::CodeList;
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
use crate::terms::{Term, ValueForm, term_form};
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
    /// How the code of the reason is read: from the list of its kind.
    reason_codes: Reading<Code>,
}

const ALLOWANCE: DocumentAdjustmentTerms = DocumentAdjustmentTerms {
    amount: bt::DOCUMENT_LEVEL_ALLOWANCE_AMOUNT,
    base_amount: bt::DOCUMENT_LEVEL_ALLOWANCE_BASE_AMOUNT,
    percentage: bt::DOCUMENT_LEVEL_ALLOWANCE_PERCENTAGE,
    vat_category: bt::DOCUMENT_LEVEL_ALLOWANCE_VAT_CATEGORY_CODE,
    vat_rate: bt::DOCUMENT_LEVEL_ALLOWANCE_VAT_RATE,
    reason: bt::DOCUMENT_LEVEL_ALLOWANCE_REASON,
    reason_code: bt::DOCUMENT_LEVEL_ALLOWANCE_REASON_CODE,
    reason_codes: ALLOWANCE_REASON,
};
const CHARGE: DocumentAdjustmentTerms = DocumentAdjustmentTerms {
    amount: bt::DOCUMENT_LEVEL_CHARGE_AMOUNT,
    base_amount: bt::DOCUMENT_LEVEL_CHARGE_BASE_AMOUNT,
    percentage: bt::DOCUMENT_LEVEL_CHARGE_PERCENTAGE,
    vat_category: bt::DOCUMENT_LEVEL_CHARGE_VAT_CATEGORY_CODE,
    vat_rate: bt::DOCUMENT_LEVEL_CHARGE_VAT_RATE,
    reason: bt::DOCUMENT_LEVEL_CHARGE_REASON,
    reason_code: bt::DOCUMENT_LEVEL_CHARGE_REASON_CODE,
    reason_codes: CHARGE_REASON,
};

/// The business terms of an allowance or a charge on an invoice line.
struct LineAdjustmentTerms {
    amount: u16,
    base_amount: u16,
    percentage: u16,
    reason: u16,
    reason_code: u16,
    /// How the code of the reason is read: from the list of its kind.
    reason_codes: Reading<Code>,
}

const LINE_ALLOWANCE: LineAdjustmentTerms = LineAdjustmentTerms {
    amount: bt::INVOICE_LINE_ALLOWANCE_AMOUNT,
    base_amount: bt::INVOICE_LINE_ALLOWANCE_BASE_AMOUNT,
    percentage: bt::INVOICE_LINE_ALLOWANCE_PERCENTAGE,
    reason: bt::INVOICE_LINE_ALLOWANCE_REASON,
    reason_code: bt::INVOICE_LINE_ALLOWANCE_REASON_CODE,
    reason_codes: ALLOWANCE_REASON,
};
const LINE_CHARGE: LineAdjustmentTerms = LineAdjustmentTerms {
    amount: bt::INVOICE_LINE_CHARGE_AMOUNT,
    base_amount: bt::INVOICE_LINE_CHARGE_BASE_AMOUNT,
    percentage: bt::INVOICE_LINE_CHARGE_PERCENTAGE,
    reason: bt::INVOICE_LINE_CHARGE_REASON,
    reason_code: bt::INVOICE_LINE_CHARGE_REASON_CODE,
    reason_codes: CHARGE_REASON,
};

/// A value that stands beside no scheme, as its text.
fn plain(entry: &Entry) -> Result<String, ProblemKind> {
    form::scheme(entry.scheme.as_ref(), SchemeUse::None)?;
    Ok(entry.text.clone())
}

fn code(entry: &Entry) -> Result<Code, ProblemKind> {
    plain(entry).map(Code)
}

/// A code of a closed list, as the list writes it: the rule of the list
/// takes it with spaces around it, and a reason of an exemption in other
/// letters ([`CodeList::code_of`]).
fn listed(entry: &Entry, list: CodeList) -> Result<Code, ProblemKind> {
    list.code_of(&plain(entry)?)
        .map(|code| Code(code.to_owned()))
        .ok_or(ProblemKind::UnknownCode)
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

/// A form with the function that reads a value of it: the builder reads a
/// term only through the reading of its form.
struct Reading<T> {
    form: ValueForm,
    parse: fn(&Entry) -> Result<T, ProblemKind>,
}

// By hand: a derive would ask the value read to be `Copy` as well, and a
// reading holds only a form and a function.
impl<T> Clone for Reading<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Reading<T> {}

const TEXT: Reading<String> = Reading {
    form: ValueForm::Text,
    parse: plain,
};
const CODE: Reading<Code> = Reading {
    form: ValueForm::Code,
    parse: code,
};
const VAT_POINT_DATE: Reading<Code> = Reading {
    form: ValueForm::Listed(CodeList::VatPointDate),
    parse: |entry| listed(entry, CodeList::VatPointDate),
};
const NOTE_SUBJECT: Reading<Code> = Reading {
    form: ValueForm::Listed(CodeList::NoteSubject),
    parse: |entry| listed(entry, CodeList::NoteSubject),
};
const PAYMENT_MEANS: Reading<Code> = Reading {
    form: ValueForm::Listed(CodeList::PaymentMeans),
    parse: |entry| listed(entry, CodeList::PaymentMeans),
};
const ALLOWANCE_REASON: Reading<Code> = Reading {
    form: ValueForm::Listed(CodeList::AllowanceReason),
    parse: |entry| listed(entry, CodeList::AllowanceReason),
};
const CHARGE_REASON: Reading<Code> = Reading {
    form: ValueForm::Listed(CodeList::ChargeReason),
    parse: |entry| listed(entry, CodeList::ChargeReason),
};
const VAT_EXEMPTION_REASON: Reading<Code> = Reading {
    form: ValueForm::Listed(CodeList::VatExemptionReason),
    parse: |entry| listed(entry, CodeList::VatExemptionReason),
};
const IDENTIFIER: Reading<Identifier> = Reading {
    form: ValueForm::Identifier,
    parse: identifier,
};
const OPTIONAL_SCHEME: Reading<OptionalSchemeIdentifier> = Reading {
    form: ValueForm::OptionalScheme,
    parse: optional_scheme,
};
const REQUIRED_SCHEME: Reading<RequiredSchemeIdentifier> = Reading {
    form: ValueForm::RequiredScheme,
    parse: required_scheme,
};
const CLASSIFICATION: Reading<ItemClassification> = Reading {
    form: ValueForm::Classification,
    parse: classification,
};
const CURRENCY: Reading<CurrencyCode> = Reading {
    form: ValueForm::Currency,
    parse: currency,
};
const COUNTRY: Reading<CountryCode> = Reading {
    form: ValueForm::Country,
    parse: country,
};
const VAT_CATEGORY: Reading<VatCategory> = Reading {
    form: ValueForm::VatCategory,
    parse: vat_category,
};
const DATE: Reading<Date> = Reading {
    form: ValueForm::Date,
    parse: day,
};
const PERCENTAGE: Reading<Percentage> = Reading {
    form: ValueForm::Percentage,
    parse: percentage,
};
const PRICE: Reading<UnitPriceAmount> = Reading {
    form: ValueForm::Price,
    parse: price,
};
const BASE_QUANTITY: Reading<Quantity> = Reading {
    form: ValueForm::BaseQuantity,
    parse: base_quantity,
};

/// An amount as a value on its own: a number with at most two decimal
/// places. Its sign is the conversion's to settle, with the other values.
fn amount_alone(entry: &Entry) -> Result<Amount, ProblemKind> {
    amount_of(number(entry)?)
}

/// The number an amount written in a draft is, read as the conversion reads an
/// amount; none where it reads none. What else compares or weighs an amount,
/// such as the tax law with a small amount, reads it here, so that it judges
/// a text as the conversion does.
///
/// | Text                               | Number                          |
/// |------------------------------------|---------------------------------|
/// | `100`, `100.0`, `100.00`, `-100`   | the number                      |
/// | ` 100 `                            | none: a draft writes no space   |
/// | `1,50`, `abc`, empty               | none                            |
/// | `1.234`                            | none: more than two decimal places |
#[must_use]
pub fn amount_value(text: &str) -> Option<Decimal> {
    form::number(text)
        .ok()
        .filter(|value| amount_of(*value).is_ok())
}

impl ValueForm {
    /// Whether a value that is neither empty nor of spaces alone has this
    /// form, read by the same function the builder reads it with.
    ///
    /// # Errors
    ///
    /// The problem the builder notes for the value.
    pub fn check(self, entry: &Entry) -> Result<(), ProblemKind> {
        match self {
            Self::Text => plain(entry).map(drop),
            Self::Code => code(entry).map(drop),
            Self::Listed(list) => listed(entry, list).map(drop),
            Self::Identifier => identifier(entry).map(drop),
            Self::OptionalScheme => optional_scheme(entry).map(drop),
            Self::RequiredScheme => required_scheme(entry).map(drop),
            Self::Classification => classification(entry).map(drop),
            Self::Currency => currency(entry).map(drop),
            Self::Country => country(entry).map(drop),
            Self::VatCategory => vat_category(entry).map(drop),
            Self::Date => day(entry).map(drop),
            Self::Percentage => percentage(entry).map(drop),
            Self::Amount => amount_alone(entry).map(drop),
            Self::Quantity => number(entry).map(drop),
            Self::Price => price(entry).map(drop),
            Self::BaseQuantity => base_quantity(entry).map(drop),
            Self::GivenByProfile => Err(ProblemKind::GivenByProfile),
            Self::NotSupported => Err(ProblemKind::NotSupported),
        }
    }
}

/// Whether a value the user gives for a business term is one the conversion
/// takes, judged as the conversion judges it: by the form of the term
/// ([`Term::form`]) and by what the profile gives. Asked for a value that is
/// not empty: an emptied field holds no value at all. Rules over several
/// values (the signs of a credit note, the totals) stay the conversion's.
///
/// | Term, form                              | Value                         | Outcome                    |
/// |-----------------------------------------|-------------------------------|----------------------------|
/// | any                                     | only spaces                   | blank                      |
/// | BT-24                                   | any                           | given by the profile       |
/// | BT-23, the profile states a process     | any                           | given by the profile       |
/// | BT-23, the profile states none          | `urn:fdc:peppol.eu:2017:poacc:billing:01:1.0` | taken      |
/// | date                                    | `2026-11-21`                  | taken                      |
/// | date                                    | `21.11.2026`, `2026-02-30`    | not a date: the field turns the notation of the user into this form first; arriving raw, it is none |
/// | amount                                  | `100`, `-100`, `100.50`       | taken: the sign is the conversion's, also with 381 and 384 |
/// | amount                                  | `1,50`, `abc`                 | not a number               |
/// | amount                                  | `1.234`                       | too many decimals          |
/// | quantity                                | `-2`, `2.5`                   | taken                      |
/// | price                                   | `0`, `-0`, `12.5`             | taken                      |
/// | price                                   | `-1`                          | negative price             |
/// | base quantity                           | `0`, `-1`                     | base quantity not positive |
/// | percentage                              | `19`, `7.5`                   | taken                      |
/// | currency, country, VAT category         | `EUR`, `DE`, `S`              | taken                      |
/// | currency, country, VAT category         | `EURO`, `Deutschland`, `X`    | unknown code               |
/// | code of no closed list (BT-3, BT-130)   | `999`                         | taken                      |
/// | code of a closed list (BT-81)           | `58`, ` 58 `                  | taken, as the rule takes it |
/// | code of a closed list (BT-81)           | `999`, `5 8`                  | unknown code               |
/// | reason of an exemption (BT-121)         | `vatex-eu-ae`                 | taken: its rule ignores case |
/// | reason of a charge (BT-105)             | `fc`                          | unknown code: its rule compares the letters as they are |
/// | date VAT is due on (BT-8)               | `29`, a code of the CII syntax | unknown code: a draft holds the codes of the model |
/// | identifier without a scheme             | beside a scheme               | scheme not allowed         |
/// | identifier, scheme required             | beside none                   | scheme missing             |
/// | identifier, scheme required             | beside a scheme with a version | scheme version not allowed |
/// | identifier, scheme optional             | beside a scheme of spaces     | scheme blank               |
/// | classification                          | beside a scheme without a version | taken                  |
/// | classification                          | beside none                   | scheme missing             |
/// | BT-125                                  | any                           | not supported              |
///
/// # Errors
///
/// The problem the conversion notes for the value.
pub fn check_value(
    term: &Term,
    entry: &Entry,
    profile: &InvoiceProfile<'_>,
) -> Result<(), ProblemKind> {
    if entry.text.trim().is_empty() {
        return Err(ProblemKind::Blank);
    }
    if term.number == bt::BUSINESS_PROCESS_TYPE && profile.business_process.is_some() {
        return Err(ProblemKind::GivenByProfile);
    }
    term.form.check(entry)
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

/// A price of one unit: the net price, the gross price, or the discount
/// between the two.
///
/// A negative price is refused, on every invoice. The standard forbids a
/// negative net price and a negative gross price (BR-27, BR-28). It has no
/// rule on the sign of the discount; that one is refused here by a decision
/// of this conversion: with a negative discount it is not settled which of
/// the three prices the page meant with which sign, and the conversion
/// settles nothing the page does not.
///
/// Whoever shows the draft has the line corrected. The conversion does not
/// reverse a price, not even with the signs of a credit note: the prices say
/// what one unit costs, and nothing printed says a negative one was meant
/// the other way round.
///
/// The price is not corrected alone. Price and invoiced quantity together
/// make the net amount of the line: a line printed as one unit at -50.00 whose
/// price alone is set to 50.00 makes its net amount with the other sign, and
/// is refused for that ([`signs_disagree`]).
///
/// | Price as written          | Outcome                         |
/// |---------------------------|---------------------------------|
/// | positive                  | the price                       |
/// | zero, also written `-0`   | the price, zero                 |
/// | negative                  | refused: negative price         |
/// | not a number              | refused: not a number           |
/// | beside a scheme           | refused: scheme not allowed     |
/// | empty, or only spaces     | not asked here: refused before, as blank |
/// | missing                   | not asked here: none, or missing where the standard asks for the price |
fn price(entry: &Entry) -> Result<UnitPriceAmount, ProblemKind> {
    let value = number(entry)?;
    if value.is_sign_negative() && !value.is_zero() {
        return Err(ProblemKind::NegativePrice);
    }
    Ok(UnitPriceAmount(value))
}

/// The quantity the price of one unit is for (BT-149).
///
/// The price is divided by it, and a price for no units or for less than
/// none says nothing: XRechnung and Peppol ask for a number above zero
/// (PEPPOL-EN16931-R121), and so does this conversion on every invoice. It
/// keeps its sign with a credit note, like the prices it belongs to.
///
/// | Base quantity as written   | Outcome                              |
/// |----------------------------|--------------------------------------|
/// | positive                   | the quantity                         |
/// | zero, also `-0` and `0.00` | refused: base quantity not positive  |
/// | negative                   | refused: base quantity not positive  |
/// | not a number               | refused: not a number                |
/// | beside a scheme            | refused: scheme not allowed          |
/// | empty, or only spaces      | not asked here: refused before, as blank |
/// | missing                    | not asked here: none, the price is for one unit |
fn base_quantity(entry: &Entry) -> Result<Quantity, ProblemKind> {
    let value = number(entry)?;
    if value.is_sign_negative() || value.is_zero() {
        return Err(ProblemKind::BaseQuantityNotPositive);
    }
    Ok(Quantity(value))
}

/// How far quantity and price of a line may be off its net amount and still
/// give it: 0.02, in every currency. It is the tolerance of the rule that
/// checks the product (PEPPOL-EN16931-R120), which is wider for one currency;
/// the narrower one refuses less, never more.
const LINE_SUM_TOLERANCE: Decimal = Decimal::from_parts(2, 0, 0, false, 2);

/// The business terms whose values make the net amount of a line: the
/// invoiced quantity, the net amount, the net price, the quantity the price
/// is for, and the amounts of the allowances and charges of the line.
const LINE_SUM_TERMS: [u16; 6] = [
    bt::INVOICED_QUANTITY,
    bt::INVOICE_LINE_NET_AMOUNT,
    bt::ITEM_NET_PRICE,
    bt::ITEM_PRICE_BASE_QUANTITY,
    bt::INVOICE_LINE_ALLOWANCE_AMOUNT,
    bt::INVOICE_LINE_CHARGE_AMOUNT,
];

/// The numbers of an invoice line that make its net amount, as the invoice
/// states them.
struct LineSum {
    net_amount: Decimal,
    quantity: Decimal,
    net_price: Decimal,
    /// The quantity the price is for; one where the line names none.
    base_quantity: Decimal,
    charges: Decimal,
    allowances: Decimal,
}

/// The numbers that make the net amount of a line, where the line states
/// all of them: none where one the standard asks for is missing, or where
/// the charges or the allowances sum to more than a number holds.
fn line_sum(
    quantity: Option<Quantity>,
    net_amount: Option<Amount>,
    net_price: Option<UnitPriceAmount>,
    base_quantity: Option<Quantity>,
    charges: &[LineAdjustment],
    allowances: &[LineAdjustment],
) -> Option<LineSum> {
    let amounts_of = |adjustments: &[LineAdjustment]| {
        sum_of(
            adjustments
                .iter()
                .map(|adjustment| Some(adjustment.amount.value())),
        )
    };
    Some(LineSum {
        net_amount: net_amount?.value(),
        quantity: quantity?.0,
        net_price: net_price?.0,
        base_quantity: base_quantity.map_or(Decimal::ONE, |base| base.0),
        charges: amounts_of(charges)?,
        allowances: amounts_of(allowances)?,
    })
}

/// Whether two amounts are within the tolerance of each other. They are not
/// where their difference is beyond what a number holds.
fn within_tolerance(one: Decimal, other: Decimal) -> bool {
    one.checked_sub(other)
        .is_some_and(|difference| difference.abs() <= LINE_SUM_TOLERANCE)
}

/// Whether quantity and price of a line make its net amount with the other
/// sign.
///
/// The net amount of a line is its quantity times the price of one unit,
/// plus its charges, less its allowances. Only the sign is asked here: a
/// line that gives its net amount the other way round was corrected in part,
/// as a credit note line whose negative price alone was set right. The
/// product is held against the net amount with a tolerance, because a page
/// may print a rounded price. Any other difference is left to the rule that
/// checks the product, where the profile has such a rule: EN 16931 has none,
/// XRechnung warns (PEPPOL-EN16931-R120).
///
/// | Net amount            | Quantity, price, charges and allowances give | Disagree |
/// |-----------------------|----------------------------------------------|----------|
/// | any                   | the net amount, within the tolerance         | no       |
/// | beyond the tolerance  | the net amount with the other sign, within the tolerance | yes |
/// | up to half the tolerance, either way | the net amount with the other sign | no: both signs lie within the tolerance |
/// | zero                  | anything                                     | no: zero has no sign |
/// | any                   | another amount                               | no: left to the rule, where the profile has one |
/// | any                   | nothing, the base quantity being zero        | no: refused where it is read |
/// | any                   | nothing, being beyond what a number holds    | no: nothing to hold against |
fn signs_disagree(line: &LineSum) -> bool {
    if line.base_quantity.is_zero() {
        return false;
    }
    let made = line
        .net_price
        .checked_div(line.base_quantity)
        .and_then(|price| price.checked_mul(line.quantity))
        .and_then(|product| product.checked_add(line.charges))
        .and_then(|sum| sum.checked_sub(line.allowances));
    made.is_some_and(|made| {
        within_tolerance(made, -line.net_amount) && !within_tolerance(made, line.net_amount)
    })
}

/// What the totals say about the sign of a value they are made with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sign {
    /// The value stands as the draft holds it.
    AsWritten,
    /// The value stands with the other sign.
    Reversed,
    /// Neither sign makes the totals add up.
    Unsettled,
}

/// The sign of a value that is taken off a sum, settled by the result the
/// page prints: `result = sum - value`.
///
/// Many pages print the sum of allowances and the paid amount with a minus,
/// and the standard takes both off as positive values. Which way a page
/// means its value is read from its own totals, and from nothing else: the
/// value is reversed only where the reversed one alone makes them add up.
/// Each number is given as the draft holds it, before the signs of a credit
/// note are reversed; reversing all of them leaves the outcome as it is.
///
/// | Value        | Adds up as written | Adds up reversed | Sign       |
/// |--------------|--------------------|------------------|------------|
/// | zero         | either             | either           | as written |
/// | not zero     | yes                | no               | as written |
/// | not zero     | no                 | yes              | reversed   |
/// | not zero     | no                 | no               | unsettled  |
/// | not zero     | yes                | yes              | cannot be: the two differ by twice the value |
/// | none         | not asked          | not asked        | as written: nothing to settle |
/// | any, without a result or a sum | not asked | not asked | as written: what is missing is named where it is read |
/// | any, one of the three being no amount | not asked | not asked | as written: it is named where it is read |
/// | any, the sum less or plus the value being beyond what a number holds | not asked | not asked | as written: nothing is settled |
fn sign_by_totals(result: Option<Decimal>, sum: Option<Decimal>, value: Option<Decimal>) -> Sign {
    let (Some(result), Some(sum), Some(value)) = (result, sum, value) else {
        return Sign::AsWritten;
    };
    if value.is_zero() {
        return Sign::AsWritten;
    }
    let (Some(as_written), Some(reversed)) = (sum.checked_sub(value), sum.checked_add(value))
    else {
        return Sign::AsWritten;
    };
    if result == as_written {
        Sign::AsWritten
    } else if result == reversed {
        Sign::Reversed
    } else {
        Sign::Unsettled
    }
}

/// The sum of numbers a draft holds: none where one of them is none, and
/// none where the sum is beyond what a number holds. A draft may hold any
/// number, and what cannot be reckoned with settles nothing.
fn sum_of(numbers: impl IntoIterator<Item = Option<Decimal>>) -> Option<Decimal> {
    numbers
        .into_iter()
        .try_fold(Decimal::ZERO, |sum, number| sum.checked_add(number?))
}

/// The sign of the single allowances, settled by their sum: the sum of
/// allowances is the sum of every allowance (BR-CO-11).
///
/// A page that prints its sum of allowances with a minus mostly prints each
/// allowance the same way. They are reversed all together, and only where
/// that alone makes them give their sum, taken with the sign the totals
/// settled for it. Both numbers are given as the draft holds them.
///
/// | Sum of allowances | The allowances sum to          | Sign       |
/// |-------------------|--------------------------------|------------|
/// | a number          | the same                       | as written |
/// | a number          | the same with the other sign   | reversed   |
/// | zero              | zero                           | as written |
/// | a number          | another amount                 | as written: left to the rule |
/// | none              | anything                       | as written: nothing to hold them against |
/// | any               | nothing, one of them being no amount | as written: it is named where it is read |
/// | any               | nothing, their sum being beyond what a number holds | as written: nothing is settled |
fn sign_by_sum(sum: Option<Decimal>, parts: Option<Decimal>) -> Sign {
    match (sum, parts) {
        (Some(sum), Some(parts)) if parts != sum && -parts == sum => Sign::Reversed,
        _ => Sign::AsWritten,
    }
}

/// The sign of the amount an allowance is taken of, given the sign settled
/// for the allowance: it is reversed with its allowance only where the page
/// prints both with the same sign. Both numbers are given as the draft holds
/// them.
///
/// | Allowance says | Allowance | Taken of | Sign of what it is taken of |
/// |----------------|-----------|----------|-----------------------------|
/// | reversed       | -10       | -100     | reversed: printed like its allowance |
/// | reversed       | -10       | 100      | as written: it carries no minus to take away |
/// | reversed       | 10        | -100     | as written: likewise, the other way round |
/// | reversed       | -10       | 0        | as written: zero has no sign |
/// | reversed       | none      | 100      | as written: nothing to hold it against |
/// | reversed       | -10       | none     | as written: there is none |
/// | as written     | any       | any      | as written                  |
/// | unsettled      | any       | any      | unsettled, which is read as written |
fn base_sign(allowance: Sign, amount: Option<Decimal>, base: Option<Decimal>) -> Sign {
    let alike = matches!(
        (amount, base),
        (Some(amount), Some(base))
            if !amount.is_zero()
                && !base.is_zero()
                && amount.is_sign_negative() == base.is_sign_negative()
    );
    match allowance {
        Sign::Reversed if !alike => Sign::AsWritten,
        sign => sign,
    }
}

/// Builds an invoice from the entries of a draft.
pub struct Builder<'a> {
    reader: Reader<'a>,
    /// Whether the signs of a credit note are reversed: that of every amount
    /// and of every invoiced quantity, all together. A price of one unit is
    /// never reversed; a negative one is refused on every invoice.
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

    /// A value the standard asks for, read in the form of its term.
    fn required<T>(&mut self, term: u16, within: &[Occurrence], reading: Reading<T>) -> Option<T> {
        Self::in_form(term, reading.form);
        self.read(term, within, true, reading.parse)
    }

    /// A value the standard does not ask for, read in the form of its term.
    fn optional<T>(&mut self, term: u16, within: &[Occurrence], reading: Reading<T>) -> Option<T> {
        Self::in_form(term, reading.form);
        self.read(term, within, false, reading.parse)
    }

    /// Fails a test where a term is read in another form than its own: the
    /// form of a term (`term_form`) and the reading the builder takes it
    /// through are kept together by this. Every place a term is read runs in
    /// a test of a draft that holds every term.
    fn in_form(term: u16, form: ValueForm) {
        debug_assert_eq!(
            term_form(term),
            Some(form),
            "BT-{term} read in another form"
        );
    }

    /// Every value of a term that may occur several times where it stands.
    fn every<T>(&mut self, term: u16, within: &[Occurrence], reading: Reading<T>) -> Vec<T> {
        Self::in_form(term, reading.form);
        let mut values = Vec::new();
        for entry in self.reader.values(term, within) {
            values.extend(self.typed(term, within, entry, reading.parse));
        }
        values
    }

    /// A quantity whose sign is reversed with those of a credit note, and
    /// names the reversal. A value of zero has no sign to reverse.
    fn signed(&mut self, term: u16, within: &[Occurrence], asked_for: bool) -> Option<Decimal> {
        Self::in_form(term, ValueForm::Quantity);
        self.signed_as(term, within, asked_for, Sign::AsWritten)
    }

    /// A number whose sign follows the credit note and what the totals say
    /// about it. Each reversal is named with its reason; a value of zero has
    /// no sign to reverse.
    ///
    /// | Credit note reversed | Totals say | Value stated | Named as                |
    /// |----------------------|------------|--------------|-------------------------|
    /// | no                   | as written | as written   | nothing                 |
    /// | yes                  | as written | reversed     | sign of the credit note |
    /// | no                   | reversed   | reversed     | sign by the totals      |
    /// | yes                  | reversed   | as written   | nothing: the two reversals undo each other |
    /// | either               | unsettled  | as for "as written" | nothing: the totals are refused where they are read |
    fn signed_as(
        &mut self,
        term: u16,
        within: &[Occurrence],
        asked_for: bool,
        sign: Sign,
    ) -> Option<Decimal> {
        let written = self.read(term, within, asked_for, |entry| {
            number(entry).map(|value| (value, entry.text.clone()))
        });
        let (value, text) = written?;
        if value.is_zero() {
            return Some(value);
        }
        let reason = match (self.reverse, sign == Sign::Reversed) {
            (false, false) | (true, true) => return Some(value),
            (true, false) => AdjustmentReason::CreditNoteSign,
            (false, true) => AdjustmentReason::SignByTotals,
        };
        self.adjustments.push(Adjustment {
            term,
            within: within.to_vec(),
            reason,
            written: text,
        });
        Some(-value)
    }

    /// An amount. Its sign is reversed with those of a credit note.
    fn amount(&mut self, term: u16, within: &[Occurrence], asked_for: bool) -> Option<Amount> {
        self.amount_as(term, within, asked_for, Sign::AsWritten)
    }

    /// An amount whose sign follows the credit note and what the totals say
    /// about it.
    fn amount_as(
        &mut self,
        term: u16,
        within: &[Occurrence],
        asked_for: bool,
        sign: Sign,
    ) -> Option<Amount> {
        Self::in_form(term, ValueForm::Amount);
        let value = self.signed_as(term, within, asked_for, sign)?;
        match amount_of(value) {
            Ok(amount) => Some(amount),
            Err(problem) => {
                self.note(term, within, problem);
                None
            }
        }
    }

    /// An amount as the draft holds it, without taking it up: none where the
    /// draft holds none, contradicts itself, or holds no amount.
    fn written_amount(&self, term: u16, within: &[Occurrence]) -> Option<Decimal> {
        self.reader
            .peek(term, within)
            .and_then(|text| form::number(text).ok())
            .filter(|value| amount_of(*value).is_ok())
    }

    /// A total the standard does not ask for, as the draft holds it: zero
    /// where the draft holds none, and none where it holds no amount.
    fn written_or_zero(&self, term: u16) -> Option<Decimal> {
        match self.reader.peek(term, &[]) {
            Some(_) => self.written_amount(term, &[]),
            None => Some(Decimal::ZERO),
        }
    }

    /// What the total without VAT says about the sign of the sum of
    /// allowances: it is the sum of the lines, less the allowances, plus the
    /// charges (BR-CO-13).
    fn allowance_total_sign(&self) -> Sign {
        sign_by_totals(
            self.written_amount(bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, &[]),
            sum_of([
                self.written_amount(bt::SUM_OF_INVOICE_LINE_NET_AMOUNT, &[]),
                self.written_or_zero(bt::SUM_OF_CHARGES_ON_DOCUMENT_LEVEL),
            ]),
            self.written_amount(bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL, &[]),
        )
    }

    /// What the amount due says about the sign of the paid amount: it is the
    /// total with VAT, less what is paid, plus the rounding amount
    /// (BR-CO-16).
    fn paid_sign(&self) -> Sign {
        sign_by_totals(
            self.written_amount(bt::AMOUNT_DUE_FOR_PAYMENT, &[]),
            sum_of([
                self.written_amount(bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, &[]),
                self.written_or_zero(bt::ROUNDING_AMOUNT),
            ]),
            self.written_amount(bt::PAID_AMOUNT, &[]),
        )
    }

    /// What the sum of allowances says about the sign of the single
    /// allowances, at the occurrences given ([`sign_by_sum`]).
    fn allowance_amounts_sign(&self, occurrences: &[usize]) -> Sign {
        let written = self.written_amount(bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL, &[]);
        let sum = match self.allowance_total_sign() {
            Sign::AsWritten => written,
            Sign::Reversed => written.map(|sum| -sum),
            Sign::Unsettled => None,
        };
        let parts = sum_of(occurrences.iter().map(|index| {
            self.written_amount(
                bt::DOCUMENT_LEVEL_ALLOWANCE_AMOUNT,
                &deeper(&[], bg::ALLOWANCE, *index),
            )
        }));
        sign_by_sum(sum, parts)
    }

    /// Refuses totals that add up with neither sign of the value taken off
    /// them. Every total of the sum the draft holds is named, the value
    /// among them: nothing says which of them is not what the page prints.
    fn refuse_unsettled(&mut self, sign: Sign, totals: [u16; 4]) {
        if sign != Sign::Unsettled {
            return;
        }
        for term in totals {
            if self.reader.peek(term, &[]).is_some() {
                self.note(term, &[], ProblemKind::TotalsDoNotAddUp);
            }
        }
    }

    /// The whole invoice, or nothing where a part the standard asks for
    /// could not be made.
    pub fn invoice(&mut self, profile: &InvoiceProfile<'_>) -> Option<Invoice> {
        let top: &[Occurrence] = &[];
        let number = self.required(bt::INVOICE_NUMBER, top, IDENTIFIER);
        let issue_date = self.required(bt::INVOICE_ISSUE_DATE, top, DATE);
        let type_code = self.required(bt::INVOICE_TYPE_CODE, top, CODE);
        let currency_code = self.required(bt::INVOICE_CURRENCY_CODE, top, CURRENCY);
        let vat_accounting_currency =
            self.optional(bt::VAT_ACCOUNTING_CURRENCY_CODE, top, CURRENCY);
        let vat_point = self.vat_point();
        let payment_due_date = self.optional(bt::PAYMENT_DUE_DATE, top, DATE);
        let buyer_reference = self.optional(bt::BUYER_REFERENCE, top, TEXT);
        let project_reference = self.optional(bt::PROJECT_REFERENCE, top, TEXT);
        let contract_reference = self.optional(bt::CONTRACT_REFERENCE, top, TEXT);
        let purchase_order_reference = self.optional(bt::PURCHASE_ORDER_REFERENCE, top, TEXT);
        let sales_order_reference = self.optional(bt::SALES_ORDER_REFERENCE, top, TEXT);
        let receiving_advice_reference = self.optional(bt::RECEIVING_ADVICE_REFERENCE, top, TEXT);
        let despatch_advice_reference = self.optional(bt::DESPATCH_ADVICE_REFERENCE, top, TEXT);
        let tender_or_lot_reference = self.optional(bt::TENDER_OR_LOT_REFERENCE, top, TEXT);
        let invoiced_object = self.optional(bt::INVOICED_OBJECT_IDENTIFIER, top, OPTIONAL_SCHEME);
        let buyer_accounting_reference = self.optional(bt::BUYER_ACCOUNTING_REFERENCE, top, TEXT);
        let payment_terms = self.optional(bt::PAYMENT_TERMS, top, TEXT);
        let notes = self.notes();
        let process_control = self.process_control(profile);
        let preceding_invoices = self.preceding_invoices();
        let seller = self.seller();
        let buyer = self.buyer();
        let payee = self.payee();
        let tax_representative = self.tax_representative();
        let delivery = self.delivery();
        let payment_instructions = self.payment_instructions();
        let allowances =
            self.document_adjustments(bg::ALLOWANCE, &ALLOWANCE, Self::allowance_amounts_sign);
        let charges = self.document_adjustments(bg::CHARGE, &CHARGE, |_, _| Sign::AsWritten);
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
        let date = self.optional(bt::VALUE_ADDED_TAX_POINT_DATE, &[], DATE);
        let code = self.optional(bt::VALUE_ADDED_TAX_POINT_DATE_CODE, &[], VAT_POINT_DATE);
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
            let subject_code = self.optional(bt::INVOICE_NOTE_SUBJECT_CODE, &within, NOTE_SUBJECT);
            let text = self.required(bt::INVOICE_NOTE, &within, TEXT);
            notes.extend(text.map(|text| InvoiceNote { subject_code, text }));
        }
        notes
    }

    /// A value the profile gives is not a value of the draft: an entry for
    /// its term is refused.
    fn refuse_what_the_profile_gives(&mut self, term: u16) {
        if !self.reader.values(term, &[]).is_empty() {
            self.note(term, &[], ProblemKind::GivenByProfile);
        }
    }

    /// The business process and the specification, as the profile gives
    /// them.
    ///
    /// | Specification of the profile | Draft holds BT-24 | Outcome                     |
    /// |------------------------------|-------------------|-----------------------------|
    /// | a text                       | no                | the specification           |
    /// | a text                       | yes               | refused: given by profile   |
    /// | empty, or only spaces        | no                | refused: missing            |
    /// | empty, or only spaces        | yes               | refused: given by profile, and missing |
    ///
    /// | Business process of the profile | Draft holds BT-23 | Outcome                   |
    /// |---------------------------------|-------------------|---------------------------|
    /// | none                            | no                | none                      |
    /// | none                            | yes               | the value of the draft    |
    /// | a text                          | no                | the value of the profile  |
    /// | a text                          | yes, also the same text | refused: given by profile |
    /// | empty, or only spaces           | no                | refused: blank            |
    /// | empty, or only spaces           | yes               | refused: given by profile, and blank |
    ///
    /// An empty specification is named as missing and an empty business
    /// process as blank: the standard asks for the specification, so an
    /// empty one leaves out a value every invoice has; it does not ask for
    /// the business process, so an empty one is a value that says nothing.
    fn process_control(&mut self, profile: &InvoiceProfile<'_>) -> Option<ProcessControl> {
        let business_process = match profile.business_process {
            None => self.optional(bt::BUSINESS_PROCESS_TYPE, &[], TEXT),
            Some(stated) => {
                self.refuse_what_the_profile_gives(bt::BUSINESS_PROCESS_TYPE);
                if stated.trim().is_empty() {
                    self.note(bt::BUSINESS_PROCESS_TYPE, &[], ProblemKind::Blank);
                    None
                } else {
                    Some(stated.to_owned())
                }
            }
        };
        self.refuse_what_the_profile_gives(bt::SPECIFICATION_IDENTIFIER);
        if profile.specification.trim().is_empty() {
            self.note(bt::SPECIFICATION_IDENTIFIER, &[], ProblemKind::Missing);
            return None;
        }
        Some(ProcessControl {
            business_process,
            specification: Identifier(profile.specification.to_owned()),
        })
    }

    fn preceding_invoices(&mut self) -> Vec<PrecedingInvoice> {
        let mut invoices = Vec::new();
        for index in self.reader.occurrences(bg::PRECEDING_INVOICE, &[]) {
            let within = deeper(&[], bg::PRECEDING_INVOICE, index);
            let reference = self.required(bt::PRECEDING_INVOICE_REFERENCE, &within, TEXT);
            let issue_date = self.optional(bt::PRECEDING_INVOICE_ISSUE_DATE, &within, DATE);
            invoices.extend(reference.map(|reference| PrecedingInvoice {
                reference,
                issue_date,
            }));
        }
        invoices
    }

    /// A postal address. Only its country is asked for.
    fn address(&mut self, terms: &AddressTerms, within: &[Occurrence]) -> Option<PostalAddress> {
        let line_1 = self.optional(terms.line_1, within, TEXT);
        let line_2 = self.optional(terms.line_2, within, TEXT);
        let line_3 = self.optional(terms.line_3, within, TEXT);
        let city = self.optional(terms.city, within, TEXT);
        let post_code = self.optional(terms.post_code, within, TEXT);
        let country_subdivision = self.optional(terms.country_subdivision, within, TEXT);
        let country = self.required(terms.country, within, COUNTRY);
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
            point: self.optional(point, &[], TEXT),
            telephone: self.optional(telephone, &[], TEXT),
            email: self.optional(email, &[], TEXT),
        })
    }

    fn seller(&mut self) -> Option<Seller> {
        let top: &[Occurrence] = &[];
        let name = self.required(bt::SELLER_NAME, top, TEXT);
        let trading_name = self.optional(bt::SELLER_TRADING_NAME, top, TEXT);
        let identifiers = self.every(bt::SELLER_IDENTIFIER, top, OPTIONAL_SCHEME);
        let legal_registration = self.optional(
            bt::SELLER_LEGAL_REGISTRATION_IDENTIFIER,
            top,
            OPTIONAL_SCHEME,
        );
        let vat_identifier = self.optional(bt::SELLER_VAT_IDENTIFIER, top, IDENTIFIER);
        let tax_registration =
            self.optional(bt::SELLER_TAX_REGISTRATION_IDENTIFIER, top, IDENTIFIER);
        let additional_legal_information =
            self.optional(bt::SELLER_ADDITIONAL_LEGAL_INFORMATION, top, TEXT);
        let electronic_address = self.optional(bt::SELLER_ELECTRONIC_ADDRESS, top, REQUIRED_SCHEME);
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
        let name = self.required(bt::BUYER_NAME, top, TEXT);
        let trading_name = self.optional(bt::BUYER_TRADING_NAME, top, TEXT);
        let buyer_identifier = self.optional(bt::BUYER_IDENTIFIER, top, OPTIONAL_SCHEME);
        let legal_registration = self.optional(
            bt::BUYER_LEGAL_REGISTRATION_IDENTIFIER,
            top,
            OPTIONAL_SCHEME,
        );
        let vat_identifier = self.optional(bt::BUYER_VAT_IDENTIFIER, top, IDENTIFIER);
        let electronic_address = self.optional(bt::BUYER_ELECTRONIC_ADDRESS, top, REQUIRED_SCHEME);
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
            let name = builder.required(bt::PAYEE_NAME, &[], TEXT);
            let payee_identifier = builder.optional(bt::PAYEE_IDENTIFIER, &[], OPTIONAL_SCHEME);
            let legal_registration = builder.optional(
                bt::PAYEE_LEGAL_REGISTRATION_IDENTIFIER,
                &[],
                OPTIONAL_SCHEME,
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
            let name = builder.required(bt::SELLER_TAX_REPRESENTATIVE_NAME, &[], TEXT);
            let vat_identifier = builder.required(
                bt::SELLER_TAX_REPRESENTATIVE_VAT_IDENTIFIER,
                &[],
                IDENTIFIER,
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
            start: self.optional(start, within, DATE),
            end: self.optional(end, within, DATE),
        })
    }

    fn delivery(&mut self) -> Part<DeliveryInformation> {
        self.group(bg::DELIVERY, &[], |builder| {
            let party_name = builder.optional(bt::DELIVER_TO_PARTY_NAME, &[], TEXT);
            let location =
                builder.optional(bt::DELIVER_TO_LOCATION_IDENTIFIER, &[], OPTIONAL_SCHEME);
            let actual_date = builder.optional(bt::ACTUAL_DELIVERY_DATE, &[], DATE);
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
            let means_code = builder.required(bt::PAYMENT_MEANS_TYPE_CODE, &[], PAYMENT_MEANS);
            let means_text = builder.optional(bt::PAYMENT_MEANS_TEXT, &[], TEXT);
            let remittance_information = builder.optional(bt::REMITTANCE_INFORMATION, &[], TEXT);
            let credit_transfers = builder.credit_transfers();
            let card = builder.group(bg::PAYMENT_CARD, &[], |builder| {
                let primary_account_number =
                    builder.required(bt::PAYMENT_CARD_PRIMARY_ACCOUNT_NUMBER, &[], TEXT);
                let holder_name = builder.optional(bt::PAYMENT_CARD_HOLDER_NAME, &[], TEXT);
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
                        IDENTIFIER,
                    ),
                    creditor_identifier: builder.optional(
                        bt::BANK_ASSIGNED_CREDITOR_IDENTIFIER,
                        &[],
                        IDENTIFIER,
                    ),
                    debited_account: builder.optional(
                        bt::DEBITED_ACCOUNT_IDENTIFIER,
                        &[],
                        IDENTIFIER,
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
            let account = self.required(bt::PAYMENT_ACCOUNT_IDENTIFIER, &within, IDENTIFIER);
            let account_name = self.optional(bt::PAYMENT_ACCOUNT_NAME, &within, TEXT);
            let service_provider =
                self.optional(bt::PAYMENT_SERVICE_PROVIDER_IDENTIFIER, &within, IDENTIFIER);
            transfers.extend(account.map(|account| CreditTransfer {
                account,
                account_name,
                service_provider,
            }));
        }
        transfers
    }

    /// The allowances or the charges on the invoice as a whole. Their
    /// amounts take the sign given for the occurrences found, and the
    /// amounts they are taken of follow them where they are printed alike
    /// ([`base_sign`]).
    fn document_adjustments(
        &mut self,
        group: u16,
        terms: &DocumentAdjustmentTerms,
        sign_of: fn(&Self, &[usize]) -> Sign,
    ) -> Vec<DocumentAdjustment> {
        let mut adjustments = Vec::new();
        let occurrences = self.reader.occurrences(group, &[]);
        let sign = sign_of(self, &occurrences);
        for index in occurrences {
            let within = deeper(&[], group, index);
            let taken_of = base_sign(
                sign,
                self.written_amount(terms.amount, &within),
                self.written_amount(terms.base_amount, &within),
            );
            let amount = self.amount_as(terms.amount, &within, true, sign);
            let base_amount = self.amount_as(terms.base_amount, &within, false, taken_of);
            let rate = self.optional(terms.percentage, &within, PERCENTAGE);
            let category = self.required(terms.vat_category, &within, VAT_CATEGORY);
            let vat_rate = self.optional(terms.vat_rate, &within, PERCENTAGE);
            let reason = self.optional(terms.reason, &within, TEXT);
            let reason_code = self.optional(terms.reason_code, &within, terms.reason_codes);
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

    /// The totals. The sum of allowances and the paid amount take their sign
    /// from the totals they are taken off; where neither sign makes those
    /// add up, they are refused.
    fn totals(&mut self) -> Option<DocumentTotals> {
        let top: &[Occurrence] = &[];
        let allowance_sign = self.allowance_total_sign();
        let paid_sign = self.paid_sign();
        self.refuse_unsettled(
            allowance_sign,
            [
                bt::SUM_OF_INVOICE_LINE_NET_AMOUNT,
                bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL,
                bt::SUM_OF_CHARGES_ON_DOCUMENT_LEVEL,
                bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT,
            ],
        );
        self.refuse_unsettled(
            paid_sign,
            [
                bt::INVOICE_TOTAL_AMOUNT_WITH_VAT,
                bt::PAID_AMOUNT,
                bt::ROUNDING_AMOUNT,
                bt::AMOUNT_DUE_FOR_PAYMENT,
            ],
        );
        let line_net_total = self.amount(bt::SUM_OF_INVOICE_LINE_NET_AMOUNT, top, true);
        let allowance_total = self.amount_as(
            bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL,
            top,
            false,
            allowance_sign,
        );
        let charge_total = self.amount(bt::SUM_OF_CHARGES_ON_DOCUMENT_LEVEL, top, false);
        let total_without_vat = self.amount(bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, top, true);
        let vat_total = self.amount(bt::INVOICE_TOTAL_VAT_AMOUNT, top, false);
        let vat_total_in_accounting_currency = self.amount(
            bt::INVOICE_TOTAL_VAT_AMOUNT_IN_ACCOUNTING_CURRENCY,
            top,
            false,
        );
        let total_with_vat = self.amount(bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, top, true);
        let paid = self.amount_as(bt::PAID_AMOUNT, top, false, paid_sign);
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
            let category = self.required(bt::VAT_CATEGORY_CODE, &within, VAT_CATEGORY);
            let rate = self.optional(bt::VAT_CATEGORY_RATE, &within, PERCENTAGE);
            let exemption_reason = self.optional(bt::VAT_EXEMPTION_REASON_TEXT, &within, TEXT);
            let exemption_reason_code =
                self.optional(bt::VAT_EXEMPTION_REASON_CODE, &within, VAT_EXEMPTION_REASON);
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
            let reference = self.required(bt::SUPPORTING_DOCUMENT_REFERENCE, &within, TEXT);
            let description = self.optional(bt::SUPPORTING_DOCUMENT_DESCRIPTION, &within, TEXT);
            let external_location = self.optional(bt::EXTERNAL_DOCUMENT_LOCATION, &within, TEXT);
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
            let rate = self.optional(terms.percentage, &within, PERCENTAGE);
            let reason = self.optional(terms.reason, &within, TEXT);
            let reason_code = self.optional(terms.reason_code, &within, terms.reason_codes);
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
        let name = self.required(bt::ITEM_NAME, line, TEXT);
        let description = self.optional(bt::ITEM_DESCRIPTION, line, TEXT);
        let seller_identifier = self.optional(bt::ITEM_SELLERS_IDENTIFIER, line, IDENTIFIER);
        let buyer_identifier = self.optional(bt::ITEM_BUYERS_IDENTIFIER, line, IDENTIFIER);
        let standard_identifier =
            self.optional(bt::ITEM_STANDARD_IDENTIFIER, line, REQUIRED_SCHEME);
        let classifications = self.every(bt::ITEM_CLASSIFICATION_IDENTIFIER, line, CLASSIFICATION);
        let country_of_origin = self.optional(bt::ITEM_COUNTRY_OF_ORIGIN, line, COUNTRY);
        let mut attributes = Vec::new();
        for index in self.reader.occurrences(bg::ITEM_ATTRIBUTE, line) {
            let within = deeper(line, bg::ITEM_ATTRIBUTE, index);
            let attribute = self.required(bt::ITEM_ATTRIBUTE_NAME, &within, TEXT);
            let value = self.required(bt::ITEM_ATTRIBUTE_VALUE, &within, TEXT);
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

    /// Holds the quantity and the price of a line against its net amount: a
    /// line that makes its net amount with the other sign is refused, with
    /// the quantity and the net amount named, the two a sign was set for.
    /// `noted_before` is the number of problems noted before the line was
    /// read.
    ///
    /// | Problems noted for the line                            | Held against its amount |
    /// |--------------------------------------------------------|-------------------------|
    /// | none                                                   | yes                     |
    /// | for values the amount is not made of, as the VAT category or the name of the item | yes: everything is named in one run |
    /// | for a value the amount is made of ([`LINE_SUM_TERMS`]) | no: there is nothing to reckon with |
    fn refuse_signs_that_disagree(
        &mut self,
        line: &[Occurrence],
        noted_before: usize,
        sum: Option<&LineSum>,
    ) {
        let sum_was_read = !self.reader.problems[noted_before..].iter().any(|problem| {
            matches!(problem.subject, Subject::Term(term) if LINE_SUM_TERMS.contains(&term))
        });
        if sum_was_read && sum.is_some_and(signs_disagree) {
            self.note(bt::INVOICED_QUANTITY, line, ProblemKind::LineSignsDisagree);
            self.note(
                bt::INVOICE_LINE_NET_AMOUNT,
                line,
                ProblemKind::LineSignsDisagree,
            );
        }
    }

    /// An invoice line.
    fn line(&mut self, line: &[Occurrence]) -> Option<InvoiceLine> {
        let noted_before = self.reader.problems.len();
        let line_identifier = self.required(bt::INVOICE_LINE_IDENTIFIER, line, IDENTIFIER);
        let note = self.optional(bt::INVOICE_LINE_NOTE, line, TEXT);
        let object_identifier =
            self.optional(bt::INVOICE_LINE_OBJECT_IDENTIFIER, line, OPTIONAL_SCHEME);
        // The invoiced quantity goes with the amounts: a credit note printed
        // with negative amounts counts its lines the same way.
        let invoiced = self.signed(bt::INVOICED_QUANTITY, line, true).map(Quantity);
        let unit = self.required(bt::INVOICED_QUANTITY_UNIT_OF_MEASURE_CODE, line, CODE);
        let net_amount = self.amount(bt::INVOICE_LINE_NET_AMOUNT, line, true);
        let purchase_order_line =
            self.optional(bt::REFERENCED_PURCHASE_ORDER_LINE_REFERENCE, line, TEXT);
        let buyer_accounting_reference =
            self.optional(bt::INVOICE_LINE_BUYER_ACCOUNTING_REFERENCE, line, TEXT);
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
        // The prices of one unit are never reversed, and a negative one is
        // refused. The quantity they are the prices of, the price base
        // quantity, keeps its sign: all of them say what one unit costs, not
        // what was invoiced.
        let net_price = self.required(bt::ITEM_NET_PRICE, line, PRICE);
        let discount = self.optional(bt::ITEM_PRICE_DISCOUNT, line, PRICE);
        let gross_price = self.optional(bt::ITEM_GROSS_PRICE, line, PRICE);
        let base_quantity = self.optional(bt::ITEM_PRICE_BASE_QUANTITY, line, BASE_QUANTITY);
        let base_quantity_unit = self.optional(
            bt::ITEM_PRICE_BASE_QUANTITY_UNIT_OF_MEASURE_CODE,
            line,
            CODE,
        );
        let category = self.required(bt::INVOICED_ITEM_VAT_CATEGORY_CODE, line, VAT_CATEGORY);
        let rate = self.optional(bt::INVOICED_ITEM_VAT_RATE, line, PERCENTAGE);
        let item = self.item(line);
        let sum = line_sum(
            invoiced,
            net_amount,
            net_price,
            base_quantity,
            &charges,
            &allowances,
        );
        self.refuse_signs_that_disagree(line, noted_before, sum.as_ref());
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

    use super::{LineSum, Sign, base_sign, sign_by_sum, sign_by_totals, signs_disagree, sum_of};

    fn decimal(text: &str) -> Option<Decimal> {
        Decimal::from_str(text).ok()
    }

    #[test]
    fn the_sign_a_value_takes_from_its_totals_follows_its_table() {
        // The result, the sum the value is taken off, the value.
        let table = [
            (("100", "100", "0"), Sign::AsWritten),
            (("90", "100", "-0.00"), Sign::AsWritten),
            (("90", "100", "10"), Sign::AsWritten),
            (("90", "100", "-10"), Sign::Reversed),
            (("110", "100", "-10"), Sign::AsWritten),
            (("110", "100", "10"), Sign::Reversed),
            (("-90", "-100", "-10"), Sign::AsWritten),
            (("-90", "-100", "10"), Sign::Reversed),
            (("95", "100", "10"), Sign::Unsettled),
            (("95", "100", "-10"), Sign::Unsettled),
            (("90.00", "100", "10.0"), Sign::AsWritten),
            (("90", "100", "10.001"), Sign::Unsettled),
        ];
        for ((result, sum, value), expected) in table {
            assert_eq!(
                sign_by_totals(decimal(result), decimal(sum), decimal(value)),
                expected,
                "{result} = {sum} - {value}"
            );
        }
        // A sum less or plus its value that no number holds settles nothing,
        // also where the other of the two would give the result.
        let most = Some(Decimal::MAX);
        let least = Some(Decimal::MIN);
        assert_eq!(sign_by_totals(decimal("0"), most, most), Sign::AsWritten);
        assert_eq!(sign_by_totals(decimal("0"), least, most), Sign::AsWritten);
        assert_eq!(sign_by_totals(decimal("0"), most, least), Sign::AsWritten);
        // Nothing is settled without all three numbers.
        let ten = decimal("10");
        assert_eq!(sign_by_totals(None, ten, ten), Sign::AsWritten);
        assert_eq!(sign_by_totals(ten, None, ten), Sign::AsWritten);
        assert_eq!(sign_by_totals(ten, ten, None), Sign::AsWritten);
    }

    #[test]
    fn a_sum_is_none_where_a_number_is_missing_or_it_holds_no_number() {
        let most = Some(Decimal::MAX);
        assert_eq!(sum_of([decimal("1"), decimal("2.5")]), decimal("3.5"));
        assert_eq!(sum_of([]), decimal("0"));
        assert_eq!(sum_of([decimal("1"), None]), None);
        assert_eq!(sum_of([most, decimal("1")]), None);
        assert_eq!(sum_of([most, most]), None);
        assert_eq!(sum_of([Some(Decimal::MIN), Some(Decimal::MIN)]), None);
        // What is beyond a number in between is none, whatever follows.
        assert_eq!(sum_of([most, most, Some(Decimal::MIN)]), None);
    }

    #[test]
    fn the_sign_allowances_take_from_their_sum_follows_its_table() {
        // The sum of allowances, what the allowances sum to.
        let table = [
            ((Some("10"), Some("10")), Sign::AsWritten),
            ((Some("10"), Some("-10")), Sign::Reversed),
            ((Some("-10"), Some("10")), Sign::Reversed),
            ((Some("-10"), Some("-10")), Sign::AsWritten),
            ((Some("0"), Some("0")), Sign::AsWritten),
            ((Some("0"), Some("-0.00")), Sign::AsWritten),
            ((Some("10"), Some("4")), Sign::AsWritten),
            ((Some("10"), Some("-4")), Sign::AsWritten),
            ((None, Some("-10")), Sign::AsWritten),
            ((Some("10"), None), Sign::AsWritten),
        ];
        for ((sum, parts), expected) in table {
            assert_eq!(
                sign_by_sum(sum.and_then(decimal), parts.and_then(decimal)),
                expected,
                "{sum:?} {parts:?}"
            );
        }
    }

    #[test]
    fn the_sign_of_what_an_allowance_is_taken_of_follows_its_table() {
        // What the allowance says, the allowance, what it is taken of.
        let table = [
            ((Sign::Reversed, Some("-10"), Some("-100")), Sign::Reversed),
            ((Sign::Reversed, Some("10"), Some("100")), Sign::Reversed),
            ((Sign::Reversed, Some("-10"), Some("100")), Sign::AsWritten),
            ((Sign::Reversed, Some("10"), Some("-100")), Sign::AsWritten),
            ((Sign::Reversed, Some("-10"), Some("0")), Sign::AsWritten),
            (
                (Sign::Reversed, Some("-10"), Some("-0.00")),
                Sign::AsWritten,
            ),
            ((Sign::Reversed, None, Some("100")), Sign::AsWritten),
            ((Sign::Reversed, Some("-10"), None), Sign::AsWritten),
            (
                (Sign::AsWritten, Some("-10"), Some("-100")),
                Sign::AsWritten,
            ),
            ((Sign::AsWritten, Some("-10"), Some("100")), Sign::AsWritten),
            (
                (Sign::Unsettled, Some("-10"), Some("-100")),
                Sign::Unsettled,
            ),
            ((Sign::Unsettled, Some("-10"), Some("100")), Sign::Unsettled),
        ];
        for ((allowance, amount, base), expected) in table {
            assert_eq!(
                base_sign(allowance, amount.and_then(decimal), base.and_then(decimal)),
                expected,
                "{allowance:?} {amount:?} {base:?}"
            );
        }
    }

    #[test]
    fn whether_the_signs_of_a_line_disagree_follows_its_table() {
        // Net amount, quantity, net price, base quantity, charges,
        // allowances.
        let table = [
            (["100", "2", "50", "1", "0", "0"], false),
            (["100", "-2", "50", "1", "0", "0"], true),
            (["-100", "2", "50", "1", "0", "0"], true),
            (["-100", "-2", "50", "1", "0", "0"], false),
            // Zero has no sign.
            (["0", "0", "50", "1", "0", "0"], false),
            (["0.00", "-2", "0", "1", "0", "0"], false),
            (["0", "2", "50", "1", "0", "0"], false),
            // Another amount than the net amount, either way round.
            (["100", "2", "49", "1", "0", "0"], false),
            (["100", "-2", "49", "1", "0", "0"], false),
            // The price is for a hundred units.
            (["-1", "2", "50", "100", "0", "0"], true),
            (["1", "2", "50", "100", "0", "0"], false),
            // Charges and allowances belong to the amount.
            (["-95", "2", "50", "1", "5", "10"], true),
            (["95", "2", "50", "1", "5", "10"], false),
            (["-100", "2", "50", "1", "5", "10"], false),
            // A rounded price: three at 0.33 are printed as 1.00.
            (["1.00", "3", "0.33", "1", "0", "0"], false),
            (["1.00", "-3", "0.33", "1", "0", "0"], true),
            (["-1.00", "3", "0.33", "1", "0", "0"], true),
            // The tolerance is 0.02 to either side, and no more.
            (["1.00", "-1", "0.98", "1", "0", "0"], true),
            (["1.00", "-1", "1.02", "1", "0", "0"], true),
            (["1.00", "-1", "0.97", "1", "0", "0"], false),
            (["1.00", "-1", "1.03", "1", "0", "0"], false),
            // Up to 0.01 both signs lie within the tolerance: never refused.
            (["0.01", "-1", "0.01", "1", "0", "0"], false),
            (["-0.01", "1", "0.01", "1", "0", "0"], false),
            (["0.02", "-1", "0.02", "1", "0", "0"], true),
            // A third of a unit price does not divide evenly.
            (["-0.33", "1", "1", "3", "0", "0"], true),
            // No price is made with a base quantity of zero.
            (["-100", "2", "50", "0", "0", "0"], false),
            // What is beyond a number is held against nothing.
            (
                [
                    "-100",
                    "10000000000000000",
                    "10000000000000000",
                    "1",
                    "0",
                    "0",
                ],
                false,
            ),
            (
                [
                    "-100",
                    "2",
                    "50",
                    "1",
                    "70000000000000000000000000000",
                    "-70000000000000000000000000000",
                ],
                false,
            ),
            (
                [
                    "70000000000000000000000000000",
                    "1",
                    "70000000000000000000000000000",
                    "1",
                    "0",
                    "0",
                ],
                false,
            ),
        ];
        for (texts, expected) in table {
            let [
                net_amount,
                quantity,
                net_price,
                base_quantity,
                charges,
                allowances,
            ] = texts.map(|text| decimal(text).unwrap_or_default());
            let line = LineSum {
                net_amount,
                quantity,
                net_price,
                base_quantity,
                charges,
                allowances,
            };
            assert_eq!(signs_disagree(&line), expected, "{texts:?}");
        }
    }
}
