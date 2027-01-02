// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! What becomes of the files attached to the e-invoice a draft was made from:
//! which go into its export, each at the supporting document it belongs to, and
//! why another does not.
//!
//! A file and its supporting document (BG-24) are found together by the element
//! of the e-invoice both stand in: the values of the draft keep where they were
//! read. So the file follows its document wherever that stands in the draft.
//!
//! | Of the document, in the draft          | The file                            |
//! |----------------------------------------|-------------------------------------|
//! | a value and its reference (BT-122)     | goes along, unless its own reason   |
//! |                                        | is in the way                       |
//! | a value, but no reference              | is missing: one can be given        |
//! | no value, but fields that are shown    | is missing: the document is empty   |
//! | nothing but what is set aside          | is deleted with it, and not missing |
//! | nothing at all                         | is missing: it is not found, or the |
//! |                                        | e-invoice says nothing else of it   |

use std::collections::BTreeSet;

use doc2einvoice_model::{ATTACHED_DOCUMENT_KINDS, BinaryObject, Entry, Invoice, bg, bt};
use doc2einvoice_syntax::{AttachedFile, FileContent, contents_of_files};
use doc2einvoice_validation::Profile;
use serde::Serialize;
use ts_rs::TS;

use super::session::Held;
use super::source::InvoiceSource;
use super::view::listed_text;

/// Why a file attached to the e-invoice does not go into the export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "reason", rename_all = "camelCase")]
#[ts(export)]
pub enum MissingFile {
    /// It is attached where the standard has no place for a file, as to a line.
    NoPlace,
    /// Its supporting document is not found in the draft.
    NotFound,
    /// The e-invoice says nothing of its supporting document but the file, so that
    /// the draft has none.
    OnlyFile,
    /// Every field of its supporting document is empty.
    Emptied,
    /// Its supporting document has no reference (BT-122).
    NoReference,
    /// It has no name or no kind.
    Incomplete,
    /// The standard does not allow its kind.
    Kind {
        /// That kind, such as `application/octet-stream`, cut short where it is
        /// long.
        kind: String,
    },
    /// It holds nothing.
    Empty,
    /// Its content cannot be read.
    Damaged,
    /// Its supporting document has another file, and takes one alone.
    Another,
    /// A file before it has the same name, which `XRechnung` allows once.
    SameName,
}

/// What becomes of a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Becomes {
    /// It goes into the export.
    Exported,
    /// Its supporting document was deleted, and it with that.
    Deleted,
    /// It is missing from the export.
    Missing(MissingFile),
}

/// A file with what becomes of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileOf<'a> {
    /// The file.
    pub file: &'a AttachedFile,
    /// Which supporting document of the draft it belongs to, counted from zero;
    /// none where that does not stand in it.
    pub document: Option<usize>,
    /// What becomes of it.
    pub becomes: Becomes,
}

/// The files of the e-invoice a draft was made from, in the order of the
/// e-invoice, each with what becomes of it as the draft stands.
#[must_use]
pub fn files_of<'a>(invoice: &'a InvoiceSource, held: &Held) -> Vec<FileOf<'a>> {
    // The documents a file goes with already, and the names of these files.
    let mut taken = BTreeSet::new();
    let mut names = BTreeSet::new();
    invoice
        .files()
        .iter()
        .map(|file| {
            let (document, found) = match &file.document {
                None => (None, Err(Becomes::Missing(MissingFile::NoPlace))),
                Some(_) if !file.described => (None, Err(Becomes::Missing(MissingFile::OnlyFile))),
                Some(place) => document_of(place, held),
            };
            let becomes = match found {
                Err(becomes) => becomes,
                Ok(index) => reason_of(file)
                    .or_else(|| (!has_reference(held, index)).then_some(MissingFile::NoReference))
                    .or_else(|| taken.contains(&index).then_some(MissingFile::Another))
                    .or_else(|| {
                        let twice = held.profile == Profile::XRechnung
                            && names.contains(&file.name.as_deref());
                        twice.then_some(MissingFile::SameName)
                    })
                    .map_or_else(
                        || {
                            taken.insert(index);
                            names.insert(file.name.as_deref());
                            Becomes::Exported
                        },
                        Becomes::Missing,
                    ),
            };
            FileOf {
                file,
                document,
                becomes,
            }
        })
        .collect()
}

