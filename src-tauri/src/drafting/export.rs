// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Writing the e-invoice a draft becomes: made of the draft as it is held,
//! written in the syntax asked for, checked as every e-invoice is, and put
//! into a new file only where the check is passed. The draft is not changed
//! by it, and is not saved.
//!
//! | The draft                                   | Comes to                       |
//! |---------------------------------------------|--------------------------------|
//! | becomes no invoice                          | nothing written: no invoice    |
//! | becomes one the syntax cannot express       | nothing written: what it lacks |
//! | becomes one that fails the check            | nothing written: the result of |
//! |                                             | the check                      |
//! | becomes one that passes it                  | the file, where none is yet    |

use std::io::ErrorKind;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Arc;

use doc2einvoice_model::{CREDIT_NOTE_TYPE_CODES, Invoice, bt};
use doc2einvoice_syntax::{Gap, UblDocument, WriteError, write_cii, write_ubl};
use serde::Serialize;
use ts_rs::TS;

use super::conversion;
use super::session::Held;
use super::view::ConversionKind;
use crate::checking::document::Document;
use crate::checking::outcome::{InvoiceCheck, SyntaxKind};
use crate::checking::service::ValidationService;
use crate::file;

/// How exporting the e-invoice of a draft ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum ExportOutcome {
    /// The e-invoice is written.
    Exported {
        /// The name of its file, without the directory.
        name: String,
    },
    /// The user closed the file dialog without choosing a file.
    Cancelled,
    /// The draft named is not held any more: its tab was closed.
    Closed,
    /// The draft becomes no invoice: the form says what it lacks.
    NoInvoice,
    /// The syntax cannot express the invoice.
    NotExpressible {
        /// What stands in the way.
        gap: GapView,
        /// Whether it can be exported in the other syntax.
        #[serde(rename = "otherCan")]
        other_can: bool,
    },
    /// The e-invoice does not pass the check.
    Rejected {
        /// The result of the check.
        check: Box<InvoiceCheck>,
    },
    /// A file is there already: an export writes over none.
    Exists {
        /// Its name, without the directory.
        name: String,
    },
    /// The file could not be written, as where the folder may not be written
    /// to or the disk is full.
    Unwritable,
    /// Exporting failed for a reason that lies in the program.
    Internal,
}

/// Why a syntax cannot express an invoice, with the identifiers of the terms
/// concerned, such as `BT-14`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "reason", rename_all = "camelCase")]
#[ts(export)]
pub enum GapView {
    /// One value is written only together with another, which is not given.
    Needs {
        /// The value given.
        given: String,
        /// The one it is written with.
        needed: String,
    },
    /// A value the syntax asks of every invoice is not given, or only blank.
    Lacks {
        /// That value.
        needed: String,
    },
    /// A payment card is given without its network, which no term holds.
    CardNetwork,
    /// More preceding invoices are given than the one the syntax takes.
    SeveralPrecedingInvoices,
    /// A note without a subject begins as one with a subject is written.
    NoteLikeSubject,
}

/// The identifier of a term, such as `BT-14`.
fn term(number: u16) -> String {
    format!("BT-{number}")
}

