// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading an invoice from a PDF the user chose: load the file, find the
//! values on its pages, hold them as a draft beside the others the window
//! works on, and describe them for the user interface.
//!
//! - [`document`]: reads the chosen PDF into memory, within limits.
//! - [`session`]: the drafts the window is working on, one for each tab.
//! - [`edit`]: changes the user makes to it, place by place.
//! - [`numbering`]: how the occurrences of its groups are counted meanwhile.
//! - [`history`]: the changes made while it is open, undone and done again.
//! - [`conversion`]: what the draft makes as an invoice, after every change.
//! - [`pages`]: the pages of the file, drawn for the view beside the draft.
//! - [`text`]: the words of a page with their boxes, laid over the drawn page.
//! - [`demands`]: the places the rules of the profile demand a value at.
//! - [`legal`]: the places the tax law of the seller's country demands one at.
//! - [`source`]: what the draft was made from, the pages of a PDF or an
//!   e-invoice.
//! - [`view`]: the draft as data for the interface.
//! - [`lock`]: the lock beside a draft file open, so that two windows never
//!   save over each other unasked.
//! - [`machine`]: what tells this computer from another in such a lock.

pub mod backup;
pub mod conversion;
pub mod demands;
pub mod document;
pub mod edit;
pub mod export;
pub mod files;
pub mod folders;
pub mod history;
pub mod legal;
pub mod lock;
pub mod machine;
pub mod numbering;
pub mod pages;
pub mod saved;
pub mod saved_history;
pub mod session;
pub mod source;
pub mod text;
pub mod view;

use std::fs::File;
use std::io::{ErrorKind, Read};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use doc2einvoice_extract::{PageDifference, compare, extract};
use doc2einvoice_model::{Draft, DraftSource, Origin};
use doc2einvoice_pdf::{HEAD_BYTES, PageLayout};
use doc2einvoice_syntax::{count_values, read_invoice};
use doc2einvoice_validation::Profile;

use self::document::PdfDocument;
use self::edit::{Change, EditError, NamedGroup, NamedPlace};
use self::history::{Action, Content, History, Input, StepId};
use self::legal::TaxLawChoice;
use self::pages::Original;
use self::saved::{OpenRefusal, Saved};
use self::saved_history::HistoryDropped;
use self::session::{BackupLacks, DraftSession, Held, Reserved};
use self::source::{InvoiceSource, Source};
use self::text::PageText;
use self::view::{
    DraftOutcome, DraftPage, DraftRefusal, EditOutcome, EditRefusal, InvoiceDraft, MovedView,
    OpenVersion, SaveFailure, SaveOutcome,
};
use crate::checking::document::{Document, load};
use crate::checking::embedded::{self, Embedded};
use crate::documents::DocumentId;
use crate::file;

/// Reads the PDF or draft file at the given path and holds its draft beside
/// the others, under an identifier of its own. Without a path, the dialog
/// returned something that is no file in the file system, and it is refused
/// as unreadable.
///
/// | File                                         | Answer                         |
/// |----------------------------------------------|--------------------------------|
/// | read, a draft made                           | drafted, held beside the others |
/// | refused, or no path                          | refused; the drafts held stay  |
/// | one a draft was opened from or saved to      | open: names that draft; the    |
/// |                                              | file is not read again         |
/// | the same file read by another request at     | open: the one held first; the  |
/// | the same time                                | later reading is let go        |
#[must_use]
pub fn draft_file(session: &DraftSession, path: Option<&Path>) -> DraftOutcome {
    draft_file_as(session, path, false)
}

/// Reads a file as [`draft_file`] does, opened read-only where `read_only`
/// says so: another window holds the draft file, and the draft is never
/// saved over it.
#[must_use]
pub fn draft_file_as(session: &DraftSession, path: Option<&Path>, read_only: bool) -> DraftOutcome {
    let Some(path) = path else {
        return DraftOutcome::Refused {
            refusal: DraftRefusal::Unreadable,
        };
    };
    if let Some(open) = session.open_at(path, DraftSource::Pages) {
        return DraftOutcome::Open {
            id: open.number(),
            version: OpenVersion::Same,
        };
    }
    let id = DocumentId::next();
    match drafted(path) {
        Ok(held) => held_as(session, id, Held { read_only, ..held }, Some(path)),
        Err(refusal) => DraftOutcome::Refused { refusal },
    }
}

/// The most values an e-invoice a draft is made from may state. The whole draft
/// is judged anew after each change, which takes about a second for so many;
/// one of more is only checked.
pub const MOST_VALUES: usize = 20_000;

/// Whether an e-invoice states so few values that a draft is made from it. Told
/// from the XML alone, before anything is read of it.
///
/// | E-invoice                                   | Few enough |
/// |---------------------------------------------|------------|
/// | of [`MOST_VALUES`] values, or fewer         | yes        |
/// | of more                                     | no         |
/// | of a few, one of them a large attached file | yes        |
#[must_use]
pub fn can_be_drafted(document: &Document) -> bool {
    few_enough(&document.text)
}

fn few_enough(xml: &str) -> bool {
    count_values(xml) <= MOST_VALUES
}

/// Makes a draft from an e-invoice read for a check, the file at `path` or
/// the one embedded in it, and holds it beside the others. The file is not
/// read again: the draft is made from what was checked.
///
/// | E-invoice                                     | Answer                         |
/// |-----------------------------------------------|--------------------------------|
/// | read                                          | drafted, written for the       |
/// |                                               | profile a check starts with    |
/// | one a draft was made from already             | open: names that draft         |
/// | the same, but of another version of the file  | the same, telling which of the |
/// |                                               | two is earlier ([`version_of`]) |
/// | embedded in a PDF whose pages cannot be read, | drafted: the pages are only    |
/// | or which is a scan                            | shown beside it, where they    |
/// |                                               | can be                         |
/// | with more values than a draft is made of      | refused: too large; nothing is |
/// | ([`can_be_drafted`])                          | read of it                     |
/// | with more once read: attributes that are      | refused: too large             |
/// | values of their own                           |                                |
/// | with texts longer than a draft is saved with  | refused: too large             |
/// | not read, though it was checked               | refused: internal              |
#[must_use]
pub fn draft_invoice(session: &DraftSession, path: &Path, document: &Document) -> DraftOutcome {
    if let Some(open) = session.open_at(path, DraftSource::Invoice) {
        let held = session.held(open);
        let version = held
            .as_ref()
            .and_then(|held| held.source.invoice())
            .map_or(OpenVersion::Same, |made_of| {
                version_of(made_of, document, || load(path).ok())
            });
        return DraftOutcome::Open {
            id: open.number(),
            version,
        };
    }
    let id = DocumentId::next();
    match made_of(path, document) {
        Ok(held) => held_as(session, id, held, Some(path)),
        Err(refusal) => DraftOutcome::Refused { refusal },
    }
}

/// How the draft made of one version of an e-invoice stands to another asked for:
/// which of the two is the file as it is now, which is read only where they
/// differ. The pages of the PDF count as well, as they are shown beside it.
///
/// | The file holds                     | Told                 |
/// |------------------------------------|----------------------|
/// | not looked at: the two are one     | the same             |
/// | what was asked for                 | the draft is earlier |
/// | what the draft was made of         | the check is earlier |
/// | neither, or it cannot be read      | they differ          |
fn version_of(
    made_of: &InvoiceSource,
    asked: &Document,
    now: impl FnOnce() -> Option<Document>,
) -> OpenVersion {
    let draft_is = |document: &Document| {
        made_of.text == document.text
            && made_of.marked == document.marked
            && made_of.pdf == document.pdf
    };
    if draft_is(asked) {
        return OpenVersion::Same;
    }
    match now() {
        Some(now) if now == *asked => OpenVersion::DraftEarlier,
        Some(now) if draft_is(&now) => OpenVersion::CheckEarlier,
        _ => OpenVersion::Differs,
    }
}

/// Makes a draft from the e-invoice embedded in the PDF at `path`, as
/// [`draft_invoice`] makes it. A PDF that changed since it was asked about, so
/// that no e-invoice is read of it any more, is refused as unreadable.
#[must_use]
pub fn draft_embedded(session: &DraftSession, path: &Path) -> DraftOutcome {
    match load(path) {
        Ok(document) => draft_invoice(session, path, &document),
        Err(_) => DraftOutcome::Refused {
            refusal: DraftRefusal::Unreadable,
        },
    }
}

/// Where the e-invoice a draft was made from states a value read at a place, as
/// the findings of a check name one. The value is told by its order among those
/// set aside there, or among those that stand where none are: a text typed
/// meanwhile sets them aside in that order.
///
/// | The place, the value                       | Told                         |
/// |--------------------------------------------|------------------------------|
/// | a value as it was read                     | where it is stated           |
/// | one the user changed or removed            | where what was read is       |
/// | of a line that moved up                    | by its identifier, the same  |
/// | of a line gone since, or never there       | nothing                      |
/// | a value behind the last one                | nothing                      |
/// | typed by the user, or read from a page     | nothing                      |
#[must_use]
pub fn stated_place(held: &Held, place: &NamedPlace, value: usize) -> Option<String> {
    let path = place.path();
    let numbering = numbering::counted(held);
    if !numbering.counts_path(&path) || numbering.is_gone(&path) {
        return None;
    }
    let slot = edit::Slot {
        term: place.term,
        within: numbering.within_of(&path),
    };
    let read = if let Some(read) = held.read.get(&slot) {
        read.get(value)
    } else {
        let standing = held.draft.entries.iter();
        standing.filter(|entry| slot.holds(entry)).nth(value)
    };
    read?.stated_at.as_deref().map(str::to_owned)
}

/// The draft of an e-invoice, as [`draft_invoice`] holds it.
fn made_of(path: &Path, document: &Document) -> Result<Held, DraftRefusal> {
    if !can_be_drafted(document) {
        return Err(DraftRefusal::InvoiceTooLarge);
    }
    let read = guarded(|| read_invoice(&document.text, Origin::Invoice))?
        .map_err(|_| DraftRefusal::Internal)?;
    // An attribute may be a value of its own, such as a unit, which the count
    // of the texts leaves out.
    if read.draft.entries.len() > MOST_VALUES {
        return Err(DraftRefusal::InvoiceTooLarge);
    }
    let profile = Profile::suggested_for(read.specification.as_deref());
    let source = Source::Invoice(Arc::new(InvoiceSource::new(
        Arc::clone(&document.text),
        document.marked,
        document.pdf.clone(),
        read.specification,
        read.untaken,
    )));
    let (mut held, layouts) =
        beside_its_pages(path, document.file_name.clone(), source, read.draft);
    held.page_differences = Arc::new(differing(&layouts, &held.draft));
    held.profile = profile;
    let held = held.with_nothing_unsaved();
    if saved::can_be_saved(&saved_of(&held, false)) {
        Ok(held)
    } else {
        Err(DraftRefusal::InvoiceTooLarge)
    }
}

/// A draft made from an e-invoice, with the pages of the PDF it was embedded
/// in, where there is one and its pages can be read: they are only shown, and
/// the draft stands without them. How the text of these pages is laid out is
/// given as well, nothing where there are none.
fn beside_its_pages(
    path: &Path,
    file_name: String,
    source: Source,
    draft: Draft,
) -> (Held, Vec<PageLayout>) {
    let shown = source.pdf().and_then(|pdf| {
        let document = document::shown(file_name.clone(), Arc::clone(pdf)).ok()?;
        let layouts = layouts_of(&document).ok()?;
        Some((document, layouts))
    });
    let Some((document, layouts)) = shown else {
        let held = Held::made_from(file_name, source, Vec::new(), draft);
        return (held, Vec::new());
    };
    let held = Held::made_from(file_name, source, pages_of(&document, &layouts), draft)
        .with_text(layouts.iter().map(PageText::of).collect());
    (with_drawn_pages(held, path, document.bytes), layouts)
}

/// Where the pages show another value than the e-invoice embedded beside them
/// stated, `stated` being its draft as it was read. A failure of the reading
/// leaves the draft without the comparison.
///
/// | The pages                      | Given                            |
/// |--------------------------------|----------------------------------|
/// | read                           | as [`compare`] tells             |
/// | none, or a scan without text   | nothing                          |
/// | their reading stops the thread | nothing                          |
fn differing(layouts: &[PageLayout], stated: &Draft) -> Vec<PageDifference> {
    if layouts.is_empty() {
        return Vec::new();
    }
    guarded(|| compare(layouts, &extract(layouts), stated)).unwrap_or_default()
}

/// The same for a draft opened from its file, which the user may have
/// changed: the e-invoice kept with it is read again for what it stated.
fn differing_from_source(layouts: &[PageLayout], source: &Source) -> Vec<PageDifference> {
    let Some(invoice) = source.invoice().filter(|_| !layouts.is_empty()) else {
        return Vec::new();
    };
    match guarded(|| read_invoice(&invoice.text, Origin::Invoice)) {
        Ok(Ok(read)) => differing(layouts, &read.draft),
        Ok(Err(_)) | Err(_) => Vec::new(),
    }
}

/// The draft with the file its pages are drawn from, where they can be.
fn with_drawn_pages(held: Held, path: &Path, pdf: Arc<Vec<u8>>) -> Held {
    match Original::of(path.to_path_buf(), pdf) {
        Some(original) => held.with_original(original),
        None => held,
    }
}

/// How the text of each page is laid out.
fn layouts_of(document: &PdfDocument) -> Result<Vec<PageLayout>, DraftRefusal> {
    guarded(|| document.pages.iter().map(PageLayout::of).collect())
}

/// The pages as the interface shows them.
fn pages_of(document: &PdfDocument, layouts: &[PageLayout]) -> Vec<DraftPage> {
    document
        .pages
        .iter()
        .zip(layouts)
        .map(|(page, layout)| DraftPage::of(page, layout))
        .collect()
}

/// Holds a draft read under `id` and describes it; names the draft held for
/// the same file instead, if there is one.
fn held_as(
    session: &DraftSession,
    id: DocumentId,
    held: Held,
    opened_from: Option<&Path>,
) -> DraftOutcome {
    let draft = Box::new(described(id, &held));
    match session.hold(id, held, opened_from) {
        Ok(()) => DraftOutcome::Drafted { draft },
        Err((open, _)) => DraftOutcome::Open {
            id: open.number(),
            version: OpenVersion::Same,
        },
    }
}

/// Makes a change at a place of the draft named, if that draft is held, and
/// describes the whole draft afterwards.
///
/// A draft that is not held, as one whose tab was closed, is answered as
/// closed.
#[must_use]
pub fn change_value(
    session: &DraftSession,
    id: DocumentId,
    place: &NamedPlace,
    change: Change,
) -> EditOutcome {
    step(
        session,
        id,
        Input::Change {
            place: place.clone(),
            change,
        },
    )
}

/// Adds places to the draft named together, if that draft is held: those a
/// group begins with are one change, undone as one.
#[must_use]
pub fn add_places(session: &DraftSession, id: DocumentId, places: &[NamedPlace]) -> EditOutcome {
    step(session, id, Input::Add(places.to_vec()))
}

/// Takes the last action on the history of the draft named back, if that
/// draft is held, and describes the whole draft afterwards: where the action
/// was a change, with that change, so that the interface leads to it. Where
/// there is nothing to take back, the draft is described as it is.
#[must_use]
pub fn back_change(session: &DraftSession, id: DocumentId) -> EditOutcome {
    went(session, id, history::back)
}

/// Does the last action taken back again, as [`back_change`] takes it back.
#[must_use]
pub fn on_change(session: &DraftSession, id: DocumentId) -> EditOutcome {
    went(session, id, history::on)
}

/// Moves the marker of the history of the draft named, if that draft is
/// held, and describes the whole draft afterwards; `moving` while it is
/// dragged or played, so that the movement is taken back as one action.
#[must_use]
pub fn seek_history(
    session: &DraftSession,
    id: DocumentId,
    slot: usize,
    moving: bool,
) -> EditOutcome {
    let changed = session.change(id, |held| {
        history::seek(held, slot, moving);
        held.clone()
    });
    changed.map_or(EditOutcome::Closed, |held| EditOutcome::Changed {
        draft: Box::new(described(id, &held)),
        moved: None,
        cleared: false,
    })
}

