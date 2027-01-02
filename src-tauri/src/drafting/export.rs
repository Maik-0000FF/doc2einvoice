// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Writing the e-invoice a draft becomes: made of the draft as it is held,
//! with the files of the e-invoice it was made from ([`super::files`]), written
//! in the syntax asked for, checked as every e-invoice is, and put into a new
//! file only where the check is passed. The draft is not changed by it, and is
//! not saved.
//!
//! | The draft                                   | Comes to                       |
//! |---------------------------------------------|--------------------------------|
//! | is not at the revision that was compared    | nothing written: changed       |
//! | has a step of its history being edited      | judged as it is once that is   |
//! |                                             | left, as it is saved           |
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

use super::as_left;
use super::conversion;
use super::files::with_files;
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
    /// The draft was changed since its export was asked for: what the user
    /// compared is not what would be written.
    Changed,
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
    /// The subject of a note is no code of three characters.
    NoteSubject,
    /// Two VAT totals differ though they are in one currency.
    VatTotals {
        /// The total of the invoice.
        total: String,
        /// The total for its accounting.
        accounting: String,
    },
    /// The VAT total is given for the accounting alone, though that is in the
    /// currency of the invoice.
    VatTotalAlone {
        /// The total of the invoice, which is not given.
        total: String,
        /// The total for its accounting.
        accounting: String,
    },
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
            Gap::NoteSubjectNoCode => Self::NoteSubject,
            Gap::VatTotalsDiffer => Self::VatTotals {
                total: term(bt::INVOICE_TOTAL_VAT_AMOUNT),
                accounting: term(bt::INVOICE_TOTAL_VAT_AMOUNT_IN_ACCOUNTING_CURRENCY),
            },
            Gap::AccountingTotalAlone => Self::VatTotalAlone {
                total: term(bt::INVOICE_TOTAL_VAT_AMOUNT),
                accounting: term(bt::INVOICE_TOTAL_VAT_AMOUNT_IN_ACCOUNTING_CURRENCY),
            },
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
/// the check of its profile, as the table of the module says; `revision` is
/// that of the draft compared, and `name` what the result of the check calls
/// it.
///
/// # Errors
///
/// What kept it from being written.
pub fn checked(
    service: &ValidationService,
    held: &Held,
    revision: u64,
    syntax: SyntaxKind,
    name: &str,
) -> Result<Vec<u8>, ExportOutcome> {
    if held.revision != revision {
        return Err(ExportOutcome::Changed);
    }
    let held = &as_left(held);
    // What the draft becomes is judged as it is held now, never taken from a
    // view of it.
    let judged = conversion::judge(held);
    let Some(invoice) = judged.invoice() else {
        return Err(match judged.kind() {
            ConversionKind::Failed => ExportOutcome::Internal,
            ConversionKind::Complete | ConversionKind::Incomplete => ExportOutcome::NoInvoice,
        });
    };
    let invoice = &with_files(invoice, held).ok_or(ExportOutcome::Internal)?;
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
        text: text.into(),
        marked: false,
        pdf: None,
    });
    let check = service
        .check(Arc::clone(&document), Some(held.profile))
        .map_err(|_| ExportOutcome::Internal)?;
    if !check.conforms {
        return Err(ExportOutcome::Rejected {
            check: Box::new(check),
        });
    }
    Ok(document.text.as_bytes().to_vec())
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

    use doc2einvoice_model::{
        CREDIT_NOTE_TYPE_CODES, Draft, Entry, Occurrence, Origin, Scheme, bg, bt, term_by_id,
    };
    use doc2einvoice_syntax::Gap;
    use doc2einvoice_validation::Profile;
    use tempfile::TempDir;

    use super::{ExportOutcome, GapView, put};
    use crate::checking::outcome::SyntaxKind;
    use crate::checking::service::ValidationService;
    use crate::drafting::conversion::tests::least;
    use crate::drafting::edit::{Change, NamedPlace};
    use crate::drafting::legal::TaxLawChoice;
    use crate::drafting::session::{DraftSession, Held};
    use crate::drafting::{DocumentId, change_value, revise_history};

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

    /// [`super::checked`] of a draft that was not changed since it was compared.
    fn checked(
        service: &ValidationService,
        held: &Held,
        syntax: SyntaxKind,
        name: &str,
    ) -> Result<Vec<u8>, ExportOutcome> {
        super::checked(service, held, held.revision, syntax, name)
    }

    /// Values of a draft, those of one term set to another text.
    fn set(entries: Vec<Entry>, term: u16, text: &str) -> Vec<Entry> {
        entries
            .into_iter()
            .map(|mut entry| {
                if entry.term == term {
                    text.clone_into(&mut entry.text);
                }
                entry
            })
            .collect()
    }

    /// The least draft, naming a sales order without a purchase order, which
    /// UBL cannot express.
    fn with_a_sales_order() -> Vec<Entry> {
        let mut entries = least();
        entries.push(Entry::new(bt::SALES_ORDER_REFERENCE, "SO-1", Origin::User));
        entries
    }

    /// The least draft exempt from VAT, without a VAT total.
    fn exempt() -> Vec<Entry> {
        let mut entries = least();
        entries.retain(|entry| entry.term != bt::INVOICE_TOTAL_VAT_AMOUNT);
        let row = vec![Occurrence {
            group: bg::VAT_BREAKDOWN,
            index: 0,
        }];
        entries.push(
            Entry::new(bt::VAT_EXEMPTION_REASON_TEXT, "Exempt", Origin::User).in_occurrences(row),
        );
        [
            (bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, "100.00"),
            (bt::AMOUNT_DUE_FOR_PAYMENT, "100.00"),
            (bt::VAT_CATEGORY_TAX_AMOUNT, "0.00"),
            (bt::VAT_CATEGORY_CODE, "E"),
            (bt::VAT_CATEGORY_RATE, "0"),
            (bt::INVOICED_ITEM_VAT_CATEGORY_CODE, "E"),
            (bt::INVOICED_ITEM_VAT_RATE, "0"),
        ]
        .into_iter()
        .fold(entries, |entries, (term, text)| set(entries, term, text))
    }

    #[test]
    fn a_complete_draft_is_written_in_both_syntaxes_and_left_as_it_is() -> io::Result<()> {
        let service = ValidationService::start()?;
        let draft = held(least());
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

    /// What XRechnung asks for beside the least draft.
    fn as_xrechnung() -> Held {
        let transfer = vec![Occurrence {
            group: bg::CREDIT_TRANSFER,
            index: 0,
        }];
        let mut entries = least();
        entries.extend(
            [
                (bt::BUYER_REFERENCE, "04011000-12345-34"),
                (bt::SELLER_CITY, "Sample City"),
                (bt::SELLER_POST_CODE, "12345"),
                (bt::SELLER_CONTACT_POINT, "Sample Contact"),
                (bt::SELLER_CONTACT_TELEPHONE_NUMBER, "+49 30 1234567"),
                (bt::SELLER_CONTACT_EMAIL_ADDRESS, "contact@seller.example"),
                (bt::BUYER_CITY, "Buyer City"),
                (bt::BUYER_POST_CODE, "54321"),
                (bt::ACTUAL_DELIVERY_DATE, "2026-11-20"),
                (bt::PAYMENT_MEANS_TYPE_CODE, "58"),
            ]
            .map(|(term, text)| Entry::new(term, text, Origin::User)),
        );
        entries.extend(
            [
                (bt::SELLER_ELECTRONIC_ADDRESS, "invoices@seller.example"),
                (bt::BUYER_ELECTRONIC_ADDRESS, "invoices@buyer.example"),
            ]
            .map(|(term, text)| {
                Entry::new(term, text, Origin::User).formed_after(Scheme {
                    identifier: "EM".to_owned(),
                    version: None,
                })
            }),
        );
        entries.push(
            Entry::new(
                bt::PAYMENT_ACCOUNT_IDENTIFIER,
                "DE02120300000000202051",
                Origin::User,
            )
            .in_occurrences(transfer),
        );
        let mut held = held(entries);
        held.profile = Profile::XRechnung;
        held
    }

    #[test]
    fn a_complete_draft_is_written_as_xrechnung() -> io::Result<()> {
        let service = ValidationService::start()?;
        let draft = as_xrechnung();
        for syntax in BOTH {
            let bytes = checked(&service, &draft, syntax, "invoice.xml");
            let text = bytes.map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
            let names = Profile::XRechnung.specification_identifier();
            assert!(
                matches!(&text, Ok(text) if text.contains(names)),
                "{syntax:?}: {text:?}"
            );
        }
        Ok(())
    }

    /// What was compared is what is written: a draft at another revision is
    /// not.
    #[test]
    fn a_draft_changed_since_it_was_compared_is_not_written() -> io::Result<()> {
        let service = ValidationService::start()?;
        let mut draft = held(least());
        let compared = draft.revision;
        draft.revision += 1;
        for syntax in BOTH {
            assert_eq!(
                super::checked(&service, &draft, compared, syntax, "invoice.xml"),
                Err(ExportOutcome::Changed)
            );
        }
        Ok(())
    }

    /// While a step of the history is edited the view shows the draft as of
    /// that step; the draft as it is once that is left is written.
    #[test]
    fn a_step_being_edited_does_not_bring_back_an_old_value() -> io::Result<()> {
        let service = ValidationService::start()?;
        let session = DraftSession::default();
        let id = DocumentId::from_number(1);
        assert!(session.hold(id, held(least()), None).is_ok());
        let number = NamedPlace {
            term: bt::INVOICE_NUMBER,
            within: Vec::new(),
        };
        for text in ["OLD-1", "NEW-2"] {
            let set = Change::Set {
                text: text.to_owned(),
                scheme: None,
            };
            let _changed = change_value(&session, id, &number, set);
        }
        let first = session
            .held(id)
            .and_then(|held| held.history.steps().first().map(|step| step.id));
        assert!(first.is_some());
        let _revising = revise_history(&session, id, first);
        let Some(draft) = session.held(id) else {
            unreachable!("the draft is held");
        };
        assert!(draft.history.is_revising());
        for syntax in BOTH {
            let bytes = checked(&service, &draft, syntax, "invoice.xml");
            let text = bytes.map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
            assert!(
                matches!(&text, Ok(text) if text.contains("NEW-2") && !text.contains("OLD-1")),
                "{syntax:?}: {text:?}"
            );
        }
        Ok(())
    }

    /// Every kind of credit note is written as UBL has it, and passes.
    #[test]
    fn a_credit_note_is_written_as_one() -> io::Result<()> {
        let service = ValidationService::start()?;
        for kind in CREDIT_NOTE_TYPE_CODES {
            let draft = held(set(least(), bt::INVOICE_TYPE_CODE, kind));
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
        let lacking = |term: u16| {
            let mut entries = least();
            entries.retain(|entry| entry.term != term);
            held(entries)
        };
        // Nor is one that lacks only what tax law demands.
        let mut by_law = held(least());
        by_law.tax_law = TaxLawChoice::Automatic;
        for draft in [
            lacking(bt::BUYER_NAME),
            // The totals differ, and what lies between them is not said.
            lacking(bt::INVOICE_TOTAL_VAT_AMOUNT),
            by_law,
        ] {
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
        let draft = held(with_a_sales_order());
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

    /// An invoice without VAT needs no VAT total, but UBL asks for one.
    #[test]
    fn an_invoice_without_vat_lacks_its_vat_total_in_ubl_alone() -> io::Result<()> {
        let service = ValidationService::start()?;
        let draft = held(exempt());
        assert_eq!(
            checked(&service, &draft, SyntaxKind::Ubl, "invoice.xml"),
            Err(ExportOutcome::NotExpressible {
                gap: GapView::Lacks {
                    needed: "BT-110".to_owned()
                },
                other_can: true
            })
        );
        let written = checked(&service, &draft, SyntaxKind::Cii, "invoice.xml");
        assert!(written.is_ok(), "{written:?}");
        Ok(())
    }

    /// Totals that do not add up are only hinted at in the form, but break a
    /// rule: nothing is written, and a syntax it fails in is not offered for
    /// one that cannot express it.
    #[test]
    fn an_invoice_that_fails_the_check_is_not_written() -> io::Result<()> {
        let service = ValidationService::start()?;
        let wrong = |entries| {
            let entries = set(entries, bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, "120.00");
            held(set(entries, bt::AMOUNT_DUE_FOR_PAYMENT, "120.00"))
        };
        for syntax in BOTH {
            let broken: Vec<String> =
                match checked(&service, &wrong(least()), syntax, "invoice.xml") {
                    Err(ExportOutcome::Rejected { check }) => check
                        .rule_sets
                        .iter()
                        .flat_map(|set| &set.findings)
                        .map(|note| note.rule_id.clone())
                        .collect(),
                    _ => Vec::new(),
                };
            assert_eq!(broken, ["BR-CO-15"], "{syntax:?}");
        }
        let neither = checked(
            &service,
            &wrong(with_a_sales_order()),
            SyntaxKind::Ubl,
            "invoice.xml",
        );
        assert!(
            matches!(
                neither,
                Err(ExportOutcome::NotExpressible {
                    other_can: false,
                    ..
                })
            ),
            "{neither:?}"
        );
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
            Gap::VatTotalsDiffer,
            Gap::AccountingTotalAlone,
        ] {
            let named = match GapView::from(gap) {
                GapView::Needs { given, needed } => vec![given, needed],
                GapView::Lacks { needed } => vec![needed],
                GapView::VatTotals { total, accounting }
                | GapView::VatTotalAlone { total, accounting } => vec![total, accounting],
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