impl From<Gap> for GapView {
    fn from(gap: Gap) -> Self {
        let needs = |given: u16, needed: u16| Self::Needs {
            given: term(given),
            needed: term(needed),
        };
        match gap {
            Gap::SalesOrderWithoutPurchaseOrder => {
                needs(bt::SALES_ORDER_REFERENCE, bt::PURCHASE_ORDER_REFERENCE)
            }
            Gap::VatTotalMissing => Self::Lacks {
                needed: term(bt::INVOICE_TOTAL_VAT_AMOUNT),
            },
            Gap::GrossPriceWithoutDiscount => needs(bt::ITEM_GROSS_PRICE, bt::ITEM_PRICE_DISCOUNT),
            Gap::BaseUnitWithoutBaseQuantity => needs(
                bt::ITEM_PRICE_BASE_QUANTITY_UNIT_OF_MEASURE_CODE,
                bt::ITEM_PRICE_BASE_QUANTITY,
            ),
            Gap::CardNetworkMissing => Self::CardNetwork,
            Gap::DueDateWithoutPaymentInstructions => {
                needs(bt::PAYMENT_DUE_DATE, bt::PAYMENT_MEANS_TYPE_CODE)
            }
            Gap::AccountingCurrencyMissing => needs(
                bt::INVOICE_TOTAL_VAT_AMOUNT_IN_ACCOUNTING_CURRENCY,
                bt::VAT_ACCOUNTING_CURRENCY_CODE,
            ),
            Gap::SeveralPrecedingInvoices => Self::SeveralPrecedingInvoices,
            Gap::DiscountWithoutGrossPrice => needs(bt::ITEM_PRICE_DISCOUNT, bt::ITEM_GROSS_PRICE),
            Gap::NoteTextLikeSubject => Self::NoteLikeSubject,
            Gap::BlankRequiredValue(needed) => Self::Lacks {
                needed: needed.to_owned(),
            },
        }
    }
}

/// The document UBL writes an invoice of a kind as: the kinds of credit note
/// have one of their own.
fn ubl_document(invoice: &Invoice) -> UblDocument {
    if CREDIT_NOTE_TYPE_CODES.contains(&invoice.type_code.0.as_str()) {
        UblDocument::CreditNote
    } else {
        UblDocument::Invoice
    }
}

/// The invoice in a syntax.
fn written(invoice: &Invoice, syntax: SyntaxKind) -> Result<Vec<u8>, WriteError> {
    match syntax {
        SyntaxKind::Ubl => write_ubl(invoice, ubl_document(invoice)),
        SyntaxKind::Cii => write_cii(invoice),
    }
}

/// The other of the two syntaxes.
const fn other(syntax: SyntaxKind) -> SyntaxKind {
    match syntax {
        SyntaxKind::Ubl => SyntaxKind::Cii,
        SyntaxKind::Cii => SyntaxKind::Ubl,
    }
}

/// The e-invoice the draft held becomes, written in a syntax and passed by
/// the check of its profile, as the table of the module says; `name` is what
/// the result of the check calls it.
///
/// # Errors
///
/// What kept it from being written.
pub fn checked(
    service: &ValidationService,
    held: &Held,
    syntax: SyntaxKind,
    name: &str,
) -> Result<Vec<u8>, ExportOutcome> {
    // What the draft becomes is judged as it is held now, never taken from a
    // view of it.
    let judged = conversion::judge(held);
    let Some(invoice) = judged.invoice() else {
        return Err(match judged.kind() {
            ConversionKind::Failed => ExportOutcome::Internal,
            ConversionKind::Complete | ConversionKind::Incomplete => ExportOutcome::NoInvoice,
        });
    };
    let made = |syntax| passed(service, held, invoice, syntax, name);
    match made(syntax) {
        // The other one is offered only where it leads to a file.
        Err(ExportOutcome::NotExpressible { gap, .. }) => Err(ExportOutcome::NotExpressible {
            gap,
            other_can: made(other(syntax)).is_ok(),
        }),
        made => made,
    }
}

/// The invoice in a syntax, passed by the check of the profile of its draft;
/// what is said of the other syntax is left open.
fn passed(
    service: &ValidationService,
    held: &Held,
    invoice: &Invoice,
    syntax: SyntaxKind,
    name: &str,
) -> Result<Vec<u8>, ExportOutcome> {
    let bytes = catch_unwind(AssertUnwindSafe(|| written(invoice, syntax)))
        .map_err(|_| ExportOutcome::Internal)?
        .map_err(|error| match error {
            WriteError::NotExpressible { gap, .. } => ExportOutcome::NotExpressible {
                gap: gap.into(),
                other_can: false,
            },
            WriteError::Xml(_) => ExportOutcome::Internal,
        })?;
    let text = String::from_utf8(bytes).map_err(|_| ExportOutcome::Internal)?;
    let document = Arc::new(Document {
        file_name: name.to_owned(),
        text,
    });
    let check = service
        .check(Arc::clone(&document), Some(held.profile))
        .map_err(|_| ExportOutcome::Internal)?;
    if !check.conforms {
        return Err(ExportOutcome::Rejected {
            check: Box::new(check),
        });
    }
    Ok(document.text.clone().into_bytes())
}

