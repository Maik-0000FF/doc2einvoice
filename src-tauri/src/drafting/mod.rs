// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading an invoice from a PDF the user chose: load the file, find the
//! values on its pages, hold them as the draft of the window and describe
//! them for the user interface.
//!
//! - [`document`]: reads the chosen PDF into memory, within limits.
//! - [`session`]: the draft the window is working on.
//! - [`edit`]: changes the user makes to it, place by place.
//! - [`conversion`]: what the draft makes as an invoice, after every change.
//! - [`pages`]: the pages of the file, drawn for the view beside the draft.
//! - [`view`]: the draft as data for the interface.

pub mod conversion;
pub mod demands;
pub mod document;
pub mod edit;
pub mod pages;
pub mod session;
pub mod view;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use doc2einvoice_model::Occurrence;
use doc2einvoice_pdf::PageLayout;
use doc2einvoice_validation::Profile;

use self::edit::{Change, Slot};
use self::pages::Original;
use self::session::{DraftId, DraftSession, Held};
use self::view::{DraftOutcome, DraftPage, DraftRefusal, EditOutcome, InvoiceDraft};

/// Reads the PDF at the given path and makes it the draft that is held.
/// Without a path, the dialog returned something that is no file in the
/// file system, and it is refused as unreadable.
///
/// The draft held before is let go as soon as a file is to be read, whatever
/// becomes of that file: the window never shows a draft beside a file it was
/// not read from ([`DraftSession`]). A request that a later one overtook
/// leaves the draft to that one and answers that it was superseded.
///
/// A request can still begin between the check that this one is the latest
/// and the moment its answer reaches the window. That is left open on
/// purpose: the later request has to read its file first, so its answer
/// arrives after this one.
#[must_use]
pub fn draft_file(session: &DraftSession, path: Option<&Path>) -> DraftOutcome {
    let id = session.begin();
    let read = path
        .ok_or(DraftRefusal::Unreadable)
        .and_then(|path| drafted(id, path));
    let outcome = match read {
        Ok((held, draft)) => session
            .hold(id, held)
            .then_some(DraftOutcome::Drafted { draft }),
        Err(refusal) => session
            .is_latest(id)
            .then_some(DraftOutcome::Refused { refusal }),
    };
    outcome.unwrap_or(DraftOutcome::Superseded)
}

/// Makes a change at a place of the draft named, if that draft is held, and
/// describes the whole draft afterwards.
///
/// A draft that is not held any more is answered as superseded. That is also
/// the answer when the latest file was refused and no draft is held at all,
/// though no later draft took its place: for the interface both mean that
/// the draft it shows is gone.
#[must_use]
pub fn change_value(
    session: &DraftSession,
    id: DraftId,
    slot: &Slot,
    change: Change,
) -> EditOutcome {
    let changed = session.change(id, |held| {
        edit::apply(held, slot, change).map(|()| held.clone())
    });
    answered(id, changed)
}

/// Discards the occurrence of a repeatable group of the draft named, if that
/// draft is held, and describes the whole draft afterwards. The answers are
/// those of a change at a place.
#[must_use]
pub fn discard_occurrence(
    session: &DraftSession,
    id: DraftId,
    within: &[Occurrence],
) -> EditOutcome {
    let changed = session.change(id, |held| {
        edit::discard(held, within).map(|()| held.clone())
    });
    answered(id, changed)
}

/// What a change of the draft answers: the draft as it is now, why the change
/// was refused, or that the draft is not held any more.
fn answered(id: DraftId, changed: Option<Result<Held, edit::EditError>>) -> EditOutcome {
    match changed {
        Some(Ok(held)) => EditOutcome::Changed {
            draft: described(id, &held),
        },
        Some(Err(error)) => EditOutcome::Refused {
            refusal: error.into(),
        },
        None => EditOutcome::Superseded,
    }
}

/// Writes the draft named for a profile, if that draft is held, and
/// describes the whole draft afterwards. The same profile again changes
/// nothing and is not counted.
#[must_use]
pub fn change_profile(session: &DraftSession, id: DraftId, profile: Profile) -> EditOutcome {
    let changed = session.change(id, |held| {
        held.write_for(profile);
        held.clone()
    });
    changed.map_or(EditOutcome::Superseded, |held| EditOutcome::Changed {
        draft: described(id, &held),
    })
}