/// Edits the history of the draft named as `edit` does it, and describes the
/// whole draft afterwards.
fn edited_history(
    session: &DraftSession,
    id: DocumentId,
    edit: impl FnOnce(&mut Held),
) -> EditOutcome {
    let changed = session.change(id, |held| {
        edit(held);
        held.clone()
    });
    changed.map_or(EditOutcome::Closed, |held| EditOutcome::Changed {
        draft: Box::new(described(id, &held)),
        moved: None,
        cleared: false,
    })
}

/// Suppresses the steps named of the history of a draft, or takes the
/// suppression back: one action.
#[must_use]
pub fn suppress_history(
    session: &DraftSession,
    id: DocumentId,
    steps: &[history::StepId],
    suppressed: bool,
) -> EditOutcome {
    edited_history(session, id, |held| {
        history::suppress(held, steps, suppressed);
    })
}

/// Takes one step of the history of a draft back alone, with those that rest
/// on it, or makes one taken back so again, without any other: one action.
#[must_use]
pub fn take_alone_in_history(
    session: &DraftSession,
    id: DocumentId,
    step: history::StepId,
    back: bool,
) -> EditOutcome {
    edited_history(session, id, |held| history::take_alone(held, step, back))
}

/// Applies a step of the history of a draft, unsuppressed and before the
/// marker, without unsuppressing any other: one action.
#[must_use]
pub fn apply_in_history(
    session: &DraftSession,
    id: DocumentId,
    step: history::StepId,
) -> EditOutcome {
    edited_history(session, id, |held| history::apply(held, step))
}

/// Deletes the steps named of the history of a draft: one action.
#[must_use]
pub fn delete_history(
    session: &DraftSession,
    id: DocumentId,
    steps: &[history::StepId],
) -> EditOutcome {
    edited_history(session, id, |held| history::delete(held, steps))
}

/// Deletes every step of the history of a draft and leaves its values as they
/// are: one action.
#[must_use]
pub fn clear_history(session: &DraftSession, id: DocumentId) -> EditOutcome {
    let mut outcome = edited_history(session, id, history::clear);
    if let EditOutcome::Changed { cleared, .. } = &mut outcome {
        *cleared = true;
    }
    outcome
}

/// The steps of the history of a draft that rest on those named and would go
/// with them; none where the draft is not held.
#[must_use]
pub fn history_dependents(
    session: &DraftSession,
    id: DocumentId,
    steps: &[history::StepId],
) -> Vec<history::StepId> {
    session
        .change(id, |held| history::dependents(held, steps))
        .unwrap_or_default()
}

/// Puts a step of the history of a draft at another place: one action.
#[must_use]
pub fn reorder_history(
    session: &DraftSession,
    id: DocumentId,
    step: history::StepId,
    slot: usize,
    before: bool,
    into: Option<folders::FolderId>,
) -> EditOutcome {
    edited_history(session, id, |held| {
        history::reorder(held, step, slot, before, into);
    })
}

/// Names a step of the history of a draft, or takes its name away where it is
/// empty: one action.
#[must_use]
pub fn rename_in_history(
    session: &DraftSession,
    id: DocumentId,
    step: history::StepId,
    name: &str,
) -> EditOutcome {
    edited_history(session, id, |held| history::rename(held, step, name))
}

/// Puts steps of the history of a draft into a new folder of the name given:
/// one action. Steps that cannot be put into one stay as they are; the
/// interface asks for none of these.
#[must_use]
pub fn group_history(
    session: &DraftSession,
    id: DocumentId,
    steps: &[history::StepId],
    name: &str,
) -> EditOutcome {
    edited_history(session, id, |held| {
        let _refused = history::group(held, steps, name);
    })
}

/// Names a folder of the history of a draft: one action.
#[must_use]
pub fn rename_folder(
    session: &DraftSession,
    id: DocumentId,
    folder: folders::FolderId,
    name: &str,
) -> EditOutcome {
    edited_history(session, id, |held| {
        history::rename_folder(held, folder, name);
    })
}

/// Takes a folder of the history of a draft away and leaves its steps: one
/// action.
#[must_use]
pub fn ungroup_history(
    session: &DraftSession,
    id: DocumentId,
    folder: folders::FolderId,
) -> EditOutcome {
    edited_history(session, id, |held| history::ungroup(held, folder))
}

/// Begins to revise a step of the history of a draft, or ends it where none
/// is named: the marker stands behind the step while its field is edited.
#[must_use]
pub fn revise_history(
    session: &DraftSession,
    id: DocumentId,
    step: Option<history::StepId>,
) -> EditOutcome {
    edited_history(session, id, |held| match step {
        Some(step) => history::revise(held, step),
        None => history::revised(held),
    })
}

/// Goes one way through the actions on the history of the draft named.
fn went(
    session: &DraftSession,
    id: DocumentId,
    go: impl FnOnce(&mut Held) -> Option<Action>,
) -> EditOutcome {
    let changed = session.change(id, |held| {
        let action = go(held);
        (action, held.clone())
    });
    changed.map_or(EditOutcome::Closed, |(action, held)| EditOutcome::Changed {
        draft: Box::new(described(id, &held)),
        cleared: matches!(action, Some(Action::Cleared)),
        moved: match action {
            Some(Action::Changed(step)) => Some(Box::new(MovedView::of(
                &step,
                &held.history,
                &held.numbering,
            ))),
            _ => None,
        },
    })
}

/// Makes a change of the draft named, if that draft is held, as one step of
/// its history, and describes the whole draft afterwards.
fn step(session: &DraftSession, id: DocumentId, input: Input) -> EditOutcome {
    let changed = session.change(id, |held| {
        history::record(held, input).map(|()| held.clone())
    });
    answered(id, changed)
}

/// Discards a group of the draft named whole, if that draft is held, and
/// describes the whole draft afterwards. The answers are those of a change
/// at a place.
#[must_use]
pub fn discard_group(session: &DraftSession, id: DocumentId, group: &NamedGroup) -> EditOutcome {
    step(session, id, Input::Discard(group.clone()))
}

/// What a change of the draft answers: the draft as it is now, why the change
/// was refused, or that the draft is not held any more.
fn answered(id: DocumentId, changed: Option<Result<Held, EditError>>) -> EditOutcome {
    match changed {
        Some(Ok(held)) => EditOutcome::Changed {
            draft: Box::new(described(id, &held)),
            moved: None,
            cleared: false,
        },
        Some(Err(error)) => EditOutcome::Refused {
            refusal: error.into(),
        },
        None => EditOutcome::Closed,
    }
}

/// Writes the draft named for a profile, if that draft is held, and
/// describes the whole draft afterwards. The same profile again changes
/// nothing and is not counted.
#[must_use]
pub fn change_profile(session: &DraftSession, id: DocumentId, profile: Profile) -> EditOutcome {
    step(session, id, Input::Profile(profile))
}

/// Checks the draft named against the tax law chosen, if that draft is held,
/// and describes the whole draft afterwards. The same choice again changes
/// nothing and is not counted.
///
/// | Choice                                   | Answer                     |
/// |------------------------------------------|----------------------------|
/// | one that can be chosen, the draft held   | changed: the draft as now  |
/// | refused: a country whose law is not held, or no code of a country | refused for that reason; nothing changed |
/// | anything, the draft not held             | closed                     |
#[must_use]
pub fn change_tax_law(
    session: &DraftSession,
    id: DocumentId,
    tax_law: Result<TaxLawChoice, EditRefusal>,
) -> EditOutcome {
    let tax_law = match tax_law {
        Ok(tax_law) => tax_law,
        Err(refusal) => {
            return if session.standing(id).is_some() {
                EditOutcome::Refused { refusal }
            } else {
                EditOutcome::Closed
            };
        }
    };
    step(session, id, Input::TaxLaw(tax_law))
}

/// The whole draft as the interface shows it, with what the conversion makes
/// of it. It is given a copy of the draft held: the conversion runs outside
/// the lock of the session.
fn described(id: DocumentId, held: &Held) -> InvoiceDraft {
    InvoiceDraft::of(id, held, &conversion::judge(held))
}

/// Runs the reading of a page that is done by code which answers for no
/// failure of its own: where it stops the thread, the file is refused for a
/// reason that lies in the program, as every other refusal is.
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
/// | a draft file, a part of it too large    | refused: part too large        |
/// | anything else, or too large             | refused, as a PDF would be     |
fn drafted(path: &Path) -> Result<Held, DraftRefusal> {
    let largest = document::largest_bytes();
    let read = file::read_as(path, |head| {
        if saved::looks_like(head) {
            saved::largest_file(largest)
        } else {
            largest
        }
    })?;
    if saved::looks_like(&read.bytes) {
        return reopened(path, &read.bytes);
    }
    // What stands in the way of reading it is named by the reading below.
    let embedded = match embedded::find(&read.bytes) {
        Ok(Embedded::Unfit(note)) => Some(note),
        Ok(Embedded::Nothing | Embedded::Invoice(_)) | Err(_) => None,
    };
    let document = document::of_bytes(read.file_name, read.bytes)?;
    let layouts = layouts_of(&document)?;
    let draft = guarded(|| extract(&layouts))?;
    let pages = pages_of(&document, &layouts);
    let mut read = Held::read_from(
        document.file_name,
        Arc::clone(&document.bytes),
        pages,
        draft,
    )
    .with_text(layouts.iter().map(PageText::of).collect());
    read.embedded = embedded;
    Ok(with_drawn_pages(read, path, document.bytes))
}

/// Whether the file at `path` is one a draft is made of, a PDF or a draft
/// file, by what it begins with. One that cannot be read is not.
#[must_use]
pub fn is_drafted(path: &Path) -> bool {
    let mut head = Vec::new();
    // A device or a pipe may never answer: only a file is opened.
    let read = path.is_file()
        && File::open(path)
            .and_then(|file| file.take(HEAD_BYTES as u64).read_to_end(&mut head))
            .is_ok();
    read && (embedded::is_pdf(&head) || saved::looks_like(&head))
}

/// Why no draft can be made of the e-invoice embedded in a PDF, and why none of
/// the printed text of that PDF; none each where one can.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ways {
    /// Of the e-invoice.
    pub invoice_refused: Option<DraftRefusal>,
    /// Of the printed text.
    pub pages_refused: Option<DraftRefusal>,
}

/// Which drafts can be made of the PDF at `path` an e-invoice is embedded in,
/// which is asked about before one is; none where nothing is to be asked.
///
/// | File                                              | Answer               |
/// |---------------------------------------------------|----------------------|
/// | a PDF with one e-invoice that can be checked, its | both                 |
/// | pages showing text                                |                      |
/// | the same, a scan, or its text beyond the limits   | of the e-invoice     |
/// |                                                   | alone, saying why    |
/// | the same, the e-invoice of more values than a     | of the pages alone,  |
/// | draft is made of ([`can_be_drafted`])             | saying why           |
/// | a PDF with none, or with one that is not checked  | none: drafted, with  |
/// |                                                   | a note where there   |
/// |                                                   | is one               |
/// | a draft file, anything else, or not readable      | none: opened, or     |
/// |                                                   | refused, as ever     |
#[must_use]
pub fn beside_an_invoice(path: &Path) -> Option<Ways> {
    let read = file::read(path, document::largest_bytes()).ok()?;
    if !embedded::is_pdf(&read.bytes) {
        return None;
    }
    match embedded::find(&read.bytes) {
        Ok(Embedded::Invoice(xml)) => Some(Ways {
            invoice_refused: (!few_enough(&xml)).then_some(DraftRefusal::InvoiceTooLarge),
            pages_refused: document::of_bytes(read.file_name, read.bytes).err(),
        }),
        _ => None,
    }
}

/// The draft a draft file holds, held as it was saved: nothing of it is read
/// anew from what it was made from. Of a PDF the pages alone are read, to show
/// and draw them; those beside an e-invoice may be a scan, or not be read.
fn reopened(path: &Path, bytes: &[u8]) -> Result<Held, DraftRefusal> {
    let saved = saved::read(bytes, document::largest_bytes()).map_err(|refusal| match refusal {
        OpenRefusal::NotADraft => DraftRefusal::NotAPdf,
        OpenRefusal::Newer { format } => DraftRefusal::NewerDraftFile { format },
        OpenRefusal::Damaged => DraftRefusal::DamagedDraftFile,
        OpenRefusal::TooLarge { limit_bytes } => DraftRefusal::PartTooLarge { limit_bytes },
    })?;
    let Saved {
        file_name,
        source,
        draft,
        read,
        added,
        profile,
        tax_law,
        tax_law_unread,
        law_kept,
        history,
        history_dropped,
    } = saved;
    let mut held = match source {
        Source::Pages(pdf) => {
            let document = document::with_text(document::shown(file_name, pdf)?)?;
            let layouts = layouts_of(&document)?;
            let pages = pages_of(&document, &layouts);
            let held = Held::read_from(
                document.file_name,
                Arc::clone(&document.bytes),
                pages,
                draft,
            )
            .with_text(layouts.iter().map(PageText::of).collect());
            with_drawn_pages(held, path, document.bytes)
        }
        Source::Invoice(_) => {
            let (mut held, layouts) = beside_its_pages(path, file_name, source, draft);
            held.page_differences = Arc::new(differing_from_source(&layouts, &held.source));
            held
        }
    };
    let pages = held.pages.len();
    // The values of an e-invoice stand on no page.
    let on_a_page = |entry: &doc2einvoice_model::Entry| {
        entry.location.is_none_or(|location| location.page < pages)
    };
    if !held
        .draft
        .entries
        .iter()
        .chain(read.values().flatten())
        .all(on_a_page)
    {
        return Err(DraftRefusal::DamagedDraftFile);
    }
    held.read = read;
    held.added = added;
    held.profile = profile;
    held.tax_law = tax_law;
    held.tax_law_unread = tax_law_unread;
    held.law_kept = law_kept;
    held.keep_law();
    // A history whose base names a page the PDF has not is damaged as a
    // draft would be.
    let history_dropped = match history.kept() {
        Some(kept)
            if !kept
                .base
                .draft
                .entries
                .iter()
                .chain(kept.base.read.values().flatten())
                .all(on_a_page) =>
        {
            Some(HistoryDropped::Damaged)
        }
        Some(_) => taken_up(&mut held, history).err(),
        None => history_dropped,
    };
    held.history_unread = history_dropped;
    held.saved_as = Some(path.to_path_buf());
    held.saved_stamp = file::stamp_holding(path, bytes);
    Ok(held.with_nothing_unsaved())
}

/// Takes up the history a draft file kept, for the draft held as the file
/// saved it: the history is made again, and kept only where it ends where
/// the values saved stand. Those always win: a later program may make a step
/// otherwise, and no value saved is ever changed by it.
///
/// | Made again, at the marker                 | The draft                    |
/// |-------------------------------------------|------------------------------|
/// | as the values saved, the same country     | with its history             |
/// | whose law was found last                  |                              |
/// | with other values, or another country     | as saved, without a history: |
/// |                                           | it differs                   |
fn taken_up(held: &mut Held, history: History) -> Result<(), HistoryDropped> {
    let saved = Content::of(held);
    let as_saved = held.clone();
    history::take_up(held, history);
    if Content::of(held).same_as(&saved) && held.law_kept == as_saved.law_kept {
        let mut as_saved = as_saved;
        history::share_places(held, &mut as_saved);
        // The values stand in the order the file saved them, not in the one
        // making the steps again left them in.
        held.draft = as_saved.draft;
        held.read = as_saved.read;
        Ok(())
    } else {
        *held = as_saved;
        Err(HistoryDropped::Differs)
    }
}

