// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a value of a business term looks like: the code list a coded value
//! is taken from, and an example in the form a draft writes it, to be shown
//! in an empty field. The examples are made here, from the lists and forms
//! the model holds, and a test makes sure the conversion takes every one of
//! them.

use crate::code_lists::{
    ALLOWANCE_REASON_CODES, CHARGE_REASON_CODES, NOTE_SUBJECT_CODES, PAYMENT_MEANS_CODES,
    VAT_EXEMPTION_REASON_CODES, VAT_POINT_DATE_CODES,
};
use crate::numbers::bt;
use crate::terms::{DataType, term_by_number};
use crate::terms::{ValueForm, term_form};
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
    /// The days VAT becomes chargeable on (UNTDID 2005, rule BR-CL-06).
    VatPointDate,
    /// The subjects of an invoice note (UNTDID 4451, rule BR-CL-08).
    NoteSubject,
    /// The means of payment (UNTDID 4461, rule BR-CL-16).
    PaymentMeans,
    /// The reasons for an allowance (UNTDID 5189, rule BR-CL-19).
    AllowanceReason,
    /// The reasons for a charge (UNTDID 7161, rule BR-CL-20).
    ChargeReason,
    /// The reasons for an exemption from VAT (VATEX, rule BR-CL-22).
    VatExemptionReason,
}

/// The kind of invoice of the examples: a commercial invoice.
const EXAMPLE_INVOICE_TYPE: &str = "380";
/// The currency of the examples.
const EXAMPLE_CURRENCY: &str = "EUR";
/// The country of the examples.
const EXAMPLE_COUNTRY: &str = "DE";
/// The unit of the examples: one piece.
const EXAMPLE_UNIT: &str = "C62";
/// The day VAT becomes chargeable on of the examples: the day the invoice is
/// issued.
const EXAMPLE_VAT_POINT_DATE: &str = "3";
/// The subject of a note of the examples: general information.
const EXAMPLE_NOTE_SUBJECT: &str = "AAI";
/// The means of payment of the examples: a SEPA credit transfer.
const EXAMPLE_PAYMENT_MEANS: &str = "58";
/// The reason for an allowance of the examples: a discount.
const EXAMPLE_ALLOWANCE_REASON: &str = "95";
/// The reason for a charge of the examples: freight.
const EXAMPLE_CHARGE_REASON: &str = "FC";
/// The reason for an exemption of the examples: the reverse charge.
const EXAMPLE_VAT_EXEMPTION_REASON: &str = "VATEX-EU-AE";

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
            Self::VatPointDate => Some(VAT_POINT_DATE_CODES.to_vec()),
            Self::NoteSubject => Some(NOTE_SUBJECT_CODES.to_vec()),
            Self::PaymentMeans => Some(PAYMENT_MEANS_CODES.to_vec()),
            Self::AllowanceReason => Some(ALLOWANCE_REASON_CODES.to_vec()),
            Self::ChargeReason => Some(CHARGE_REASON_CODES.to_vec()),
            Self::VatExemptionReason => Some(VAT_EXEMPTION_REASON_CODES.to_vec()),
        }
    }

    /// The code of the list a value stands for, as the rule of the list
    /// compares them: without spaces around it, and for the reasons of an
    /// exemption without regard to case. Asked of the closed lists a draft
    /// takes a code of (`ValueForm::Listed`).
    ///
    /// | List                   | Value           | Code            |
    /// |------------------------|-----------------|-----------------|
    /// | means of payment       | `58`, ` 58 `    | `58`            |
    /// | means of payment       | `5 8`, `999`    | none            |
    /// | reason of an exemption | `vatex-eu-ae`   | `VATEX-EU-AE`   |
    /// | reason of a charge     | `fc`            | none: the rule compares the letters as they are |
    /// | any                    | empty           | none            |
    #[must_use]
    pub fn code_of(self, value: &str) -> Option<&'static str> {
        let value = value.trim();
        let ignores_case = matches!(self, Self::VatExemptionReason);
        self.codes()?.into_iter().find(|code| {
            if ignores_case {
                code.eq_ignore_ascii_case(value)
            } else {
                *code == value
            }
        })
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
            Self::VatPointDate => EXAMPLE_VAT_POINT_DATE,
            Self::NoteSubject => EXAMPLE_NOTE_SUBJECT,
            Self::PaymentMeans => EXAMPLE_PAYMENT_MEANS,
            Self::AllowanceReason => EXAMPLE_ALLOWANCE_REASON,
            Self::ChargeReason => EXAMPLE_CHARGE_REASON,
            Self::VatExemptionReason => EXAMPLE_VAT_EXEMPTION_REASON,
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
/// | a term of the form of a closed list (BT-81)  | that list, as its form names it |
/// | any other code, and every term not a code    | none          |
#[must_use]
pub fn code_list(term: u16) -> Option<CodeList> {
    if let Some(ValueForm::Listed(list)) = term_form(term) {
        return Some(list);
    }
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

/// The scheme a value of a business term names: from which list, whether it
/// has to name one, and the country whose schemes fit it first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchemeOf {
    /// The list the scheme is taken from.
    pub list: SchemeList,
    /// The value has to name a scheme (rules BR-62, BR-63 and BR-64).
    pub required: bool,
    /// The business term of the country of the party or place the value
    /// identifies, whose schemes the interface offers first; none where it
    /// has no country of its own, as the payee and an item.
    pub country: Option<u16>,
}

