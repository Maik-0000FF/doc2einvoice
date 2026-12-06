// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a value of a business term looks like: the code list a coded value
//! is taken from, and an example in the form a draft writes it, to be shown
//! in an empty field. The examples are made here, from the lists and forms
//! the model holds, and a test makes sure the conversion takes every one of
//! them.

use crate::numbers::bt;
use crate::terms::{DataType, term_by_number};
use crate::unit_codes::UNIT_CODES;
use crate::values::{CURRENCY_CODES, INVOICE_TYPE_CODES, VatCategory};

/// A list the code of a business term is taken from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeList {
    /// The kinds of invoices and credit notes the standard allows (UNTDID
    /// 1001, rule BR-CL-01).
    InvoiceType,
    /// The currencies of ISO 4217 (rule BR-CL-04): a code of three capital
    /// letters, never a name or a sign.
    Currency,
    /// The countries the standard allows (rule BR-CL-14): the codes of ISO
    /// 3166-1 with two capital letters and the few codes beside them, as
    /// `1A` for Kosovo. The model holds the list and checks a code against
    /// it.
    Country,
    /// The VAT categories of the standard (UNTDID 5305, rule BR-CL-17 and
    /// BR-CL-18).
    VatCategory,
    /// The units of measure of UN/ECE Recommendations 20 and 21 (rule
    /// BR-CL-23).
    Unit,
}

/// The kind of invoice of the examples: a commercial invoice.
const EXAMPLE_INVOICE_TYPE: &str = "380";
/// The currency of the examples.
const EXAMPLE_CURRENCY: &str = "EUR";
/// The country of the examples.
const EXAMPLE_COUNTRY: &str = "DE";
/// The unit of the examples: one piece.
const EXAMPLE_UNIT: &str = "C62";

/// The day of the examples, in the form a draft writes a day.
const EXAMPLE_DAY: &str = "2026-11-21";
/// An amount of money of the examples, with the two decimal places an
/// amount may have.
const EXAMPLE_AMOUNT: &str = "1234.50";
/// A price of one unit of the examples.
const EXAMPLE_UNIT_PRICE: &str = "12.5";
/// A quantity of the examples.
const EXAMPLE_QUANTITY: &str = "10";
/// A percentage of the examples: a common rate of VAT.
const EXAMPLE_PERCENTAGE: &str = "19";

impl CodeList {
    /// The codes of the list, where the model holds it. The countries it
    /// checks by their form only.
    #[must_use]
    pub fn codes(self) -> Option<Vec<&'static str>> {
        match self {
            Self::InvoiceType => Some(INVOICE_TYPE_CODES.to_vec()),
            Self::Currency => Some(CURRENCY_CODES.to_vec()),
            Self::Country => None,
            Self::VatCategory => Some(
                VatCategory::ALL
                    .iter()
                    .map(|category| category.code())
                    .collect(),
            ),
            Self::Unit => Some(UNIT_CODES.to_vec()),
        }
    }

    /// A code of the list, as an example.
    #[must_use]
    pub fn example(self) -> &'static str {
        match self {
            Self::InvoiceType => EXAMPLE_INVOICE_TYPE,
            Self::Currency => EXAMPLE_CURRENCY,
            Self::Country => EXAMPLE_COUNTRY,
            Self::VatCategory => VatCategory::StandardRate.code(),
            Self::Unit => EXAMPLE_UNIT,
        }
    }
}

/// The list the code of a business term is taken from, for the terms whose
/// list the model knows.
///
/// | Term                                         | List          |
/// |----------------------------------------------|---------------|
/// | BT-3                                         | invoice type  |
/// | BT-5, BT-6                                   | currency      |
/// | BT-40, BT-55, BT-69, BT-80                   | country       |
/// | BT-95, BT-102, BT-118, BT-151                | VAT category  |
/// | BT-130, BT-150                               | unit          |
/// | any other code, and every term not a code    | none          |
#[must_use]
pub const fn code_list(term: u16) -> Option<CodeList> {
    match term {
        bt::INVOICE_TYPE_CODE => Some(CodeList::InvoiceType),
        bt::INVOICE_CURRENCY_CODE | bt::VAT_ACCOUNTING_CURRENCY_CODE => Some(CodeList::Currency),
        bt::SELLER_COUNTRY_CODE
        | bt::BUYER_COUNTRY_CODE
        | bt::TAX_REPRESENTATIVE_COUNTRY_CODE
        | bt::DELIVER_TO_COUNTRY_CODE => Some(CodeList::Country),
        bt::DOCUMENT_LEVEL_ALLOWANCE_VAT_CATEGORY_CODE
        | bt::DOCUMENT_LEVEL_CHARGE_VAT_CATEGORY_CODE
        | bt::VAT_CATEGORY_CODE
        | bt::INVOICED_ITEM_VAT_CATEGORY_CODE => Some(CodeList::VatCategory),
        bt::INVOICED_QUANTITY_UNIT_OF_MEASURE_CODE
        | bt::ITEM_PRICE_BASE_QUANTITY_UNIT_OF_MEASURE_CODE => Some(CodeList::Unit),
        _ => None,
    }
}

