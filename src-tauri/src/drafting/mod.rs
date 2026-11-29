// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading an invoice from a PDF the user chose: load the file, find the
//! values on its pages, hold them as the draft of the window and describe
//! them for the user interface.
//!
//! - [`document`]: reads the chosen PDF into memory, within limits.
//! - [`session`]: the draft the window is working on.
//! - [`view`]: the draft as data for the interface.

pub mod document;
pub mod session;
pub mod view;

use std::path::Path;

use doc2einvoice_pdf::PageLayout;

use self::session::{DraftSession, Held};
use self::view::{DraftOutcome, DraftRefusal, InvoiceDraft, PageNotes};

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
    let request = session.begin();
    let outcome = match path.ok_or(DraftRefusal::Unreadable).and_then(drafted) {
        Ok((held, draft)) => session
            .hold(request, held)
            .then_some(DraftOutcome::Drafted { draft }),
        Err(refusal) => session
            .is_latest(request)
            .then_some(DraftOutcome::Refused { refusal }),
    };
    outcome.unwrap_or(DraftOutcome::Superseded)
}

/// What is held and what is shown of the PDF at the given path.
fn drafted(path: &Path) -> Result<(Held, InvoiceDraft), DraftRefusal> {
    let document = document::load(path)?;
    let layouts: Vec<PageLayout> = document.pages.iter().map(PageLayout::of).collect();
    let draft = doc2einvoice_extract::extract(&layouts);
    let notes = document
        .pages
        .iter()
        .zip(&layouts)
        .map(|(page, layout)| PageNotes::of(page, layout))
        .collect();
    let view = InvoiceDraft::of(&document.file_name, &draft, notes);
    Ok((
        Held {
            file_name: document.file_name,
            draft,
        },
        view,
    ))
}

// The files of the tests are written by the module that writes those the
// reader is tested with: what a small PDF looks like is said once.
#[cfg(test)]
#[path = "../../../crates/doc2einvoice-pdf/tests/support/mod.rs"]
mod written_pdfs;

/// The PDF files the tests of this module read.
#[cfg(test)]
mod test_files {
    pub use super::written_pdfs::pdf_of;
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
    use std::path::PathBuf;

    use doc2einvoice_model::bt;
    use tempfile::TempDir;

    use super::draft_file;
    use super::session::DraftSession;
    use super::test_files::{PAGE_WITHOUT_TEXT, invoice_page, pdf_of};
    use super::view::{DraftOutcome, DraftRefusal, PageNotes};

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
            .entries
            .iter()
            .filter(|entry| entry.number == bt::INVOICE_NUMBER)
            .map(|entry| entry.text.as_str())
            .collect();
        assert_eq!(numbers, ["RE-1"]);
        // A note for every page, also for one that shows nothing.
        let nothing_left_out = PageNotes {
            unreadable: 0,
            off_axis: 0,
            copied: 0,
        };
        assert_eq!(draft.pages, [nothing_left_out, nothing_left_out]);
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
