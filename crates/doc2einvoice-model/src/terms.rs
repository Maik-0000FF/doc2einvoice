// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The business terms of EN 16931 as a list: the number, the name the
//! standard gives each, its semantic data type, and the business group it
//! belongs to. Labels for a form and the comparison of values read from a
//! page take them from here.

use crate::draft::Occurrence;
use crate::examples::CodeList;
use crate::numbers::{LAST_GROUP, bg, bt};

/// What the identifier of a business term starts with, as in `BT-27`.
const TERM_PREFIX: &str = "BT-";

/// What the identifier of a business group starts with, as in `BG-25`.
const GROUP_PREFIX: &str = "BG-";

/// What a single value of a business term must be, whatever the other values
/// of the draft say: the form the conversion reads it in. Rules over several
/// values, such as the signs of the amounts of a credit note, are not part
/// of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueForm {
    /// A text, beside no scheme.
    Text,
    /// A code, beside no scheme; whether its list holds it is not asked.
    Code,
    /// A code of a closed list, beside no scheme, with spaces around it
    /// allowed, as the rule of the list allows them.
    Listed(CodeList),
    /// An identifier, beside no scheme.
    Identifier,
    /// An identifier, beside a scheme or none.
    OptionalScheme,
    /// An identifier beside a scheme.
    RequiredScheme,
    /// A classification of an item, beside a scheme with its version.
    Classification,
    /// A code of a currency.
    Currency,
    /// A code of a country.
    Country,
    /// A code of a VAT category.
    VatCategory,
    /// A day.
    Date,
    /// A percentage.
    Percentage,
    /// An amount: a number of at most two decimal places, of either sign.
    Amount,
    /// A number of units, of either sign.
    Quantity,
    /// A price of one unit, not negative.
    Price,
    /// The quantity a price of one unit is for, above zero.
    BaseQuantity,
    /// Given by the profile, never by the draft (the specification, BT-24).
    GivenByProfile,
    /// Not taken by the conversion yet (an attached document, BT-125).
    NotSupported,
}

/// The semantic data type of a business term.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataType {
    /// A monetary amount, at most two decimal places.
    Amount,
    /// An attached file.
    BinaryObject,
    /// A code from a code list.
    Code,
    /// A calendar day.
    Date,
    /// A reference to a document.
    DocumentReference,
    /// An identifier, possibly after a scheme.
    Identifier,
    /// A percentage.
    Percentage,
    /// A number of units.
    Quantity,
    /// A written text.
    Text,
    /// The price of one unit.
    UnitPriceAmount,
}

/// A business term (BT) of EN 16931.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Term {
    /// The number, 27 for BT-27.
    pub number: u16,
    /// The name the standard gives it, such as "Seller name".
    pub name: &'static str,
    /// Its semantic data type.
    pub data_type: DataType,
    /// The number of the business group it belongs to directly, none for a
    /// term of the invoice itself.
    pub group: Option<u16>,
    /// The form a single value of it is read in.
    pub form: ValueForm,
}

impl Term {
    /// The identifier as the standard writes it, such as `BT-27`.
    #[must_use]
    pub fn id(&self) -> String {
        format!("{TERM_PREFIX}{}", self.number)
    }
}

const fn term(
    number: u16,
    name: &'static str,
    data_type: DataType,
    group: Option<u16>,
    form: ValueForm,
) -> Term {
    Term {
        number,
        name,
        data_type,
        group,
        form,
    }
}

/// The terms whose value is running text, which takes several lines as a rule:
/// the payment terms, the note of the invoice, the note of a line and the
/// description of an item. Any other text may hold several lines as well, as a
/// name printed over two, but is seldom typed so.
pub const RUNNING_TEXTS: [u16; 4] = [
    bt::PAYMENT_TERMS,
    bt::INVOICE_NOTE,
    bt::INVOICE_LINE_NOTE,
    bt::ITEM_DESCRIPTION,
];

