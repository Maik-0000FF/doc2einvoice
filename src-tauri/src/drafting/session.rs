// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The drafts the window is working on, one for each of its tabs.
//!
//! The drafts live here, not in the user interface: the interface shows them
//! and asks for changes, so that there is one copy of each and one place that
//! says where a value came from.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use doc2einvoice_extract::PageDifference;
use doc2einvoice_model::{Draft, DraftSource, Entry};
use doc2einvoice_validation::Profile;

use super::conversion::DEFAULT_PROFILE;
use super::edit::Slot;
use super::history::{Content, History, StepsNow};
use super::legal::{self, TaxLawChoice};
use super::numbering::Numbering;
use super::pages::Original;
use super::saved_history::HistoryDropped;
use super::source::Source;
use super::text::PageText;
use super::view::DraftPage;
use crate::checking::embedded::EmbeddedNote;
use crate::checking::lines::ShownXml;
use crate::documents::{DocumentId, normalized};
use crate::file::FileStamp;

/// A draft with the file it was read from, and what the user changed of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Held {
    /// The name of the file, without its directory.
    pub file_name: String,
    /// The pages of the file: their size, and what the reader left out.
    pub pages: Vec<DraftPage>,
    /// What the draft was made from, kept whole, so that it is saved with it
    /// whether pages of it can be drawn or not.
    pub source: Source,
    /// The file as it was read, to draw its pages from; none where it was
    /// not kept, as in tests of the draft alone.
    pub original: Option<Arc<Original>>,
    /// The text of each page, to lay over the drawn page in the view; none
    /// where it was not kept, as in tests of the draft alone.
    pub text: Arc<Vec<PageText>>,
    /// Where the pages show another value than the e-invoice the draft was
    /// made from stated: of its values as they were read, whatever the user
    /// changed since. None for a draft read from pages, or where the pages
    /// cannot be read. It is not saved, but found anew from the two.
    pub page_differences: Arc<Vec<PageDifference>>,
    /// The values as they stand now: what was found on the pages, with what
    /// the user changed in its place. Only this is made into an invoice.
    pub draft: Draft,
    /// What stood at a place before the user first changed it there, for a
    /// place the user changed: the values found there, or nothing if none
    /// were. It is shown beside the value of the user and brought back on
    /// request, and never made into an invoice.
    pub read: BTreeMap<Slot, Vec<Entry>>,
    /// The places the user added to fill them. An added place is shown though
    /// it holds nothing, and it is never made into an invoice empty.
    pub added: BTreeSet<Slot>,
    /// The profile the invoice is written for.
    pub profile: Profile,
    /// The tax law the invoice is checked against, as the user chose it.
    pub tax_law: TaxLawChoice,
    /// The name of a tax law the draft file chose that this version does not
    /// know, written back on saving until the user chooses a law.
    pub tax_law_unread: Option<String>,
    /// The country whose law was found last while the tax law is chosen
    /// automatically: its law is checked on while nothing names a country
    /// ([`legal::law_check`]). It is saved with the draft.
    pub law_kept: Option<String>,
    /// How often the draft was changed since it was read: its values, its
    /// profile or its tax law.
    pub revision: u64,
    /// The draft file the draft was saved to or opened from last; none while
    /// it was never saved.
    pub saved_as: Option<PathBuf>,
    /// The revision the draft had when it was saved or opened from a draft
    /// file last; that of a draft just read while it was never saved. A
    /// draft of another revision has changes that are not saved.
    pub saved_revision: u64,
    /// What the draft held when it was saved or opened from a draft file
    /// last, or read while it was never saved: a draft changed back to it
    /// has nothing unsaved. None for a draft taken up from its backup, as
    /// what its file holds is not known.
    pub saved_content: Option<Arc<Content>>,
    /// How the steps of the history stood then, beside the values: a step
    /// moved, suppressed or deleted since is not saved either. Where the
    /// history was too large for the file and left out, they are noted all
    /// the same: saving again would keep no more of them, and
    /// [`Held::history_left_out`] says that they are missing. So are they where
    /// the user chose to leave it out. None where the content is none.
    pub saved_steps: Option<Arc<StepsNow>>,
    /// Why the history its draft file keeps was not taken up when it was
    /// opened: saving over that file loses it, which is asked first. None
    /// where it was taken up, there was none, or the draft was saved since.
    pub history_unread: Option<HistoryDropped>,
    /// Whether its own history was left out when it was saved last, being too
    /// large for the file.
    pub history_left_out: bool,
    /// What of it was too large for its backup, when that was due last.
    pub backup_lacks: BackupLacks,
    /// The changes made of the draft while it is open, to be undone and done
    /// again.
    pub history: History,
    /// How the occurrences of its groups are counted while it is open.
    pub numbering: Numbering,
    /// What the draft file was like when the draft was opened from it or
    /// saved to it last; none where that is not known, as for a draft taken
    /// up from its backup.
    pub saved_stamp: Option<FileStamp>,
    /// What the PDF embeds in the way of an invoice that is not checked, noted
    /// when it was read; none for a draft opened from its draft file.
    pub embedded: Option<EmbeddedNote>,
    /// Whether the draft was opened read-only: another window held its
    /// draft file. It is never saved over that file and holds no lock on
    /// it; saving asks for a new file, and the draft is its own from then.
    pub read_only: bool,
}