/// The list a scheme beside a value is taken from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchemeList {
    /// The schemes of an electronic address (CEF EAS, rule BR-CL-25).
    ElectronicAddress,
    /// The schemes of an identifier or a registration identifier (ISO 6523
    /// ICD, rules BR-CL-10 and BR-CL-11).
    Identifier,
}

/// The scheme a value of a business term names: from which list, and
/// whether it has to name one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchemeOf {
    /// The list the scheme is taken from.
    pub list: SchemeList,
    /// The value has to name a scheme (rules BR-62, BR-63 and BR-64).
    pub required: bool,
}

/// The scheme of a value of the business term, where the standard lets it
/// name one from a list the model knows.
///
/// | Term                                              | Scheme                  |
/// |---------------------------------------------------|-------------------------|
/// | BT-34, BT-49 (electronic addresses)               | EAS, required           |
/// | BT-157 (item standard identifier)                 | ICD, required           |
/// | BT-29, BT-30, BT-46, BT-47, BT-60, BT-61, BT-71   | ICD, optional           |
/// | BT-18, BT-128 (UNTDID 1153), BT-158 (UNTDID 7143) | none: a list the model  |
/// |                                                   | does not know           |
/// | any other term                                    | none                    |
#[must_use]
pub const fn scheme_of(term: u16) -> Option<SchemeOf> {
    let (list, required) = match term {
        bt::SELLER_ELECTRONIC_ADDRESS | bt::BUYER_ELECTRONIC_ADDRESS => {
            (SchemeList::ElectronicAddress, true)
        }
        bt::ITEM_STANDARD_IDENTIFIER => (SchemeList::Identifier, true),
        bt::SELLER_IDENTIFIER
        | bt::SELLER_LEGAL_REGISTRATION_IDENTIFIER
        | bt::BUYER_IDENTIFIER
        | bt::BUYER_LEGAL_REGISTRATION_IDENTIFIER
        | bt::PAYEE_IDENTIFIER
        | bt::PAYEE_LEGAL_REGISTRATION_IDENTIFIER
        | bt::DELIVER_TO_LOCATION_IDENTIFIER => (SchemeList::Identifier, false),
        _ => return None,
    };
    Some(SchemeOf { list, required })
}

/// An example of a value of the business term, in the form a draft writes
/// it, where one helps: a code of its list, or a day or number in the form
/// of a draft. A text, an identifier or a reference is written as the page
/// prints it and has none; neither has a code whose list the model does not
/// know, nor a number that is no business term.
#[must_use]
pub fn example_of(term: u16) -> Option<&'static str> {
    if let Some(list) = code_list(term) {
        return Some(list.example());
    }
    match term_by_number(term)?.data_type {
        DataType::Date => Some(EXAMPLE_DAY),
        DataType::Amount => Some(EXAMPLE_AMOUNT),
        DataType::UnitPriceAmount => Some(EXAMPLE_UNIT_PRICE),
        DataType::Quantity => Some(EXAMPLE_QUANTITY),
        DataType::Percentage => Some(EXAMPLE_PERCENTAGE),
        DataType::Code
        | DataType::Identifier
        | DataType::Text
        | DataType::DocumentReference
        | DataType::BinaryObject => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{CodeList, code_list, example_of};
    use crate::terms::{DataType, TERMS};

    #[test]
    fn every_example_of_a_list_is_one_of_its_codes() {
        let lists = [
            CodeList::InvoiceType,
            CodeList::Currency,
            CodeList::Country,
            CodeList::VatCategory,
            CodeList::Unit,
        ];
        for list in lists {
            if let Some(codes) = list.codes() {
                assert!(codes.contains(&list.example()), "{list:?}");
            }
        }
    }

    #[test]
    fn only_codes_have_a_list() {
        for term in &TERMS {
            if code_list(term.number).is_some() {
                assert_eq!(term.data_type, DataType::Code, "{}", term.id());
            }
        }
    }

    #[test]
    fn texts_identifiers_and_references_have_no_example() {
        for term in &TERMS {
            let none = matches!(
                term.data_type,
                DataType::Text
                    | DataType::Identifier
                    | DataType::DocumentReference
                    | DataType::BinaryObject
            );
            if none {
                assert_eq!(example_of(term.number), None, "{}", term.id());
            }
        }
        assert_eq!(example_of(4), None);
    }
}