/// Saves the draft named to the draft file at `path`, written whole, and
/// describes it as it is now.
///
/// | Draft                                  | Result                        |
/// |----------------------------------------|-------------------------------|
/// | held, the file written                 | saved: nothing unsaved, the   |
/// |                                        | file noted as where it is     |
/// |                                        | saved                         |
/// | a step of it being revised             | saved as it stands once the   |
/// |                                        | revising is left; the draft   |
/// |                                        | held leaves it once the file  |
/// |                                        | is written                    |
/// | its history too large for the file     | saved without it, which is    |
/// |                                        | noted; nothing unsaved        |
/// | its history not to be saved            | saved without it; the draft   |
/// | (`with_history`)                       | held keeps it, nothing unsaved |
/// | changed while it was written           | saved as it was when asked;   |
/// |                                        | the change stays unsaved      |
/// | not held any more                      | closed; nothing written       |
/// | closed while it was written            | closed; the file is written   |
/// |                                        | whole, as it was when asked   |
/// | the file is that of another draft held | failed: open elsewhere;       |
/// | (opened from, saved to, or being saved | nothing written, so that no   |
/// | to just now)                           | two tabs hold one file        |
/// | two drafts saved to one new file at    | the first that reserves it    |
/// | once                                   | saved, the other failed: open |
/// |                                        | elsewhere                     |
/// | its pages not drawable                 | saved all the same: the PDF   |
/// |                                        | is kept apart from the pages  |
/// | the file not written                   | failed: unwritable; the file  |
/// |                                        | before is as it was, and a    |
/// |                                        | step being revised still is   |
#[must_use]
pub fn save_draft(
    session: &DraftSession,
    id: DocumentId,
    path: &Path,
    with_history: bool,
) -> SaveOutcome {
    if session.held(id).is_none() {
        return SaveOutcome::Closed;
    }
    match session.reserve(id, path) {
        Reserved::Yes => {}
        Reserved::Taken(_) => {
            return SaveOutcome::Failed {
                reason: SaveFailure::OpenElsewhere,
            };
        }
        Reserved::Closed => return SaveOutcome::Closed,
    }
    let Some(asked) = session.held(id) else {
        session.release(id);
        return SaveOutcome::Closed;
    };
    let copy = as_left(&asked);
    let written = saved::write_told(&saved_of(&copy, with_history))
        .and_then(|written| file::write_whole(path, &written.bytes).map(|()| written));
    let written = match written {
        Ok(written) => written,
        Err(error) => {
            session.release(id);
            return SaveOutcome::Failed {
                reason: if error.kind() == ErrorKind::FileTooLarge {
                    SaveFailure::TooLarge
                } else {
                    SaveFailure::Unwritable
                },
            };
        }
    };
    let stamp = file::stamp_holding(path, &written.bytes);
    if session.saved_to(id, path, &copy, stamp).is_none() {
        return SaveOutcome::Closed;
    }
    let step = asked.history.step_revised();
    let Some(now) = after_writing(session, id, step, written.history_left_out) else {
        return SaveOutcome::Closed;
    };
    SaveOutcome::Saved {
        draft: Box::new(described(id, &now)),
    }
}

/// The draft as it stands once the revising of a step is left: what is saved
/// of it, as a step being revised moves the marker for the view alone. It
/// keeps the revision of the draft held, so that saving never notes the
/// revision of a change made meanwhile as the one saved.
fn as_left(held: &Held) -> Held {
    let mut left = held.clone();
    history::revised(&mut left);
    left.revision = held.revision;
    left
}

/// Brings the draft held in line with the file just written of it: leaves the
/// revising of `step`, the one revised when saving was asked for, and notes
/// whether the history was left out of the file. Answers the draft as it is
/// then; nothing if it is not held any more.
///
/// | Revised when asked | Meanwhile             | Revised after | Unsaved      |
/// |--------------------|-----------------------|---------------|--------------|
/// | nothing            | nothing               | nothing       | no           |
/// | nothing            | a value changed       | nothing       | yes          |
/// | nothing            | a step taken up       | that step     | no           |
/// | a step             | nothing               | nothing       | no           |
/// | a step             | its field changed     | nothing       | yes          |
/// | a step             | the revising left     | nothing       | no           |
/// | a step             | another step taken up | the other     | no           |
/// | a step             | left and taken up     | nothing       | no           |
/// |                    | again                 |               |              |
///
/// Each of them stands the same whether the history was left out or not.
fn after_writing(
    session: &DraftSession,
    id: DocumentId,
    step: Option<StepId>,
    history_left_out: bool,
) -> Option<Held> {
    session.change(id, |held| {
        if step.is_some() && held.history.step_revised() == step {
            history::revised(held);
        }
        held.history_unread = None;
        held.history_left_out = history_left_out;
        held.backup_lacks = BackupLacks::Nothing;
        held.clone()
    })
}

/// What a draft file of a draft held holds, with its history or without.
#[must_use]
pub fn saved_of(held: &Held, with_history: bool) -> Saved {
    let left;
    let held = if held.history.is_revising() {
        left = as_left(held);
        &left
    } else {
        held
    };
    Saved {
        file_name: held.file_name.clone(),
        source: held.source.clone(),
        draft: held.draft.clone(),
        read: held.read.clone(),
        added: held.added.clone(),
        profile: held.profile,
        tax_law: held.tax_law,
        tax_law_unread: held.tax_law_unread.clone(),
        law_kept: held.law_kept.clone(),
        history: if with_history {
            held.history.clone()
        } else {
            History::default()
        },
        history_dropped: held.history_unread,
    }
}

/// Takes up the draft a backup holds: as it was backed up, saved to the
/// draft file it was saved to before, if any, and with changes that are not
/// saved, since the backup holds what was not. It is held beside the drafts
/// open, as opened from no file of the user: the backup is no file the user
/// chose.
///
/// | Draft file it was saved to          | Taken up                               |
/// |-------------------------------------|----------------------------------------|
/// | none                                | without one                            |
/// | one no draft held stands for        | to be saved there                      |
/// | one another draft held stands for   | without one: two tabs never hold one   |
/// |                                     | file, and the work backed up is shown  |
/// |                                     | all the same; saving asks for a file   |
/// | one it was opened read-only from    | read-only again: saving asks for a     |
/// |                                     | file, never writes over that one       |
///
/// Why the history of that draft file was not taken up (`history_unread`) is
/// told again while the draft stands for it.
#[must_use]
pub fn recover_file(
    session: &DraftSession,
    backup: &Path,
    saved_as: Option<PathBuf>,
    read_only: bool,
    history_unread: Option<HistoryDropped>,
) -> DraftOutcome {
    let id = DocumentId::next();
    let mut held = match drafted(backup) {
        Ok(held) => held,
        Err(refusal) => return DraftOutcome::Refused { refusal },
    };
    held.history_unread = history_unread
        .filter(|_| saved_as.is_some())
        .or(held.history_unread);
    held.saved_as = saved_as;
    held.read_only = read_only;
    // What the draft file holds is not known here: nothing the draft is
    // changed back to is saved.
    held.saved_content = None;
    held.saved_steps = None;
    held.count_change();
    let draft = Box::new(described(id, &held));
    match session.hold(id, held, None) {
        Ok(()) => DraftOutcome::Drafted { draft },
        Err((_, mut taken)) => {
            taken.saved_as = None;
            taken.history_unread = None;
            held_as(session, id, *taken, None)
        }
    }
}

// The files of the tests are written by the module that writes those the
// reader is tested with: what a small PDF looks like is said once.
#[cfg(test)]
#[path = "../../../crates/doc2einvoice-pdf/tests/support/mod.rs"]
mod written_pdfs;

/// The PDF files the tests of this module read.
#[cfg(test)]
pub(crate) mod test_files {
    pub use super::written_pdfs::text_at as text_line_at;
    use super::written_pdfs::text_at;
    pub use super::written_pdfs::{embedding, packed_stream, pdf_embedding_beside, pdf_of};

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
    use std::iter;
    use std::path::{Path, PathBuf};

    use doc2einvoice_model::{DraftSource, Origin, bg, bt};
    use doc2einvoice_validation::Profile;
    use tempfile::TempDir;

    use crate::checking::embedded::EmbeddedNote;
    use crate::checking::embedded::testing::{
        EN16931, EXTENDED, MINIMUM, cii, pdf_showing, pdf_with,
    };
    use crate::checking::outcome::PartialProfileKind;

    use super::edit::{Change, NamedPlace, VALUE_LIMIT};
    use super::history::{Input, StepId, record};
    use super::legal::TaxLawChoice;
    use super::numbering::Named;
    use super::saved::LARGEST_DRAFT_BYTES;
    use super::session::{BackupLacks, DraftSession, Reserved};
    use super::test_files::{PAGE_WITHOUT_TEXT, invoice_page, pdf_of, text_line_at};
    use super::view::OpenVersion;
    use super::view::{
        DraftOutcome, DraftPage, DraftRefusal, EditOutcome, EditRefusal, HistoryNote, InvoiceDraft,
        PageNotes, PdfKind, SaveFailure, SaveOutcome, StepKind,
    };
    use super::{
        add_places, back_change, change_profile, change_tax_law, change_value, draft_file, guarded,
        on_change, recover_file,
    };
    use crate::checking::outcome::ProfileKind;
    use crate::documents::DocumentId;

    /// Saves a draft with its history.
    fn save_draft(session: &DraftSession, id: DocumentId, path: &Path) -> SaveOutcome {
        super::save_draft(session, id, path, true)
    }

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

    /// A PDF named `name` whose page names the invoice number `number`.
    fn invoice(directory: &TempDir, name: &str, number: &str) -> io::Result<PathBuf> {
        written(directory, name, &pdf_of(&[&invoice_page(number)]))
    }

    /// The invoice numbers the draft named holds, with the file they are from.
    fn held_numbers(session: &DraftSession, id: DocumentId) -> Option<(String, Vec<String>)> {
        let held = session.held(id)?;
        Some((
            held.file_name,
            held.draft
                .values_of(bt::INVOICE_NUMBER)
                .map(|entry| entry.text.clone())
                .collect(),
        ))
    }

    /// The identifier of the draft read from the file at the path.
    fn drafted_id(session: &DraftSession, path: &Path) -> DocumentId {
        let DraftOutcome::Drafted { draft } = draft_file(session, Some(path)) else {
            unreachable!("the file is a PDF with text")
        };
        DocumentId::from_number(draft.id)
    }

    /// The revision a change answers with, if it was made.
    fn revision_of(outcome: &EditOutcome) -> Option<u64> {
        match outcome {
            EditOutcome::Changed { draft, .. } => Some(draft.revision),
            EditOutcome::Refused { .. } | EditOutcome::Closed => None,
        }
    }

    fn set(text: &str) -> Change {
        Change::Set {
            text: text.to_owned(),
            scheme: None,
        }
    }

    /// The place of the invoice number.
    fn number() -> NamedPlace {
        NamedPlace {
            term: bt::INVOICE_NUMBER,
            within: Vec::new(),
        }
    }

    #[test]
    fn a_pdf_becomes_a_draft_that_is_shown_and_held() -> io::Result<()> {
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
        let id = DocumentId::from_number(draft.id);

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
        assert_eq!(draft.pdf, PdfKind::Drawable);
        // The file is kept to draw its pages from.
        assert!(session.held(id).is_some_and(|held| held.original.is_some()));
        assert_eq!(
            held_numbers(&session, id),
            Some(("invoice.pdf".to_owned(), vec!["RE-1".to_owned()]))
        );
        Ok(())
    }

    #[test]
    fn a_second_pdf_is_held_beside_the_first() -> io::Result<()> {
        let directory = TempDir::new()?;
        let first = invoice(&directory, "first.pdf", "RE-1")?;
        let second = invoice(&directory, "second.pdf", "RE-2")?;
        let session = DraftSession::default();

        let first = drafted_id(&session, &first);
        let second = drafted_id(&session, &second);

        assert_ne!(first, second);
        assert_eq!(
            held_numbers(&session, first),
            Some(("first.pdf".to_owned(), vec!["RE-1".to_owned()]))
        );
        assert_eq!(
            held_numbers(&session, second),
            Some(("second.pdf".to_owned(), vec!["RE-2".to_owned()]))
        );
        Ok(())
    }

    #[test]
    fn a_file_open_is_not_read_again_and_its_draft_is_named() -> io::Result<()> {
        let directory = TempDir::new()?;
        let path = invoice(&directory, "invoice.pdf", "RE-1")?;
        let session = DraftSession::default();
        let id = drafted_id(&session, &path);
        let _changed = change_value(&session, id, &number(), set("RE-2"));

        let detour = directory.path().join(".").join("invoice.pdf");
        assert_eq!(
            draft_file(&session, Some(&detour)),
            DraftOutcome::Open {
                id: id.number(),
                version: OpenVersion::Same
            }
        );
        // What the user changed is kept: the file was not read again.
        assert_eq!(
            held_numbers(&session, id),
            Some(("invoice.pdf".to_owned(), vec!["RE-2".to_owned()]))
        );
        assert_eq!(session.ids(), [id]);
        Ok(())
    }

    #[test]
    fn a_file_that_is_refused_leaves_the_drafts_held() -> io::Result<()> {
        let directory = TempDir::new()?;
        let invoice = invoice(&directory, "invoice.pdf", "RE-1")?;
        let refused = [
            (
                Some(written(
                    &directory,
                    "scan.pdf",
                    &pdf_of(&[PAGE_WITHOUT_TEXT]),
                )?),
                DraftRefusal::NoText,
            ),
            (
                Some(written(&directory, "invoice.xml", b"<Invoice/>")?),
                DraftRefusal::NotAPdf,
            ),
            (
                Some(directory.path().join("missing.pdf")),
                DraftRefusal::Unreadable,
            ),
            // The dialog returned no path.
            (None, DraftRefusal::Unreadable),
        ];
        let session = DraftSession::default();
        let held = drafted_id(&session, &invoice);

        for (path, refusal) in refused {
            assert_eq!(
                draft_file(&session, path.as_deref()),
                DraftOutcome::Refused { refusal },
                "{path:?}"
            );
            assert_eq!(session.ids(), [held], "{path:?}");
        }
        Ok(())
    }