/// What of a draft its backup does not hold, being too large for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupLacks {
    /// Nothing.
    Nothing,
    /// Its history.
    History,
    /// The draft itself: no backup was written of it as it stands.
    Draft,
}

impl Held {
    /// A draft just read from the PDF named, given as it was read, not
    /// changed yet, written for the profile every draft starts with.
    #[must_use]
    pub fn read_from(
        file_name: String,
        source: Arc<Vec<u8>>,
        pages: Vec<DraftPage>,
        draft: Draft,
    ) -> Self {
        Self::made_from(file_name, Source::Pages(source), pages, draft)
    }

    /// A draft just made from what is named, not changed yet, written for the
    /// profile every draft starts with.
    #[must_use]
    pub fn made_from(
        file_name: String,
        source: Source,
        pages: Vec<DraftPage>,
        draft: Draft,
    ) -> Self {
        let read = Self {
            file_name,
            pages,
            source,
            original: None,
            text: Arc::new(Vec::new()),
            page_differences: Arc::new(Vec::new()),
            draft,
            read: BTreeMap::new(),
            added: BTreeSet::new(),
            profile: DEFAULT_PROFILE,
            tax_law: TaxLawChoice::Automatic,
            tax_law_unread: None,
            law_kept: None,
            revision: FIRST_REVISION,
            saved_as: None,
            saved_revision: FIRST_REVISION,
            saved_content: None,
            saved_steps: None,
            history_unread: None,
            history_left_out: false,
            backup_lacks: BackupLacks::Nothing,
            history: History::default(),
            numbering: Numbering::default(),
            saved_stamp: None,
            embedded: None,
            read_only: false,
        };
        let mut read = read;
        // What the PDF named is found as soon as it is read, so that the
        // first change, deleting that country, keeps its law.
        read.keep_law();
        read.with_nothing_unsaved()
    }

    /// The draft with what it holds now noted as what is saved, as it is
    /// when just read or opened from its draft file.
    #[must_use]
    pub fn with_nothing_unsaved(mut self) -> Self {
        self.saved_revision = self.revision;
        self.saved_content = Some(Arc::new(Content::of(&self)));
        self.saved_steps = Some(Arc::new(self.history.steps_now()));
        self
    }

    /// Whether the draft has changes that are not saved: it holds something
    /// else than when it was saved or opened, or, if it never was, read, or
    /// its history stands otherwise.
    ///
    /// While a step is revised, the view shows the draft with the marker just
    /// behind it; what is saved is the draft once the revising is left. The
    /// steps alone tell that: made of the same base, the same steps leave the
    /// same draft, so none has to be made again to compare what it holds.
    ///
    /// | The draft                                        | Unsaved |
    /// |--------------------------------------------------|---------|
    /// | not changed since it was saved, opened or read   | no      |
    /// | changed since                                    | yes     |
    /// | changed, and every change undone                 | no      |
    /// | changed, undone, and done again                  | yes     |
    /// | changed, saved, and the change undone            | yes     |
    /// | taken up from its backup, whatever it holds      | yes     |
    /// | a step moved, suppressed or deleted, the values  | yes     |
    /// | as they were, also one behind the marker         |         |
    /// | the step moved back                              | no      |
    /// | the marker moved before steps: the values as     | yes     |
    /// | they were, the steps behind it go into the file  |         |
    /// | a step taken up to be revised, nothing changed   | no      |
    /// | a step revised, its field changed                | yes     |
    /// | a step revised, its field changed and back again | no      |
    /// | the same, the step taken up anew in between      | no      |
    /// | saved while a step is revised: the revising is   | no      |
    /// | left once the file is written                    |         |
    /// | saved, the history too large and left out, a     | no      |
    /// | step revised or not                              |         |
    /// | saved so, then a change undone                   | yes     |
    #[must_use]
    pub fn unsaved(&self) -> bool {
        if self.revision == self.saved_revision {
            return false;
        }
        let steps_differ = self
            .saved_steps
            .as_ref()
            .is_none_or(|saved| !self.history.stands_as(saved));
        let content_differs = || {
            self.saved_content
                .as_ref()
                .is_none_or(|saved| !saved.same_as(&Content::of(self)))
        };
        steps_differ || (!self.history.is_revising() && content_differs())
    }

