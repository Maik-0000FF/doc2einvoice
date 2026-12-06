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

pub mod backup;
pub mod conversion;
pub mod demands;
pub mod document;
pub mod edit;
pub mod pages;
pub mod saved;
pub mod session;
pub mod view;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use doc2einvoice_model::Occurrence;
use doc2einvoice_pdf::PageLayout;
use doc2einvoice_validation::Profile;

use self::edit::{Change, Slot};
use self::pages::Original;
use self::saved::{OpenRefusal, Saved};
use self::session::{DraftId, DraftSession, Held};
use self::view::{
    DraftOutcome, DraftPage, DraftRefusal, EditOutcome, InvoiceDraft, SaveFailure, SaveOutcome,
};
use crate::file;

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

/// What is held and what is shown of the file at the given path: a PDF,
/// read; or a draft file, taken up as it was saved.
///
/// | File                                    | Result                         |
/// |-----------------------------------------|--------------------------------|
/// | a PDF                                   | its draft, as the reader finds |
/// | a draft file                            | the draft it holds, the PDF in |
/// |                                         | it opened for its pages alone  |
/// | a draft file of a later format          | refused: newer                 |
/// | a damaged draft file                    | refused: damaged               |
/// | anything else, or too large             | refused, as a PDF would be     |
fn drafted(id: DraftId, path: &Path) -> Result<(Held, InvoiceDraft), DraftRefusal> {
    let largest = document::largest_bytes();
    let read = file::read(path, saved::largest_file(largest))?;
    if saved::looks_like(&read.bytes) {
        return reopened(id, path, &read.bytes);
    }
    if read.bytes.len() as u64 > largest {
        return Err(DraftRefusal::TooLarge {
            limit_bytes: largest,
        });
    }
    let document = document::of_bytes(read.file_name, read.bytes)?;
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
    let read = Held::read_from(
        document.file_name,
        Arc::clone(&document.bytes),
        pages,
        draft,
    );
    let held = match Original::of(path.to_path_buf(), document.bytes) {
        Some(original) => read.with_original(original),
        None => read,
    };
    let view = described(id, &held);
    Ok((held, view))
}

/// The draft a draft file holds, held as it was saved: nothing of it is read
/// from the PDF anew, whose pages alone are read, to show and draw them.
fn reopened(id: DraftId, path: &Path, bytes: &[u8]) -> Result<(Held, InvoiceDraft), DraftRefusal> {
    let saved = saved::read(bytes, document::largest_bytes()).map_err(|refusal| match refusal {
        OpenRefusal::NotADraft => DraftRefusal::NotAPdf,
        OpenRefusal::Newer { format } => DraftRefusal::NewerDraftFile { format },
        OpenRefusal::Damaged => DraftRefusal::DamagedDraftFile,
        OpenRefusal::TooLarge => DraftRefusal::TooLarge {
            limit_bytes: document::largest_bytes(),
        },
    })?;
    let Saved {
        file_name,
        pdf,
        draft,
        read,
        added,
        profile,
    } = saved;
    let document = document::of_bytes(file_name, pdf)?;
    let on_a_page = |entry: &doc2einvoice_model::Entry| {
        entry
            .location
            .is_none_or(|location| location.page < document.pages.len())
    };
    if !draft
        .entries
        .iter()
        .chain(read.values().flatten())
        .all(on_a_page)
    {
        return Err(DraftRefusal::DamagedDraftFile);
    }
    let layouts = guarded(|| {
        document
            .pages
            .iter()
            .map(PageLayout::of)
            .collect::<Vec<_>>()
    })?;
    let pages = document
        .pages
        .iter()
        .zip(&layouts)
        .map(|(page, layout)| DraftPage::of(page, layout))
        .collect();
    let mut held = Held::read_from(
        document.file_name,
        Arc::clone(&document.bytes),
        pages,
        draft,
    );
    held.read = read;
    held.added = added;
    held.profile = profile;
    held.saved_as = Some(path.to_path_buf());
    let held = match Original::of(path.to_path_buf(), document.bytes) {
        Some(original) => held.with_original(original),
        None => held,
    };
    let view = described(id, &held);
    Ok((held, view))
}