    #[test]
    fn changes_of_a_draft_are_counted_in_their_order() -> io::Result<()> {
        let directory = TempDir::new()?;
        let path = invoice(&directory, "invoice.pdf", "RE-1")?;
        let session = DraftSession::default();
        let id = drafted_id(&session, &path);

        let first = change_value(&session, id, &number(), set("RE-2"));
        let second = change_value(&session, id, &number(), set("RE-3"));
        let refused = change_value(
            &session,
            id,
            &NamedPlace {
                term: 4,
                within: Vec::new(),
            },
            set("x"),
        );
        let third = change_value(&session, id, &number(), Change::Restore);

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
            held_numbers(&session, id),
            Some(("invoice.pdf".to_owned(), vec!["RE-1".to_owned()]))
        );
        Ok(())
    }

    #[test]
    fn a_change_of_one_draft_leaves_the_others() -> io::Result<()> {
        let directory = TempDir::new()?;
        let first = invoice(&directory, "first.pdf", "RE-1")?;
        let second = invoice(&directory, "second.pdf", "RE-2")?;
        let session = DraftSession::default();
        let first = drafted_id(&session, &first);
        let second = drafted_id(&session, &second);

        let _changed = change_value(&session, first, &number(), set("RE-9"));
        let _profile = change_profile(&session, second, Profile::XRechnung);

        assert_eq!(
            held_numbers(&session, first),
            Some(("first.pdf".to_owned(), vec!["RE-9".to_owned()]))
        );
        assert_eq!(
            held_numbers(&session, second),
            Some(("second.pdf".to_owned(), vec!["RE-2".to_owned()]))
        );
        assert_eq!(
            session.held(first).map(|held| held.profile),
            Some(Profile::En16931)
        );
        Ok(())
    }

    #[test]
    fn another_profile_is_a_change_of_the_draft() -> io::Result<()> {
        let directory = TempDir::new()?;
        let path = invoice(&directory, "invoice.pdf", "RE-1")?;
        let session = DraftSession::default();
        let id = drafted_id(&session, &path);
        let profile_of = |outcome: &EditOutcome| match outcome {
            EditOutcome::Changed { draft, .. } => Some((draft.revision, draft.profile)),
            EditOutcome::Refused { .. } | EditOutcome::Closed => None,
        };

        let other = change_profile(&session, id, Profile::XRechnung);
        let same = change_profile(&session, id, Profile::XRechnung);

        assert_eq!(profile_of(&other), Some((1, ProfileKind::XRechnung)));
        assert_eq!(profile_of(&same), Some((1, ProfileKind::XRechnung)));
        session.let_go(id);
        assert_eq!(
            change_profile(&session, id, Profile::En16931),
            EditOutcome::Closed
        );
        Ok(())
    }

    // The table of change_tax_law, row by row.
    #[test]
    fn a_tax_law_is_chosen_as_its_table_says() -> io::Result<()> {
        let directory = TempDir::new()?;
        let path = invoice(&directory, "invoice.pdf", "RE-1")?;
        let session = DraftSession::default();
        let id = drafted_id(&session, &path);
        let revision_of = |outcome: &EditOutcome| match outcome {
            EditOutcome::Changed { draft, .. } => Some(draft.revision),
            EditOutcome::Refused { .. } | EditOutcome::Closed => None,
        };

        let chosen = change_tax_law(&session, id, Ok(TaxLawChoice::Unchecked));
        let same = change_tax_law(&session, id, Ok(TaxLawChoice::Unchecked));
        assert_eq!(revision_of(&chosen), Some(1));
        assert_eq!(revision_of(&same), Some(1));
        assert_eq!(
            change_tax_law(&session, id, Err(EditRefusal::LawNotHeld)),
            EditOutcome::Refused {
                refusal: EditRefusal::LawNotHeld
            }
        );
        assert_eq!(
            session.held(id).map(|held| (held.revision, held.tax_law)),
            Some((1, TaxLawChoice::Unchecked))
        );
        session.let_go(id);
        assert_eq!(
            change_tax_law(&session, id, Err(EditRefusal::NotACountry)),
            EditOutcome::Closed
        );
        assert_eq!(
            change_tax_law(&session, id, Ok(TaxLawChoice::Automatic)),
            EditOutcome::Closed
        );
        Ok(())
    }

    #[test]
    fn a_change_of_a_draft_let_go_is_answered_as_closed() -> io::Result<()> {
        let directory = TempDir::new()?;
        let first = invoice(&directory, "first.pdf", "RE-1")?;
        let second = invoice(&directory, "second.pdf", "RE-2")?;
        let session = DraftSession::default();
        let old = drafted_id(&session, &first);
        let other = drafted_id(&session, &second);
        session.let_go(old);

        assert_eq!(
            change_value(&session, old, &number(), set("RE-9")),
            EditOutcome::Closed
        );
        assert_eq!(
            held_numbers(&session, other),
            Some(("second.pdf".to_owned(), vec!["RE-2".to_owned()]))
        );
        // An identifier never held is closed as well.
        assert_eq!(
            change_value(&session, DocumentId::next(), &number(), set("RE-9")),
            EditOutcome::Closed
        );
        Ok(())
    }

    /// Whether the draft an answer shows has unsaved changes, and the draft
    /// file it names.
    fn saved_state(outcome: &SaveOutcome) -> Option<(bool, Option<String>)> {
        match outcome {
            SaveOutcome::Saved { draft } => Some((draft.unsaved, draft.saved_name.clone())),
            SaveOutcome::ChangedElsewhere
            | SaveOutcome::LosesHistory
            | SaveOutcome::AsksHistory
            | SaveOutcome::Cancelled
            | SaveOutcome::Closed
            | SaveOutcome::Failed { .. } => None,
        }
    }

    /// Whether the draft named has changes that are not saved.
    fn unsaved(session: &DraftSession, id: DocumentId) -> Option<bool> {
        session.held(id).map(|held| held.unsaved())
    }

    #[test]
    fn a_saved_draft_is_opened_again_as_it_was_left() -> io::Result<()> {
        let directory = TempDir::new()?;
        let pdf = invoice(&directory, "invoice.pdf", "RE-1")?;
        let saved = directory.path().join("invoice.d2e");
        let session = DraftSession::default();
        let id = drafted_id(&session, &pdf);
        let _changed = change_value(&session, id, &number(), set("RE-2"));
        let _profile = change_profile(&session, id, Profile::XRechnung);
        assert_eq!(unsaved(&session, id), Some(true));

        let outcome = save_draft(&session, id, &saved);
        assert_eq!(
            saved_state(&outcome),
            Some((false, Some("invoice.d2e".to_owned())))
        );
        // The draft file is open in its tab: it is named, not read again.
        assert_eq!(
            draft_file(&session, Some(&saved)),
            DraftOutcome::Open {
                id: id.number(),
                version: OpenVersion::Same
            }
        );

        // The tab is closed and the PDF is gone: the draft file holds all it
        // needs.
        session.let_go(id);
        fs::remove_file(&pdf)?;
        let DraftOutcome::Drafted { draft } = draft_file(&session, Some(&saved)) else {
            unreachable!("the draft file was just written")
        };
        let reopened = DocumentId::from_number(draft.id);
        assert!(!draft.unsaved);
        assert_eq!(draft.saved_name.as_deref(), Some("invoice.d2e"));
        assert_eq!(draft.profile, ProfileKind::XRechnung);
        assert_eq!(draft.pdf, PdfKind::Drawable);
        assert_eq!(
            held_numbers(&session, reopened),
            Some(("invoice.pdf".to_owned(), vec!["RE-2".to_owned()]))
        );
        // What was read before the change is kept, so that it can be restored.
        let _restored = change_value(&session, reopened, &number(), Change::Restore);
        assert_eq!(
            held_numbers(&session, reopened),
            Some(("invoice.pdf".to_owned(), vec!["RE-1".to_owned()]))
        );
        assert_eq!(unsaved(&session, reopened), Some(true));
        Ok(())
    }

    // The table of taken_up: made again as the values saved. Saved, closed
    // and opened, the marker goes to the start and back to the end, and the
    // draft is the same again.
    #[test]
    fn a_saved_draft_is_opened_again_with_its_history() -> io::Result<()> {
        let directory = TempDir::new()?;
        let pdf = invoice(&directory, "invoice.pdf", "RE-1")?;
        let saved = directory.path().join("invoice.d2e");
        let session = DraftSession::default();
        let id = drafted_id(&session, &pdf);
        let _changed = change_value(&session, id, &number(), set("RE-2"));
        let _again = change_value(&session, id, &number(), set("RE-3"));
        let _saved = save_draft(&session, id, &saved);
        session.let_go(id);
        let DraftOutcome::Drafted { draft } = draft_file(&session, Some(&saved)) else {
            unreachable!("the draft file was just written")
        };
        let reopened = DocumentId::from_number(draft.id);
        assert!(!draft.unsaved);
        let steps = |session: &DraftSession| {
            session.held(reopened).map(|held| {
                (
                    held.history.steps().len(),
                    held.history.marker(),
                    held.history_unread,
                )
            })
        };
        assert_eq!(steps(&session), Some((2, 2, None)));
        let numbers = |text: &str| Some(("invoice.pdf".to_owned(), vec![text.to_owned()]));
        let _start = super::seek_history(&session, reopened, 0, false);
        assert_eq!(held_numbers(&session, reopened), numbers("RE-1"));
        let _end = super::seek_history(&session, reopened, 2, false);
        assert_eq!(held_numbers(&session, reopened), numbers("RE-3"));
        assert_eq!(unsaved(&session, reopened), Some(false));
        Ok(())
    }

    // The table of Held::unsaved: saved while a step is revised, the draft
    // is saved; a change taken back after it is not.
    #[test]
    fn a_draft_saved_while_a_step_is_revised_is_saved_until_it_changes() -> io::Result<()> {
        let directory = TempDir::new()?;
        let pdf = invoice(&directory, "invoice.pdf", "RE-1")?;
        let saved = directory.path().join("invoice.d2e");
        let session = DraftSession::default();
        let id = drafted_id(&session, &pdf);
        let _changed = change_value(&session, id, &number(), set("RE-2"));
        let _again = change_value(&session, id, &number(), set("RE-3"));
        let first = session
            .held(id)
            .and_then(|held| held.history.steps().first().map(|step| step.id));
        let _revising = super::revise_history(&session, id, first);
        // What was noted of the history before ends once it is saved whole.
        let _noted = session.change(id, |held| {
            held.history_unread = Some(super::HistoryDropped::Differs);
        });
        let _saved = save_draft(&session, id, &saved);
        assert_eq!(unsaved(&session, id), Some(false));
        // Saving left the revising, in the draft held as well.
        assert_eq!(
            session.held(id).map(|held| held.history.is_revising()),
            Some(false)
        );
        assert_eq!(session.held(id).map(|held| held.history_unread), Some(None));
        let _back = back_change(&session, id);
        assert_eq!(unsaved(&session, id), Some(true));
        Ok(())
    }

    #[test]
    fn a_change_after_saving_is_unsaved_again() -> io::Result<()> {
        let directory = TempDir::new()?;
        let pdf = invoice(&directory, "invoice.pdf", "RE-1")?;
        let session = DraftSession::default();
        let id = drafted_id(&session, &pdf);
        assert_eq!(unsaved(&session, id), Some(false));
        let _saved = save_draft(&session, id, &directory.path().join("invoice.d2e"));
        let changed = change_value(&session, id, &number(), set("RE-2"));
        assert!(matches!(changed, EditOutcome::Changed { draft, .. } if draft.unsaved));
        Ok(())
    }

    /// The draft a change answered.
    fn changed(outcome: EditOutcome) -> InvoiceDraft {
        let EditOutcome::Changed { draft, .. } = outcome else {
            unreachable!("the draft is held and the change is made")
        };
        *draft
    }

    /// Undone to what its file holds, a draft has nothing unsaved; done
    /// again, it has. What can be undone and done again is named.
    #[test]
    fn a_draft_undone_to_what_was_saved_has_nothing_unsaved() -> io::Result<()> {
        let directory = TempDir::new()?;
        let pdf = invoice(&directory, "invoice.pdf", "RE-1")?;
        let session = DraftSession::default();
        let id = drafted_id(&session, &pdf);
        let _changed = change_value(&session, id, &number(), set("RE-2"));
        let _saved = save_draft(&session, id, &directory.path().join("invoice.d2e"));
        let third = changed(change_value(&session, id, &number(), set("RE-3")));
        assert!(third.unsaved);
        assert_eq!(
            third.history.steps.last().map(|step| step.kind),
            Some(StepKind::Set)
        );
        assert!(third.history.can_back && !third.history.can_on);

        let back = changed(back_change(&session, id));
        assert!(!back.unsaved);
        assert!(back.revision > third.revision);
        assert!(back.history.can_on);
        // Further back than the file: that is a change as well.
        assert!(changed(back_change(&session, id)).unsaved);
        assert!(!changed(on_change(&session, id)).unsaved);
        assert!(changed(on_change(&session, id)).unsaved);
        Ok(())
    }

    #[test]
    fn places_added_together_are_undone_together() -> io::Result<()> {
        let directory = TempDir::new()?;
        let pdf = invoice(&directory, "invoice.pdf", "RE-1")?;
        let session = DraftSession::default();
        let id = drafted_id(&session, &pdf);
        let within = vec![Named {
            group: bg::CHARGE,
            index: 0,
            id: None,
        }];
        let place = |term: u16| NamedPlace {
            term,
            within: within.clone(),
        };
        let added_in = |draft: &InvoiceDraft| draft.slots.iter().filter(|slot| slot.added).count();
        let places = [
            place(bt::DOCUMENT_LEVEL_CHARGE_AMOUNT),
            place(bt::DOCUMENT_LEVEL_CHARGE_VAT_CATEGORY_CODE),
        ];
        let added = changed(add_places(&session, id, &places));
        assert_eq!(added_in(&added), places.len());
        // Named by the group they begin, not by one of them.
        let step = added
            .history
            .steps
            .last()
            .map(|step| (step.kind, step.term.clone(), step.path.len()));
        assert_eq!(step, Some((StepKind::Added, None, 1)));
        assert_eq!(added_in(&changed(back_change(&session, id))), 0);
        assert_eq!(added_in(&changed(on_change(&session, id))), places.len());

        // One that cannot be added keeps the others from being added.
        let _undone = back_change(&session, id);
        let refused = add_places(
            &session,
            id,
            &[places[0].clone(), place(bt::INVOICE_NUMBER)],
        );
        assert!(matches!(refused, EditOutcome::Refused { .. }));
        assert_eq!(added_in(&changed(on_change(&session, id))), places.len());
        Ok(())
    }

    /// What was undone is told by the core, with every place it changed; where
    /// there was nothing, it says nothing, as after a new value took the
    /// place of what could be done again.
    #[test]
    fn the_core_tells_which_change_it_undid_if_any() -> io::Result<()> {
        let directory = TempDir::new()?;
        let pdf = invoice(&directory, "invoice.pdf", "RE-1")?;
        let session = DraftSession::default();
        let id = drafted_id(&session, &pdf);
        let moved = |outcome: EditOutcome| match outcome {
            EditOutcome::Changed { moved, .. } => {
                moved.map(|moved| (moved.step.kind, moved.places.len()))
            }
            EditOutcome::Refused { .. } | EditOutcome::Closed => None,
        };
        assert_eq!(moved(back_change(&session, id)), None);
        let set_one = change_value(&session, id, &number(), set("RE-2"));
        assert_eq!(moved(set_one), None);
        assert_eq!(moved(back_change(&session, id)), Some((StepKind::Set, 1)));
        let _set = change_value(&session, id, &number(), set("RE-3"));
        assert_eq!(moved(on_change(&session, id)), None);

        // The last action taken back alone: the change of the subject, with
        // its place, while the note it was made in stays.
        let within = vec![Named {
            group: bg::NOTE,
            index: 0,
            id: None,
        }];
        let place = |term: u16| NamedPlace {
            term,
            within: within.clone(),
        };
        let added = changed(add_places(&session, id, &[place(bt::INVOICE_NOTE)]));
        let note = added.history.steps.last().map(|step| step.id);
        let _subject = change_value(
            &session,
            id,
            &place(bt::INVOICE_NOTE_SUBJECT_CODE),
            set("AAI"),
        );
        let EditOutcome::Changed {
            moved: Some(subject),
            draft,
            ..
        } = back_change(&session, id)
        else {
            unreachable!("both steps stand")
        };
        assert_ne!(Some(subject.step.id), note);
        assert_eq!(
            (subject.step.kind, subject.places.len()),
            (StepKind::Set, 1)
        );
        assert_eq!(draft.history.steps.last().map(|step| step.id), note);
        Ok(())
    }

    /// Clearing the history, and that taken back or done again, is told as a
    /// change of no value; every other action is not.
    #[test]
    fn the_core_tells_that_the_history_was_cleared() -> io::Result<()> {
        let directory = TempDir::new()?;
        let pdf = invoice(&directory, "invoice.pdf", "RE-1")?;
        let session = DraftSession::default();
        let id = drafted_id(&session, &pdf);
        let told = |outcome: EditOutcome| match outcome {
            EditOutcome::Changed { cleared, .. } => Some(cleared),
            EditOutcome::Refused { .. } | EditOutcome::Closed => None,
        };
        let set_one = change_value(&session, id, &number(), set("RE-2"));
        assert_eq!(told(set_one), Some(false));
        assert_eq!(told(super::clear_history(&session, id)), Some(true));
        assert_eq!(told(back_change(&session, id)), Some(true));
        assert_eq!(told(on_change(&session, id)), Some(true));
        assert_eq!(told(back_change(&session, id)), Some(true));
        assert_eq!(told(back_change(&session, id)), Some(false));
        Ok(())
    }

    #[test]
    fn nothing_is_undone_in_a_draft_that_is_closed() {
        let session = DraftSession::default();
        let id = DocumentId::from_number(1);
        assert!(matches!(back_change(&session, id), EditOutcome::Closed));
        assert!(matches!(on_change(&session, id), EditOutcome::Closed));
    }

    // The table of after_writing, each row with the history written and left
    // out, the step revised just before the marker and further before it.
    #[test]
    fn a_draft_written_stands_as_its_file_whatever_happened_meanwhile() -> io::Result<()> {
        type Meanwhile = fn(&DraftSession, DocumentId, &[StepId]);
        let nothing: Meanwhile = |_, _, _| {};
        let value: Meanwhile = |session, id, _| {
            let _changed = change_value(session, id, &number(), set("RE-9"));
        };
        let take_up: Meanwhile = |session, id, steps| {
            let _other = super::revise_history(session, id, Some(steps[1]));
        };
        let leave: Meanwhile = |session, id, _| {
            let _left = super::revise_history(session, id, None);
        };
        let again: Meanwhile = |session, id, steps| {
            let _left = super::revise_history(session, id, None);
            let _again = super::revise_history(session, id, Some(steps[0]));
        };
        // The step revised when asked, what happens meanwhile, the step
        // revised after it, and whether the draft is unsaved then.
        let rows: [(Option<usize>, Meanwhile, Option<usize>, bool); 11] = [
            (None, nothing, None, false),
            (None, value, None, true),
            (None, take_up, Some(1), false),
            (Some(0), nothing, None, false),
            (Some(2), nothing, None, false),
            (Some(0), value, None, true),
            (Some(2), value, None, true),
            (Some(0), leave, None, false),
            (Some(0), take_up, Some(1), false),
            (Some(2), take_up, Some(1), false),
            (Some(0), again, None, false),
        ];
        let directory = TempDir::new()?;
        let pdf = invoice(&directory, "invoice.pdf", "RE-1")?;
        let path = directory.path().join("invoice.d2e");
        for (row, (revised, meanwhile, after, is_unsaved)) in rows.into_iter().enumerate() {
            for left_out in [false, true] {
                let session = DraftSession::default();
                let id = drafted_id(&session, &pdf);
                for text in ["RE-2", "RE-3", "RE-4"] {
                    let _changed = change_value(&session, id, &number(), set(text));
                }
                let Some(held) = session.held(id) else {
                    unreachable!("the draft is held");
                };
                let steps: Vec<StepId> = held.history.steps().iter().map(|step| step.id).collect();
                let step = revised.map(|at| steps[at]);
                if step.is_some() {
                    let _revising = super::revise_history(&session, id, step);
                }
                let Some(asked) = session.held(id) else {
                    unreachable!("the draft is held");
                };
                meanwhile(&session, id, &steps);
                let _saved = session.saved_to(id, &path, &super::as_left(&asked), None);
                let now = super::after_writing(&session, id, step, left_out);
                assert_eq!(
                    now.map(|held| {
                        (
                            held.history.step_revised(),
                            held.unsaved(),
                            held.history_left_out,
                        )
                    }),
                    Some((after.map(|at| steps[at]), is_unsaved, left_out,)),
                    "row {row}, history left out: {left_out}"
                );
            }
        }
        Ok(())
    }

    // The table of beside_an_invoice, row by row, and the note a draft of each
    // PDF carries.
    #[test]
    fn an_embedded_invoice_is_asked_about_or_noted() -> io::Result<()> {
        let invoice = cii(EN16931);
        let extended = cii(EXTENDED);
        let minimum = cii(MINIMUM);
        let page = invoice_page("RE-1");
        let of = |page: &str, text: &str| pdf_showing(page, &[("a.xml", text.as_bytes())]);
        let both = super::Ways {
            invoice_refused: None,
            pages_refused: None,
        };
        let scan = super::Ways {
            pages_refused: Some(DraftRefusal::NoText),
            ..both
        };
        let too_large = super::Ways {
            invoice_refused: Some(DraftRefusal::InvoiceTooLarge),
            ..both
        };
        // More values than a draft is made of, at a place that ends the document.
        let more = format!("<x>{}</x></", "<y>1</y>".repeat(super::MOST_VALUES));
        let large = invoice
            .rsplit_once("</")
            .map(|(start, end)| format!("{start}{more}{end}"))
            .unwrap_or_default();
        let rows = [
            ("an invoice", of(&page, &invoice), Some(both), Some(None)),
            ("EXTENDED", of(&page, &extended), Some(both), Some(None)),
            ("a scan", of(PAGE_WITHOUT_TEXT, &invoice), Some(scan), None),
            ("too large", of(&page, &large), Some(too_large), Some(None)),
            ("nothing", pdf_with(&[]), None, Some(None)),
            (
                "MINIMUM",
                of(&page, &minimum),
                None,
                Some(Some(EmbeddedNote::LessThanInvoice {
                    profile: PartialProfileKind::Minimum,
                })),
            ),
            (
                "damaged",
                of(&page, "<a"),
                None,
                Some(Some(EmbeddedNote::Damaged)),
            ),
            ("no PDF", b"<Invoice/>".to_vec(), None, None),
        ];
        let directory = TempDir::new()?;
        for (index, (name, bytes, asked, noted)) in rows.into_iter().enumerate() {
            let path = directory.path().join(format!("{index}.pdf"));
            fs::write(&path, bytes)?;
            assert_eq!(super::beside_an_invoice(&path), asked, "{name}");
            let drafted = match draft_file(&DraftSession::default(), Some(&path)) {
                DraftOutcome::Drafted { draft } => Some(draft.embedded_note),
                _ => None,
            };
            assert_eq!(drafted, noted, "{name}");
        }
        assert_eq!(
            super::beside_an_invoice(&directory.path().join("none")),
            None
        );
        Ok(())
    }

    /// What the program is started with is told by what it holds.
    #[test]
    fn a_pdf_and_a_draft_file_are_opened_and_anything_else_checked() -> io::Result<()> {
        let directory = TempDir::new()?;
        let pdf = invoice(&directory, "invoice", "RE-1")?;
        assert!(super::is_drafted(&pdf));
        let session = DraftSession::default();
        let id = drafted_id(&session, &pdf);
        let file = directory.path().join("draft");
        let _saved = save_draft(&session, id, &file);
        assert!(super::is_drafted(&file));
        let xml = directory.path().join("a.pdf");
        fs::write(&xml, "<Invoice/>")?;
        assert!(!super::is_drafted(&xml));
        assert!(!super::is_drafted(directory.path()));
        assert!(!super::is_drafted(&directory.path().join("none")));
        Ok(())
    }

    // The table of HistoryNote::of, row by row; saving ends what was not taken
    // up.
    #[test]
    fn what_became_of_the_history_is_told_until_the_draft_is_saved() -> io::Result<()> {
        use super::HistoryDropped::{Damaged, Differs, Newer, TooLarge};
        let directory = TempDir::new()?;
        let pdf = invoice(&directory, "invoice.pdf", "RE-1")?;
        let session = DraftSession::default();
        let id = drafted_id(&session, &pdf);
        let noted = |unread, left_out, of_backup| {
            let noted = session.change(id, |held| {
                held.history_unread = unread;
                held.history_left_out = left_out;
                held.backup_lacks = if of_backup {
                    BackupLacks::History
                } else {
                    BackupLacks::Nothing
                };
                HistoryNote::of(held)
            });
            noted.flatten()
        };
        // Without a step there is no history to leave out.
        assert_eq!(noted(None, true, true), None);
        let _changed = change_value(&session, id, &number(), set("RE-2"));
        assert_eq!(noted(None, false, false), None);
        assert_eq!(noted(None, true, false), Some(HistoryNote::LeftOut));
        assert_eq!(noted(None, true, true), Some(HistoryNote::LeftOut));
        assert_eq!(noted(None, false, true), Some(HistoryNote::BackupLeftOut));
        for left_out in [false, true] {
            for (unread, note) in [
                (TooLarge, HistoryNote::Damaged),
                (Damaged, HistoryNote::Damaged),
                (Differs, HistoryNote::Differs),
                (Newer { version: 2 }, HistoryNote::Newer),
            ] {
                assert_eq!(noted(Some(unread), left_out, left_out), Some(note));
            }
        }
        // Nothing unsaved, nothing is backed up; and a history cleared is gone.
        let _noted = noted(None, false, true);
        let _back = back_change(&session, id);
        assert_eq!(noted(None, false, true), None);
        let _again = on_change(&session, id);
        let _cleared = super::clear_history(&session, id);
        assert_eq!(noted(None, true, true), None);
        let _left = noted(Some(Damaged), true, true);
        let saved = save_draft(&session, id, &directory.path().join("invoice.d2e"));
        assert!(matches!(saved, SaveOutcome::Saved { draft } if draft.history_note.is_none()));
        Ok(())
    }

    // The table of save_draft: a history not to be saved is in the draft held
    // alone, and one the file kept unread is lost by saving over it.
    #[test]
    fn a_draft_is_saved_without_its_history_where_that_is_chosen() -> io::Result<()> {
        let directory = TempDir::new()?;
        let pdf = invoice(&directory, "invoice.pdf", "RE-1")?;
        let path = directory.path().join("invoice.d2e");
        let session = DraftSession::default();
        let id = drafted_id(&session, &pdf);
        let _changed = change_value(&session, id, &number(), set("RE-OLD"));
        let _again = change_value(&session, id, &number(), set("RE-2"));
        let SaveOutcome::Saved { draft } = super::save_draft(&session, id, &path, false) else {
            unreachable!("the folder can be written to")
        };
        assert!(!draft.unsaved);
        assert_eq!(draft.history.steps.len(), 2);
        assert_eq!(draft.history_note, None);
        // What stood before is nowhere in the file, whose entries are stored
        // as they are.
        let bytes = fs::read(&path)?;
        let holds = |text: &[u8]| bytes.windows(text.len()).any(|part| part == text);
        assert!(holds(b"RE-2"));
        assert!(!holds(b"RE-OLD"));
        session.let_go(id);
        let DraftOutcome::Drafted { draft } = draft_file(&session, Some(&path)) else {
            unreachable!("the draft file was just written")
        };
        assert!(draft.history.steps.is_empty());
        assert_eq!(draft.history_note, None);
        Ok(())
    }

    // The table of save_draft: a history too large for the file. Each step
    // holds its value twice, as asked for and as left, the draft only the
    // last: with values of the longest text allowed, enough of them fill more
    // than an entry may hold.
    #[test]
    fn a_draft_is_saved_without_a_history_too_large_for_its_file() -> io::Result<()> {
        let directory = TempDir::new()?;
        let pdf = invoice(&directory, "invoice.pdf", "RE-1")?;
        let path = directory.path().join("invoice.d2e");
        let session = DraftSession::default();
        let id = drafted_id(&session, &pdf);
        let long = |step: usize| {
            let filled: String = step
                .to_string()
                .chars()
                .chain(iter::repeat('ä'))
                .take(VALUE_LIMIT)
                .collect();
            filled
        };
        let entry = usize::try_from(LARGEST_DRAFT_BYTES).map_err(io::Error::other)?;
        let steps = entry / (2 * long(0).len()) + 1;
        let _changed = session.change(id, |held| {
            for step in 0..steps {
                let input = Input::Change {
                    place: number(),
                    change: set(&long(step)),
                };
                assert_eq!(record(held, input), Ok(()));
            }
        });
        let saved = save_draft(&session, id, &path);
        assert!(matches!(saved, SaveOutcome::Saved { .. }));
        let Some(held) = session.held(id) else {
            unreachable!("the draft is held");
        };
        assert!(held.history_left_out);
        assert_eq!(held.history.steps().len(), steps);
        assert!(!held.unsaved());
        session.let_go(id);
        let DraftOutcome::Drafted { draft } = draft_file(&session, Some(&path)) else {
            unreachable!("the draft file was just written")
        };
        let reopened = DocumentId::from_number(draft.id);
        assert!(
            session
                .held(reopened)
                .is_some_and(|held| held.history.steps().is_empty())
        );
        // Not told apart by assert_eq: a failure would print it whole.
        assert!(
            held_numbers(&session, reopened)
                .is_some_and(|(_, numbers)| numbers == [long(steps - 1)])
        );
        Ok(())
    }

    // The table of save_draft: the file not written, a step still revised.
    #[test]
    fn a_step_is_still_revised_where_the_draft_cannot_be_written() -> io::Result<()> {
        let directory = TempDir::new()?;
        let pdf = invoice(&directory, "invoice.pdf", "RE-1")?;
        let session = DraftSession::default();
        let id = drafted_id(&session, &pdf);
        let _changed = change_value(&session, id, &number(), set("RE-2"));
        let _again = change_value(&session, id, &number(), set("RE-3"));
        let first = session
            .held(id)
            .and_then(|held| held.history.steps().first().map(|step| step.id));
        let _revising = super::revise_history(&session, id, first);
        let state = |session: &DraftSession| {
            session
                .held(id)
                .map(|held| (held.history.is_revising(), held.history.marker()))
        };
        assert_eq!(state(&session), Some((true, 1)));
        // A folder stands where the file is to go: it is not written over.
        let nowhere = directory.path().join("invoice.d2e");
        fs::create_dir(&nowhere)?;
        assert_eq!(
            save_draft(&session, id, &nowhere),
            SaveOutcome::Failed {
                reason: SaveFailure::Unwritable
            }
        );
        assert_eq!(state(&session), Some((true, 1)));
        assert_eq!(unsaved(&session, id), Some(true));
        // Written elsewhere, the revising is left and the marker is back.
        let _saved = save_draft(&session, id, &directory.path().join("other.d2e"));
        assert_eq!(state(&session), Some((false, 2)));
        assert_eq!(unsaved(&session, id), Some(false));
        Ok(())
    }

    #[test]
    fn a_draft_that_cannot_be_written_stays_unsaved() -> io::Result<()> {
        let directory = TempDir::new()?;
        let pdf = invoice(&directory, "invoice.pdf", "RE-1")?;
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
        assert_eq!(unsaved(&session, id), Some(true));
        session.let_go(id);
        assert_eq!(
            save_draft(&session, id, &directory.path().join("other.d2e")),
            SaveOutcome::Closed
        );
        Ok(())
    }

    #[test]
    fn a_draft_is_not_saved_to_the_file_of_another_tab() -> io::Result<()> {
        let directory = TempDir::new()?;
        let first = invoice(&directory, "first.pdf", "RE-1")?;
        let second = invoice(&directory, "second.pdf", "RE-2")?;
        let saved = directory.path().join("first.d2e");
        let session = DraftSession::default();
        let first_id = drafted_id(&session, &first);
        let second_id = drafted_id(&session, &second);
        let _saved = save_draft(&session, first_id, &saved);
        let written = fs::read(&saved)?;

        let refused = SaveOutcome::Failed {
            reason: SaveFailure::OpenElsewhere,
        };
        // Neither the draft file of the other tab nor the PDF it was read from.
        assert_eq!(save_draft(&session, second_id, &saved), refused);
        assert_eq!(save_draft(&session, second_id, &first), refused);
        assert_eq!(fs::read(&saved)?, written);
        assert_eq!(session.held(second_id).and_then(|held| held.saved_as), None);
        // Its own file again is saved as ever.
        assert!(matches!(
            save_draft(&session, first_id, &saved),
            SaveOutcome::Saved { .. }
        ));
        Ok(())
    }

    #[test]
    fn a_new_file_another_draft_is_being_saved_to_is_not_saved_to() -> io::Result<()> {
        let directory = TempDir::new()?;
        let first = invoice(&directory, "first.pdf", "RE-1")?;
        let second = invoice(&directory, "second.pdf", "RE-2")?;
        let new = directory.path().join("new.d2e");
        let session = DraftSession::default();
        let first_id = drafted_id(&session, &first);
        let second_id = drafted_id(&session, &second);

        // The first is being saved there: its file is reserved, not written.
        assert_eq!(session.reserve(first_id, &new), Reserved::Yes);
        assert_eq!(
            save_draft(&session, second_id, &new),
            SaveOutcome::Failed {
                reason: SaveFailure::OpenElsewhere
            }
        );
        assert!(!new.exists());
        Ok(())
    }

    #[test]
    fn a_file_not_written_is_free_again() -> io::Result<()> {
        let directory = TempDir::new()?;
        let first = invoice(&directory, "first.pdf", "RE-1")?;
        let second = invoice(&directory, "second.pdf", "RE-2")?;
        let session = DraftSession::default();
        let first_id = drafted_id(&session, &first);
        let second_id = drafted_id(&session, &second);
        // A folder stands where the file is to go: it is not written.
        let nowhere = directory.path().join("invoice.d2e");
        fs::create_dir(&nowhere)?;
        let _failed = save_draft(&session, first_id, &nowhere);
        fs::remove_dir(&nowhere)?;

        assert!(matches!(
            save_draft(&session, second_id, &nowhere),
            SaveOutcome::Saved { .. }
        ));
        Ok(())
    }

    #[test]
    fn a_damaged_draft_file_is_refused_as_such() -> io::Result<()> {
        let directory = TempDir::new()?;
        let pdf = invoice(&directory, "invoice.pdf", "RE-1")?;
        let saved = directory.path().join("invoice.d2e");
        let session = DraftSession::default();
        let id = drafted_id(&session, &pdf);
        let _saved = save_draft(&session, id, &saved);
        session.let_go(id);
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
    fn a_draft_file_of_which_a_part_is_too_large_says_so() -> io::Result<()> {
        let directory = TempDir::new()?;
        let pdf = invoice(&directory, "invoice.pdf", "RE-1")?;
        let saved = directory.path().join("invoice.d2e");
        let session = DraftSession::default();
        let id = drafted_id(&session, &pdf);
        let _saved = save_draft(&session, id, &saved);
        session.let_go(id);
        let limit_bytes = super::saved::LARGEST_DRAFT_BYTES;
        let larger = super::saved::with_draft_padded(&fs::read(&saved)?, limit_bytes)?;
        fs::write(&saved, larger)?;
        let refused = draft_file(&session, Some(&saved));
        assert!(
            refused
                == DraftOutcome::Refused {
                    refusal: DraftRefusal::PartTooLarge { limit_bytes }
                }
        );
        Ok(())
    }

    #[test]
    fn a_draft_whose_pages_cannot_be_drawn_is_saved_all_the_same() -> io::Result<()> {
        let directory = TempDir::new()?;
        let pdf = invoice(&directory, "invoice.pdf", "RE-1")?;
        let saved = directory.path().join("invoice.d2e");
        let session = DraftSession::default();
        let id = drafted_id(&session, &pdf);
        let _undrawable = session.change(id, |held| held.original = None);
        assert!(matches!(
            save_draft(&session, id, &saved),
            SaveOutcome::Saved { .. }
        ));
        session.let_go(id);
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
            source: super::source::Source::Pages(std::sync::Arc::new(pdf)),
            draft: doc2einvoice_model::Draft {
                entries: vec![entry],
            },
            read: std::collections::BTreeMap::new(),
            added: std::collections::BTreeSet::new(),
            profile: Profile::En16931,
            tax_law: super::legal::TaxLawChoice::Automatic,
            tax_law_unread: None,
            law_kept: None,
            history: super::history::History::default(),
            history_dropped: None,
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
        let pdf = invoice(&directory, "invoice.pdf", "RE-1")?;
        let backup = directory.path().join("backup.d2e");
        let saved_as = directory.path().join("invoice.d2e");
        let session = DraftSession::default();
        let id = drafted_id(&session, &pdf);
        let _saved = save_draft(&session, id, &backup);

        // Taken up beside the draft held: a backup is no file the user chose.
        let DraftOutcome::Drafted { draft } =
            recover_file(&session, &backup, Some(saved_as.clone()), false, None)
        else {
            unreachable!("the backup was just written")
        };
        let recovered = DocumentId::from_number(draft.id);
        assert_ne!(recovered, id);
        assert!(draft.unsaved);
        assert_eq!(draft.saved_name.as_deref(), Some("invoice.d2e"));
        assert_eq!(
            session.held(recovered).and_then(|held| held.saved_as),
            Some(saved_as.clone())
        );
        assert_eq!(
            session.open_at(&saved_as, DraftSource::Pages),
            Some(recovered)
        );
        Ok(())
    }

    #[test]
    fn a_draft_knows_its_file_as_saved_and_sees_it_changed_elsewhere() -> io::Result<()> {
        let directory = TempDir::new()?;
        let pdf = invoice(&directory, "invoice.pdf", "RE-1")?;
        let saved_as = directory.path().join("invoice.d2e");
        let session = DraftSession::default();
        let id = drafted_id(&session, &pdf);
        let _saved = save_draft(&session, id, &saved_as);
        let stamp = session.held(id).and_then(|held| held.saved_stamp);
        assert_eq!(
            stamp,
            crate::file::stamp_holding(&saved_as, &std::fs::read(&saved_as)?)
        );
        assert!(!crate::file::changed_since(&saved_as, stamp.as_ref()));

        std::fs::write(&saved_as, b"written by another program")?;
        assert!(crate::file::changed_since(&saved_as, stamp.as_ref()));
        Ok(())
    }

    #[test]
    fn a_draft_opened_from_its_file_knows_the_file_as_it_was_read() -> io::Result<()> {
        let directory = TempDir::new()?;
        let pdf = invoice(&directory, "invoice.pdf", "RE-1")?;
        let saved_as = directory.path().join("invoice.d2e");
        let session = DraftSession::default();
        let id = drafted_id(&session, &pdf);
        let _saved = save_draft(&session, id, &saved_as);
        session.let_go(id);

        let DraftOutcome::Drafted { draft } = draft_file(&session, Some(&saved_as)) else {
            unreachable!("the draft file was just written")
        };
        let opened = DocumentId::from_number(draft.id);
        assert_eq!(
            session.held(opened).and_then(|held| held.saved_stamp),
            crate::file::stamp_holding(&saved_as, &std::fs::read(&saved_as)?)
        );
        Ok(())
    }

    #[test]
    fn a_recovered_draft_whose_file_is_open_in_another_tab_is_taken_up_without_it() -> io::Result<()>
    {
        let directory = TempDir::new()?;
        let pdf = invoice(&directory, "invoice.pdf", "RE-1")?;
        let backup = directory.path().join("backup.d2e");
        let saved_as = directory.path().join("invoice.d2e");
        let session = DraftSession::default();
        let id = drafted_id(&session, &pdf);
        let _backed_up = save_draft(&session, id, &backup);
        let _saved = save_draft(&session, id, &saved_as);

        let DraftOutcome::Drafted { draft } =
            recover_file(&session, &backup, Some(saved_as.clone()), false, None)
        else {
            unreachable!("the backup was just written")
        };
        let recovered = DocumentId::from_number(draft.id);
        assert_ne!(recovered, id);
        assert!(draft.unsaved);
        assert_eq!(draft.saved_name, None);
        assert_eq!(session.held(recovered).and_then(|held| held.saved_as), None);
        // The file stays with the tab it is open in.
        assert_eq!(session.open_at(&saved_as, DraftSource::Pages), Some(id));
        Ok(())
    }

    #[test]
    fn a_draft_let_go_is_held_no_more() -> io::Result<()> {
        let directory = TempDir::new()?;
        let pdf = invoice(&directory, "invoice.pdf", "RE-1")?;
        let session = DraftSession::default();
        let id = drafted_id(&session, &pdf);
        session.let_go(DocumentId::next());
        assert!(session.holds());
        session.let_go(id);
        assert!(!session.holds());
        Ok(())
    }

    /// An e-invoice of the conformance corpus.
    fn corpus(name: &str) -> io::Result<Vec<u8>> {
        fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../tests/conformance/corpus")
                .join(name),
        )
    }

    /// Makes a draft from the e-invoice at a path, as from a check of it.
    fn drafted_from(session: &DraftSession, path: &Path) -> DraftOutcome {
        match crate::checking::document::load(path) {
            Ok(document) => super::draft_invoice(session, path, &document),
            Err(refusal) => unreachable!("not read: {refusal:?}"),
        }
    }

    fn id_of(outcome: DraftOutcome) -> DocumentId {
        match outcome {
            DraftOutcome::Drafted { draft } => DocumentId::from_number(draft.id),
            other => unreachable!("not drafted: {other:?}"),
        }
    }

    /// Saves the draft named, lets it go and opens it again.
    fn saved_and_opened(session: &DraftSession, id: DocumentId, path: &Path) -> DocumentId {
        let saved = super::save_draft(session, id, path, true);
        assert!(matches!(saved, SaveOutcome::Saved { .. }), "{saved:?}");
        session.let_go(id);
        id_of(draft_file(session, Some(path)))
    }

    const XRECHNUNG: &str = "xrechnung/instances/standard/01.01a-INVOICE_ubl.xml";
    const CII: &str = "en16931/examples-cii/CII_example5.xml";

    /// What a draft made from an e-invoice holds, and that it is the same once
    /// saved and opened again. The file itself is not changed.
    #[test]
    fn an_e_invoice_becomes_a_draft_that_is_saved_whole() -> io::Result<()> {
        let directory = TempDir::new()?;
        for (name, profile) in [(XRECHNUNG, Profile::XRechnung), (CII, Profile::En16931)] {
            let session = DraftSession::default();
            let xml = corpus(name)?;
            let path = written(&directory, "invoice.xml", &xml)?;
            let id = id_of(drafted_from(&session, &path));
            let Some(made) = session.held(id) else {
                unreachable!("not held")
            };
            assert_eq!(made.profile, profile, "{name}");
            assert!(!made.unsaved(), "{name}");
            assert!(made.pages.is_empty());
            assert!(!made.draft.entries.is_empty());
            let stated = |entry: &doc2einvoice_model::Entry| entry.origin == Origin::Invoice;
            assert!(made.draft.entries.iter().all(stated));
            assert_eq!(made.source.kind(), DraftSource::Invoice);
            let kept = made.source.invoice();
            assert!(
                kept.is_some_and(|source| *source.xml() == *xml),
                "{name}: another XML"
            );
            assert!(
                super::conversion::judge(&made).invoice().is_some(),
                "{name}"
            );

            let again = saved_and_opened(&session, id, &directory.path().join("draft.d2e"));
            let Some(opened) = session.held(again) else {
                unreachable!("not held")
            };
            assert_eq!(opened.draft, made.draft, "{name}");
            assert_eq!(opened.source, made.source, "{name}");
            assert_eq!(opened.profile, made.profile, "{name}");
            assert!(!opened.unsaved(), "{name}");
            assert_eq!(fs::read(&path)?, xml);
        }
        Ok(())
    }

    /// The business process an e-invoice names is kept whatever profile the
    /// draft is written for.
    #[test]
    fn the_business_process_of_an_e_invoice_outlasts_a_change_of_the_profile() -> io::Result<()> {
        let directory = TempDir::new()?;
        let session = DraftSession::default();
        let xml = String::from_utf8(corpus(XRECHNUNG)?).map_err(io::Error::other)?;
        let from = xml.find("<cbc:ProfileID>").unwrap_or_default();
        let to = xml.find("</cbc:ProfileID>").unwrap_or_default();
        let xml = format!(
            "{}<cbc:ProfileID>urn:sample:process{}",
            &xml[..from],
            &xml[to..]
        );
        let path = written(&directory, "invoice.xml", xml.as_bytes())?;
        let id = id_of(drafted_from(&session, &path));
        for profile in [Profile::En16931, Profile::XRechnung] {
            let changed = change_profile(&session, id, profile);
            assert!(matches!(changed, EditOutcome::Changed { .. }));
            let process = session.held(id).and_then(|held| {
                super::conversion::judge(&held)
                    .invoice()
                    .and_then(|invoice| invoice.process_control.business_process.clone())
            });
            assert_eq!(process.as_deref(), Some("urn:sample:process"));
        }
        Ok(())
    }

    /// An e-invoice of the most values becomes a draft; one of a single value
    /// more is refused, and so is one of a few values that are too long. A large
    /// attached file is one value, and no text of the draft.
    #[test]
    fn an_e_invoice_becomes_a_draft_up_to_so_many_values() -> io::Result<()> {
        let directory = TempDir::new()?;
        let session = DraftSession::default();
        let long = "a".repeat(usize::try_from(LARGEST_DRAFT_BYTES).map_err(io::Error::other)?);
        let xml = |content: &str| {
            format!(
                "<Invoice xmlns=\"urn:oasis:names:specification:ubl:schema:xsd:Invoice-2\" \
                 xmlns:cac=\"urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2\" \
                 xmlns:cbc=\"urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2\">\
                 {content}</Invoice>"
            )
        };
        // Many in each line, as many groups would only slow the test down.
        let notes = |count: usize| {
            let lines: Vec<String> = vec![(); count]
                .chunks(100)
                .map(|of_line| {
                    let notes = "<cbc:Note>a</cbc:Note>".repeat(of_line.len());
                    format!("<cac:InvoiceLine>{notes}</cac:InvoiceLine>")
                })
                .collect();
            xml(&lines.concat())
        };
        let attached = xml(&format!(
            "<cac:AdditionalDocumentReference><cbc:ID>1</cbc:ID><cac:Attachment>\
             <cbc:EmbeddedDocumentBinaryObject filename=\"a.pdf\">{long}\
             </cbc:EmbeddedDocumentBinaryObject></cac:Attachment>\
             </cac:AdditionalDocumentReference>"
        ));
        // Values of attributes alone, which no text tells of.
        let units = "<cac:InvoiceLine><cbc:InvoicedQuantity unitCode=\"C62\"/></cac:InvoiceLine>"
            .repeat(super::MOST_VALUES + 1);
        let refused = DraftOutcome::Refused {
            refusal: DraftRefusal::InvoiceTooLarge,
        };
        for (name, content, made) in [
            ("most.xml", notes(super::MOST_VALUES), true),
            ("more.xml", notes(super::MOST_VALUES + 1), false),
            ("units.xml", xml(&units), false),
            ("attached.xml", attached, true),
            (
                "long.xml",
                xml(&format!("<cbc:Note>{long}</cbc:Note>")),
                false,
            ),
        ] {
            let path = written(&directory, name, content.as_bytes())?;
            let outcome = drafted_from(&session, &path);
            if made {
                assert!(matches!(outcome, DraftOutcome::Drafted { .. }), "{name}");
            } else {
                assert!(outcome == refused, "{name}");
            }
        }
        Ok(())
    }

    /// What the pages show otherwise is found when the draft is made and, from
    /// what the e-invoice stated, when it is opened again changed.
    #[test]
    fn pages_that_show_another_number_are_told_beside_the_draft() -> io::Result<()> {
        let directory = TempDir::new()?;
        let told_of = |session: &DraftSession, id| {
            let Some(held) = session.held(id) else {
                unreachable!("not held")
            };
            let stated = held.draft.values_of(bt::INVOICE_NUMBER).next();
            let stated = stated.map(|entry| entry.text.clone()).unwrap_or_default();
            let told: Vec<_> = held
                .page_differences
                .iter()
                .filter(|each| each.stated.term == bt::INVOICE_NUMBER)
                .map(|each| (each.stated.text.clone(), each.printed.text.clone()))
                .collect();
            (stated, told)
        };
        let xml = corpus(CII)?;
        let draft_of = |session: &DraftSession, page: &str| -> io::Result<_> {
            let pdf = pdf_showing(page, &[("factur-x.xml", &xml)]);
            let path = written(&directory, "invoice.pdf", &pdf)?;
            Ok(id_of(drafted_from(session, &path)))
        };
        let session = DraftSession::default();
        let id = draft_of(&session, &invoice_page("RE-1"))?;
        let (stated, told) = told_of(&session, id);
        assert_eq!(told, [(stated.clone(), "RE-1".to_owned())]);

        // Changed by the user, saved and opened again.
        let changed = change_value(&session, id, &number(), set("RE-1"));
        assert!(
            matches!(changed, EditOutcome::Changed { .. }),
            "{changed:?}"
        );
        let again = saved_and_opened(&session, id, &directory.path().join("draft.d2e"));
        assert_eq!(told_of(&session, again), ("RE-1".to_owned(), told));

        // Pages that show the same, and a page without text.
        for page in [&invoice_page(&stated), PAGE_WITHOUT_TEXT] {
            let session = DraftSession::default();
            let id = draft_of(&session, page)?;
            assert_eq!(told_of(&session, id), (stated.clone(), Vec::new()));
        }
        Ok(())
    }

    /// The differences to the pages the view of a draft shows: the business
    /// term, the occurrences its place stands in, the value of the e-invoice,
    /// and the one of the page.
    fn differences_shown(
        session: &DraftSession,
        id: DocumentId,
    ) -> Vec<(u16, Vec<usize>, String, String)> {
        let Some(held) = session.held(id) else {
            unreachable!("not held")
        };
        let slots = super::described(id, &held).slots;
        let shown = slots.into_iter().filter_map(|slot| {
            let within = slot
                .within
                .iter()
                .map(|each| each.occurrence.index)
                .collect();
            let difference = slot.page_difference?;
            assert!(difference.location.is_some(), "no place on the page");
            Some((slot.number, within, difference.stated, difference.printed))
        });
        shown.collect()
    }

    /// A difference shows as long as the value of the e-invoice stands, however
    /// it came to stand there again.
    #[test]
    fn a_difference_to_the_pages_shows_while_the_value_stands() -> io::Result<()> {
        let directory = TempDir::new()?;
        let session = DraftSession::default();
        let pdf = pdf_showing(&invoice_page("RE-1"), &[("factur-x.xml", &corpus(CII)?)]);
        let path = written(&directory, "invoice.pdf", &pdf)?;
        let id = id_of(drafted_from(&session, &path));
        let shown = differences_shown(&session, id);
        let [(term, _, stated, printed)] = &shown[..] else {
            unreachable!("{shown:?}")
        };
        assert_eq!((*term, printed.as_str()), (bt::INVOICE_NUMBER, "RE-1"));
        let change = |change| {
            let changed = change_value(&session, id, &number(), change);
            assert!(
                matches!(changed, EditOutcome::Changed { .. }),
                "{changed:?}"
            );
            differences_shown(&session, id)
        };
        // The value of the page, and one of neither.
        assert_eq!(change(set("RE-1")), []);
        let _undone = back_change(&session, id);
        assert_eq!(differences_shown(&session, id), shown);
        assert_eq!(change(set("RE-3")), []);
        // Typed again.
        assert_eq!(change(set(stated)), shown);
        // Taken out, the field stays, as the number is demanded, and is empty.
        assert_eq!(change(Change::Remove), []);
        let held = session.held(id).map(|held| super::described(id, &held));
        let stays = held.is_some_and(|draft| {
            let mut slots = draft.slots.iter();
            slots.any(|slot| slot.number == bt::INVOICE_NUMBER && slot.entries.is_empty())
        });
        assert!(stays, "the field of the number is gone");
        assert_eq!(change(Change::Restore), shown);
        let again = saved_and_opened(&session, id, &directory.path().join("draft.d2e"));
        assert_eq!(differences_shown(&session, again), shown);
        Ok(())
    }

    /// The difference of an account stays with the account that holds it, once
    /// the one before is gone, also in a draft opened again.
    #[test]
    fn a_difference_follows_its_account() -> io::Result<()> {
        const STATED: &str = "DK5000400440116243";
        const PRINTED: &str = "DE02120300000000202051";
        let directory = TempDir::new()?;
        let session = DraftSession::default();
        // Both accounts of the e-invoice are one.
        let xml = String::from_utf8(corpus(CII)?).map_err(io::Error::other)?;
        let account = |iban: &str| format!("<ram:IBANID>{iban}</ram:IBANID>");
        for iban in ["DK1212341234123412", "A"] {
            assert!(xml.contains(&account(iban)), "{iban}");
        }
        let xml = xml
            .replace(&account("DK1212341234123412"), &account(STATED))
            .replace(&account("A"), &account(STATED));
        let page = text_line_at(72.0, 760.0, &format!("IBAN: {PRINTED}"));
        let pdf = pdf_showing(&page, &[("factur-x.xml", xml.as_bytes())]);
        let path = written(&directory, "invoice.pdf", &pdf)?;
        let id = id_of(drafted_from(&session, &path));
        let at = |index| {
            let term = bt::PAYMENT_ACCOUNT_IDENTIFIER;
            vec![(term, vec![index], STATED.to_owned(), PRINTED.to_owned())]
        };
        assert_eq!(differences_shown(&session, id), at(0));
        let place = |index| NamedPlace {
            term: bt::PAYMENT_ACCOUNT_IDENTIFIER,
            within: vec![Named {
                group: bg::CREDIT_TRANSFER,
                index,
                id: Some(index),
            }],
        };
        // The first one changed, the difference stands at the second, which
        // still holds the value.
        let changed = change_value(&session, id, &place(0), set(PRINTED));
        assert!(
            matches!(changed, EditOutcome::Changed { .. }),
            "{changed:?}"
        );
        assert_eq!(differences_shown(&session, id), at(1));
        // The first one deleted, the second moves up, and the difference with it.
        let group = super::edit::NamedGroup {
            group: bg::CREDIT_TRANSFER,
            within: place(0).within,
        };
        let outcome = super::discard_group(&session, id, &group);
        assert!(
            matches!(outcome, EditOutcome::Changed { .. }),
            "{outcome:?}"
        );
        assert_eq!(differences_shown(&session, id), at(0));
        let again = saved_and_opened(&session, id, &directory.path().join("draft.d2e"));
        assert_eq!(differences_shown(&session, again), at(0));
        Ok(())
    }

    /// Of one PDF there may be a draft of its pages and one of the e-invoice
    /// embedded in it, each once.
    #[test]
    fn the_pages_and_the_e_invoice_of_a_pdf_are_a_draft_each() -> io::Result<()> {
        let directory = TempDir::new()?;
        let session = DraftSession::default();
        let pdf = pdf_with(&[("factur-x.xml", &corpus(CII)?)]);
        let path = written(&directory, "invoice.pdf", &pdf)?;
        let of_pages = id_of(draft_file(&session, Some(&path)));
        let of_invoice = id_of(drafted_from(&session, &path));
        assert_ne!(of_pages, of_invoice);
        assert_eq!(
            draft_file(&session, Some(&path)),
            DraftOutcome::Open {
                id: of_pages.number(),
                version: OpenVersion::Same,
            }
        );
        assert_eq!(
            drafted_from(&session, &path),
            DraftOutcome::Open {
                id: of_invoice.number(),
                version: OpenVersion::Same,
            }
        );
        // A draft file is one draft, whatever that was made from.
        let file = directory.path().join("draft.d2e");
        let opened = saved_and_opened(&session, of_invoice, &file);
        assert_eq!(
            draft_file(&session, Some(&file)),
            DraftOutcome::Open {
                id: opened.number(),
                version: OpenVersion::Same,
            }
        );
        Ok(())
    }

    // The table of version_of, row by row.
    #[test]
    fn a_draft_of_another_version_says_which_is_earlier() -> io::Result<()> {
        let directory = TempDir::new()?;
        let session = DraftSession::default();
        let (first, second) = (corpus(CII)?, [&corpus(CII)?[..], b"\n"].concat());
        let read = |content: &[u8]| -> io::Result<_> {
            let path = written(&directory, "invoice.xml", content)?;
            let Ok(document) = crate::checking::document::load(&path) else {
                unreachable!("not read")
            };
            Ok((path, document))
        };
        let (path, checked_first) = read(&first)?;
        let id = id_of(super::draft_invoice(&session, &path, &checked_first)).number();
        let (_, checked_second) = read(&second)?;
        let asked = |document| super::draft_invoice(&session, &path, document);
        let open = |version| DraftOutcome::Open { id, version };
        // The file holds the second version.
        assert_eq!(asked(&checked_first), open(OpenVersion::Same));
        assert_eq!(asked(&checked_second), open(OpenVersion::DraftEarlier));
        // It holds the first one again.
        let _again = read(&first)?;
        assert_eq!(asked(&checked_second), open(OpenVersion::CheckEarlier));
        written(&directory, "invoice.xml", b"<other/>")?;
        assert_eq!(asked(&checked_second), open(OpenVersion::Differs));
        std::fs::remove_file(&path)?;
        assert_eq!(asked(&checked_second), open(OpenVersion::Differs));
        Ok(())
    }

    /// The pages beside a draft are its e-invoice's as well: other pages are
    /// another version.
    #[test]
    fn other_pages_around_the_same_e_invoice_are_another_version() -> io::Result<()> {
        let directory = TempDir::new()?;
        let session = DraftSession::default();
        let pdf = |number: &str| -> io::Result<Vec<u8>> {
            Ok(pdf_showing(
                &invoice_page(number),
                &[("factur-x.xml", &corpus(CII)?)],
            ))
        };
        let path = written(&directory, "invoice.pdf", &pdf("RE-1")?)?;
        let id = id_of(super::draft_embedded(&session, &path)).number();
        written(&directory, "invoice.pdf", &pdf("RE-2")?)?;
        assert_eq!(
            super::draft_embedded(&session, &path),
            DraftOutcome::Open {
                id,
                version: OpenVersion::DraftEarlier
            }
        );
        Ok(())
    }

    /// What the interface is told of the source of a draft, also of one saved
    /// and opened again.
    #[test]
    fn a_draft_names_what_it_does_not_hold_of_its_e_invoice() -> io::Result<()> {
        let directory = TempDir::new()?;
        let session = DraftSession::default();
        let told = |id: DocumentId| {
            let draft = session.held(id).map(|held| super::described(id, &held));
            draft.map(|draft| (draft.made_from_invoice, draft.pdf))
        };
        let note = "<cac:AdditionalDocumentReference><cbc:ID>1</cbc:ID><cac:Attachment>\
             <cbc:EmbeddedDocumentBinaryObject mimeCode=\"application/pdf\" \
             filename=\"hours.pdf\">QQ==</cbc:EmbeddedDocumentBinaryObject>\
             </cac:Attachment></cac:AdditionalDocumentReference><cbc:Unknown>x</cbc:Unknown>";
        let content = format!(
            "<Invoice xmlns=\"urn:oasis:names:specification:ubl:schema:xsd:Invoice-2\" \
             xmlns:cac=\"urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2\" \
             xmlns:cbc=\"urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2\">\
             <cbc:CustomizationID>urn:other</cbc:CustomizationID>{note}</Invoice>"
        );
        let path = written(&directory, "invoice.xml", content.as_bytes())?;
        let id = id_of(drafted_from(&session, &path));
        let source = super::view::InvoiceSourceView {
            attachments: Vec::new(),
            document_files: vec![super::view::DocumentFileView {
                document: 0,
                name: "hours.pdf".to_owned(),
                missing: None,
            }],
            others: 1,
            specification: Some("urn:other".to_owned()),
            test: false,
            grouping_lines: Vec::new(),
        };
        assert_eq!(told(id), Some((Some(source.clone()), PdfKind::None)));
        let listed = session.held(id).and_then(|held| {
            let invoice = held.source.invoice()?;
            Some(super::view::UntakenList::of(invoice, &held))
        });
        let texts = listed.map(|list| {
            let texts = list.listed.into_iter().map(|each| each.text);
            (texts.collect::<Vec<_>>(), list.more)
        });
        assert_eq!(texts, Some((vec!["x".to_owned()], 0)));
        let again = saved_and_opened(&session, id, &directory.path().join("draft.d2e"));
        assert_eq!(told(again), Some((Some(source), PdfKind::None)));

        let pdf = invoice(&directory, "invoice.pdf", "RE-1")?;
        assert_eq!(
            told(drafted_id(&session, &pdf)),
            Some((None, PdfKind::Drawable))
        );
        Ok(())
    }

    /// A file attached to a line is one that is missing, too, and is named, not
    /// listed with all it holds; nor is any other long text.
    #[test]
    fn a_file_attached_to_a_line_is_named() -> io::Result<()> {
        let directory = TempDir::new()?;
        let session = DraftSession::default();
        let long = "QUJD".repeat(1000);
        let content = format!(
            "<Invoice xmlns=\"urn:oasis:names:specification:ubl:schema:xsd:Invoice-2\" \
             xmlns:cac=\"urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2\" \
             xmlns:cbc=\"urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2\">\
             <cac:InvoiceLine><cbc:ID>1</cbc:ID><cac:DocumentReference><cac:Attachment>\
             <cbc:EmbeddedDocumentBinaryObject filename=\"sheet.pdf\">{long}\
             </cbc:EmbeddedDocumentBinaryObject></cac:Attachment></cac:DocumentReference>\
             <cbc:Unknown>{long}</cbc:Unknown></cac:InvoiceLine></Invoice>"
        );
        let path = written(&directory, "invoice.xml", content.as_bytes())?;
        let id = id_of(drafted_from(&session, &path));
        let held = session.held(id);
        let told = held
            .as_ref()
            .and_then(|held| super::described(id, held).made_from_invoice);
        assert_eq!(
            told.map(|told| told.attachments),
            Some(vec!["sheet.pdf".to_owned()])
        );
        let longest = held
            .as_ref()
            .and_then(|held| Some(super::view::UntakenList::of(held.source.invoice()?, held)))
            .and_then(|list| list.listed.iter().map(|each| each.text.len()).max());
        assert!(longest.is_some_and(|longest| longest < long.len() / 4));
        Ok(())
    }

    // The table of grouping_lines, row by row.
    #[test]
    fn a_line_that_sums_up_others_is_named_while_both_stand() -> io::Result<()> {
        let directory = TempDir::new()?;
        let session = DraftSession::default();
        let line = |id: &str, parent: &str| {
            format!(
                "<ram:IncludedSupplyChainTradeLineItem><ram:AssociatedDocumentLineDocument>\
                 <ram:LineID>{id}</ram:LineID>{parent}\
                 </ram:AssociatedDocumentLineDocument></ram:IncludedSupplyChainTradeLineItem>"
            )
        };
        let part = "<ram:ParentLineID>A</ram:ParentLineID>";
        let lines = [
            line("0", ""),
            line("A", ""),
            line("A1", part),
            line("A2", part),
        ]
        .concat();
        let content = format!(
            "<rsm:CrossIndustryInvoice \
             xmlns:rsm=\"urn:un:unece:uncefact:data:standard:CrossIndustryInvoice:100\" \
             xmlns:ram=\"urn:un:unece:uncefact:data:standard:\
             ReusableAggregateBusinessInformationEntity:100\">\
             <rsm:SupplyChainTradeTransaction>{lines}</rsm:SupplyChainTradeTransaction>\
             </rsm:CrossIndustryInvoice>"
        );
        let path = written(&directory, "invoice.xml", content.as_bytes())?;
        let id = id_of(drafted_from(&session, &path));
        let named = || {
            let held = session.held(id)?;
            Some(
                super::described(id, &held)
                    .made_from_invoice?
                    .grouping_lines,
            )
        };
        // A line by its identifier in the draft.
        let at = |line: usize| {
            vec![super::numbering::Named {
                group: doc2einvoice_model::bg::LINE,
                index: line,
                id: Some(line),
            }]
        };
        let discard = |line: usize| {
            let group = super::edit::NamedGroup {
                group: doc2einvoice_model::bg::LINE,
                within: at(line),
            };
            let outcome = super::discard_group(&session, id, &group);
            assert!(
                matches!(outcome, EditOutcome::Changed { .. }),
                "line {line}"
            );
        };
        let whole = Some(vec!["A".to_owned()]);
        assert_eq!(named(), whole);
        // The lines after one that goes move up, and are still told apart.
        discard(0);
        assert_eq!(named(), whole);
        let identifier = NamedPlace {
            term: bt::INVOICE_LINE_IDENTIFIER,
            within: at(1),
        };
        let edited = Change::Set {
            text: "B".to_owned(),
            scheme: None,
        };
        let outcome = change_value(&session, id, &identifier, edited);
        assert!(matches!(outcome, EditOutcome::Changed { .. }));
        assert_eq!(named(), whole, "by the identifier of the e-invoice");
        discard(2);
        assert_eq!(named(), whole, "a part is left");
        discard(3);
        assert_eq!(named(), Some(Vec::new()), "no part is left");
        Ok(())
    }

    /// The lines are told apart by what was read of them, also where the draft
    /// file keeps no history, and with it no count of the lines that are gone.
    #[test]
    fn lines_that_sum_up_others_are_named_the_same_once_opened_again() -> io::Result<()> {
        let directory = TempDir::new()?;
        let line = |id: &str, whole: &str| {
            let whole = if whole.is_empty() {
                String::new()
            } else {
                format!("<ram:ParentLineID>{whole}</ram:ParentLineID>")
            };
            format!(
                "<ram:IncludedSupplyChainTradeLineItem><ram:AssociatedDocumentLineDocument>\
                 <ram:LineID>{id}</ram:LineID>{whole}\
                 </ram:AssociatedDocumentLineDocument></ram:IncludedSupplyChainTradeLineItem>"
            )
        };
        let lines = [("A", ""), ("A1", "A"), ("A2", "A"), ("B", ""), ("B1", "B")];
        let lines = lines.map(|(id, whole)| line(id, whole)).concat();
        let content = format!(
            "<rsm:CrossIndustryInvoice \
             xmlns:rsm=\"urn:un:unece:uncefact:data:standard:CrossIndustryInvoice:100\" \
             xmlns:ram=\"urn:un:unece:uncefact:data:standard:\
             ReusableAggregateBusinessInformationEntity:100\">\
             <rsm:SupplyChainTradeTransaction>{lines}</rsm:SupplyChainTradeTransaction>\
             </rsm:CrossIndustryInvoice>"
        );
        for with_history in [true, false] {
            let session = DraftSession::default();
            let path = written(&directory, "invoice.xml", content.as_bytes())?;
            let id = id_of(drafted_from(&session, &path));
            let named = |id: DocumentId| {
                let held = session.held(id)?;
                Some(
                    super::described(id, &held)
                        .made_from_invoice?
                        .grouping_lines,
                )
            };
            assert_eq!(named(id), Some(vec!["A".to_owned(), "B".to_owned()]));
            for line in [1, 2] {
                let group = super::edit::NamedGroup {
                    group: doc2einvoice_model::bg::LINE,
                    within: vec![super::numbering::Named {
                        group: doc2einvoice_model::bg::LINE,
                        index: line,
                        id: Some(line),
                    }],
                };
                let _outcome = super::discard_group(&session, id, &group);
            }
            let left = Some(vec!["B".to_owned()]);
            assert_eq!(named(id), left);
            let file = directory.path().join("draft.d2e");
            let saved = super::save_draft(&session, id, &file, with_history);
            assert!(matches!(saved, SaveOutcome::Saved { .. }));
            session.let_go(id);
            let again = id_of(draft_file(&session, Some(&file)));
            assert_eq!(named(again), left, "with its history: {with_history}");
        }
        Ok(())
    }

    /// The values of a draft held, each with where its e-invoice states it.
    fn stated(session: &DraftSession, id: DocumentId) -> Vec<doc2einvoice_model::Entry> {
        session
            .held(id)
            .map(|held| held.draft.entries.clone())
            .unwrap_or_default()
    }

    /// Where the e-invoice states the one value of a term at a line, or of the
    /// invoice itself.
    fn place_of(
        entries: &[doc2einvoice_model::Entry],
        term: u16,
        line: Option<usize>,
    ) -> Option<String> {
        entries
            .iter()
            .find(|entry| {
                entry.term == term && entry.within.first().map(|around| around.index) == line
            })
            .and_then(|entry| entry.stated_at.as_deref().map(str::to_owned))
    }

    /// Takes the first line out of a draft.
    fn without_first_line(session: &DraftSession, id: DocumentId) {
        let group = super::edit::NamedGroup {
            group: doc2einvoice_model::bg::LINE,
            within: vec![super::numbering::Named {
                group: doc2einvoice_model::bg::LINE,
                index: 0,
                id: Some(0),
            }],
        };
        let outcome = super::discard_group(session, id, &group);
        assert!(matches!(outcome, EditOutcome::Changed { .. }));
    }

    /// Where the e-invoice states a value stays with what was read, whatever the
    /// user does to it, and leads to the same line once others are gone, also
    /// where the draft file keeps no history.
    #[test]
    fn a_value_keeps_where_its_e_invoice_states_it() -> io::Result<()> {
        let directory = TempDir::new()?;
        for with_history in [true, false] {
            let session = DraftSession::default();
            let path = written(&directory, "invoice.xml", &corpus(XRECHNUNG)?)?;
            let id = id_of(drafted_from(&session, &path));
            let before = stated(&session, id);
            assert!(before.iter().all(|entry| entry.stated_at.is_some()));
            let of_number = Some("/Invoice[1]/ID[1]".to_owned());
            let at = |id| place_of(&stated(&session, id), bt::INVOICE_NUMBER, None);
            let set_aside = |id| {
                let held = session.held(id)?;
                let read: Vec<_> = held.read.values().flatten().cloned().collect();
                place_of(&read, bt::INVOICE_NUMBER, None)
            };
            assert_eq!(at(id), of_number);

            let change = |to: Change| {
                let outcome = change_value(&session, id, &number(), to);
                assert!(matches!(outcome, EditOutcome::Changed { .. }));
            };
            change(set("RE-2"));
            assert_eq!((at(id), set_aside(id)), (None, of_number.clone()));
            let _back = super::back_change(&session, id);
            assert_eq!(at(id), of_number, "undone");
            change(set("RE-3"));
            change(Change::Restore);
            assert_eq!(at(id), of_number, "brought back");
            change(set("RE-4"));

            let second = place_of(&before, bt::ITEM_NAME, Some(1));
            assert!(second.is_some());
            without_first_line(&session, id);
            let first = |id| place_of(&stated(&session, id), bt::ITEM_NAME, Some(0));
            assert_eq!(first(id), second);

            let file = directory.path().join("draft.d2e");
            let saved = super::save_draft(&session, id, &file, with_history);
            assert!(matches!(saved, SaveOutcome::Saved { .. }));
            session.let_go(id);
            let again = id_of(draft_file(&session, Some(&file)));
            assert_eq!(first(again), second, "with its history: {with_history}");
            assert_eq!((at(again), set_aside(again)), (None, of_number));
        }
        Ok(())
    }

    // The table of stated_place.
    #[test]
    fn a_place_is_told_by_the_field_and_the_order_of_its_values() -> io::Result<()> {
        let directory = TempDir::new()?;
        let session = DraftSession::default();
        let path = written(&directory, "invoice.xml", &corpus(XRECHNUNG)?)?;
        let id = id_of(drafted_from(&session, &path));
        let at = |id: DocumentId, place: &NamedPlace, value: usize| {
            session
                .held(id)
                .and_then(|held| super::stated_place(&held, place, value))
        };
        let item = |line: usize| NamedPlace {
            term: bt::ITEM_NAME,
            within: vec![super::numbering::Named {
                group: doc2einvoice_model::bg::LINE,
                index: line,
                id: Some(line),
            }],
        };
        let of_number = Some("/Invoice[1]/ID[1]".to_owned());
        assert_eq!(at(id, &number(), 0), of_number);
        assert_eq!(at(id, &number(), 1), None, "behind the last");
        for change in [set("RE-2"), Change::Remove] {
            let _changed = change_value(&session, id, &number(), change);
            assert_eq!(at(id, &number(), 0), of_number);
        }
        let (first, second) = (at(id, &item(0), 0), at(id, &item(1), 0));
        assert!(first.is_some() && second.is_some() && first != second);
        without_first_line(&session, id);
        assert_eq!(at(id, &item(1), 0), second, "moved up");
        assert_eq!(at(id, &item(0), 0), None, "gone");
        assert_eq!(at(id, &item(7), 0), None, "never there");
        let typed = NamedPlace {
            term: bt::PROJECT_REFERENCE,
            within: Vec::new(),
        };
        let _typed = change_value(&session, id, &typed, set("P-1"));
        assert_eq!(at(id, &typed, 0), None);
        let pages = drafted_id(&session, &invoice(&directory, "invoice.pdf", "RE-1")?);
        assert_eq!(at(pages, &number(), 0), None);
        Ok(())
    }

    /// The entry of a draft file named, as text.
    fn part_of(file: &[u8], part: &str) -> io::Result<String> {
        let found = std::cell::RefCell::new(String::new());
        super::saved::with_entries(file, |name, bytes| {
            if name == part {
                *found.borrow_mut() = String::from_utf8_lossy(&bytes).into_owned();
            }
            bytes
        })?;
        Ok(found.into_inner())
    }

    /// The draft of an e-invoice may be large: neither it nor its history is
    /// written with white space, as those of a draft read from pages are.
    #[test]
    fn a_history_is_written_as_its_draft_is() -> io::Result<()> {
        let directory = TempDir::new()?;
        let session = DraftSession::default();
        let path = written(&directory, "invoice.xml", &corpus(XRECHNUNG)?)?;
        let of_invoice = id_of(drafted_from(&session, &path));
        let of_pages = drafted_id(&session, &invoice(&directory, "invoice.pdf", "RE-1")?);
        for (id, spaced) in [(of_invoice, false), (of_pages, true)] {
            let _changed = change_value(&session, id, &number(), set("RE-2"));
            let file = directory.path().join("draft.d2e");
            let saved = super::save_draft(&session, id, &file, true);
            assert!(matches!(saved, SaveOutcome::Saved { .. }));
            session.let_go(id);
            for part in ["draft.json", "history.json"] {
                let text = part_of(&fs::read(&file)?, part)?;
                assert!(!text.is_empty(), "{part}");
                assert_eq!(text.contains('\n'), spaced, "{part}");
            }
            fs::remove_file(&file)?;
        }
        Ok(())
    }

    // The table of history::share_places. Places that cannot be read in the
    // draft alone, or in its history alone, cost nothing: the history is taken
    // up, and the other part of the file names them, also once its steps are
    // undone.
    #[test]
    fn places_damaged_in_one_part_of_a_file_are_those_of_the_other() -> io::Result<()> {
        let directory = TempDir::new()?;
        let session = DraftSession::default();
        let path = written(&directory, "invoice.xml", &corpus(XRECHNUNG)?)?;
        let id = id_of(drafted_from(&session, &path));
        let _changed = change_value(&session, id, &number(), set("RE-2"));
        without_first_line(&session, id);
        let file = directory.path().join("draft.d2e");
        let saved = super::save_draft(&session, id, &file, true);
        assert!(matches!(saved, SaveOutcome::Saved { .. }));
        let steps = session.held(id).map(|held| held.history.steps().len());
        session.let_go(id);

        // The draft as it is opened, and after each of its two steps is undone:
        // what stands there and what is set aside.
        let seen = || {
            let id = id_of(draft_file(&session, Some(&file)));
            let all = || {
                session.held(id).map(|held| {
                    assert_eq!(Some(held.history.steps().len()), steps);
                    assert!(held.history_unread.is_none());
                    (held.draft.entries.clone(), held.read.clone())
                })
            };
            let opened = all();
            let _line = super::back_change(&session, id);
            let first = all();
            let _number = super::back_change(&session, id);
            let second = all();
            session.let_go(id);
            [opened, first, second]
        };
        let whole = fs::read(&file)?;
        let as_written = seen();
        let unreadable = "\"statedAt\":7,\"other\":\"/Invoice";
        let elsewhere = "\"statedAt\":\"/Other";
        for (damaged, by) in [
            ("draft.json", unreadable),
            ("history.json", unreadable),
            ("history.json", elsewhere),
        ] {
            let changed =
                super::saved::with_entries(&whole, |name, bytes| match String::from_utf8(bytes) {
                    Ok(text) if name == damaged => {
                        text.replace("\"statedAt\":\"/Invoice", by).into_bytes()
                    }
                    Ok(text) => text.into_bytes(),
                    Err(error) => error.into_bytes(),
                })?;
            assert!(changed != whole, "{damaged} names places");
            fs::write(&file, changed)?;
            for (at, (now, then)) in seen().iter().zip(&as_written).enumerate() {
                assert!(now == then, "{damaged}, {by}: {at} steps undone");
            }
        }
        Ok(())
    }

    /// The XML of a draft is shown as that of a check: from the text both share,
    /// without the mark in front of the file, and cut once for every look. A
    /// draft file keeps the mark.
    #[test]
    fn the_xml_of_a_draft_is_shown_without_its_mark() -> io::Result<()> {
        let directory = TempDir::new()?;
        let session = DraftSession::default();
        let marked = ["\u{FEFF}".as_bytes(), &corpus(CII)?].concat();
        let path = written(&directory, "invoice.xml", &marked)?;
        let Ok(document) = crate::checking::document::load(&path) else {
            unreachable!("not read")
        };
        let id = id_of(super::draft_invoice(&session, &path, &document));
        let text = session.held(id).and_then(|held| {
            held.source
                .invoice()
                .map(|source| std::sync::Arc::clone(&source.text))
        });
        assert!(text.is_some_and(|text| std::sync::Arc::ptr_eq(&text, &document.text)));

        let first = session.xml(id);
        let lines = |xml: &Option<crate::checking::lines::ShownXml>| {
            let cut = xml.as_ref()?.lines().ok()?;
            Some((std::ptr::from_ref(cut), cut.lines().len()))
        };
        let seen = lines(&first);
        assert!(seen.is_some_and(|(_, count)| count > 1));
        assert_eq!(lines(&session.xml(id)), seen, "cut once");

        let again = saved_and_opened(&session, id, &directory.path().join("draft.d2e"));
        assert_eq!(
            lines(&session.xml(again)).map(|(_, count)| count),
            seen.map(|(_, count)| count)
        );
        let held = session.held(again);
        let kept = held.as_ref().and_then(|held| held.source.invoice());
        assert!(
            kept.is_some_and(|source| *source.xml() == *marked),
            "the mark is lost, or the XML another"
        );

        let pdf = invoice(&directory, "invoice.pdf", "RE-1")?;
        assert!(session.xml(drafted_id(&session, &pdf)).is_none());
        session.let_go(again);
        assert!(session.xml(again).is_none());
        Ok(())
    }

    /// A PDF that was changed after the question about it is not drafted.
    #[test]
    fn an_embedded_e_invoice_gone_since_is_refused() -> io::Result<()> {
        let directory = TempDir::new()?;
        let session = DraftSession::default();
        let held = written(
            &directory,
            "invoice.pdf",
            &pdf_with(&[("factur-x.xml", &corpus(CII)?)]),
        )?;
        assert!(matches!(
            super::draft_embedded(&session, &held),
            DraftOutcome::Drafted { .. }
        ));
        let gone = invoice(&directory, "gone.pdf", "RE-1")?;
        assert_eq!(
            super::draft_embedded(&session, &gone),
            DraftOutcome::Refused {
                refusal: DraftRefusal::Unreadable
            }
        );
        Ok(())
    }

    /// The pages beside the draft of an e-invoice are only shown: a scan has
    /// them too, and a draft stands without any.
    #[test]
    fn an_e_invoice_in_a_scan_becomes_a_draft_and_is_opened_again() -> io::Result<()> {
        let directory = TempDir::new()?;
        let session = DraftSession::default();
        let scan = pdf_showing(PAGE_WITHOUT_TEXT, &[("factur-x.xml", &corpus(CII)?)]);
        let path = written(&directory, "scan.pdf", &scan)?;
        assert!(matches!(
            draft_file(&session, Some(&path)),
            DraftOutcome::Refused {
                refusal: DraftRefusal::NoText
            }
        ));
        let id = id_of(drafted_from(&session, &path));
        let again = saved_and_opened(&session, id, &directory.path().join("scan.d2e"));
        let Some(opened) = session.held(again) else {
            unreachable!("not held")
        };
        assert_eq!(opened.pages.len(), 1);
        assert_eq!(
            opened.source.pdf().map(|pdf| pdf.as_slice()),
            Some(scan.as_slice())
        );
        Ok(())
    }

    /// A draft larger than its file is opened with again is not saved, and is
    /// backed up no more until it is changed: both are told.
    #[test]
    fn a_draft_too_large_for_its_file_is_told_so() -> io::Result<()> {
        let directory = TempDir::new()?;
        let session = DraftSession::default();
        let id = drafted_id(&session, &invoice(&directory, "invoice.pdf", "RE-1")?);
        let _changed = change_value(&session, id, &number(), set("RE-2"));
        let largest = usize::try_from(LARGEST_DRAFT_BYTES).map_err(io::Error::other)?;
        let _large = session.change(id, |held| {
            held.draft.entries[0].text = "a".repeat(largest);
        });
        let path = directory.path().join("draft.d2e");
        assert_eq!(
            super::save_draft(&session, id, &path, true),
            SaveOutcome::Failed {
                reason: SaveFailure::TooLarge
            }
        );
        assert!(!path.exists());
        let backups = super::backup::Backups::open(Some(directory.path().join("backups")));
        // It is not written: a backup left behind would stay.
        assert!(!backups.write_now(&session, id, true));
        let note = |held: &mut super::session::Held| HistoryNote::of(held);
        assert_eq!(
            session.change(id, note).flatten(),
            Some(HistoryNote::NoBackup)
        );
        Ok(())
    }

    /// What of a file is too large is told with the limit of that: a PDF with
    /// that of a PDF, a draft file with that of the part.
    #[test]
    fn a_file_too_large_is_told_with_its_own_limit() -> io::Result<()> {
        let directory = TempDir::new()?;
        let largest = super::document::largest_bytes();
        let pdf = directory.path().join("large.pdf");
        fs::write(&pdf, b"%PDF-1.7")?;
        fs::OpenOptions::new()
            .write(true)
            .open(&pdf)?
            .set_len(largest + 1)?;
        assert_eq!(
            draft_file(&DraftSession::default(), Some(&pdf)),
            DraftOutcome::Refused {
                refusal: DraftRefusal::TooLarge {
                    limit_bytes: largest
                }
            }
        );
        Ok(())
    }
}