/// The supporting document of a draft that was read from the element at a place:
/// its index where it stands, and that again where it holds a value, else what
/// becomes of its files.
fn document_of(place: &str, held: &Held) -> (Option<usize>, Result<usize, Becomes>) {
    let read = held.read.values().flatten();
    let at = held
        .draft
        .entries
        .iter()
        .chain(read)
        .filter(|entry| {
            let stated = entry.stated_at.as_deref();
            stated
                .and_then(|stated| stated.strip_prefix(place))
                .is_some_and(|within| within.starts_with('/'))
        })
        .find_map(document_index);
    let Some(index) = at else {
        return (None, Err(Becomes::Missing(MissingFile::NotFound)));
    };
    let standing = held.draft.entries.iter().filter_map(document_index);
    if standing.into_iter().any(|each| each == index) {
        return (Some(index), Ok(index));
    }
    let shown = held.added.iter().any(|slot| {
        let around = slot.within.first();
        around.is_some_and(|at| at.group == bg::SUPPORTING_DOCUMENT && at.index == index)
    });
    if shown {
        (Some(index), Err(Becomes::Missing(MissingFile::Emptied)))
    } else {
        (None, Err(Becomes::Deleted))
    }
}

/// The index of the supporting document a value belongs to, if it does to one.
fn document_index(entry: &Entry) -> Option<usize> {
    let around = entry.within.first()?;
    (around.group == bg::SUPPORTING_DOCUMENT).then_some(around.index)
}

/// Whether a supporting document has a reference that is not blank.
fn has_reference(held: &Held, index: usize) -> bool {
    held.draft
        .values_of(bt::SUPPORTING_DOCUMENT_REFERENCE)
        .any(|entry| document_index(entry) == Some(index) && !entry.text.trim().is_empty())
}

/// What of a file itself keeps it from the export.
///
/// | The file                                        | The reason          |
/// |-------------------------------------------------|---------------------|
/// | `a.pdf`, `application/pdf`, readable            | none                |
/// | without a name or a kind, or a blank one        | it is incomplete    |
/// | `a.bin`, `application/octet-stream`             | its kind            |
/// | `a.pdf`, `Application/PDF`                      | its kind: the rules |
/// |                                                 | compare it exactly  |
/// | a name or a kind of a no-break space            | it is incomplete    |
/// | with no content                                 | it is empty         |
/// | with a content that is no Base64                | it is damaged       |
fn reason_of(file: &AttachedFile) -> Option<MissingFile> {
    let (Some(_), Some(kind)) = (&file.name, &file.kind) else {
        return Some(MissingFile::Incomplete);
    };
    if !ATTACHED_DOCUMENT_KINDS.contains(&kind.as_str()) {
        let kind = listed_text(kind);
        return Some(MissingFile::Kind { kind });
    }
    match file.content {
        FileContent::Readable => None,
        FileContent::Empty => Some(MissingFile::Empty),
        FileContent::Damaged => Some(MissingFile::Damaged),
    }
}