/// Every business term, by number. BT-4 is not assigned in the standard.
pub const TERMS: [Term; 164] = [
    term(
        bt::INVOICE_NUMBER,
        "Invoice number",
        DataType::Identifier,
        None,
        ValueForm::Identifier,
    ),
    term(
        bt::INVOICE_ISSUE_DATE,
        "Invoice issue date",
        DataType::Date,
        None,
        ValueForm::Date,
    ),
    term(
        bt::INVOICE_TYPE_CODE,
        "Invoice type code",
        DataType::Code,
        None,
        ValueForm::Code,
    ),
    term(
        bt::INVOICE_CURRENCY_CODE,
        "Invoice currency code",
        DataType::Code,
        None,
        ValueForm::Currency,
    ),
    term(
        bt::VAT_ACCOUNTING_CURRENCY_CODE,
        "VAT accounting currency code",
        DataType::Code,
        None,
        ValueForm::Currency,
    ),
    term(
        bt::VALUE_ADDED_TAX_POINT_DATE,
        "Value added tax point date",
        DataType::Date,
        None,
        ValueForm::Date,
    ),
    term(
        bt::VALUE_ADDED_TAX_POINT_DATE_CODE,
        "Value added tax point date code",
        DataType::Code,
        None,
        ValueForm::Listed(CodeList::VatPointDate),
    ),
    term(
        bt::PAYMENT_DUE_DATE,
        "Payment due date",
        DataType::Date,
        None,
        ValueForm::Date,
    ),
    term(
        bt::BUYER_REFERENCE,
        "Buyer reference",
        DataType::Text,
        None,
        ValueForm::Text,
    ),
    term(
        bt::PROJECT_REFERENCE,
        "Project reference",
        DataType::DocumentReference,
        None,
        ValueForm::Text,
    ),
    term(
        bt::CONTRACT_REFERENCE,
        "Contract reference",
        DataType::DocumentReference,
        None,
        ValueForm::Text,
    ),
    term(
        bt::PURCHASE_ORDER_REFERENCE,
        "Purchase order reference",
        DataType::DocumentReference,
        None,
        ValueForm::Text,
    ),
    term(
        bt::SALES_ORDER_REFERENCE,
        "Sales order reference",
        DataType::DocumentReference,
        None,
        ValueForm::Text,
    ),
    term(
        bt::RECEIVING_ADVICE_REFERENCE,
        "Receiving advice reference",
        DataType::DocumentReference,
        None,
        ValueForm::Text,
    ),
    term(
        bt::DESPATCH_ADVICE_REFERENCE,
        "Despatch advice reference",
        DataType::DocumentReference,
        None,
        ValueForm::Text,
    ),
    term(
        bt::TENDER_OR_LOT_REFERENCE,
        "Tender or lot reference",
        DataType::DocumentReference,
        None,
        ValueForm::Text,
    ),
    term(
        bt::INVOICED_OBJECT_IDENTIFIER,
        "Invoiced object identifier",
        DataType::Identifier,
        None,
        ValueForm::OptionalScheme,
    ),
    term(
        bt::BUYER_ACCOUNTING_REFERENCE,
        "Buyer accounting reference",
        DataType::Text,
        None,
        ValueForm::Text,
    ),
    term(
        bt::PAYMENT_TERMS,
        "Payment terms",
        DataType::Text,
        None,
        ValueForm::Text,
    ),
    term(
        bt::INVOICE_NOTE_SUBJECT_CODE,
        "Invoice note subject code",
        DataType::Code,
        Some(bg::NOTE),
        ValueForm::Listed(CodeList::NoteSubject),
    ),
    term(
        bt::INVOICE_NOTE,
        "Invoice note",
        DataType::Text,
        Some(bg::NOTE),
        ValueForm::Text,
    ),
    term(
        bt::BUSINESS_PROCESS_TYPE,
        "Business process type",
        DataType::Text,
        Some(bg::PROCESS_CONTROL),
        ValueForm::Text,
    ),
    term(
        bt::SPECIFICATION_IDENTIFIER,
        "Specification identifier",
        DataType::Identifier,
        Some(bg::PROCESS_CONTROL),
        ValueForm::GivenByProfile,
    ),
    term(
        bt::PRECEDING_INVOICE_REFERENCE,
        "Preceding Invoice reference",
        DataType::DocumentReference,
        Some(bg::PRECEDING_INVOICE),
        ValueForm::Text,
    ),
    term(
        bt::PRECEDING_INVOICE_ISSUE_DATE,
        "Preceding Invoice issue date",
        DataType::Date,
        Some(bg::PRECEDING_INVOICE),
        ValueForm::Date,
    ),
    term(
        bt::SELLER_NAME,
        "Seller name",
        DataType::Text,
        Some(bg::SELLER),
        ValueForm::Text,
    ),
    term(
        bt::SELLER_TRADING_NAME,
        "Seller trading name",
        DataType::Text,
        Some(bg::SELLER),
        ValueForm::Text,
    ),
    term(
        bt::SELLER_IDENTIFIER,
        "Seller identifier",
        DataType::Identifier,
        Some(bg::SELLER),
        ValueForm::OptionalScheme,
    ),
    term(
        bt::SELLER_LEGAL_REGISTRATION_IDENTIFIER,
        "Seller legal registration identifier",
        DataType::Identifier,
        Some(bg::SELLER),
        ValueForm::OptionalScheme,
    ),
    term(
        bt::SELLER_VAT_IDENTIFIER,
        "Seller VAT identifier",
        DataType::Identifier,
        Some(bg::SELLER),
        ValueForm::Identifier,
    ),
    term(
        bt::SELLER_TAX_REGISTRATION_IDENTIFIER,
        "Seller tax registration identifier",
        DataType::Identifier,
        Some(bg::SELLER),
        ValueForm::Identifier,
    ),
    term(
        bt::SELLER_ADDITIONAL_LEGAL_INFORMATION,
        "Seller additional legal information",
        DataType::Text,
        Some(bg::SELLER),
        ValueForm::Text,
    ),
    term(
        bt::SELLER_ELECTRONIC_ADDRESS,
        "Seller electronic address",
        DataType::Identifier,
        Some(bg::SELLER),
        ValueForm::RequiredScheme,
    ),
    term(
        bt::SELLER_ADDRESS_LINE_1,
        "Seller address line 1",
        DataType::Text,
        Some(bg::SELLER_ADDRESS),
        ValueForm::Text,
    ),
    term(
        bt::SELLER_ADDRESS_LINE_2,
        "Seller address line 2",
        DataType::Text,
        Some(bg::SELLER_ADDRESS),
        ValueForm::Text,
    ),
    term(
        bt::SELLER_CITY,
        "Seller city",
        DataType::Text,
        Some(bg::SELLER_ADDRESS),
        ValueForm::Text,
    ),
    term(
        bt::SELLER_POST_CODE,
        "Seller post code",
        DataType::Text,
        Some(bg::SELLER_ADDRESS),
        ValueForm::Text,
    ),
    term(
        bt::SELLER_COUNTRY_SUBDIVISION,
        "Seller country subdivision",
        DataType::Text,
        Some(bg::SELLER_ADDRESS),
        ValueForm::Text,
    ),
    term(
        bt::SELLER_COUNTRY_CODE,
        "Seller country code",
        DataType::Code,
        Some(bg::SELLER_ADDRESS),
        ValueForm::Country,
    ),
    term(
        bt::SELLER_CONTACT_POINT,
        "Seller contact point",
        DataType::Text,
        Some(bg::SELLER_CONTACT),
        ValueForm::Text,
    ),
    term(
        bt::SELLER_CONTACT_TELEPHONE_NUMBER,
        "Seller contact telephone number",
        DataType::Text,
        Some(bg::SELLER_CONTACT),
        ValueForm::Text,
    ),
    term(
        bt::SELLER_CONTACT_EMAIL_ADDRESS,
        "Seller contact email address",
        DataType::Text,
        Some(bg::SELLER_CONTACT),
        ValueForm::Text,
    ),
    term(
        bt::BUYER_NAME,
        "Buyer name",
        DataType::Text,
        Some(bg::BUYER),
        ValueForm::Text,
    ),
    term(
        bt::BUYER_TRADING_NAME,
        "Buyer trading name",
        DataType::Text,
        Some(bg::BUYER),
        ValueForm::Text,
    ),
    term(
        bt::BUYER_IDENTIFIER,
        "Buyer identifier",
        DataType::Identifier,
        Some(bg::BUYER),
        ValueForm::OptionalScheme,
    ),
    term(
        bt::BUYER_LEGAL_REGISTRATION_IDENTIFIER,
        "Buyer legal registration identifier",
        DataType::Identifier,
        Some(bg::BUYER),
        ValueForm::OptionalScheme,
    ),
    term(
        bt::BUYER_VAT_IDENTIFIER,
        "Buyer VAT identifier",
        DataType::Identifier,
        Some(bg::BUYER),
        ValueForm::Identifier,
    ),
    term(
        bt::BUYER_ELECTRONIC_ADDRESS,
        "Buyer electronic address",
        DataType::Identifier,
        Some(bg::BUYER),
        ValueForm::RequiredScheme,
    ),
    term(
        bt::BUYER_ADDRESS_LINE_1,
        "Buyer address line 1",
        DataType::Text,
        Some(bg::BUYER_ADDRESS),
        ValueForm::Text,
    ),
    term(
        bt::BUYER_ADDRESS_LINE_2,
        "Buyer address line 2",
        DataType::Text,
        Some(bg::BUYER_ADDRESS),
        ValueForm::Text,
    ),
    term(
        bt::BUYER_CITY,
        "Buyer city",
        DataType::Text,
        Some(bg::BUYER_ADDRESS),
        ValueForm::Text,
    ),
    term(
        bt::BUYER_POST_CODE,
        "Buyer post code",
        DataType::Text,
        Some(bg::BUYER_ADDRESS),
        ValueForm::Text,
    ),
    term(
        bt::BUYER_COUNTRY_SUBDIVISION,
        "Buyer country subdivision",
        DataType::Text,
        Some(bg::BUYER_ADDRESS),
        ValueForm::Text,
    ),
    term(
        bt::BUYER_COUNTRY_CODE,
        "Buyer country code",
        DataType::Code,
        Some(bg::BUYER_ADDRESS),
        ValueForm::Country,
    ),
    term(
        bt::BUYER_CONTACT_POINT,
        "Buyer contact point",
        DataType::Text,
        Some(bg::BUYER_CONTACT),
        ValueForm::Text,
    ),
    term(
        bt::BUYER_CONTACT_TELEPHONE_NUMBER,
        "Buyer contact telephone number",
        DataType::Text,
        Some(bg::BUYER_CONTACT),
        ValueForm::Text,
    ),
    term(
        bt::BUYER_CONTACT_EMAIL_ADDRESS,
        "Buyer contact email address",
        DataType::Text,
        Some(bg::BUYER_CONTACT),
        ValueForm::Text,
    ),
    term(
        bt::PAYEE_NAME,
        "Payee name",
        DataType::Text,
        Some(bg::PAYEE),
        ValueForm::Text,
    ),
    term(
        bt::PAYEE_IDENTIFIER,
        "Payee identifier",
        DataType::Identifier,
        Some(bg::PAYEE),
        ValueForm::OptionalScheme,
    ),
    term(
        bt::PAYEE_LEGAL_REGISTRATION_IDENTIFIER,
        "Payee legal registration identifier",
        DataType::Identifier,
        Some(bg::PAYEE),
        ValueForm::OptionalScheme,
    ),
    term(
        bt::SELLER_TAX_REPRESENTATIVE_NAME,
        "Seller tax representative name",
        DataType::Text,
        Some(bg::TAX_REPRESENTATIVE),
        ValueForm::Text,
    ),
    term(
        bt::SELLER_TAX_REPRESENTATIVE_VAT_IDENTIFIER,
        "Seller tax representative VAT identifier",
        DataType::Identifier,
        Some(bg::TAX_REPRESENTATIVE),
        ValueForm::Identifier,
    ),
    term(
        bt::TAX_REPRESENTATIVE_ADDRESS_LINE_1,
        "Tax representative address line 1",
        DataType::Text,
        Some(bg::TAX_REPRESENTATIVE_ADDRESS),
        ValueForm::Text,
    ),
    term(
        bt::TAX_REPRESENTATIVE_ADDRESS_LINE_2,
        "Tax representative address line 2",
        DataType::Text,
        Some(bg::TAX_REPRESENTATIVE_ADDRESS),
        ValueForm::Text,
    ),
    term(
        bt::TAX_REPRESENTATIVE_CITY,
        "Tax representative city",
        DataType::Text,
        Some(bg::TAX_REPRESENTATIVE_ADDRESS),
        ValueForm::Text,
    ),
    term(
        bt::TAX_REPRESENTATIVE_POST_CODE,
        "Tax representative post code",
        DataType::Text,
        Some(bg::TAX_REPRESENTATIVE_ADDRESS),
        ValueForm::Text,
    ),
    term(
        bt::TAX_REPRESENTATIVE_COUNTRY_SUBDIVISION,
        "Tax representative country subdivision",
        DataType::Text,
        Some(bg::TAX_REPRESENTATIVE_ADDRESS),
        ValueForm::Text,
    ),
    term(
        bt::TAX_REPRESENTATIVE_COUNTRY_CODE,
        "Tax representative country code",
        DataType::Code,
        Some(bg::TAX_REPRESENTATIVE_ADDRESS),
        ValueForm::Country,
    ),
    term(
        bt::DELIVER_TO_PARTY_NAME,
        "Deliver to party name",
        DataType::Text,
        Some(bg::DELIVERY),
        ValueForm::Text,
    ),
    term(
        bt::DELIVER_TO_LOCATION_IDENTIFIER,
        "Deliver to location identifier",
        DataType::Identifier,
        Some(bg::DELIVERY),
        ValueForm::OptionalScheme,
    ),
    term(
        bt::ACTUAL_DELIVERY_DATE,
        "Actual delivery date",
        DataType::Date,
        Some(bg::DELIVERY),
        ValueForm::Date,
    ),
    term(
        bt::INVOICING_PERIOD_START_DATE,
        "Invoicing period start date",
        DataType::Date,
        Some(bg::INVOICING_PERIOD),
        ValueForm::Date,
    ),
    term(
        bt::INVOICING_PERIOD_END_DATE,
        "Invoicing period end date",
        DataType::Date,
        Some(bg::INVOICING_PERIOD),
        ValueForm::Date,
    ),
    term(
        bt::DELIVER_TO_ADDRESS_LINE_1,
        "Deliver to address line 1",
        DataType::Text,
        Some(bg::DELIVERY_ADDRESS),
        ValueForm::Text,
    ),
    term(
        bt::DELIVER_TO_ADDRESS_LINE_2,
        "Deliver to address line 2",
        DataType::Text,
        Some(bg::DELIVERY_ADDRESS),
        ValueForm::Text,
    ),
    term(
        bt::DELIVER_TO_CITY,
        "Deliver to city",
        DataType::Text,
        Some(bg::DELIVERY_ADDRESS),
        ValueForm::Text,
    ),
    term(
        bt::DELIVER_TO_POST_CODE,
        "Deliver to post code",
        DataType::Text,
        Some(bg::DELIVERY_ADDRESS),
        ValueForm::Text,
    ),
    term(
        bt::DELIVER_TO_COUNTRY_SUBDIVISION,
        "Deliver to country subdivision",
        DataType::Text,
        Some(bg::DELIVERY_ADDRESS),
        ValueForm::Text,
    ),
    term(
        bt::DELIVER_TO_COUNTRY_CODE,
        "Deliver to country code",
        DataType::Code,
        Some(bg::DELIVERY_ADDRESS),
        ValueForm::Country,
    ),
    term(
        bt::PAYMENT_MEANS_TYPE_CODE,
        "Payment means type code",
        DataType::Code,
        Some(bg::PAYMENT),
        ValueForm::Listed(CodeList::PaymentMeans),
    ),
    term(
        bt::PAYMENT_MEANS_TEXT,
        "Payment means text",
        DataType::Text,
        Some(bg::PAYMENT),
        ValueForm::Text,
    ),
    term(
        bt::REMITTANCE_INFORMATION,
        "Remittance information",
        DataType::Text,
        Some(bg::PAYMENT),
        ValueForm::Text,
    ),
    term(
        bt::PAYMENT_ACCOUNT_IDENTIFIER,
        "Payment account identifier",
        DataType::Identifier,
        Some(bg::CREDIT_TRANSFER),
        ValueForm::Identifier,
    ),
    term(
        bt::PAYMENT_ACCOUNT_NAME,
        "Payment account name",
        DataType::Text,
        Some(bg::CREDIT_TRANSFER),
        ValueForm::Text,
    ),
    term(
        bt::PAYMENT_SERVICE_PROVIDER_IDENTIFIER,
        "Payment service provider identifier",
        DataType::Identifier,
        Some(bg::CREDIT_TRANSFER),
        ValueForm::Identifier,
    ),
    term(
        bt::PAYMENT_CARD_PRIMARY_ACCOUNT_NUMBER,
        "Payment card primary account number",
        DataType::Text,
        Some(bg::PAYMENT_CARD),
        ValueForm::Text,
    ),
    term(
        bt::PAYMENT_CARD_HOLDER_NAME,
        "Payment card holder name",
        DataType::Text,
        Some(bg::PAYMENT_CARD),
        ValueForm::Text,
    ),
    term(
        bt::MANDATE_REFERENCE_IDENTIFIER,
        "Mandate reference identifier",
        DataType::Identifier,
        Some(bg::DIRECT_DEBIT),
        ValueForm::Identifier,
    ),
    term(
        bt::BANK_ASSIGNED_CREDITOR_IDENTIFIER,
        "Bank assigned creditor identifier",
        DataType::Identifier,
        Some(bg::DIRECT_DEBIT),
        ValueForm::Identifier,
    ),
    term(
        bt::DEBITED_ACCOUNT_IDENTIFIER,
        "Debited account identifier",
        DataType::Identifier,
        Some(bg::DIRECT_DEBIT),
        ValueForm::Identifier,
    ),
    term(
        bt::DOCUMENT_LEVEL_ALLOWANCE_AMOUNT,
        "Document level allowance amount",
        DataType::Amount,
        Some(bg::ALLOWANCE),
        ValueForm::Amount,
    ),
    term(
        bt::DOCUMENT_LEVEL_ALLOWANCE_BASE_AMOUNT,
        "Document level allowance base amount",
        DataType::Amount,
        Some(bg::ALLOWANCE),
        ValueForm::Amount,
    ),
    term(
        bt::DOCUMENT_LEVEL_ALLOWANCE_PERCENTAGE,
        "Document level allowance percentage",
        DataType::Percentage,
        Some(bg::ALLOWANCE),
        ValueForm::Percentage,
    ),
    term(
        bt::DOCUMENT_LEVEL_ALLOWANCE_VAT_CATEGORY_CODE,
        "Document level allowance VAT category code",
        DataType::Code,
        Some(bg::ALLOWANCE),
        ValueForm::VatCategory,
    ),
    term(
        bt::DOCUMENT_LEVEL_ALLOWANCE_VAT_RATE,
        "Document level allowance VAT rate",
        DataType::Percentage,
        Some(bg::ALLOWANCE),
        ValueForm::Percentage,
    ),
    term(
        bt::DOCUMENT_LEVEL_ALLOWANCE_REASON,
        "Document level allowance reason",
        DataType::Text,
        Some(bg::ALLOWANCE),
        ValueForm::Text,
    ),
    term(
        bt::DOCUMENT_LEVEL_ALLOWANCE_REASON_CODE,
        "Document level allowance reason code",
        DataType::Code,
        Some(bg::ALLOWANCE),
        ValueForm::Listed(CodeList::AllowanceReason),
    ),
    term(
        bt::DOCUMENT_LEVEL_CHARGE_AMOUNT,
        "Document level charge amount",
        DataType::Amount,
        Some(bg::CHARGE),
        ValueForm::Amount,
    ),
    term(
        bt::DOCUMENT_LEVEL_CHARGE_BASE_AMOUNT,
        "Document level charge base amount",
        DataType::Amount,
        Some(bg::CHARGE),
        ValueForm::Amount,
    ),
    term(
        bt::DOCUMENT_LEVEL_CHARGE_PERCENTAGE,
        "Document level charge percentage",
        DataType::Percentage,
        Some(bg::CHARGE),
        ValueForm::Percentage,
    ),
    term(
        bt::DOCUMENT_LEVEL_CHARGE_VAT_CATEGORY_CODE,
        "Document level charge VAT category code",
        DataType::Code,
        Some(bg::CHARGE),
        ValueForm::VatCategory,
    ),
    term(
        bt::DOCUMENT_LEVEL_CHARGE_VAT_RATE,
        "Document level charge VAT rate",
        DataType::Percentage,
        Some(bg::CHARGE),
        ValueForm::Percentage,
    ),
    term(
        bt::DOCUMENT_LEVEL_CHARGE_REASON,
        "Document level charge reason",
        DataType::Text,
        Some(bg::CHARGE),
        ValueForm::Text,
    ),
    term(
        bt::DOCUMENT_LEVEL_CHARGE_REASON_CODE,
        "Document level charge reason code",
        DataType::Code,
        Some(bg::CHARGE),
        ValueForm::Listed(CodeList::ChargeReason),
    ),
    term(
        bt::SUM_OF_INVOICE_LINE_NET_AMOUNT,
        "Sum of Invoice line net amount",
        DataType::Amount,
        Some(bg::TOTALS),
        ValueForm::Amount,
    ),
    term(
        bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL,
        "Sum of allowances on document level",
        DataType::Amount,
        Some(bg::TOTALS),
        ValueForm::Amount,
    ),
    term(
        bt::SUM_OF_CHARGES_ON_DOCUMENT_LEVEL,
        "Sum of charges on document level",
        DataType::Amount,
        Some(bg::TOTALS),
        ValueForm::Amount,
    ),
    term(
        bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT,
        "Invoice total amount without VAT",
        DataType::Amount,
        Some(bg::TOTALS),
        ValueForm::Amount,
    ),
    term(
        bt::INVOICE_TOTAL_VAT_AMOUNT,
        "Invoice total VAT amount",
        DataType::Amount,
        Some(bg::TOTALS),
        ValueForm::Amount,
    ),
    term(
        bt::INVOICE_TOTAL_VAT_AMOUNT_IN_ACCOUNTING_CURRENCY,
        "Invoice total VAT amount in accounting currency",
        DataType::Amount,
        Some(bg::TOTALS),
        ValueForm::Amount,
    ),
    term(
        bt::INVOICE_TOTAL_AMOUNT_WITH_VAT,
        "Invoice total amount with VAT",
        DataType::Amount,
        Some(bg::TOTALS),
        ValueForm::Amount,
    ),
    term(
        bt::PAID_AMOUNT,
        "Paid amount",
        DataType::Amount,
        Some(bg::TOTALS),
        ValueForm::Amount,
    ),
    term(
        bt::ROUNDING_AMOUNT,
        "Rounding amount",
        DataType::Amount,
        Some(bg::TOTALS),
        ValueForm::Amount,
    ),
    term(
        bt::AMOUNT_DUE_FOR_PAYMENT,
        "Amount due for payment",
        DataType::Amount,
        Some(bg::TOTALS),
        ValueForm::Amount,
    ),
    term(
        bt::VAT_CATEGORY_TAXABLE_AMOUNT,
        "VAT category taxable amount",
        DataType::Amount,
        Some(bg::VAT_BREAKDOWN),
        ValueForm::Amount,
    ),
    term(
        bt::VAT_CATEGORY_TAX_AMOUNT,
        "VAT category tax amount",
        DataType::Amount,
        Some(bg::VAT_BREAKDOWN),
        ValueForm::Amount,
    ),
    term(
        bt::VAT_CATEGORY_CODE,
        "VAT category code",
        DataType::Code,
        Some(bg::VAT_BREAKDOWN),
        ValueForm::VatCategory,
    ),
    term(
        bt::VAT_CATEGORY_RATE,
        "VAT category rate",
        DataType::Percentage,
        Some(bg::VAT_BREAKDOWN),
        ValueForm::Percentage,
    ),
    term(
        bt::VAT_EXEMPTION_REASON_TEXT,
        "VAT exemption reason text",
        DataType::Text,
        Some(bg::VAT_BREAKDOWN),
        ValueForm::Text,
    ),
    term(
        bt::VAT_EXEMPTION_REASON_CODE,
        "VAT exemption reason code",
        DataType::Code,
        Some(bg::VAT_BREAKDOWN),
        ValueForm::Listed(CodeList::VatExemptionReason),
    ),
    term(
        bt::SUPPORTING_DOCUMENT_REFERENCE,
        "Supporting document reference",
        DataType::DocumentReference,
        Some(bg::SUPPORTING_DOCUMENT),
        ValueForm::Text,
    ),
    term(
        bt::SUPPORTING_DOCUMENT_DESCRIPTION,
        "Supporting document description",
        DataType::Text,
        Some(bg::SUPPORTING_DOCUMENT),
        ValueForm::Text,
    ),
    term(
        bt::EXTERNAL_DOCUMENT_LOCATION,
        "External document location",
        DataType::Text,
        Some(bg::SUPPORTING_DOCUMENT),
        ValueForm::Text,
    ),
    term(
        bt::ATTACHED_DOCUMENT,
        "Attached document",
        DataType::BinaryObject,
        Some(bg::SUPPORTING_DOCUMENT),
        ValueForm::NotSupported,
    ),
    term(
        bt::INVOICE_LINE_IDENTIFIER,
        "Invoice line identifier",
        DataType::Identifier,
        Some(bg::LINE),
        ValueForm::Identifier,
    ),
    term(
        bt::INVOICE_LINE_NOTE,
        "Invoice line note",
        DataType::Text,
        Some(bg::LINE),
        ValueForm::Text,
    ),
    term(
        bt::INVOICE_LINE_OBJECT_IDENTIFIER,
        "Invoice line object identifier",
        DataType::Identifier,
        Some(bg::LINE),
        ValueForm::OptionalScheme,
    ),
    term(
        bt::INVOICED_QUANTITY,
        "Invoiced quantity",
        DataType::Quantity,
        Some(bg::LINE),
        ValueForm::Quantity,
    ),
    term(
        bt::INVOICED_QUANTITY_UNIT_OF_MEASURE_CODE,
        "Invoiced quantity unit of measure code",
        DataType::Code,
        Some(bg::LINE),
        ValueForm::Code,
    ),
    term(
        bt::INVOICE_LINE_NET_AMOUNT,
        "Invoice line net amount",
        DataType::Amount,
        Some(bg::LINE),
        ValueForm::Amount,
    ),
    term(
        bt::REFERENCED_PURCHASE_ORDER_LINE_REFERENCE,
        "Referenced purchase order line reference",
        DataType::DocumentReference,
        Some(bg::LINE),
        ValueForm::Text,
    ),
    term(
        bt::INVOICE_LINE_BUYER_ACCOUNTING_REFERENCE,
        "Invoice line Buyer accounting reference",
        DataType::Text,
        Some(bg::LINE),
        ValueForm::Text,
    ),
    term(
        bt::INVOICE_LINE_PERIOD_START_DATE,
        "Invoice line period start date",
        DataType::Date,
        Some(bg::LINE_PERIOD),
        ValueForm::Date,
    ),
    term(
        bt::INVOICE_LINE_PERIOD_END_DATE,
        "Invoice line period end date",
        DataType::Date,
        Some(bg::LINE_PERIOD),
        ValueForm::Date,
    ),
    term(
        bt::INVOICE_LINE_ALLOWANCE_AMOUNT,
        "Invoice line allowance amount",
        DataType::Amount,
        Some(bg::LINE_ALLOWANCE),
        ValueForm::Amount,
    ),
    term(
        bt::INVOICE_LINE_ALLOWANCE_BASE_AMOUNT,
        "Invoice line allowance base amount",
        DataType::Amount,
        Some(bg::LINE_ALLOWANCE),
        ValueForm::Amount,
    ),
    term(
        bt::INVOICE_LINE_ALLOWANCE_PERCENTAGE,
        "Invoice line allowance percentage",
        DataType::Percentage,
        Some(bg::LINE_ALLOWANCE),
        ValueForm::Percentage,
    ),
    term(
        bt::INVOICE_LINE_ALLOWANCE_REASON,
        "Invoice line allowance reason",
        DataType::Text,
        Some(bg::LINE_ALLOWANCE),
        ValueForm::Text,
    ),
    term(
        bt::INVOICE_LINE_ALLOWANCE_REASON_CODE,
        "Invoice line allowance reason code",
        DataType::Code,
        Some(bg::LINE_ALLOWANCE),
        ValueForm::Listed(CodeList::AllowanceReason),
    ),
    term(
        bt::INVOICE_LINE_CHARGE_AMOUNT,
        "Invoice line charge amount",
        DataType::Amount,
        Some(bg::LINE_CHARGE),
        ValueForm::Amount,
    ),
    term(
        bt::INVOICE_LINE_CHARGE_BASE_AMOUNT,
        "Invoice line charge base amount",
        DataType::Amount,
        Some(bg::LINE_CHARGE),
        ValueForm::Amount,
    ),
    term(
        bt::INVOICE_LINE_CHARGE_PERCENTAGE,
        "Invoice line charge percentage",
        DataType::Percentage,
        Some(bg::LINE_CHARGE),
        ValueForm::Percentage,
    ),
    term(
        bt::INVOICE_LINE_CHARGE_REASON,
        "Invoice line charge reason",
        DataType::Text,
        Some(bg::LINE_CHARGE),
        ValueForm::Text,
    ),
    term(
        bt::INVOICE_LINE_CHARGE_REASON_CODE,
        "Invoice line charge reason code",
        DataType::Code,
        Some(bg::LINE_CHARGE),
        ValueForm::Listed(CodeList::ChargeReason),
    ),
    term(
        bt::ITEM_NET_PRICE,
        "Item net price",
        DataType::UnitPriceAmount,
        Some(bg::PRICE),
        ValueForm::Price,
    ),
    term(
        bt::ITEM_PRICE_DISCOUNT,
        "Item price discount",
        DataType::UnitPriceAmount,
        Some(bg::PRICE),
        ValueForm::Price,
    ),
    term(
        bt::ITEM_GROSS_PRICE,
        "Item gross price",
        DataType::UnitPriceAmount,
        Some(bg::PRICE),
        ValueForm::Price,
    ),
    term(
        bt::ITEM_PRICE_BASE_QUANTITY,
        "Item price base quantity",
        DataType::Quantity,
        Some(bg::PRICE),
        ValueForm::BaseQuantity,
    ),
    term(
        bt::ITEM_PRICE_BASE_QUANTITY_UNIT_OF_MEASURE_CODE,
        "Item price base quantity unit of measure code",
        DataType::Code,
        Some(bg::PRICE),
        ValueForm::Code,
    ),
    term(
        bt::INVOICED_ITEM_VAT_CATEGORY_CODE,
        "Invoiced item VAT category code",
        DataType::Code,
        Some(bg::LINE_VAT),
        ValueForm::VatCategory,
    ),
    term(
        bt::INVOICED_ITEM_VAT_RATE,
        "Invoiced item VAT rate",
        DataType::Percentage,
        Some(bg::LINE_VAT),
        ValueForm::Percentage,
    ),
    term(
        bt::ITEM_NAME,
        "Item name",
        DataType::Text,
        Some(bg::ITEM),
        ValueForm::Text,
    ),
    term(
        bt::ITEM_DESCRIPTION,
        "Item description",
        DataType::Text,
        Some(bg::ITEM),
        ValueForm::Text,
    ),
    term(
        bt::ITEM_SELLERS_IDENTIFIER,
        "Item Sellers identifier",
        DataType::Identifier,
        Some(bg::ITEM),
        ValueForm::Identifier,
    ),
    term(
        bt::ITEM_BUYERS_IDENTIFIER,
        "Item Buyers identifier",
        DataType::Identifier,
        Some(bg::ITEM),
        ValueForm::Identifier,
    ),
    term(
        bt::ITEM_STANDARD_IDENTIFIER,
        "Item standard identifier",
        DataType::Identifier,
        Some(bg::ITEM),
        ValueForm::RequiredScheme,
    ),
    term(
        bt::ITEM_CLASSIFICATION_IDENTIFIER,
        "Item classification identifier",
        DataType::Identifier,
        Some(bg::ITEM),
        ValueForm::Classification,
    ),
    term(
        bt::ITEM_COUNTRY_OF_ORIGIN,
        "Item country of origin",
        DataType::Code,
        Some(bg::ITEM),
        ValueForm::Country,
    ),
    term(
        bt::ITEM_ATTRIBUTE_NAME,
        "Item attribute name",
        DataType::Text,
        Some(bg::ITEM_ATTRIBUTE),
        ValueForm::Text,
    ),
    term(
        bt::ITEM_ATTRIBUTE_VALUE,
        "Item attribute value",
        DataType::Text,
        Some(bg::ITEM_ATTRIBUTE),
        ValueForm::Text,
    ),
    term(
        bt::SELLER_ADDRESS_LINE_3,
        "Seller address line 3",
        DataType::Text,
        Some(bg::SELLER_ADDRESS),
        ValueForm::Text,
    ),
    term(
        bt::BUYER_ADDRESS_LINE_3,
        "Buyer address line 3",
        DataType::Text,
        Some(bg::BUYER_ADDRESS),
        ValueForm::Text,
    ),
    term(
        bt::TAX_REPRESENTATIVE_ADDRESS_LINE_3,
        "Tax representative address line 3",
        DataType::Text,
        Some(bg::TAX_REPRESENTATIVE_ADDRESS),
        ValueForm::Text,
    ),
    term(
        bt::DELIVER_TO_ADDRESS_LINE_3,
        "Deliver to address line 3",
        DataType::Text,
        Some(bg::DELIVERY_ADDRESS),
        ValueForm::Text,
    ),
];

