// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Validation of e-invoices against published rule sets.
//!
//! The rule files are embedded unchanged, exactly as their publishers released
//! them, and evaluated by the Schematron interpreter. Every rule set states
//! its version and the date it was published: a validation result is a
//! statement about those versions and nothing else.
//!
//! The layers:
//!
//! - [`XmlSchemaInfo`]: the XML Schema of a syntax with its provenance.
//! - [`RuleSet`]: one published rule file with its provenance and checksum.
//! - [`Syntax`]: which XML syntax a document is written in.
//! - [`Profile`]: what a document is validated as, which decides the rule sets.
//! - [`specification_identifier`]: the specification a document says it follows.
//! - [`RuleCoverage`]: whether the rules of that specification were applied.
//! - [`Validator`]: validates documents and returns a [`ValidationReport`].
//!
//! A document is checked in the two steps a specification requires: against
//! the XML Schema of its syntax, and against the Schematron rules.
//!
//! Findings carry identifiers and data, never text for a user interface. The
//! only text in a finding is the wording of the rule as its publisher wrote it.
//!
//! ```
//! use doc2einvoice_validation::{Profile, Validator};
//!
//! let invoice = r#"<Invoice xmlns="urn:oasis:names:specification:ubl:schema:xsd:Invoice-2"/>"#;
//! let report = Validator::new().validate(invoice, Profile::En16931)?;
//!
//! // An empty invoice breaks many rules of the standard.
//! assert!(!report.conforms());
//! # Ok::<(), doc2einvoice_validation::ValidationError>(())
//! ```

mod duties;
mod embedded;
mod error;
mod lines;
mod nesting;
mod profile;
mod report;
mod rule_set;
mod specification;
mod syntax;
mod tax_law;
mod validator;
mod xml_schema;

pub use duties::{
    CATEGORY_FAMILIES, CATEGORY_SCOPES, Condition, DUTIES, Duty, NOT_DUTIES, Need, Subject,
    XRECHNUNG_INVOICE_TYPE_CODES, category_of, condition_of, duties_under,
};
pub use embedded::{EmbeddedFile, sha256_hex};
pub use error::{RuleSetError, ValidationError, XmlSchemaError};
pub use lines::{Hit, INDENT, Line, LineKind, LinesError, MAX_LINES, Place, Position, XmlLines};
pub use nesting::MAX_NESTING_DEPTH;
pub use profile::{
    EN16931_IDENTIFIER, PEPPOL_BILLING_PROCESS, Profile, XRECHNUNG_CVD_IDENTIFIER,
    XRECHNUNG_EXTENSION_IDENTIFIER, XRECHNUNG_IDENTIFIER, XRECHNUNG_IDENTIFIERS,
};
pub use report::{RuleSetResult, SchemaFinding, Severity, ValidationFinding, ValidationReport};
pub use rule_set::{RuleSet, RuleSetInfo};
pub use specification::{PartialProfile, RuleCoverage, specification_identifier};
pub use syntax::Syntax;
pub use tax_law::{
    LegalDuty, PREPAYMENT_INVOICE_TYPE, Relief, SMALL_AMOUNT_CURRENCY,
    SMALL_AMOUNT_EXCLUDED_CATEGORIES, SMALL_AMOUNT_LIMIT, SMALL_BUSINESS_PHRASES, TAX_LAWS, TaxLaw,
    tax_law_of,
};
pub use validator::Validator;
pub use xml_schema::{XmlSchema, XmlSchemaInfo};

/// The Schematron interpreter the rule sets are evaluated with.
pub use doc2einvoice_schematron as schematron;