/// The invoice a draft becomes, with the files of its e-invoice that go along;
/// none where one of them is not where it was found before.
#[must_use]
pub fn with_files(invoice: &Invoice, held: &Held) -> Option<Invoice> {
    let mut invoice = invoice.clone();
    let Some(source) = held.source.invoice() else {
        return Some(invoice);
    };
    let going: Vec<(usize, &AttachedFile)> = files_of(source, held)
        .into_iter()
        .filter(|each| each.becomes == Becomes::Exported)
        .filter_map(|each| Some((each.document?, each.file)))
        .collect();
    if going.is_empty() {
        return Some(invoice);
    }
    let places = going.iter().map(|(_, file)| file.place.as_str()).collect();
    let mut contents = contents_of_files(&source.text, &places);
    for (index, file) in going {
        // A draft that becomes an invoice counts its documents without a gap, and
        // the invoice has each of them, in that order.
        let document = invoice.supporting_documents.get_mut(index)?;
        document.attachment = Some(BinaryObject {
            content: contents.remove(&file.place)?,
            mime_code: file.kind.clone()?,
            filename: file.name.clone()?,
        });
    }
    Some(invoice)
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::path::Path;

    use doc2einvoice_model::{bg, bt};
    use doc2einvoice_syntax::{attached_files, contents_of_files};
    use doc2einvoice_validation::Profile;
    use tempfile::TempDir;

    use super::{Becomes, MissingFile, files_of};
    use crate::checking::document::Document;
    use crate::checking::outcome::SyntaxKind;
    use crate::checking::service::ValidationService;
    use crate::drafting::edit::{Change, NamedGroup, NamedPlace};
    use crate::drafting::numbering::Named;
    use crate::drafting::session::DraftSession;
    use crate::drafting::view::{DraftOutcome, UntakenList};
    use crate::drafting::{
        DocumentId, back_change, change_profile, change_value, discard_group, draft_file,
        draft_invoice, export, save_draft,
    };

    const PDF: &str = "application/pdf";
    const CONTENT: &[u8] = b"a file of some length, so that it is written in lines";
    /// The same in Base64, in lines.
    const WRITTEN: &str =
        "YSBmaWxlIG9mIHNvbWUgbGVuZ3RoLCBzbyB0aGF0\n IGl0IGlzIHdyaXR0ZW4gaW4gbGluZXM=";

    /// An e-invoice of the corpus that keeps the rules of `XRechnung`, with more
    /// put in front of what stands in it once.
    fn invoice_with(name: &str, before: &str, more: &str) -> io::Result<String> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../tests/conformance/corpus/xrechnung/instances/standard")
            .join(name);
        let xml = std::fs::read_to_string(path)?;
        assert_eq!(xml.matches(before).count(), 1, "{before}");
        Ok(xml.replace(before, &format!("{more}{before}")))
    }

    fn ubl(more: &str) -> io::Result<String> {
        invoice_with(
            "01.01a-INVOICE_ubl.xml",
            "<cac:AccountingSupplierParty>",
            more,
        )
    }

    fn cii(more: &str) -> io::Result<String> {
        invoice_with(
            "01.01a-INVOICE_uncefact.xml",
            "</ram:ApplicableHeaderTradeAgreement>",
            more,
        )
    }

    /// A supporting document in UBL with the file given, and its reference.
    fn document(reference: &str, name: &str, kind: &str) -> String {
        let reference = match reference {
            "" => String::new(),
            reference => format!("<cbc:ID>{reference}</cbc:ID>"),
        };
        format!(
            "<cac:AdditionalDocumentReference>{reference}\
             <cbc:DocumentDescription>described</cbc:DocumentDescription><cac:Attachment>\
             <cbc:EmbeddedDocumentBinaryObject mimeCode=\"{kind}\" filename=\"{name}\">{WRITTEN}\
             </cbc:EmbeddedDocumentBinaryObject></cac:Attachment></cac:AdditionalDocumentReference>"
        )
    }

    fn drafted(session: &DraftSession, xml: String) -> DocumentId {
        let document = Document {
            file_name: "invoice.xml".to_owned(),
            text: xml.into(),
            marked: false,
            pdf: None,
        };
        id_of(draft_invoice(session, Path::new("invoice.xml"), &document))
    }

    fn id_of(outcome: DraftOutcome) -> DocumentId {
        match outcome {
            DraftOutcome::Drafted { draft } => DocumentId::from_number(draft.id),
            other => unreachable!("not drafted: {other:?}"),
        }
    }

    /// What becomes of each file of a draft, in their order.
    fn becomes(session: &DraftSession, id: DocumentId) -> Vec<Becomes> {
        let Some(held) = session.held(id) else {
            unreachable!("not held")
        };
        let invoice = held.source.invoice();
        invoice
            .map(|invoice| files_of(invoice, &held))
            .unwrap_or_default()
            .into_iter()
            .map(|each| each.becomes)
            .collect()
    }

    fn at(index: usize) -> Vec<Named> {
        vec![Named {
            group: bg::SUPPORTING_DOCUMENT,
            index,
            id: Some(index),
        }]
    }

    fn change(session: &DraftSession, id: DocumentId, index: usize, term: u16, change: Change) {
        let place = NamedPlace {
            term,
            within: at(index),
        };
        let outcome = change_value(session, id, &place, change);
        assert!(
            matches!(outcome, crate::drafting::view::EditOutcome::Changed { .. }),
            "{outcome:?}"
        );
    }

    fn set(text: &str) -> Change {
        Change::Set {
            text: text.to_owned(),
            scheme: None,
        }
    }

    fn discard(session: &DraftSession, id: DocumentId, index: usize) {
        let group = NamedGroup {
            group: bg::SUPPORTING_DOCUMENT,
            within: at(index),
        };
        let _outcome = discard_group(session, id, &group);
    }

    fn reopened(session: &DraftSession, id: DocumentId, path: &Path, history: bool) -> DocumentId {
        let _saved = save_draft(session, id, path, history);
        session.let_go(id);
        id_of(draft_file(session, Some(path)))
    }

    const REFERENCE: u16 = bt::SUPPORTING_DOCUMENT_REFERENCE;
    const DESCRIPTION: u16 = bt::SUPPORTING_DOCUMENT_DESCRIPTION;

    fn missing(reason: MissingFile) -> Becomes {
        Becomes::Missing(reason)
    }

    // The table of the module, row by row.
    #[test]
    fn a_file_follows_its_document() -> io::Result<()> {
        let directory = TempDir::new()?;
        let session = DraftSession::default();
        let id = drafted(
            &session,
            ubl(&[
                document("A", "a.pdf", PDF),
                document("B", "b.pdf", PDF),
                document("", "c.pdf", PDF),
            ]
            .concat())?,
        );
        let exported = Becomes::Exported;
        let no_reference = missing(MissingFile::NoReference);
        assert_eq!(
            becomes(&session, id),
            [exported.clone(), exported.clone(), no_reference.clone()]
        );
        // The reference is given, another is changed, and a document before goes.
        change(&session, id, 2, REFERENCE, set("C"));
        change(&session, id, 1, REFERENCE, set("other"));
        discard(&session, id, 0);
        let after = [Becomes::Deleted, exported.clone(), exported.clone()];
        assert_eq!(becomes(&session, id), after);
        for history in [true, false] {
            let path = directory.path().join(format!("{history}.d2e"));
            let _saved = save_draft(&session, id, &path, history);
            let other = DraftSession::default();
            let again = id_of(draft_file(&other, Some(&path)));
            assert_eq!(becomes(&other, again), after, "history {history}");
        }
        // Undone, it is there again.
        let _undone = back_change(&session, id);
        assert_eq!(becomes(&session, id)[0], exported);
        Ok(())
    }

    /// Fields taken out one by one delete the document with the last of them;
    /// emptied, they leave it standing, and the file is missing.
    #[test]
    fn a_document_emptied_is_told_from_one_deleted() -> io::Result<()> {
        let directory = TempDir::new()?;
        for (to, left) in [
            (Change::Remove, Becomes::Deleted),
            (set(""), missing(MissingFile::Emptied)),
        ] {
            let session = DraftSession::default();
            let id = drafted(&session, ubl(&document("A", "a.pdf", PDF))?);
            change(&session, id, 0, DESCRIPTION, to.clone());
            assert_eq!(becomes(&session, id), [Becomes::Exported]);
            change(&session, id, 0, REFERENCE, to);
            assert_eq!(becomes(&session, id), std::slice::from_ref(&left));
            let again = reopened(&session, id, &directory.path().join("d.d2e"), false);
            assert_eq!(becomes(&session, again), [left]);
        }
        Ok(())
    }

    /// A draft that does not know where its values were read does not lose a file
    /// without a word.
    #[test]
    fn a_file_whose_document_is_not_found_is_missing() -> io::Result<()> {
        let session = DraftSession::default();
        let id = drafted(&session, ubl(&document("A", "a.pdf", PDF))?);
        let _places = session.change(id, |held| {
            for entry in &mut held.draft.entries {
                entry.stated_at = None;
            }
        });
        assert_eq!(becomes(&session, id), [missing(MissingFile::NotFound)]);
        Ok(())
    }

    #[test]
    fn a_file_the_standard_does_not_take_says_why() -> io::Result<()> {
        let session = DraftSession::default();
        let of_contract = document("K", "k.pdf", PDF)
            .replace("AdditionalDocumentReference", "ContractDocumentReference");
        let id = drafted(
            &session,
            ubl(&[
                of_contract,
                document("A", "", PDF),
                document("B", "b.pdf", ""),
                document("C", "c.bin", "application/octet-stream"),
                document("D", "d.pdf", PDF).replace(WRITTEN, "no Base64!"),
                document("E", "e.pdf", PDF).replace(WRITTEN, " "),
                document("F", "\u{A0}", PDF),
                document("", "g.pdf", PDF).replace(
                    "<cbc:DocumentDescription>described</cbc:DocumentDescription>",
                    "",
                ),
            ]
            .concat())?,
        );
        let kind = "application/octet-stream".to_owned();
        assert_eq!(
            becomes(&session, id),
            [
                MissingFile::NoPlace,
                MissingFile::Incomplete,
                MissingFile::Incomplete,
                MissingFile::Kind { kind },
                MissingFile::Damaged,
                MissingFile::Empty,
                MissingFile::Incomplete,
                MissingFile::OnlyFile,
            ]
            .map(missing)
        );
        // None of them keeps the invoice from its export.
        let service = ValidationService::start()?;
        let Some(held) = session.held(id) else {
            unreachable!("not held")
        };
        for syntax in [SyntaxKind::Ubl, SyntaxKind::Cii] {
            let bytes = export::checked(&service, &held, held.revision, syntax, "e.xml");
            assert!(bytes.is_ok(), "{syntax:?}: {bytes:?}");
        }
        // Each is listed with its reason, and counts for no other value.
        let invoice = held.source.invoice();
        let list = invoice.map(|invoice| UntakenList::of(invoice, &held));
        let called = list.map(|list| {
            let listed = list.listed.into_iter();
            let files = listed.filter(|each| each.missing.is_some());
            files.map(|each| each.text).collect::<Vec<_>>()
        });
        // Each is called as the note calls it: one without a name by its kind.
        let names = [
            "k.pdf", PDF, "b.pdf", "c.bin", "d.pdf", "e.pdf", PDF, "g.pdf",
        ];
        assert_eq!(called, Some(names.map(str::to_owned).to_vec()));
        Ok(())
    }

    /// Names count among the files that go along alone, and under `XRechnung`.
    #[test]
    fn a_name_is_taken_once_under_xrechnung() -> io::Result<()> {
        let session = DraftSession::default();
        let id = drafted(
            &session,
            ubl(&[
                document("A", "same.pdf", "application/octet-stream"),
                document("B", "same.pdf", PDF),
                document("C", "same.pdf", PDF),
            ]
            .concat())?,
        );
        let second = |id| becomes(&session, id)[2].clone();
        assert_eq!(becomes(&session, id)[1], Becomes::Exported);
        assert_eq!(second(id), missing(MissingFile::SameName));
        let _changed = change_profile(&session, id, Profile::En16931);
        assert_eq!(second(id), Becomes::Exported);
        let _changed = change_profile(&session, id, Profile::XRechnung);
        discard(&session, id, 1);
        assert_eq!(second(id), Becomes::Exported);
        Ok(())
    }

    /// Of several files of one document the first that may go along does.
    #[test]
    fn a_document_takes_one_file() -> io::Result<()> {
        let session = DraftSession::default();
        let file = |name: &str, kind: &str| {
            format!(
                "<ram:AttachmentBinaryObject mimeCode=\"{kind}\" filename=\"{name}\">{WRITTEN}\
                 </ram:AttachmentBinaryObject>"
            )
        };
        let id = drafted(
            &session,
            cii(&format!(
                "<ram:AdditionalReferencedDocument><ram:IssuerAssignedID>A</ram:IssuerAssignedID>\
                 <ram:TypeCode>916</ram:TypeCode>{}{}{}</ram:AdditionalReferencedDocument>",
                file("a.zip", "application/zip"),
                file("b.pdf", PDF),
                file("c.pdf", PDF)
            ))?,
        );
        let kind = "application/zip".to_owned();
        assert_eq!(
            becomes(&session, id),
            [
                missing(MissingFile::Kind { kind }),
                Becomes::Exported,
                missing(MissingFile::Another)
            ]
        );
        Ok(())
    }

    /// Every kind the standard allows passes the check in both syntaxes, and the
    /// files of the export are byte for byte those of the e-invoice, each at its
    /// own document.
    #[test]
    fn the_export_has_the_files_of_the_e_invoice() -> io::Result<()> {
        let service = ValidationService::start()?;
        let session = DraftSession::default();
        let documents: Vec<String> = super::ATTACHED_DOCUMENT_KINDS
            .iter()
            .enumerate()
            .map(|(at, kind)| document(&format!("D-{at}"), &format!("{at} & more"), kind))
            .map(|document| document.replace(" & ", " &amp; "))
            .collect();
        let id = drafted(&session, ubl(&documents.concat())?);
        discard(&session, id, 1);
        for syntax in [SyntaxKind::Ubl, SyntaxKind::Cii] {
            let Some(held) = session.held(id) else {
                unreachable!("not held")
            };
            let bytes = export::checked(&service, &held, held.revision, syntax, "e.xml");
            let Ok(bytes) = bytes else {
                unreachable!("{syntax:?}: {bytes:?}")
            };
            let xml = String::from_utf8(bytes).map_err(io::Error::other)?;
            let files = attached_files(&xml);
            let names: Vec<&str> = files.iter().map(super::AttachedFile::called).collect();
            assert_eq!(
                names,
                ["0 & more", "2 & more", "3 & more", "4 & more", "5 & more"]
            );
            let places = files.iter().map(|file| file.place.as_str()).collect();
            let contents = contents_of_files(&xml, &places);
            assert_eq!(contents.len(), names.len());
            assert!(contents.values().all(|content| content == CONTENT));
            // Each beside the reference of its own document.
            let other = DraftSession::default();
            let again = drafted(&other, xml);
            let Some(held) = other.held(again) else {
                unreachable!("not held")
            };
            for (file, number) in files.iter().zip([0, 2, 3, 4, 5]) {
                let document = file.document.clone().unwrap_or_default();
                let reference = held.draft.values_of(REFERENCE).find(|entry| {
                    let stated = entry.stated_at.as_deref().unwrap_or_default();
                    stated.starts_with(&format!("{document}/"))
                });
                let reference = reference.map(|entry| entry.text.clone());
                assert_eq!(reference, Some(format!("D-{number}")), "{syntax:?}");
            }
        }
        Ok(())
    }

    /// What is listed follows the files: the kind of one that goes along is in the
    /// export, and nothing is said of one the user deleted.
    #[test]
    fn what_is_left_out_follows_the_files() -> io::Result<()> {
        let session = DraftSession::default();
        let id = drafted(
            &session,
            ubl(&[
                document("A", "a.pdf", PDF),
                document("B", "b.pdf", PDF)
                    .replace("filename=", "characterSetCode=\"x\" filename="),
                document("C", "c.bin", "application/octet-stream"),
            ]
            .concat())?,
        );
        let listed = || {
            let held = session.held(id);
            let list = held
                .as_ref()
                .and_then(|held| Some(UntakenList::of(held.source.invoice()?, held)));
            let listed = list.map(|list| list.listed).unwrap_or_default();
            listed
                .into_iter()
                .filter(|each| each.place.contains("EmbeddedDocumentBinaryObject"))
                .map(|each| (each.text, each.missing.is_some()))
                .collect::<Vec<_>>()
        };
        let said = |text: &str, missing: bool| (text.to_owned(), missing);
        let of_c = [said("application/octet-stream", false), said("c.bin", true)];
        assert_eq!(listed(), [vec![said("x", false)], of_c.to_vec()].concat());
        discard(&session, id, 1);
        assert_eq!(listed(), of_c);
        Ok(())
    }
}