/// A business group (BG) of EN 16931: its name, and its place among the
/// groups.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Group {
    /// The number, 25 for BG-25.
    pub number: u16,
    /// The name the standard gives it.
    pub name: &'static str,
    /// The number of the group it belongs to, none for a group of the invoice
    /// itself.
    pub parent: Option<u16>,
    /// Whether it may occur more than once where it stands.
    pub repeatable: bool,
}

impl Group {
    /// The identifier as the standard writes it, such as `BG-25`.
    #[must_use]
    pub fn id(&self) -> String {
        group_id(self.number)
    }
}

const fn group(number: u16, name: &'static str, parent: Option<u16>, repeatable: bool) -> Group {
    Group {
        number,
        name,
        parent,
        repeatable,
    }
}

/// Every business group, by number, with the name the standard gives it.
pub const GROUPS: [Group; 32] = [
    group(bg::NOTE, "Invoice note", None, true),
    group(bg::PROCESS_CONTROL, "Process control", None, false),
    group(
        bg::PRECEDING_INVOICE,
        "Preceding invoice reference",
        None,
        true,
    ),
    group(bg::SELLER, "Seller", None, false),
    group(
        bg::SELLER_ADDRESS,
        "Seller postal address",
        Some(bg::SELLER),
        false,
    ),
    group(
        bg::SELLER_CONTACT,
        "Seller contact",
        Some(bg::SELLER),
        false,
    ),
    group(bg::BUYER, "Buyer", None, false),
    group(
        bg::BUYER_ADDRESS,
        "Buyer postal address",
        Some(bg::BUYER),
        false,
    ),
    group(bg::BUYER_CONTACT, "Buyer contact", Some(bg::BUYER), false),
    group(bg::PAYEE, "Payee", None, false),
    group(
        bg::TAX_REPRESENTATIVE,
        "Seller tax representative party",
        None,
        false,
    ),
    group(
        bg::TAX_REPRESENTATIVE_ADDRESS,
        "Seller tax representative postal address",
        Some(bg::TAX_REPRESENTATIVE),
        false,
    ),
    group(bg::DELIVERY, "Delivery information", None, false),
    group(
        bg::INVOICING_PERIOD,
        "Invoicing period",
        Some(bg::DELIVERY),
        false,
    ),
    group(
        bg::DELIVERY_ADDRESS,
        "Deliver to address",
        Some(bg::DELIVERY),
        false,
    ),
    group(bg::PAYMENT, "Payment instructions", None, false),
    group(
        bg::CREDIT_TRANSFER,
        "Credit transfer",
        Some(bg::PAYMENT),
        true,
    ),
    group(
        bg::PAYMENT_CARD,
        "Payment card information",
        Some(bg::PAYMENT),
        false,
    ),
    group(bg::DIRECT_DEBIT, "Direct debit", Some(bg::PAYMENT), false),
    group(bg::ALLOWANCE, "Document level allowances", None, true),
    group(bg::CHARGE, "Document level charges", None, true),
    group(bg::TOTALS, "Document totals", None, false),
    group(bg::VAT_BREAKDOWN, "VAT breakdown", None, true),
    group(
        bg::SUPPORTING_DOCUMENT,
        "Additional supporting documents",
        None,
        true,
    ),
    group(bg::LINE, "Invoice line", None, true),
    group(
        bg::LINE_PERIOD,
        "Invoice line period",
        Some(bg::LINE),
        false,
    ),
    group(
        bg::LINE_ALLOWANCE,
        "Invoice line allowances",
        Some(bg::LINE),
        true,
    ),
    group(
        bg::LINE_CHARGE,
        "Invoice line charges",
        Some(bg::LINE),
        true,
    ),
    group(bg::PRICE, "Price details", Some(bg::LINE), false),
    group(bg::LINE_VAT, "Line VAT information", Some(bg::LINE), false),
    group(bg::ITEM, "Item information", Some(bg::LINE), false),
    group(bg::ITEM_ATTRIBUTE, "Item attributes", Some(bg::ITEM), true),
];