    /// The draft with the text of its pages, kept for the view.
    #[must_use]
    pub fn with_text(mut self, text: Vec<PageText>) -> Self {
        self.text = Arc::new(text);
        self
    }

    /// The draft with the file it was read from, kept to draw its pages.
    #[must_use]
    pub fn with_original(mut self, original: Original) -> Self {
        self.original = Some(Arc::new(original));
        self
    }

    /// Counts a change of the draft.
    pub fn count_change(&mut self) {
        self.revision = self.revision.saturating_add(1);
        self.keep_law();
    }

    /// Notes the country the draft names now, if any, as the one found last.
    pub fn keep_law(&mut self) {
        if let legal::Detected::Country(country, _) = legal::detected(&self.draft.entries) {
            self.law_kept = Some(country);
        }
    }

    /// Writes the draft for a profile. Returns whether that changed it.
    pub fn write_for(&mut self, profile: Profile) -> bool {
        let changed = self.profile != profile;
        if changed {
            self.profile = profile;
            self.count_change();
        }
        changed
    }

    /// Checks the draft against the tax law chosen. Returns whether that
    /// changed it: a choice the draft file named and this version does not
    /// know is given up by any choice, automatic as well, as the status bar
    /// names it and the user chose on seeing it.
    pub fn check_by(&mut self, tax_law: TaxLawChoice) -> bool {
        let changed = self.tax_law != tax_law || self.tax_law_unread.is_some();
        if changed {
            self.tax_law = tax_law;
            self.tax_law_unread = None;
            self.count_change();
        }
        changed
    }
}

/// The revision of a draft that was not changed since it was read.
pub const FIRST_REVISION: u64 = 0;

/// How the state of the revision and of saving of a draft looks at a moment:
/// its revision, and whether it has changes that are not saved.
pub type Standing = (u64, bool);

/// A draft held, with the files it stands for.
///
/// The draft is behind a lock of its own: a change of one draft never waits
/// for a change of another, and a change that fails costs only its draft.
/// Its files lie beside it in the table, as [`normalized`] names them, so
/// that a file is looked up without waiting for any change of a draft.
#[derive(Debug)]
struct Kept {
    draft: Arc<Mutex<Held>>,
    /// The XML of the e-invoice the draft was made from, to be shown; none for
    /// one read from printed pages. It never changes, so that a look at it waits
    /// for no change of the draft.
    xml: Option<ShownXml>,
    /// The file the user opened the draft from; none for a draft taken up from
    /// a backup, whose file the user never chose.
    opened_from: Option<OpenedFrom>,
    /// The draft file the draft was saved to or opened from last.
    saved_as: Option<PathBuf>,
    /// The file the draft is being saved to, reserved until it is written
    /// or not ([`DraftSession::reserve`]).
    reserved: Option<PathBuf>,
}

/// The file a draft was opened from.
#[derive(Debug)]
struct OpenedFrom {
    path: PathBuf,
    /// What of it the draft was made from; none for a draft file, which holds
    /// one draft whatever that was made from.
    made_from: Option<DraftSource>,
}

impl Kept {
    /// Whether the file at `path`, as [`normalized`] names it, is one the
    /// draft stands for or reserved.
    fn is_at(&self, path: &Path) -> bool {
        self.opened_from
            .as_ref()
            .is_some_and(|opened| opened.path == path)
            || self.is_saved_at(path)
    }

    /// Whether the draft is the one opened again where that file is opened to
    /// make a draft of what is named: of a PDF an e-invoice is embedded in
    /// there may be two, one of its pages and one of the e-invoice.
    ///
    /// | The draft held                             | Opened as       | The same |
    /// |--------------------------------------------|-----------------|----------|
    /// | made from the pages of the file            | its pages       | yes      |
    /// | made from the pages of the file            | its e-invoice   | no       |
    /// | made from the e-invoice of the file        | its pages       | no       |
    /// | opened from that draft file, saved to it,  | either          | yes      |
    /// | or being saved to it                       |                 |          |
    fn stands_for(&self, path: &Path, made_from: DraftSource) -> bool {
        self.opened_from.as_ref().is_some_and(|opened| {
            opened.path == path && opened.made_from.is_none_or(|own| own == made_from)
        }) || self.is_saved_at(path)
    }