/// Saves the draft named to the draft file at `path`, written whole, and
/// describes it as it is now.
///
/// | Draft                                  | Result                        |
/// |----------------------------------------|-------------------------------|
/// | held, the file written                 | saved: nothing unsaved, the   |
/// |                                        | file noted as where it is     |
/// |                                        | saved                         |
/// | changed while it was written           | saved as it was when asked;   |
/// |                                        | the change stays unsaved      |
/// | not held any more                      | superseded; nothing written   |
/// | its pages not drawable                 | saved all the same: the PDF   |
/// |                                        | is kept apart from the pages  |
/// | the file not written                   | failed: unwritable; the file  |
/// |                                        | before is as it was           |
#[must_use]
pub fn save_draft(session: &DraftSession, id: DraftId, path: &Path) -> SaveOutcome {
    let Some(held) = session.change(id, |held| held.clone()) else {
        return SaveOutcome::Superseded;
    };
    let saved = saved_of(&held);
    let written = saved::write(&saved).and_then(|bytes| file::write_whole(path, &bytes));
    if written.is_err() {
        return SaveOutcome::Failed {
            reason: SaveFailure::Unwritable,
        };
    }
    session
        .change(id, |now| {
            now.saved_as = Some(path.to_path_buf());
            now.saved_revision = held.revision;
            described(id, now)
        })
        .map_or(SaveOutcome::Superseded, |draft| SaveOutcome::Saved {
            draft,
        })
}

/// What a draft file of the draft held holds.
#[must_use]
pub fn saved_of(held: &Held) -> Saved {
    Saved {
        file_name: held.file_name.clone(),
        pdf: held.source.to_vec(),
        draft: held.draft.clone(),
        read: held.read.clone(),
        added: held.added.clone(),
        profile: held.profile,
    }
}