/// The business group with `number`, if there is one.
#[must_use]
pub fn group_by_number(number: u16) -> Option<&'static Group> {
    GROUPS.iter().find(|group| group.number == number)
}

/// The repeatable groups a group stands in, itself included, outermost
/// first: the groups whose occurrence has to be named to say where one of
/// its values stands.
///
/// | Group                          | Repeatable groups |
/// |--------------------------------|-------------------|
/// | none: the invoice itself       | none              |
/// | BG-4, the seller               | none              |
/// | BG-5, in BG-4                  | none              |
/// | BG-25, an invoice line         | BG-25             |
/// | BG-29, in BG-25                | BG-25             |
/// | BG-27, repeatable in BG-25     | BG-25, BG-27      |
/// | BG-32, in BG-31, in BG-25      | BG-25, BG-32      |
/// | BG-17, repeatable in BG-16     | BG-17             |
/// | a number that is no group      | none              |
#[must_use]
pub fn repeatable_groups(group: Option<u16>) -> Vec<u16> {
    group_chain(group)
        .into_iter()
        .filter(|group| group.repeatable)
        .map(|group| group.number)
        .collect()
}

/// The groups a group stands in, itself included, outermost first: where the
/// form shows its terms.
///
/// | Group                          | Chain               |
/// |--------------------------------|---------------------|
/// | none: the invoice itself       | none                |
/// | BG-4, the seller               | BG-4                |
/// | BG-5, in BG-4                  | BG-4, BG-5          |
/// | BG-25, an invoice line         | BG-25               |
/// | BG-32, in BG-31, in BG-25      | BG-25, BG-31, BG-32 |
/// | a number that is no group      | none                |
#[must_use]
pub fn group_chain(group: Option<u16>) -> Vec<&'static Group> {
    let mut chain = Vec::new();
    let mut current = group.and_then(group_by_number);
    while let Some(group) = current {
        chain.push(group);
        current = group.parent.and_then(group_by_number);
    }
    chain.reverse();
    chain
}

