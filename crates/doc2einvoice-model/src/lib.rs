// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The semantic data model of an electronic invoice after EN 16931-1.
//!
//! This is the one description of an invoice that reading a document,
//! writing UBL and CII, and the form the user confirms all work towards. It
//! reads and writes nothing itself.
//!
//! What reads a document fills a [`Draft`]; [`invoice_from_draft`] makes the
//! [`Invoice`] from it, or says what stands in the way.
//!
//! Every business term (BT) and business group (BG) of the standard is a
//! field or a type here, named after what it means; the identifier of the
//! standard is given in its documentation. Its cardinality is its type: a
//! mandatory term is a plain field, an optional one an [`Option`], a repeated
//! one a [`Vec`], one that must occur at least once a [`NonEmpty`].
//!
//! The cardinalities are those of EN 16931, not those of a usage that makes
//! more terms mandatory, such as XRechnung. Such a usage is checked by its own
//! validation rules.

mod code_countries;
mod code_lists;
mod conversion;
mod delivery;
mod draft;
mod examples;
mod invoice;
mod line;
mod list;
mod numbers;
mod party;
mod payment;
mod terms;
mod totals;
mod unit_codes;
mod values;

pub use code_countries::{SCHEME_COUNTRIES, scheme_countries, vat_exemption_country};
pub use code_lists::{
    ALLOWANCE_REASON_CODES, ATTACHED_DOCUMENT_KINDS, CHARGE_REASON_CODES,
    COMMON_CHARGE_REASON_CODES, COMMON_NOTE_SUBJECT_CODES, COMMON_PAYMENT_MEANS_CODES,
    COMMON_VAT_EXEMPTION_REASON_CODES, NOTE_SUBJECT_CODES, PAYMENT_MEANS_CODES,
    VAT_EXEMPTION_REASON_CODES, VAT_POINT_DATE_CODES,
};
pub use conversion::{
    Adjustment, AdjustmentReason, Calculation, Conversion, Difference, InvoiceProfile, Problem,
    ProblemKind, Subject, amount_value, check_value, invoice_from_draft, recalculate,
};
pub use delivery::{DeliveryInformation, Period};
pub use draft::{DATE_FORMAT, Draft, DraftSource, Entry, Location, Occurrence, Origin, Scheme};
pub use examples::{CodeList, SchemeList, SchemeOf, code_list, example_of, scheme_of};
pub use invoice::{
    Invoice, InvoiceNote, PrecedingInvoice, ProcessControl, SupportingDocument, VatPoint,
};
pub use line::{
    InvoiceLine, ItemAttribute, ItemInformation, LineAdjustment, LineVat, PriceDetails,
};
pub use list::NonEmpty;
pub use numbers::{LAST_GROUP, LAST_TERM, STANDARD_EDITION, UNASSIGNED_TERMS, bg, bt};
pub use party::{Buyer, Contact, Payee, PostalAddress, Seller, TaxRepresentative};
pub use payment::{CreditTransfer, DirectDebit, PaymentCard, PaymentInstructions};
pub use terms::{
    DataType, FORM_ORDER, FormPart, GROUPS, Group, Misplacement, RUNNING_TEXTS, TERMS, Term,
    ValueForm, form_rank, group_by_number, group_chain, group_id, group_number, repeatable_groups,
    stands_at, term_by_id, term_by_number, term_form,
};
pub use totals::{DocumentAdjustment, DocumentTotals, VatBreakdown};
pub use unit_codes::{COMMON_UNIT_CODES, UNIT_CODES};
pub use values::{
    AMOUNT_DECIMAL_PLACES, Amount, BinaryObject, COMMON_CURRENCY_CODES, COUNTRY_CODES,
    CREDIT_NOTE_TYPE_CODES, CURRENCY_CODES, Code, CountryCode, CurrencyCode, Date,
    DocumentReference, EAS_CODES, EU_COUNTRY_CODES, FIRST_YEAR, ICD_CODES, INVOICE_TYPE_CODES,
    Identifier, ItemClassification, LAST_YEAR, LetterCode, OptionalSchemeIdentifier,
    PLACE_TABLE_COUNTRIES, Percentage, Quantity, RequiredSchemeIdentifier, Text, UnitPriceAmount,
    ValueError, VatCategory, WHITE_SPACE, forbidden_character,
};