/// Takes up the draft a backup holds: as it was backed up, saved to the
/// draft file it was saved to before, if any, and with changes that are not
/// saved, since the backup holds what was not.
#[must_use]
pub fn recover_file(
    session: &DraftSession,
    backup: &Path,
    saved_as: Option<PathBuf>,
) -> DraftOutcome {
    let outcome = draft_file(session, Some(backup));
    let DraftOutcome::Drafted { draft } = &outcome else {
        return outcome;
    };
    let id = DraftId::from_number(draft.id);
    session
        .change(id, |held| {
            held.saved_as = saved_as;
            held.count_change();
            described(id, held)
        })
        .map_or(DraftOutcome::Superseded, |draft| DraftOutcome::Drafted {
            draft,
        })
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
    use super::view::{
        DraftOutcome, DraftPage, DraftRefusal, EditOutcome, EditRefusal, PageNotes, SaveFailure,
        SaveOutcome,
    };
    use super::{change_profile, change_value, draft_file, guarded, recover_file, save_draft};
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

    /// Whether the draft an answer shows has unsaved changes, and the draft
    /// file it names.
    fn saved_state(outcome: &SaveOutcome) -> Option<(bool, Option<String>)> {
        match outcome {
            SaveOutcome::Saved { draft } => Some((draft.unsaved, draft.saved_name.clone())),
            SaveOutcome::Cancelled | SaveOutcome::Superseded | SaveOutcome::Failed { .. } => None,
        }
    }

    #[test]
    fn a_saved_draft_is_opened_again_as_it_was_left() -> io::Result<()> {
        let directory = TempDir::new()?;
        let pdf = written(&directory, "invoice.pdf", &pdf_of(&[&invoice_page("RE-1")]))?;
        let saved = directory.path().join("invoice.d2e");
        let session = DraftSession::default();
        let id = drafted_id(&session, &pdf);
        let number = Slot {
            term: bt::INVOICE_NUMBER,
            within: Vec::new(),
        };
        let _changed = change_value(&session, id, &number, set("RE-2"));
        let _profile = change_profile(&session, id, Profile::XRechnung);
        assert_eq!(session.held().map(|held| held.unsaved()), Some(true));

        let outcome = save_draft(&session, id, &saved);
        assert_eq!(
            saved_state(&outcome),
            Some((false, Some("invoice.d2e".to_owned())))
        );

        // The PDF is gone: the draft file holds all it needs.
        fs::remove_file(&pdf)?;
        let DraftOutcome::Drafted { draft } = draft_file(&session, Some(&saved)) else {
            unreachable!("the draft file was just written")
        };
        assert!(!draft.unsaved);
        assert_eq!(draft.saved_name.as_deref(), Some("invoice.d2e"));
        assert_eq!(draft.profile, ProfileKind::XRechnung);
        assert!(draft.pages_drawable);
        assert_eq!(
            held_numbers(&session),
            Some(("invoice.pdf".to_owned(), vec!["RE-2".to_owned()]))
        );
        // What was read before the change is kept, so that it can be restored.
        let reopened = DraftId::from_number(draft.id);
        let _restored = change_value(&session, reopened, &number, Change::Restore);
        assert_eq!(
            held_numbers(&session),
            Some(("invoice.pdf".to_owned(), vec!["RE-1".to_owned()]))
        );
        assert_eq!(session.held().map(|held| held.unsaved()), Some(true));
        Ok(())
    }

    #[test]
    fn a_change_after_saving_is_unsaved_again() -> io::Result<()> {
        let directory = TempDir::new()?;
        let pdf = written(&directory, "invoice.pdf", &pdf_of(&[&invoice_page("RE-1")]))?;
        let session = DraftSession::default();
        let id = drafted_id(&session, &pdf);
        assert_eq!(session.held().map(|held| held.unsaved()), Some(false));
        let _saved = save_draft(&session, id, &directory.path().join("invoice.d2e"));
        let number = Slot {
            term: bt::INVOICE_NUMBER,
            within: Vec::new(),
        };
        let changed = change_value(&session, id, &number, set("RE-2"));
        assert!(matches!(changed, EditOutcome::Changed { draft } if draft.unsaved));
        Ok(())
    }

    #[test]
    fn a_draft_that_cannot_be_written_stays_unsaved() -> io::Result<()> {
        let directory = TempDir::new()?;
        let pdf = written(&directory, "invoice.pdf", &pdf_of(&[&invoice_page("RE-1")]))?;
        let session = DraftSession::default();
        let id = drafted_id(&session, &pdf);
        let _changed = change_profile(&session, id, Profile::XRechnung);
        // A folder stands where the file is to go: it is not written over.
        let nowhere = directory.path().join("invoice.d2e");
        fs::create_dir(&nowhere)?;
        assert_eq!(
            save_draft(&session, id, &nowhere),
            SaveOutcome::Failed {
                reason: SaveFailure::Unwritable
            }
        );
        assert_eq!(session.held().map(|held| held.unsaved()), Some(true));
        let _later = drafted_id(&session, &pdf);
        assert_eq!(
            save_draft(&session, id, &directory.path().join("other.d2e")),
            SaveOutcome::Superseded
        );
        Ok(())
    }

    #[test]
    fn a_damaged_draft_file_is_refused_as_such() -> io::Result<()> {
        let directory = TempDir::new()?;
        let pdf = written(&directory, "invoice.pdf", &pdf_of(&[&invoice_page("RE-1")]))?;
        let saved = directory.path().join("invoice.d2e");
        let session = DraftSession::default();
        let id = drafted_id(&session, &pdf);
        let _saved = save_draft(&session, id, &saved);
        let mut bytes = fs::read(&saved)?;
        let half = bytes.len() / 2;
        bytes.truncate(half);
        fs::write(&saved, bytes)?;
        assert!(matches!(
            draft_file(&session, Some(&saved)),
            DraftOutcome::Refused {
                refusal: DraftRefusal::DamagedDraftFile | DraftRefusal::NotAPdf
            }
        ));
        Ok(())
    }

    #[test]
    fn a_draft_whose_pages_cannot_be_drawn_is_saved_all_the_same() -> io::Result<()> {
        let directory = TempDir::new()?;
        let pdf = written(&directory, "invoice.pdf", &pdf_of(&[&invoice_page("RE-1")]))?;
        let saved = directory.path().join("invoice.d2e");
        let session = DraftSession::default();
        let id = drafted_id(&session, &pdf);
        let _undrawable = session.change(id, |held| held.original = None);
        assert!(matches!(
            save_draft(&session, id, &saved),
            SaveOutcome::Saved { .. }
        ));
        assert!(matches!(
            draft_file(&session, Some(&saved)),
            DraftOutcome::Drafted { .. }
        ));
        Ok(())
    }

    #[test]
    fn a_draft_file_with_a_value_on_a_page_the_pdf_lacks_is_refused_as_damaged() -> io::Result<()> {
        let directory = TempDir::new()?;
        let pdf = pdf_of(&[&invoice_page("RE-1")]);
        let mut entry = doc2einvoice_model::Entry::new(
            bt::INVOICE_NUMBER,
            "RE-1",
            doc2einvoice_model::Origin::Rule,
        );
        entry.location = Some(doc2einvoice_model::Location {
            page: 1,
            left: 0.0,
            top: 0.0,
            right: 1.0,
            bottom: 1.0,
        });
        let bytes = super::saved::write(&super::saved::Saved {
            file_name: "invoice.pdf".to_owned(),
            pdf,
            draft: doc2einvoice_model::Draft {
                entries: vec![entry],
            },
            read: std::collections::BTreeMap::new(),
            added: std::collections::BTreeSet::new(),
            profile: Profile::En16931,
        })?;
        let path = written(&directory, "invoice.d2e", &bytes)?;
        assert_eq!(
            draft_file(&DraftSession::default(), Some(&path)),
            DraftOutcome::Refused {
                refusal: DraftRefusal::DamagedDraftFile
            }
        );
        Ok(())
    }

    #[test]
    fn a_recovered_draft_has_changes_and_saves_where_it_was_saved_before() -> io::Result<()> {
        let directory = TempDir::new()?;
        let pdf = written(&directory, "invoice.pdf", &pdf_of(&[&invoice_page("RE-1")]))?;
        let backup = directory.path().join("backup.d2e");
        let saved_as = directory.path().join("invoice.d2e");
        let session = DraftSession::default();
        let id = drafted_id(&session, &pdf);
        let _saved = save_draft(&session, id, &backup);

        let DraftOutcome::Drafted { draft } =
            recover_file(&session, &backup, Some(saved_as.clone()))
        else {
            unreachable!("the backup was just written")
        };
        assert!(draft.unsaved);
        assert_eq!(draft.saved_name.as_deref(), Some("invoice.d2e"));
        assert_eq!(
            session.held().and_then(|held| held.saved_as),
            Some(saved_as)
        );
        Ok(())
    }

    #[test]
    fn a_draft_let_go_is_held_no_more() -> io::Result<()> {
        let directory = TempDir::new()?;
        let pdf = written(&directory, "invoice.pdf", &pdf_of(&[&invoice_page("RE-1")]))?;
        let session = DraftSession::default();
        let id = drafted_id(&session, &pdf);
        session.let_go(DraftId::from_number(id.number() + 1));
        assert!(session.holds());
        session.let_go(id);
        assert!(!session.holds());
        Ok(())
    }
}