/// Why a value of a business term cannot stand at the place it names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Misplacement {
    /// The number is no business term of the standard.
    UnknownTerm,
    /// The place names occurrences of groups the term does not stand in.
    Misplaced,
}

/// Whether a value of the business term `term` can stand at the place
/// `within` names: the occurrences of the repeatable groups it stands in,
/// outermost first, and no others.
///
/// | Term                 | Occurrences it names                 | Outcome              |
/// |----------------------|--------------------------------------|----------------------|
/// | of the invoice       | none                                 | stands               |
/// | of an invoice line   | the line                             | stands               |
/// | of an item attribute | the line, then the attribute         | stands               |
/// | of an invoice line   | a line with a large index            | stands               |
/// | of the invoice       | a line                               | refused: misplaced   |
/// | of an invoice line   | none                                 | refused: misplaced   |
/// | of an invoice line   | a row of the VAT breakdown           | refused: misplaced   |
/// | of an invoice line   | the line twice                       | refused: misplaced   |
/// | of an item attribute | the attribute, then the line         | refused: misplaced   |
/// | not assigned, as 4   | any                                  | refused: unknown     |
/// | beyond the last term | any                                  | refused: unknown     |
/// | 0                    | any                                  | refused: unknown     |
///
/// How large the index of an occurrence is does not matter here: whether the
/// occurrences of a group are counted without a gap is a question of the
/// whole draft.
///
/// # Errors
///
/// Returns the [`Misplacement`] that says why the value cannot stand there.
pub fn stands_at(term: u16, within: &[Occurrence]) -> Result<(), Misplacement> {
    let term = term_by_number(term).ok_or(Misplacement::UnknownTerm)?;
    let named = within.iter().map(|occurrence| occurrence.group);
    if named.eq(repeatable_groups(term.group)) {
        Ok(())
    } else {
        Err(Misplacement::Misplaced)
    }
}