    fn is_saved_at(&self, path: &Path) -> bool {
        [&self.saved_as, &self.reserved]
            .into_iter()
            .any(|own| own.as_deref() == Some(path))
    }
}

/// What reserving a file to save a draft to answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reserved {
    /// The file is the draft's to be saved to.
    Yes,
    /// Another draft stands for the file or reserved it.
    Taken(DocumentId),
    /// The draft is not held.
    Closed,
}

/// The drafts that are held, each by the identifier of its document.
///
/// | Request for a draft                          | Held afterwards                     |
/// |----------------------------------------------|-------------------------------------|
/// | a file is chosen and a draft is made         | the new draft beside the others     |
/// | two dialogs at once, both choose a file      | two drafts, under two identifiers   |
/// | a file is chosen and refused                 | the drafts held before, untouched   |
/// | the dialog returns no path                   | the same, as for a refused file     |
/// | the reading of a file fails in the program   | the same                            |
/// | the file is one a draft was opened from or   | nothing new: the answer names the   |
/// | saved to (the same once links are followed)  | draft held; the file is not read    |
/// | a draft whose file another draft stands for  | not held: two tabs never hold one   |
/// | (opened from or saved to)                    | file                                |
/// | the e-invoice of a PDF whose pages a draft   | the new draft beside that one       |
/// | is held of, or the other way round           |                                     |
///
/// | Change of a draft                            | Done                                |
/// |----------------------------------------------|-------------------------------------|
/// | of a draft held                              | yes                                 |
/// | of a draft let go, or never held             | no: it is closed                    |
/// | of one draft while another is changed        | yes, neither waits for the other    |
/// | a thread failed while it changed a draft     | that draft is let go, the others    |
/// |                                              | stay as they were                   |
/// | letting go of a draft                        | that one goes; an unknown one: none |
///
/// The table of the drafts is locked only to look up, put in or take out a
/// draft and to note its files, never while a draft is changed or its lock
/// is waited for: a lock of the table that a failing thread left behind
/// holds a table that is whole all the same, and is taken up.
#[derive(Debug, Default)]
pub struct DraftSession(Mutex<BTreeMap<DocumentId, Kept>>);

impl DraftSession {
    /// Holds the draft of a document beside the others, as opened by the
    /// user from the file at `opened_from`, if any, unless another draft
    /// stands for its file or for its draft file meanwhile: that one is
    /// named then, and the draft is handed back. Looking and putting in
    /// happen under one lock, so that two requests for one file never hold
    /// it twice.
    ///
    /// # Errors
    ///
    /// The identifier of the draft held for the same file, with the draft
    /// that was not held.
    pub fn hold(
        &self,
        id: DocumentId,
        held: Held,
        opened_from: Option<&Path>,
    ) -> Result<(), (DocumentId, Box<Held>)> {
        let opened_from = opened_from.map(normalized);
        let saved_as = held.saved_as.as_deref().map(normalized);
        let mut drafts = self.drafts();
        let made_from = held.source.kind();
        let taken = [&opened_from, &saved_as]
            .into_iter()
            .flatten()
            .find_map(|path| open_at(&drafts, path, made_from));
        if let Some(open) = taken {
            return Err((open, Box::new(held)));
        }
        drafts.insert(
            id,
            Kept {
                xml: held
                    .source
                    .invoice()
                    .map(|invoice| ShownXml::of(Arc::clone(&invoice.text))),
                draft: Arc::new(Mutex::new(held)),
                opened_from: opened_from.map(|path| OpenedFrom {
                    made_from: (saved_as.as_ref() != Some(&path)).then_some(made_from),
                    path,
                }),
                saved_as,
                reserved: None,
            },
        );
        Ok(())
    }

    /// The draft held for the file at `path`, if one was made from what is
    /// named of it, opened from it or saved to it last.
    #[must_use]
    pub fn open_at(&self, path: &Path, made_from: DraftSource) -> Option<DocumentId> {
        let path = normalized(path);
        open_at(&self.drafts(), &path, made_from)
    }