/// Puts an e-invoice passed by the check into a new file.
///
/// | At the path                          | Comes to                            |
/// |--------------------------------------|-------------------------------------|
/// | nothing                              | exported                            |
/// | a file or a folder, whatever it is   | exists: it is left as it is         |
/// | nothing, and it cannot be written    | unwritable; nothing is left there   |
#[must_use]
pub fn put(path: &Path, bytes: &[u8]) -> ExportOutcome {
    let name = path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    match file::write_new(path, bytes) {
        Ok(()) => ExportOutcome::Exported { name },
        Err(error) if error.kind() == ErrorKind::AlreadyExists => ExportOutcome::Exists { name },
        Err(_) => ExportOutcome::Unwritable,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io;
    use std::sync::Arc;

    use doc2einvoice_model::{CREDIT_NOTE_TYPE_CODES, Draft, Entry, Origin, bt, term_by_id};
    use doc2einvoice_syntax::Gap;
    use tempfile::TempDir;

    use super::{ExportOutcome, GapView, checked, put};
    use crate::checking::outcome::SyntaxKind;
    use crate::checking::service::ValidationService;
    use crate::drafting::conversion::tests::least;
    use crate::drafting::legal::TaxLawChoice;
    use crate::drafting::session::Held;

    const BOTH: [SyntaxKind; 2] = [SyntaxKind::Ubl, SyntaxKind::Cii];

    /// A draft checked against the standard alone: what tax law demands beside
    /// it is no matter of the export.
    fn held(entries: Vec<Entry>) -> Held {
        let mut held = Held::read_from(
            "invoice.pdf".to_owned(),
            Arc::default(),
            Vec::new(),
            Draft { entries },
        );
        held.tax_law = TaxLawChoice::Unchecked;
        held
    }

    /// The least draft with its VAT total, which UBL asks of every invoice.
    fn whole() -> Vec<Entry> {
        let mut entries = least();
        entries.push(Entry::new(
            bt::INVOICE_TOTAL_VAT_AMOUNT,
            "19.00",
            Origin::Rule,
        ));
        entries
    }

    /// The same, a value of the invoice itself set to another.
    fn with(term: u16, text: &str) -> Held {
        let mut entries = whole();
        entries.retain(|entry| entry.term != term);
        entries.push(Entry::new(term, text, Origin::User));
        held(entries)
    }

    #[test]
    fn a_complete_draft_is_written_in_both_syntaxes_and_left_as_it_is() -> io::Result<()> {
        let service = ValidationService::start()?;
        let draft = held(whole());
        let before = draft.clone();
        for (syntax, root) in [
            (SyntaxKind::Ubl, "Invoice-2"),
            (SyntaxKind::Cii, "CrossIndustryInvoice"),
        ] {
            let bytes = checked(&service, &draft, syntax, "invoice.xml");
            let text = bytes.map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
            assert!(
                matches!(&text, Ok(text) if text.contains(root) && text.contains("RE-2026-001")),
                "{syntax:?}: {text:?}"
            );
        }
        assert_eq!(draft, before);
        Ok(())
    }

    /// Every kind of credit note is written as UBL has it, and passes.
    #[test]
    fn a_credit_note_is_written_as_one() -> io::Result<()> {
        let service = ValidationService::start()?;
        for kind in CREDIT_NOTE_TYPE_CODES {
            let draft = with(bt::INVOICE_TYPE_CODE, kind);
            for syntax in BOTH {
                let bytes = checked(&service, &draft, syntax, "invoice.xml");
                assert!(bytes.is_ok(), "{kind} {syntax:?}: {bytes:?}");
            }
        }
        Ok(())
    }

    #[test]
    fn a_draft_that_lacks_a_value_is_not_written() -> io::Result<()> {
        let service = ValidationService::start()?;
        let mut entries = whole();
        entries.retain(|entry| entry.term != bt::BUYER_NAME);
        let draft = held(entries);
        // Nor is one that lacks only what tax law demands.
        let mut by_law = held(whole());
        by_law.tax_law = TaxLawChoice::Automatic;
        for draft in [draft, by_law] {
            for syntax in BOTH {
                assert_eq!(
                    checked(&service, &draft, syntax, "invoice.xml"),
                    Err(ExportOutcome::NoInvoice)
                );
            }
        }
        Ok(())
    }

    #[test]
    fn what_a_syntax_cannot_express_is_named_and_whether_the_other_can() -> io::Result<()> {
        let service = ValidationService::start()?;
        let draft = with(bt::SALES_ORDER_REFERENCE, "SO-1");
        assert_eq!(
            checked(&service, &draft, SyntaxKind::Ubl, "invoice.xml"),
            Err(ExportOutcome::NotExpressible {
                gap: GapView::Needs {
                    given: "BT-14".to_owned(),
                    needed: "BT-13".to_owned()
                },
                other_can: true
            })
        );
        assert!(checked(&service, &draft, SyntaxKind::Cii, "invoice.xml").is_ok());
        Ok(())
    }

    /// Without a VAT total the draft becomes an invoice, but UBL has no way to
    /// write it, and as CII it breaks a rule: neither is written, and the one
    /// is not offered for the other.
    #[test]
    fn an_invoice_that_fails_the_check_is_not_written() -> io::Result<()> {
        let service = ValidationService::start()?;
        let draft = held(least());
        assert_eq!(
            checked(&service, &draft, SyntaxKind::Ubl, "invoice.xml"),
            Err(ExportOutcome::NotExpressible {
                gap: GapView::Lacks {
                    needed: "BT-110".to_owned()
                },
                other_can: false
            })
        );
        let rejected = checked(&service, &draft, SyntaxKind::Cii, "invoice.xml");
        let broken = match rejected {
            Err(ExportOutcome::Rejected { check }) => check
                .rule_sets
                .iter()
                .flat_map(|set| &set.findings)
                .map(|note| note.rule_id.clone())
                .collect(),
            _ => Vec::new(),
        };
        assert_eq!(broken, ["BR-CO-15"]);
        Ok(())
    }

    /// Every term a gap names is one of the standard.
    #[test]
    fn a_gap_names_terms_of_the_standard() {
        for gap in [
            Gap::SalesOrderWithoutPurchaseOrder,
            Gap::VatTotalMissing,
            Gap::GrossPriceWithoutDiscount,
            Gap::BaseUnitWithoutBaseQuantity,
            Gap::DueDateWithoutPaymentInstructions,
            Gap::AccountingCurrencyMissing,
            Gap::DiscountWithoutGrossPrice,
            Gap::BlankRequiredValue("BT-27"),
        ] {
            let named = match GapView::from(gap) {
                GapView::Needs { given, needed } => vec![given, needed],
                GapView::Lacks { needed } => vec![needed],
                _ => Vec::new(),
            };
            assert!(!named.is_empty(), "{gap:?}");
            assert!(named.iter().all(|id| term_by_id(id).is_some()), "{named:?}");
        }
    }

    // The table of put, row by row.
    #[test]
    fn an_export_writes_a_new_file_and_over_none() -> io::Result<()> {
        let folder = TempDir::new()?;
        let path = folder.path().join("invoice.xml");
        let name = "invoice.xml".to_owned();
        assert_eq!(
            put(&path, b"first"),
            ExportOutcome::Exported { name: name.clone() }
        );
        assert_eq!(put(&path, b"second"), ExportOutcome::Exists { name });
        assert_eq!(fs::read(&path)?, b"first");
        assert_eq!(
            put(folder.path(), b"any"),
            ExportOutcome::Exists {
                name: folder
                    .path()
                    .file_name()
                    .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
            }
        );
        let nowhere = folder.path().join("missing").join("invoice.xml");
        assert_eq!(put(&nowhere, b"any"), ExportOutcome::Unwritable);
        assert!(!nowhere.exists());
        Ok(())
    }
}