/// The business term with `number`, if the standard assigns it.
#[must_use]
pub fn term_by_number(number: u16) -> Option<&'static Term> {
    TERMS.iter().find(|term| term.number == number)
}

/// The form a value of a business term is read in; none for a number that
/// names no term.
#[must_use]
pub fn term_form(number: u16) -> Option<ValueForm> {
    term_by_number(number).map(|term| term.form)
}

/// The business term an identifier such as `BT-27` names, if there is one.
///
/// | Identifier | Term   |
/// |------------|--------|
/// | `BT-27`    | BT-27  |
/// | `BT-4`     | none (the number is not assigned) |
/// | `BG-25`    | none (a group, not a term) |
/// | `BT-027`, `BT-+27`, `bt-27`, `BT-`, `27`, `BT-27 ` | none |
#[must_use]
pub fn term_by_id(id: &str) -> Option<&'static Term> {
    term_by_number(number_after(id, TERM_PREFIX)?)
}

/// The identifier of the business group `number`, as in `BG-25`.
#[must_use]
pub fn group_id(number: u16) -> String {
    format!("{GROUP_PREFIX}{number}")
}

/// The number of the business group an identifier such as `BG-25` names.
///
/// | Identifier | Number |
/// |------------|--------|
/// | `BG-25`    | 25     |
/// | `BG-32`    | 32     |
/// | `BG-0`, `BG-33` | none (no such group) |
/// | `BT-25`    | none (a term, not a group) |
/// | `BG-025`, `BG-+25`, `bg-25`, `BG-`, `BG-25 ` | none |
#[must_use]
pub fn group_number(id: &str) -> Option<u16> {
    number_after(id, GROUP_PREFIX).filter(|number| (1..=LAST_GROUP).contains(number))
}

/// The number written after `prefix` in `id`, in plain digits without a
/// leading zero.
fn number_after(id: &str, prefix: &str) -> Option<u16> {
    let digits = id.strip_prefix(prefix)?;
    let canonical = !digits.is_empty()
        && !digits.starts_with('0')
        && digits.bytes().all(|byte| byte.is_ascii_digit());
    if !canonical {
        return None;
    }
    digits.parse().ok()
}

/// A part of the form: a business term or a business group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormPart {
    /// The business term with this number.
    Term(u16),
    /// The business group with this number.
    Group(u16),
}