/// The scheme of a value of the business term, where the standard lets it
/// name one from a list the model knows.
///
/// | Term                                              | Scheme        | Country  |
/// |---------------------------------------------------|---------------|----------|
/// | BT-34 (seller's electronic address)               | EAS, required | BT-40    |
/// | BT-49 (buyer's electronic address)                | EAS, required | BT-55    |
/// | BT-29, BT-30 (seller's identifiers)               | ICD, optional | BT-40    |
/// | BT-46, BT-47 (buyer's identifiers)                | ICD, optional | BT-55    |
/// | BT-71 (identifier of the place of delivery)       | ICD, optional | BT-80    |
/// | BT-60, BT-61 (payee's identifiers)                | ICD, optional | none: the payee names no country |
/// | BT-157 (item standard identifier)                 | ICD, required | none: an item has no country |
/// | BT-18, BT-128 (UNTDID 1153), BT-158 (UNTDID 7143) | none: a list the model does not know | |
/// | any other term                                    | none          |          |
#[must_use]
pub const fn scheme_of(term: u16) -> Option<SchemeOf> {
    let (list, required, country) = match term {
        bt::SELLER_ELECTRONIC_ADDRESS => (
            SchemeList::ElectronicAddress,
            true,
            Some(bt::SELLER_COUNTRY_CODE),
        ),
        bt::BUYER_ELECTRONIC_ADDRESS => (
            SchemeList::ElectronicAddress,
            true,
            Some(bt::BUYER_COUNTRY_CODE),
        ),
        bt::ITEM_STANDARD_IDENTIFIER => (SchemeList::Identifier, true, None),
        bt::SELLER_IDENTIFIER | bt::SELLER_LEGAL_REGISTRATION_IDENTIFIER => {
            (SchemeList::Identifier, false, Some(bt::SELLER_COUNTRY_CODE))
        }
        bt::BUYER_IDENTIFIER | bt::BUYER_LEGAL_REGISTRATION_IDENTIFIER => {
            (SchemeList::Identifier, false, Some(bt::BUYER_COUNTRY_CODE))
        }
        bt::DELIVER_TO_LOCATION_IDENTIFIER => (
            SchemeList::Identifier,
            false,
            Some(bt::DELIVER_TO_COUNTRY_CODE),
        ),
        bt::PAYEE_IDENTIFIER | bt::PAYEE_LEGAL_REGISTRATION_IDENTIFIER => {
            (SchemeList::Identifier, false, None)
        }
        _ => return None,
    };
    Some(SchemeOf {
        list,
        required,
        country,
    })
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
            CodeList::VatPointDate,
            CodeList::NoteSubject,
            CodeList::PaymentMeans,
            CodeList::AllowanceReason,
            CodeList::ChargeReason,
            CodeList::VatExemptionReason,
        ];
        for list in lists {
            if let Some(codes) = list.codes() {
                assert!(codes.contains(&list.example()), "{list:?}");
            }
        }
    }

    /// The table of `code_of`, row by row.
    #[test]
    fn a_value_stands_for_a_code_as_the_rule_of_its_list_compares_them() {
        let rows = [
            (CodeList::PaymentMeans, "58", Some("58")),
            (CodeList::PaymentMeans, " 58 ", Some("58")),
            (CodeList::PaymentMeans, "5 8", None),
            (CodeList::PaymentMeans, "999", None),
            (
                CodeList::VatExemptionReason,
                "vatex-eu-ae",
                Some("VATEX-EU-AE"),
            ),
            (CodeList::ChargeReason, "fc", None),
            (CodeList::PaymentMeans, "", None),
        ];
        for (list, value, expected) in rows {
            assert_eq!(list.code_of(value), expected, "{list:?} {value:?}");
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