/// The whole draft as the interface shows it, with what the conversion makes
/// of it. It is given a copy of the draft held: the conversion runs outside
/// the lock of the session.
fn described(id: DraftId, held: &Held) -> InvoiceDraft {
    InvoiceDraft::of(id, held, &conversion::convert(&held.draft, held.profile))
}

/// Runs the reading of a page that is done by code which answers for no
/// failure of its own: where it stops the thread, the file is refused for a
/// reason that lies in the program, as every other refusal is, and the
/// request still learns whether a later one overtook it.
///
/// | The work                 | Result                          |
/// |--------------------------|---------------------------------|
/// | gives a value            | the value                       |
/// | stops the thread         | refused: internal               |
fn guarded<Value>(work: impl FnOnce() -> Value) -> Result<Value, DraftRefusal> {
    catch_unwind(AssertUnwindSafe(work)).map_err(|_| DraftRefusal::Internal)
}

/// What is held and what is shown of the PDF at the given path.
fn drafted(id: DraftId, path: &Path) -> Result<(Held, InvoiceDraft), DraftRefusal> {
    let document = document::load(path)?;
    let (layouts, draft) = guarded(|| {
        let layouts: Vec<PageLayout> = document.pages.iter().map(PageLayout::of).collect();
        let draft = doc2einvoice_extract::extract(&layouts);
        (layouts, draft)
    })?;
    let pages = document
        .pages
        .iter()
        .zip(&layouts)
        .map(|(page, layout)| DraftPage::of(page, layout))
        .collect();
    let read = Held::read_from(document.file_name, pages, draft);
    let held = match Original::of(path.to_path_buf(), document.bytes) {
        Some(original) => read.with_original(original),
        None => read,
    };
    let view = described(id, &held);
    Ok((held, view))
}

// The files of the tests are written by the module that writes those the
// reader is tested with: what a small PDF looks like is said once.
#[cfg(test)]
#[path = "../../../crates/doc2einvoice-pdf/tests/support/mod.rs"]
mod written_pdfs;

/// The PDF files the tests of this module read.
#[cfg(test)]
pub(crate) mod test_files {
    pub use super::written_pdfs::pdf_of;
    pub use super::written_pdfs::text_at as text_line_at;
    use super::written_pdfs::text_at;

    /// Drawing instructions of a page that shows nothing.
    pub const PAGE_WITHOUT_TEXT: &str = "";

    /// Where the lines of a page of the tests begin, from the left edge.
    const LEFT: f64 = 72.0;
    /// The baseline of the first line, from the bottom edge.
    const TOP_LINE: f64 = 760.0;
    /// The distance between two baselines.
    const LINE_HEIGHT: f64 = 24.0;