/// Every business term and group in the order the form shows them, which is
/// the order an invoice is read in, not that of their numbers: each group
/// followed by what stands in it, its own terms and its groups mixed. The
/// form, its search, the next field and the menus that add all follow it;
/// the invoice written is not touched by it.
pub const FORM_ORDER: [FormPart; 196] = [
    // The invoice itself: what identifies it, when it falls due, what it refers
    // to; then the rest.
    FormPart::Term(bt::INVOICE_NUMBER),
    FormPart::Term(bt::INVOICE_ISSUE_DATE),
    FormPart::Term(bt::INVOICE_TYPE_CODE),
    FormPart::Term(bt::INVOICE_CURRENCY_CODE),
    FormPart::Term(bt::PAYMENT_DUE_DATE),
    FormPart::Term(bt::PAYMENT_TERMS),
    FormPart::Term(bt::BUYER_REFERENCE),
    FormPart::Term(bt::PURCHASE_ORDER_REFERENCE),
    FormPart::Term(bt::CONTRACT_REFERENCE),
    FormPart::Term(bt::VALUE_ADDED_TAX_POINT_DATE),
    FormPart::Term(bt::VALUE_ADDED_TAX_POINT_DATE_CODE),
    FormPart::Term(bt::VAT_ACCOUNTING_CURRENCY_CODE),
    FormPart::Term(bt::PROJECT_REFERENCE),
    FormPart::Term(bt::SALES_ORDER_REFERENCE),
    FormPart::Term(bt::RECEIVING_ADVICE_REFERENCE),
    FormPart::Term(bt::DESPATCH_ADVICE_REFERENCE),
    FormPart::Term(bt::TENDER_OR_LOT_REFERENCE),
    FormPart::Term(bt::INVOICED_OBJECT_IDENTIFIER),
    FormPart::Term(bt::BUYER_ACCOUNTING_REFERENCE),
    // The seller: name, address, tax identifiers, contact, electronic address;
    // then the other identifiers.
    FormPart::Group(bg::SELLER),
    FormPart::Term(bt::SELLER_NAME),
    FormPart::Term(bt::SELLER_TRADING_NAME),
    FormPart::Group(bg::SELLER_ADDRESS),
    FormPart::Term(bt::SELLER_ADDRESS_LINE_1),
    FormPart::Term(bt::SELLER_ADDRESS_LINE_2),
    FormPart::Term(bt::SELLER_ADDRESS_LINE_3),
    FormPart::Term(bt::SELLER_POST_CODE),
    FormPart::Term(bt::SELLER_CITY),
    FormPart::Term(bt::SELLER_COUNTRY_SUBDIVISION),
    FormPart::Term(bt::SELLER_COUNTRY_CODE),
    FormPart::Term(bt::SELLER_VAT_IDENTIFIER),
    FormPart::Term(bt::SELLER_TAX_REGISTRATION_IDENTIFIER),
    FormPart::Group(bg::SELLER_CONTACT),
    FormPart::Term(bt::SELLER_CONTACT_POINT),
    FormPart::Term(bt::SELLER_CONTACT_TELEPHONE_NUMBER),
    FormPart::Term(bt::SELLER_CONTACT_EMAIL_ADDRESS),
    FormPart::Term(bt::SELLER_ELECTRONIC_ADDRESS),
    FormPart::Term(bt::SELLER_IDENTIFIER),
    FormPart::Term(bt::SELLER_LEGAL_REGISTRATION_IDENTIFIER),
    FormPart::Term(bt::SELLER_ADDITIONAL_LEGAL_INFORMATION),
    // The buyer, as the seller.
    FormPart::Group(bg::BUYER),
    FormPart::Term(bt::BUYER_NAME),
    FormPart::Term(bt::BUYER_TRADING_NAME),
    FormPart::Group(bg::BUYER_ADDRESS),
    FormPart::Term(bt::BUYER_ADDRESS_LINE_1),
    FormPart::Term(bt::BUYER_ADDRESS_LINE_2),
    FormPart::Term(bt::BUYER_ADDRESS_LINE_3),
    FormPart::Term(bt::BUYER_POST_CODE),
    FormPart::Term(bt::BUYER_CITY),
    FormPart::Term(bt::BUYER_COUNTRY_SUBDIVISION),
    FormPart::Term(bt::BUYER_COUNTRY_CODE),
    FormPart::Term(bt::BUYER_VAT_IDENTIFIER),
    FormPart::Group(bg::BUYER_CONTACT),
    FormPart::Term(bt::BUYER_CONTACT_POINT),
    FormPart::Term(bt::BUYER_CONTACT_TELEPHONE_NUMBER),
    FormPart::Term(bt::BUYER_CONTACT_EMAIL_ADDRESS),
    FormPart::Term(bt::BUYER_ELECTRONIC_ADDRESS),
    FormPart::Term(bt::BUYER_IDENTIFIER),
    FormPart::Term(bt::BUYER_LEGAL_REGISTRATION_IDENTIFIER),
    // The delivery: when, the period invoiced, to whom and where.
    FormPart::Group(bg::DELIVERY),
    FormPart::Term(bt::ACTUAL_DELIVERY_DATE),
    FormPart::Group(bg::INVOICING_PERIOD),
    FormPart::Term(bt::INVOICING_PERIOD_START_DATE),
    FormPart::Term(bt::INVOICING_PERIOD_END_DATE),
    FormPart::Term(bt::DELIVER_TO_PARTY_NAME),
    FormPart::Group(bg::DELIVERY_ADDRESS),
    FormPart::Term(bt::DELIVER_TO_ADDRESS_LINE_1),
    FormPart::Term(bt::DELIVER_TO_ADDRESS_LINE_2),
    FormPart::Term(bt::DELIVER_TO_ADDRESS_LINE_3),
    FormPart::Term(bt::DELIVER_TO_POST_CODE),
    FormPart::Term(bt::DELIVER_TO_CITY),
    FormPart::Term(bt::DELIVER_TO_COUNTRY_SUBDIVISION),
    FormPart::Term(bt::DELIVER_TO_COUNTRY_CODE),
    FormPart::Term(bt::DELIVER_TO_LOCATION_IDENTIFIER),
    // An invoice line as it is read: number, item, quantity, price, allowances
    // and charges, VAT, net amount; then what is rare.
    FormPart::Group(bg::LINE),
    FormPart::Term(bt::INVOICE_LINE_IDENTIFIER),
    FormPart::Group(bg::ITEM),
    FormPart::Term(bt::ITEM_NAME),
    FormPart::Term(bt::ITEM_DESCRIPTION),
    FormPart::Term(bt::ITEM_SELLERS_IDENTIFIER),
    FormPart::Term(bt::ITEM_BUYERS_IDENTIFIER),
    FormPart::Term(bt::ITEM_STANDARD_IDENTIFIER),
    FormPart::Term(bt::ITEM_CLASSIFICATION_IDENTIFIER),
    FormPart::Term(bt::ITEM_COUNTRY_OF_ORIGIN),
    FormPart::Group(bg::ITEM_ATTRIBUTE),
    FormPart::Term(bt::ITEM_ATTRIBUTE_NAME),
    FormPart::Term(bt::ITEM_ATTRIBUTE_VALUE),
    FormPart::Term(bt::INVOICED_QUANTITY),
    FormPart::Term(bt::INVOICED_QUANTITY_UNIT_OF_MEASURE_CODE),
    FormPart::Group(bg::PRICE),
    FormPart::Term(bt::ITEM_NET_PRICE),
    FormPart::Term(bt::ITEM_PRICE_BASE_QUANTITY),
    FormPart::Term(bt::ITEM_PRICE_BASE_QUANTITY_UNIT_OF_MEASURE_CODE),
    FormPart::Term(bt::ITEM_GROSS_PRICE),
    FormPart::Term(bt::ITEM_PRICE_DISCOUNT),
    FormPart::Group(bg::LINE_ALLOWANCE),
    FormPart::Term(bt::INVOICE_LINE_ALLOWANCE_REASON),
    FormPart::Term(bt::INVOICE_LINE_ALLOWANCE_REASON_CODE),
    FormPart::Term(bt::INVOICE_LINE_ALLOWANCE_BASE_AMOUNT),
    FormPart::Term(bt::INVOICE_LINE_ALLOWANCE_PERCENTAGE),
    FormPart::Term(bt::INVOICE_LINE_ALLOWANCE_AMOUNT),
    FormPart::Group(bg::LINE_CHARGE),
    FormPart::Term(bt::INVOICE_LINE_CHARGE_REASON),
    FormPart::Term(bt::INVOICE_LINE_CHARGE_REASON_CODE),
    FormPart::Term(bt::INVOICE_LINE_CHARGE_BASE_AMOUNT),
    FormPart::Term(bt::INVOICE_LINE_CHARGE_PERCENTAGE),
    FormPart::Term(bt::INVOICE_LINE_CHARGE_AMOUNT),
    FormPart::Group(bg::LINE_VAT),
    FormPart::Term(bt::INVOICED_ITEM_VAT_CATEGORY_CODE),
    FormPart::Term(bt::INVOICED_ITEM_VAT_RATE),
    FormPart::Term(bt::INVOICE_LINE_NET_AMOUNT),
    FormPart::Term(bt::INVOICE_LINE_NOTE),
    FormPart::Group(bg::LINE_PERIOD),
    FormPart::Term(bt::INVOICE_LINE_PERIOD_START_DATE),
    FormPart::Term(bt::INVOICE_LINE_PERIOD_END_DATE),
    FormPart::Term(bt::REFERENCED_PURCHASE_ORDER_LINE_REFERENCE),
    FormPart::Term(bt::INVOICE_LINE_OBJECT_IDENTIFIER),
    FormPart::Term(bt::INVOICE_LINE_BUYER_ACCOUNTING_REFERENCE),
    // Allowances and charges on the invoice as a whole, as printed: why, of
    // what, how much, then the VAT.
    FormPart::Group(bg::ALLOWANCE),
    FormPart::Term(bt::DOCUMENT_LEVEL_ALLOWANCE_REASON),
    FormPart::Term(bt::DOCUMENT_LEVEL_ALLOWANCE_REASON_CODE),
    FormPart::Term(bt::DOCUMENT_LEVEL_ALLOWANCE_BASE_AMOUNT),
    FormPart::Term(bt::DOCUMENT_LEVEL_ALLOWANCE_PERCENTAGE),
    FormPart::Term(bt::DOCUMENT_LEVEL_ALLOWANCE_AMOUNT),
    FormPart::Term(bt::DOCUMENT_LEVEL_ALLOWANCE_VAT_CATEGORY_CODE),
    FormPart::Term(bt::DOCUMENT_LEVEL_ALLOWANCE_VAT_RATE),
    FormPart::Group(bg::CHARGE),
    FormPart::Term(bt::DOCUMENT_LEVEL_CHARGE_REASON),
    FormPart::Term(bt::DOCUMENT_LEVEL_CHARGE_REASON_CODE),
    FormPart::Term(bt::DOCUMENT_LEVEL_CHARGE_BASE_AMOUNT),
    FormPart::Term(bt::DOCUMENT_LEVEL_CHARGE_PERCENTAGE),
    FormPart::Term(bt::DOCUMENT_LEVEL_CHARGE_AMOUNT),
    FormPart::Term(bt::DOCUMENT_LEVEL_CHARGE_VAT_CATEGORY_CODE),
    FormPart::Term(bt::DOCUMENT_LEVEL_CHARGE_VAT_RATE),
    // The VAT breakdown, as printed: the rate, of what, how much, then why
    // exempt.
    FormPart::Group(bg::VAT_BREAKDOWN),
    FormPart::Term(bt::VAT_CATEGORY_CODE),
    FormPart::Term(bt::VAT_CATEGORY_RATE),
    FormPart::Term(bt::VAT_CATEGORY_TAXABLE_AMOUNT),
    FormPart::Term(bt::VAT_CATEGORY_TAX_AMOUNT),
    FormPart::Term(bt::VAT_EXEMPTION_REASON_TEXT),
    FormPart::Term(bt::VAT_EXEMPTION_REASON_CODE),
    // The totals, from the sum of the lines to the amount due.
    FormPart::Group(bg::TOTALS),
    FormPart::Term(bt::SUM_OF_INVOICE_LINE_NET_AMOUNT),
    FormPart::Term(bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL),
    FormPart::Term(bt::SUM_OF_CHARGES_ON_DOCUMENT_LEVEL),
    FormPart::Term(bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT),
    FormPart::Term(bt::INVOICE_TOTAL_VAT_AMOUNT),
    FormPart::Term(bt::INVOICE_TOTAL_VAT_AMOUNT_IN_ACCOUNTING_CURRENCY),
    FormPart::Term(bt::INVOICE_TOTAL_AMOUNT_WITH_VAT),
    FormPart::Term(bt::PAID_AMOUNT),
    FormPart::Term(bt::ROUNDING_AMOUNT),
    FormPart::Term(bt::AMOUNT_DUE_FOR_PAYMENT),
    // How to pay: the means, the account (holder first), card or direct debit,
    // then the remittance information.
    FormPart::Group(bg::PAYMENT),
    FormPart::Term(bt::PAYMENT_MEANS_TYPE_CODE),
    FormPart::Term(bt::PAYMENT_MEANS_TEXT),
    FormPart::Group(bg::CREDIT_TRANSFER),
    FormPart::Term(bt::PAYMENT_ACCOUNT_NAME),
    FormPart::Term(bt::PAYMENT_ACCOUNT_IDENTIFIER),
    FormPart::Term(bt::PAYMENT_SERVICE_PROVIDER_IDENTIFIER),
    FormPart::Group(bg::PAYMENT_CARD),
    FormPart::Term(bt::PAYMENT_CARD_PRIMARY_ACCOUNT_NUMBER),
    FormPart::Term(bt::PAYMENT_CARD_HOLDER_NAME),
    FormPart::Group(bg::DIRECT_DEBIT),
    FormPart::Term(bt::MANDATE_REFERENCE_IDENTIFIER),
    FormPart::Term(bt::DEBITED_ACCOUNT_IDENTIFIER),
    FormPart::Term(bt::BANK_ASSIGNED_CREDITOR_IDENTIFIER),
    FormPart::Term(bt::REMITTANCE_INFORMATION),
    // What is rare: payee, tax representative, notes, preceding invoices,
    // supporting documents, process control.
    FormPart::Group(bg::PAYEE),
    FormPart::Term(bt::PAYEE_NAME),
    FormPart::Term(bt::PAYEE_IDENTIFIER),
    FormPart::Term(bt::PAYEE_LEGAL_REGISTRATION_IDENTIFIER),
    FormPart::Group(bg::TAX_REPRESENTATIVE),
    FormPart::Term(bt::SELLER_TAX_REPRESENTATIVE_NAME),
    FormPart::Group(bg::TAX_REPRESENTATIVE_ADDRESS),
    FormPart::Term(bt::TAX_REPRESENTATIVE_ADDRESS_LINE_1),
    FormPart::Term(bt::TAX_REPRESENTATIVE_ADDRESS_LINE_2),
    FormPart::Term(bt::TAX_REPRESENTATIVE_ADDRESS_LINE_3),
    FormPart::Term(bt::TAX_REPRESENTATIVE_POST_CODE),
    FormPart::Term(bt::TAX_REPRESENTATIVE_CITY),
    FormPart::Term(bt::TAX_REPRESENTATIVE_COUNTRY_SUBDIVISION),
    FormPart::Term(bt::TAX_REPRESENTATIVE_COUNTRY_CODE),
    FormPart::Term(bt::SELLER_TAX_REPRESENTATIVE_VAT_IDENTIFIER),
    FormPart::Group(bg::NOTE),
    FormPart::Term(bt::INVOICE_NOTE_SUBJECT_CODE),
    FormPart::Term(bt::INVOICE_NOTE),
    FormPart::Group(bg::PRECEDING_INVOICE),
    FormPart::Term(bt::PRECEDING_INVOICE_REFERENCE),
    FormPart::Term(bt::PRECEDING_INVOICE_ISSUE_DATE),
    FormPart::Group(bg::SUPPORTING_DOCUMENT),
    FormPart::Term(bt::SUPPORTING_DOCUMENT_REFERENCE),
    FormPart::Term(bt::SUPPORTING_DOCUMENT_DESCRIPTION),
    FormPart::Term(bt::EXTERNAL_DOCUMENT_LOCATION),
    FormPart::Term(bt::ATTACHED_DOCUMENT),
    FormPart::Group(bg::PROCESS_CONTROL),
    FormPart::Term(bt::BUSINESS_PROCESS_TYPE),
    FormPart::Term(bt::SPECIFICATION_IDENTIFIER),
];