    /// Reserves the file at `path` for the draft named to be saved to: from
    /// now until [`Self::saved_to`] or [`Self::release`], no other draft is
    /// held for it or saved to it. Looking and reserving happen under one
    /// lock, so that two drafts saved to one new file at once never both get
    /// it.
    ///
    /// | The file at `path`                           | Answer                  |
    /// |----------------------------------------------|-------------------------|
    /// | stood for by no other draft, nor reserved    | reserved                |
    /// | the draft named stands for it already        | reserved                |
    /// | another draft stands for it or reserved it   | taken: by that draft    |
    /// | the draft named is not held                  | closed                  |
    #[must_use]
    pub fn reserve(&self, id: DocumentId, path: &Path) -> Reserved {
        let path = normalized(path);
        let mut drafts = self.drafts();
        if let Some((other, _)) = drafts
            .iter()
            .find(|(each, entry)| **each != id && entry.is_at(&path))
        {
            return Reserved::Taken(*other);
        }
        drafts.get_mut(&id).map_or(Reserved::Closed, |entry| {
            entry.reserved = Some(path);
            Reserved::Yes
        })
    }

    /// Lets go of the file the draft named reserved: it was not saved there.
    pub fn release(&self, id: DocumentId) {
        if let Some(entry) = self.drafts().get_mut(&id) {
            entry.reserved = None;
        }
    }

    /// Notes that the draft named was saved to the draft file at `path`, as
    /// `written` holds it: it stands for that file from now on in place of
    /// the one it reserved, and has no changes that are not saved unless it
    /// was changed since; `stamp` is what the file is like as written.
    /// Answers the draft as it is now; nothing if it is not held.
    pub fn saved_to(
        &self,
        id: DocumentId,
        path: &Path,
        written: &Held,
        stamp: Option<FileStamp>,
    ) -> Option<Held> {
        let normalized = normalized(path);
        let content = Arc::new(Content::of(written));
        let steps = Arc::new(written.history.steps_now());
        {
            let mut drafts = self.drafts();
            let entry = drafts.get_mut(&id)?;
            entry.saved_as = Some(normalized);
            entry.reserved = None;
        }
        self.change(id, |held| {
            held.saved_as = Some(path.to_path_buf());
            held.saved_revision = written.revision;
            held.saved_content = Some(content);
            held.saved_steps = Some(steps);
            held.saved_stamp = stamp;
            // Saved to a file of its own: the draft is no longer read-only.
            held.read_only = false;
            held.clone()
        })
    }

    /// The draft files the drafts held stand for and may be saved to: each
    /// one's draft file, except that of a draft opened read-only. The table
    /// is not held while the drafts are looked at.
    #[must_use]
    pub fn lockable(&self) -> BTreeSet<PathBuf> {
        let kept: Vec<_> = self
            .drafts()
            .values()
            .filter_map(|entry| Some((Arc::clone(&entry.draft), entry.saved_as.clone()?)))
            .collect();
        kept.into_iter()
            .filter(|(draft, _)| draft.lock().is_ok_and(|held| !held.read_only))
            .map(|(_, path)| path)
            .collect()
    }

    /// Whether any draft is held: closing the window may lose what was
    /// entered into one.
    #[must_use]
    pub fn holds(&self) -> bool {
        !self.drafts().is_empty()
    }

    /// The identifiers of the drafts held, in the order they were named.
    #[must_use]
    pub fn ids(&self) -> Vec<DocumentId> {
        self.drafts().keys().copied().collect()
    }

    /// Lets go of every draft held: the window holds none of them any more.
    /// Their backups are not stopped here, and stay to be offered again.
    pub fn let_go_all(&self) {
        self.drafts().clear();
    }

    /// Lets go of the draft named: its tab was closed. One not held is
    /// left as it is.
    pub fn let_go(&self, id: DocumentId) {
        self.drafts().remove(&id);
    }

    /// A copy of the draft named, if it is held.
    #[must_use]
    pub fn held(&self, id: DocumentId) -> Option<Held> {
        self.change(id, |held| held.clone())
    }

    /// The XML of the e-invoice the draft named was made from, to be shown; none
    /// for a draft not held or read from printed pages.
    #[must_use]
    pub fn xml(&self, id: DocumentId) -> Option<ShownXml> {
        self.drafts().get(&id).and_then(|kept| kept.xml.clone())
    }

    /// The revision of the draft named and whether it has unsaved changes,
    /// if it is held: what tells whether it is to be backed up, without a
    /// copy of it.
    #[must_use]
    pub fn standing(&self, id: DocumentId) -> Option<Standing> {
        self.change(id, |held| (held.revision, held.unsaved()))
    }