    /// Drawing instructions of a page that names an invoice number.
    pub fn invoice_page(number: &str) -> String {
        [
            text_at(LEFT, TOP_LINE, "Rechnung"),
            text_at(
                LEFT,
                TOP_LINE - LINE_HEIGHT,
                &format!("Rechnungsnummer: {number}"),
            ),
        ]
        .concat()
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io;
    use std::path::{Path, PathBuf};

    use doc2einvoice_model::bt;
    use doc2einvoice_validation::Profile;
    use tempfile::TempDir;

    use super::edit::{Change, Slot};
    use super::session::{DraftId, DraftSession};
    use super::test_files::{PAGE_WITHOUT_TEXT, invoice_page, pdf_of};
    use super::view::{DraftOutcome, DraftPage, DraftRefusal, EditOutcome, EditRefusal, PageNotes};
    use super::{change_profile, change_value, draft_file, guarded};
    use crate::checking::outcome::ProfileKind;

    #[test]
    fn work_that_stops_its_thread_is_refused_as_a_failure_of_the_program() {
        assert_eq!(guarded(|| 7), Ok(7));
        assert_eq!(
            guarded(|| -> u8 { std::panic::resume_unwind(Box::new(())) }),
            Err(DraftRefusal::Internal)
        );
    }

    fn written(directory: &TempDir, name: &str, content: &[u8]) -> io::Result<PathBuf> {
        let path = directory.path().join(name);
        fs::write(&path, content)?;
        Ok(path)
    }

    /// The invoice numbers the session holds, with the file they are from.
    fn held_numbers(session: &DraftSession) -> Option<(String, Vec<String>)> {
        let held = session.held()?;
        Some((
            held.file_name,
            held.draft
                .values_of(bt::INVOICE_NUMBER)
                .map(|entry| entry.text.clone())
                .collect(),
        ))
    }

    #[test]
    fn a_pdf_becomes_the_draft_that_is_shown_and_held() -> io::Result<()> {
        let directory = TempDir::new()?;
        let path = written(
            &directory,
            "invoice.pdf",
            &pdf_of(&[&invoice_page("RE-1"), PAGE_WITHOUT_TEXT]),
        )?;
        let session = DraftSession::default();

        let DraftOutcome::Drafted { draft } = draft_file(&session, Some(&path)) else {
            unreachable!("the file is a PDF with text")
        };

        assert_eq!(draft.file_name, "invoice.pdf");
        let numbers: Vec<&str> = draft
            .slots
            .iter()
            .filter(|slot| slot.number == bt::INVOICE_NUMBER)
            .flat_map(|slot| slot.entries.iter().map(|entry| entry.text.as_str()))
            .collect();
        assert_eq!(numbers, ["RE-1"]);
        // A note and a size for every page, also for one that shows nothing:
        // the pages of the tests are A4.
        let nothing_left_out = PageNotes {
            unreadable: 0,
            off_axis: 0,
            copied: 0,
        };
        let a4 = DraftPage {
            width: 595.0,
            height: 842.0,
            notes: nothing_left_out,
        };
        assert_eq!(draft.pages, [a4, a4]);
        assert!(draft.pages_drawable);
        // The file is kept to draw its pages from.
        assert!(session.held().is_some_and(|held| held.original.is_some()));
        assert_eq!(
            held_numbers(&session),
            Some(("invoice.pdf".to_owned(), vec!["RE-1".to_owned()]))
        );
        Ok(())
    }

    #[test]
    fn a_second_pdf_takes_the_place_of_the_first() -> io::Result<()> {
        let directory = TempDir::new()?;
        let first = written(&directory, "first.pdf", &pdf_of(&[&invoice_page("RE-1")]))?;
        let second = written(&directory, "second.pdf", &pdf_of(&[&invoice_page("RE-2")]))?;
        let session = DraftSession::default();

        let _first = draft_file(&session, Some(&first));
        let _second = draft_file(&session, Some(&second));

        assert_eq!(
            held_numbers(&session),
            Some(("second.pdf".to_owned(), vec!["RE-2".to_owned()]))
        );
        Ok(())
    }

    #[test]
    fn a_file_that_is_refused_leaves_no_draft_behind() -> io::Result<()> {
        let directory = TempDir::new()?;
        let invoice = written(&directory, "invoice.pdf", &pdf_of(&[&invoice_page("RE-1")]))?;
        let refused = [
            (
                written(&directory, "scan.pdf", &pdf_of(&[PAGE_WITHOUT_TEXT]))?,
                DraftRefusal::NoText,
            ),
            (
                written(&directory, "invoice.xml", b"<Invoice/>")?,
                DraftRefusal::NotAPdf,
            ),
            (
                directory.path().join("missing.pdf"),
                DraftRefusal::Unreadable,
            ),
        ];
        let session = DraftSession::default();

        for (path, refusal) in refused {
            let _held = draft_file(&session, Some(&invoice));
            assert!(held_numbers(&session).is_some());

            assert_eq!(
                draft_file(&session, Some(&path)),
                DraftOutcome::Refused { refusal },
                "{}",
                path.display()
            );
            assert_eq!(held_numbers(&session), None, "{}", path.display());
        }
        Ok(())
    }

    /// The identifier of the draft read from the file at the path.
    fn drafted_id(session: &DraftSession, path: &Path) -> DraftId {
        let DraftOutcome::Drafted { draft } = draft_file(session, Some(path)) else {
            unreachable!("the file is a PDF with text")
        };
        DraftId::from_number(draft.id)
    }

    /// The revision a change answers with, if it was made.
    fn revision_of(outcome: &EditOutcome) -> Option<u64> {
        match outcome {
            EditOutcome::Changed { draft } => Some(draft.revision),
            EditOutcome::Refused { .. } | EditOutcome::Superseded => None,
        }
    }

    fn set(text: &str) -> Change {
        Change::Set {
            text: text.to_owned(),
            scheme: None,
        }
    }

    #[test]
    fn changes_of_the_draft_held_are_counted_in_their_order() -> io::Result<()> {
        let directory = TempDir::new()?;
        let path = written(&directory, "invoice.pdf", &pdf_of(&[&invoice_page("RE-1")]))?;
        let session = DraftSession::default();
        let id = drafted_id(&session, &path);
        let number = Slot {
            term: bt::INVOICE_NUMBER,
            within: Vec::new(),
        };

        let first = change_value(&session, id, &number, set("RE-2"));
        let second = change_value(&session, id, &number, set("RE-3"));
        let refused = change_value(
            &session,
            id,
            &Slot {
                term: 4,
                within: Vec::new(),
            },
            set("x"),
        );
        let third = change_value(&session, id, &number, Change::Restore);

        assert_eq!(revision_of(&first), Some(1));
        assert_eq!(revision_of(&second), Some(2));
        assert_eq!(
            refused,
            EditOutcome::Refused {
                refusal: EditRefusal::UnknownTerm
            }
        );
        assert_eq!(revision_of(&third), Some(3));
        assert_eq!(
            held_numbers(&session),
            Some(("invoice.pdf".to_owned(), vec!["RE-1".to_owned()]))
        );
        Ok(())
    }

    #[test]
    fn another_profile_is_a_change_of_the_draft() -> io::Result<()> {
        let directory = TempDir::new()?;
        let path = written(&directory, "invoice.pdf", &pdf_of(&[&invoice_page("RE-1")]))?;
        let session = DraftSession::default();
        let id = drafted_id(&session, &path);
        let profile_of = |outcome: &EditOutcome| match outcome {
            EditOutcome::Changed { draft } => Some((draft.revision, draft.profile)),
            EditOutcome::Refused { .. } | EditOutcome::Superseded => None,
        };

        let other = change_profile(&session, id, Profile::XRechnung);
        let same = change_profile(&session, id, Profile::XRechnung);

        assert_eq!(profile_of(&other), Some((1, ProfileKind::XRechnung)));
        assert_eq!(profile_of(&same), Some((1, ProfileKind::XRechnung)));
        let _later = drafted_id(&session, &path);
        assert_eq!(
            change_profile(&session, id, Profile::En16931),
            EditOutcome::Superseded
        );
        Ok(())
    }

    #[test]
    fn a_change_of_a_draft_let_go_is_superseded() -> io::Result<()> {
        let directory = TempDir::new()?;
        let first = written(&directory, "first.pdf", &pdf_of(&[&invoice_page("RE-1")]))?;
        let second = written(&directory, "second.pdf", &pdf_of(&[&invoice_page("RE-2")]))?;
        let scan = written(&directory, "scan.pdf", &pdf_of(&[PAGE_WITHOUT_TEXT]))?;
        let session = DraftSession::default();
        let number = Slot {
            term: bt::INVOICE_NUMBER,
            within: Vec::new(),
        };
        let old = drafted_id(&session, &first);
        let _second = drafted_id(&session, &second);

        assert_eq!(
            change_value(&session, old, &number, set("RE-9")),
            EditOutcome::Superseded
        );
        assert_eq!(
            held_numbers(&session),
            Some(("second.pdf".to_owned(), vec!["RE-2".to_owned()]))
        );

        // The latest file is refused: no draft is held to change.
        let _refused = draft_file(&session, Some(&scan));
        assert_eq!(
            change_value(&session, old, &number, set("RE-9")),
            EditOutcome::Superseded
        );
        Ok(())
    }

    #[test]
    fn a_choice_without_a_path_is_refused_and_leaves_no_draft_behind() -> io::Result<()> {
        let directory = TempDir::new()?;
        let invoice = written(&directory, "invoice.pdf", &pdf_of(&[&invoice_page("RE-1")]))?;
        let session = DraftSession::default();
        let _held = draft_file(&session, Some(&invoice));
        assert!(held_numbers(&session).is_some());

        assert_eq!(
            draft_file(&session, None),
            DraftOutcome::Refused {
                refusal: DraftRefusal::Unreadable
            }
        );
        assert_eq!(held_numbers(&session), None);
        Ok(())
    }
}