/// Where a part stands in [`FORM_ORDER`]; none for a number that is no
/// business term or group.
#[must_use]
pub fn form_rank(part: FormPart) -> Option<usize> {
    FORM_ORDER.iter().position(|each| *each == part)
}

#[cfg(test)]
mod tests {
    use crate::draft::Occurrence;
    use crate::numbers::{LAST_TERM, UNASSIGNED_TERMS, bg, bt};

    use super::{
        FORM_ORDER, FormPart, GROUPS, LAST_GROUP, Misplacement, TERMS, form_rank, group_by_number,
        group_chain, group_id, group_number, repeatable_groups, stands_at, term_by_id,
        term_by_number,
    };

    #[test]
    fn the_form_names_every_term_and_group_once() {
        for term in &TERMS {
            let count = FORM_ORDER
                .iter()
                .filter(|part| **part == FormPart::Term(term.number))
                .count();
            assert_eq!(count, 1, "BT-{}", term.number);
        }
        for group in &GROUPS {
            let count = FORM_ORDER
                .iter()
                .filter(|part| **part == FormPart::Group(group.number))
                .count();
            assert_eq!(count, 1, "BG-{}", group.number);
        }
        assert_eq!(FORM_ORDER.len(), TERMS.len() + GROUPS.len());
    }

    // Walked in order, each part must stand in the group last opened and not
    // yet left: so a group is followed by all that stands in it, and by
    // nothing else, before the parts after it come.
    #[test]
    fn the_form_shows_a_group_whole_after_its_name() {
        let mut open: Vec<u16> = Vec::new();
        for part in FORM_ORDER {
            let parent = match part {
                FormPart::Term(number) => term_by_number(number).and_then(|term| term.group),
                FormPart::Group(number) => group_by_number(number).and_then(|group| group.parent),
            };
            while open.last().copied() != parent {
                assert!(open.pop().is_some(), "{part:?} stands apart from its group");
            }
            if let FormPart::Group(number) = part {
                open.push(number);
            }
        }
    }

    #[test]
    fn a_line_is_read_from_its_item_to_its_net_amount() {
        let rank = |part| form_rank(part).unwrap_or(usize::MAX);
        let read = [
            FormPart::Term(bt::INVOICE_LINE_IDENTIFIER),
            FormPart::Group(bg::ITEM),
            FormPart::Term(bt::INVOICED_QUANTITY),
            FormPart::Group(bg::PRICE),
            FormPart::Group(bg::LINE_ALLOWANCE),
            FormPart::Group(bg::LINE_VAT),
            FormPart::Term(bt::INVOICE_LINE_NET_AMOUNT),
            FormPart::Term(bt::INVOICE_LINE_NOTE),
        ];
        assert!(read.windows(2).all(|pair| rank(pair[0]) < rank(pair[1])));
        assert_eq!(form_rank(FormPart::Term(4)), None);
    }

    #[test]
    fn every_assigned_number_has_one_term_in_order() {
        let numbers: Vec<u16> = TERMS.iter().map(|term| term.number).collect();
        let expected: Vec<u16> = (1..=LAST_TERM)
            .filter(|number| !UNASSIGNED_TERMS.contains(number))
            .collect();
        assert_eq!(numbers, expected);
    }

    #[test]
    fn a_term_is_found_by_its_number() {
        assert_eq!(
            term_by_number(27).map(|term| term.name),
            Some("Seller name")
        );
        assert_eq!(
            term_by_number(27).map(super::Term::id),
            Some("BT-27".to_owned())
        );
        for number in UNASSIGNED_TERMS {
            assert!(term_by_number(number).is_none());
        }
    }

    #[test]
    fn the_groups_are_numbered_without_a_gap_and_stand_in_groups_before_them() {
        for (place, group) in GROUPS.iter().enumerate() {
            assert_eq!(usize::from(group.number), place + 1);
            assert!(group.parent.is_none_or(|parent| parent < group.number));
        }
        assert_eq!(usize::from(LAST_GROUP), GROUPS.len());
    }

    #[test]
    fn every_term_belongs_to_a_group_there_is() {
        for term in &TERMS {
            assert!(
                term.group
                    .is_none_or(|group| group_by_number(group).is_some()),
                "{}",
                term.id()
            );
        }
    }

    #[test]
    fn the_repeatable_groups_follow_their_table() {
        let table: [(Option<u16>, &[u16]); 9] = [
            (None, &[]),
            (Some(4), &[]),
            (Some(5), &[]),
            (Some(25), &[25]),
            (Some(29), &[25]),
            (Some(27), &[25, 27]),
            (Some(32), &[25, 32]),
            (Some(17), &[17]),
            (Some(99), &[]),
        ];
        for (group, expected) in table {
            assert_eq!(repeatable_groups(group), expected, "{group:?}");
        }
    }

    #[test]
    fn the_chain_of_groups_follows_its_table() {
        let table: [(Option<u16>, &[u16]); 6] = [
            (None, &[]),
            (Some(4), &[4]),
            (Some(5), &[4, 5]),
            (Some(25), &[25]),
            (Some(32), &[25, 31, 32]),
            (Some(99), &[]),
        ];
        for (group, expected) in table {
            let chain: Vec<u16> = group_chain(group)
                .iter()
                .map(|group| group.number)
                .collect();
            assert_eq!(chain, expected, "{group:?}");
        }
    }

    #[test]
    fn a_group_is_named_by_its_identifier_only() {
        assert_eq!(group_id(25), "BG-25");
        assert_eq!(group_number("BG-25"), Some(25));
        assert_eq!(group_number("BG-32"), Some(32));
        for id in [
            "BG-0", "BG-33", "BT-25", "BG-025", "BG-+25", "bg-25", "BG-", "BG-25 ",
        ] {
            assert!(group_number(id).is_none(), "{id}");
        }
    }

    #[test]
    fn a_term_is_found_by_its_identifier_only() {
        assert_eq!(term_by_id("BT-27").map(|term| term.number), Some(27));
        for id in [
            "BT-4", "BG-25", "BT-027", "BT-+27", "bt-27", "BT-", "27", "BT-27 ",
        ] {
            assert!(term_by_id(id).is_none(), "{id}");
        }
    }

    #[test]
    fn where_a_value_stands_follows_its_table() {
        let at = |group, index| Occurrence { group, index };
        let line = at(bg::LINE, 0);
        let attribute = at(bg::ITEM_ATTRIBUTE, 1);
        let far_line = at(bg::LINE, usize::MAX);
        let misplaced = Err(Misplacement::Misplaced);
        let unknown = Err(Misplacement::UnknownTerm);
        let table: [(u16, &[Occurrence], Result<(), Misplacement>); 12] = [
            (bt::INVOICE_NUMBER, &[], Ok(())),
            (bt::ITEM_NAME, &[line], Ok(())),
            (bt::ITEM_ATTRIBUTE_NAME, &[line, attribute], Ok(())),
            (bt::ITEM_NAME, &[far_line], Ok(())),
            (bt::INVOICE_NUMBER, &[line], misplaced),
            (bt::ITEM_NAME, &[], misplaced),
            (bt::ITEM_NAME, &[at(bg::VAT_BREAKDOWN, 0)], misplaced),
            (bt::ITEM_NAME, &[line, line], misplaced),
            (bt::ITEM_ATTRIBUTE_NAME, &[attribute, line], misplaced),
            (UNASSIGNED_TERMS[0], &[], unknown),
            (LAST_TERM + 1, &[], unknown),
            (0, &[line], unknown),
        ];
        for (term, within, expected) in table {
            assert_eq!(stands_at(term, within), expected, "{term} {within:?}");
        }
    }

    #[test]
    fn every_group_has_a_name_of_its_own() {
        let mut names: Vec<&str> = GROUPS.iter().map(|group| group.name).collect();
        assert!(names.iter().all(|name| !name.trim().is_empty()));
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), GROUPS.len());
        assert_eq!(GROUPS[0].id(), "BG-1");
    }
}