    /// The file the draft named was read from, if that draft is held and
    /// kept it. It is shared, so that pages are drawn outside the lock.
    #[must_use]
    pub fn original(&self, id: DocumentId) -> Option<Arc<Original>> {
        self.change(id, |held| held.original.clone()).flatten()
    }

    /// Changes the draft named, if it is held, and answers what `change`
    /// answers; nothing if that draft is not held. The change is made under
    /// the lock of that draft alone: no other change of it comes between
    /// finding the draft and changing it, and the drafts of other tabs are
    /// changed meanwhile as they are asked.
    ///
    /// A thread that failed while it changed the draft may have left it half
    /// done: that draft is let go then, and the change answered as if it was
    /// not held.
    pub fn change<Answer>(
        &self,
        id: DocumentId,
        change: impl FnOnce(&mut Held) -> Answer,
    ) -> Option<Answer> {
        let kept = self
            .drafts()
            .get(&id)
            .map(|entry| Arc::clone(&entry.draft))?;
        let Ok(mut held) = kept.lock() else {
            self.let_go_failed(id, &kept);
            return None;
        };
        Some(change(&mut held))
    }

    /// Lets go of a draft whose lock a failing thread left behind, if it is
    /// still the one held under its identifier.
    fn let_go_failed(&self, id: DocumentId, failed: &Arc<Mutex<Held>>) {
        let mut drafts = self.drafts();
        if drafts
            .get(&id)
            .is_some_and(|entry| Arc::ptr_eq(&entry.draft, failed))
        {
            drafts.remove(&id);
        }
    }

    /// The table of the drafts, also after a thread failed while it held its
    /// lock: no work is done under it that could leave it half changed.
    fn drafts(&self) -> MutexGuard<'_, BTreeMap<DocumentId, Kept>> {
        self.0.lock().unwrap_or_else(|poisoned| {
            self.0.clear_poison();
            poisoned.into_inner()
        })
    }
}

/// The draft of the table that stands for the file at `path`, as
/// [`normalized`] names it, where a draft is made from what is named of it.
fn open_at(
    drafts: &BTreeMap<DocumentId, Kept>,
    path: &Path,
    made_from: DraftSource,
) -> Option<DocumentId> {
    drafts
        .iter()
        .find(|(_, entry)| entry.stands_for(path, made_from))
        .map(|(id, _)| *id)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io;
    use std::panic;
    use std::sync::Arc;
    use std::thread;

    use doc2einvoice_model::{Draft, DraftSource, Entry, Origin, bt};
    use doc2einvoice_validation::Profile;
    use tempfile::TempDir;

    use super::{DraftSession, FIRST_REVISION, Held, Reserved, TaxLawChoice};
    use crate::documents::{DocumentId, normalized};
    use crate::drafting::conversion::DEFAULT_PROFILE;

    fn held(file_name: &str) -> Held {
        Held::read_from(
            file_name.to_owned(),
            Arc::default(),
            Vec::new(),
            Draft {
                entries: vec![Entry::new(bt::INVOICE_NUMBER, file_name, Origin::Rule)],
            },
        )
    }

    /// A choice of a later version is kept until the user chooses a law; any
    /// choice gives it up, automatic as well, as a change.
    #[test]
    fn a_choice_gives_up_a_tax_law_this_version_does_not_know() {
        let mut draft = held("invoice.pdf");
        assert!(!draft.check_by(TaxLawChoice::Automatic));
        draft.tax_law_unread = Some("AT".to_owned());
        assert!(draft.check_by(TaxLawChoice::Automatic));
        assert_eq!(draft.tax_law_unread, None);
        assert_eq!(draft.revision, FIRST_REVISION + 1);
        assert!(!draft.check_by(TaxLawChoice::Automatic));
    }

    /// The name of the file of the draft named, as a change sees it.
    fn changed_name(session: &DraftSession, id: DocumentId) -> Option<String> {
        session.change(id, |held| held.file_name.clone())
    }

    /// A session holding a draft of each name, and their identifiers.
    fn holding(names: &[&str]) -> (DraftSession, Vec<DocumentId>) {
        let session = DraftSession::default();
        let ids = names
            .iter()
            .map(|name| {
                let id = DocumentId::next();
                assert_eq!(session.hold(id, held(name), None), Ok(()));
                id
            })
            .collect();
        (session, ids)
    }

    #[test]
    fn drafts_are_held_beside_each_other() {
        let (session, ids) = holding(&["first.pdf", "second.pdf"]);
        assert_eq!(session.ids(), ids);
        let names: Vec<_> = ids.iter().map(|id| changed_name(&session, *id)).collect();
        assert_eq!(
            names,
            [Some("first.pdf".to_owned()), Some("second.pdf".to_owned())]
        );
    }

    #[test]
    fn a_change_reaches_only_the_draft_it_names() {
        let (session, ids) = holding(&["first.pdf", "second.pdf"]);
        let [first, second] = ids[..] else {
            unreachable!("two drafts are held")
        };
        let _changed = session.change(first, |held| held.write_for(Profile::XRechnung));
        assert_eq!(session.standing(first), Some((1, true)));
        assert_eq!(session.standing(second), Some((FIRST_REVISION, false)));
    }

    #[test]
    fn every_draft_is_let_go_at_once() {
        let (session, ids) = holding(&["first.pdf", "second.pdf"]);
        session.let_go_all();
        assert!(!session.holds());
        assert!(ids.iter().all(|id| changed_name(&session, *id).is_none()));
    }

    #[test]
    fn a_draft_let_go_is_closed_and_the_others_stay() {
        let (session, ids) = holding(&["first.pdf", "second.pdf"]);
        let [first, second] = ids[..] else {
            unreachable!("two drafts are held")
        };
        session.let_go(first);
        assert_eq!(changed_name(&session, first), None);
        assert_eq!(
            changed_name(&session, second),
            Some("second.pdf".to_owned())
        );
        // An identifier never held is let go of without effect.
        session.let_go(DocumentId::next());
        assert_eq!(session.ids(), [second]);
        session.let_go(second);
        assert!(!session.holds());
    }

    #[test]
    fn a_file_opened_twice_is_held_once() -> io::Result<()> {
        let directory = TempDir::new()?;
        let file = directory.path().join("invoice.pdf");
        fs::write(&file, b"%PDF")?;
        let session = DraftSession::default();
        let first = DocumentId::next();
        assert_eq!(
            session.hold(first, held("invoice.pdf"), Some(&file)),
            Ok(())
        );

        let detour = directory.path().join(".").join("invoice.pdf");
        assert_eq!(session.open_at(&detour, DraftSource::Pages), Some(first));
        let second = DocumentId::next();
        assert_eq!(
            session
                .hold(second, held("invoice.pdf"), Some(&detour))
                .map_err(|(open, _)| open),
            Err(first)
        );
        assert_eq!(session.ids(), [first]);
        Ok(())
    }

    #[test]
    fn a_draft_is_found_by_the_file_it_was_saved_to() -> io::Result<()> {
        let directory = TempDir::new()?;
        let pdf = directory.path().join("invoice.pdf");
        let saved = directory.path().join("invoice.d2e");
        fs::write(&pdf, b"%PDF")?;
        let (session, ids) = holding(&["other.pdf"]);
        let other = ids[0];
        let id = DocumentId::next();
        assert_eq!(session.hold(id, held("invoice.pdf"), Some(&pdf)), Ok(()));
        assert_eq!(session.open_at(&saved, DraftSource::Pages), None);

        let _saved = session.saved_to(id, &saved, &held("invoice.pdf"), None);
        assert_eq!(session.open_at(&saved, DraftSource::Pages), Some(id));
        // Saving another draft there would leave two tabs for one file.
        assert_eq!(session.reserve(other, &saved), Reserved::Taken(id));
        assert_eq!(session.reserve(id, &saved), Reserved::Yes);
        Ok(())
    }

    #[test]
    fn only_a_draft_file_that_may_be_saved_to_is_locked() -> io::Result<()> {
        let directory = TempDir::new()?;
        let own = directory.path().join("own.d2e");
        let theirs = directory.path().join("theirs.d2e");
        let copy = directory.path().join("copy.d2e");
        for file in [&own, &theirs] {
            fs::write(file, b"draft")?;
        }
        let session = DraftSession::default();
        let (never_saved, saved, read_only) =
            (DocumentId::next(), DocumentId::next(), DocumentId::next());
        assert_eq!(session.hold(never_saved, held("new.pdf"), None), Ok(()));
        let saved_draft = Held {
            saved_as: Some(own.clone()),
            ..held("own.pdf")
        };
        assert_eq!(session.hold(saved, saved_draft, Some(&own)), Ok(()));
        let read_only_draft = Held {
            saved_as: Some(theirs.clone()),
            read_only: true,
            ..held("theirs.pdf")
        };
        assert_eq!(
            session.hold(read_only, read_only_draft, Some(&theirs)),
            Ok(())
        );
        assert_eq!(session.lockable(), [normalized(&own)].into());

        // Saved to a file of its own, the read-only draft is one no more.
        let now = session.saved_to(read_only, &copy, &held("invoice.pdf"), None);
        assert!(now.is_some_and(|held| !held.read_only));
        assert_eq!(
            session.lockable(),
            [normalized(&own), normalized(&copy)].into()
        );
        Ok(())
    }

    // The table of DraftSession::reserve, row by row.
    #[test]
    fn a_file_reserved_to_be_saved_to_is_no_other_drafts() -> io::Result<()> {
        let directory = TempDir::new()?;
        let new = directory.path().join("new.d2e");
        let (session, ids) = holding(&["first.pdf", "second.pdf"]);
        let [first, second] = ids[..] else {
            unreachable!("two drafts are held")
        };

        assert_eq!(session.reserve(first, &new), Reserved::Yes);
        assert_eq!(session.reserve(second, &new), Reserved::Taken(first));
        assert_eq!(session.open_at(&new, DraftSource::Pages), Some(first));
        // Not written: the file is free again.
        session.release(first);
        assert_eq!(session.open_at(&new, DraftSource::Pages), None);
        assert_eq!(session.reserve(second, &new), Reserved::Yes);
        // Written: the draft stands for it, and the reservation is gone.
        let _saved = session.saved_to(second, &new, &held("invoice.pdf"), None);
        assert_eq!(session.reserve(first, &new), Reserved::Taken(second));
        assert_eq!(
            session.reserve(DocumentId::next(), &directory.path().join("other.d2e")),
            Reserved::Closed
        );
        Ok(())
    }

    #[test]
    fn a_draft_taken_up_from_a_backup_is_at_no_file_of_the_user() {
        let (session, _ids) = holding(&["invoice.pdf"]);
        assert_eq!(
            session.open_at(std::path::Path::new("invoice.pdf"), DraftSource::Pages),
            None
        );
    }

    #[test]
    fn a_draft_whose_draft_file_another_draft_stands_for_is_not_held() -> io::Result<()> {
        let directory = TempDir::new()?;
        let saved = directory.path().join("invoice.d2e");
        fs::write(&saved, b"draft")?;
        let session = DraftSession::default();
        let open = DocumentId::next();
        assert_eq!(
            session.hold(open, held("invoice.pdf"), Some(&saved)),
            Ok(())
        );

        // Taken up from a backup, saved to the same draft file before.
        let mut recovered = held("invoice.pdf");
        recovered.saved_as = Some(saved.clone());
        let refused = session.hold(DocumentId::next(), recovered, None);
        assert_eq!(refused.map_err(|(id, _)| id), Err(open));
        assert_eq!(session.ids(), [open]);
        Ok(())
    }

    #[test]
    fn another_profile_counts_as_a_change_and_the_same_one_does_not() {
        let mut held = held("invoice.pdf");
        assert_eq!(held.profile, DEFAULT_PROFILE);

        assert!(!held.write_for(DEFAULT_PROFILE));
        assert_eq!(held.revision, FIRST_REVISION);
        assert!(held.write_for(Profile::XRechnung));
        assert_eq!((held.profile, held.revision), (Profile::XRechnung, 1));
    }

    #[test]
    fn a_thread_that_failed_while_changing_a_draft_costs_only_that_draft() {
        let (session, ids) = holding(&["first.pdf", "second.pdf"]);
        let [first, second] = ids[..] else {
            unreachable!("two drafts are held")
        };

        let failed = thread::scope(|scope| {
            scope
                .spawn(|| {
                    session.change(first, |_held| -> () {
                        panic::resume_unwind(Box::new(()));
                    })
                })
                .join()
        });
        assert!(failed.is_err());

        assert_eq!(changed_name(&session, first), None);
        assert_eq!(
            changed_name(&session, second),
            Some("second.pdf".to_owned())
        );
        assert_eq!(session.ids(), [second]);
    }

    #[test]
    fn a_thread_that_failed_while_holding_the_table_leaves_it_whole() {
        let (session, ids) = holding(&["first.pdf"]);
        let failed = thread::scope(|scope| {
            scope
                .spawn(|| {
                    let _table = session.0.lock();
                    panic::resume_unwind(Box::new(()));
                })
                .join()
        });
        assert!(failed.is_err());
        assert_eq!(session.ids(), ids);
        assert!(!session.0.is_poisoned());
    }
}
