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

use doc2einvoice_model::{Draft, Entry};
use doc2einvoice_validation::Profile;

use super::conversion::DEFAULT_PROFILE;
use super::edit::Slot;
use super::pages::Original;
use super::view::DraftPage;
use crate::documents::{DocumentId, normalized};

/// A draft with the file it was read from, and what the user changed of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Held {
    /// The name of the file, without its directory.
    pub file_name: String,
    /// The pages of the file: their size, and what the reader left out.
    pub pages: Vec<DraftPage>,
    /// The PDF as it was read, kept whole, so that a draft is saved with it
    /// whether its pages can be drawn or not.
    pub source: Arc<Vec<u8>>,
    /// The file as it was read, to draw its pages from; none where it was
    /// not kept, as in tests of the draft alone.
    pub original: Option<Arc<Original>>,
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
    /// How often the draft was changed since it was read: its values or its
    /// profile.
    pub revision: u64,
    /// The file the user opened the draft from, a PDF or a draft file, as
    /// [`normalized`] names it; none for a draft taken up from a backup,
    /// whose file the user never chose.
    pub opened_from: Option<PathBuf>,
    /// The draft file the draft was saved to or opened from last; none while
    /// it was never saved.
    pub saved_as: Option<PathBuf>,
    /// The revision the draft had when it was saved or opened from a draft
    /// file last; that of a draft just read while it was never saved. A
    /// draft of another revision has changes that are not saved.
    pub saved_revision: u64,
}

impl Held {
    /// A draft just read from the PDF named, given as it was read, not
    /// changed yet, written for the profile every draft starts with.
    #[must_use]
    pub const fn read_from(
        file_name: String,
        source: Arc<Vec<u8>>,
        pages: Vec<DraftPage>,
        draft: Draft,
    ) -> Self {
        Self {
            file_name,
            pages,
            source,
            original: None,
            draft,
            read: BTreeMap::new(),
            added: BTreeSet::new(),
            profile: DEFAULT_PROFILE,
            revision: FIRST_REVISION,
            opened_from: None,
            saved_as: None,
            saved_revision: FIRST_REVISION,
        }
    }

    /// Whether the draft has changes that are not saved: changes since it
    /// was saved or opened, or, if it never was, since it was read.
    #[must_use]
    pub const fn unsaved(&self) -> bool {
        self.revision != self.saved_revision
    }

    /// The draft with the file it was read from, kept to draw its pages.
    #[must_use]
    pub fn with_original(mut self, original: Original) -> Self {
        self.original = Some(Arc::new(original));
        self
    }

    /// The draft as opened by the user from the file at `path`.
    #[must_use]
    pub fn opened_from(mut self, path: &Path) -> Self {
        self.opened_from = Some(normalized(path));
        self
    }

    /// Counts a change of the draft.
    pub const fn count_change(&mut self) {
        self.revision = self.revision.saturating_add(1);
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

    /// Whether the file at `path`, as [`normalized`] names it, is the one
    /// the draft was opened from or saved to last.
    fn is_at(&self, path: &Path) -> bool {
        self.opened_from.as_deref() == Some(path)
            || self
                .saved_as
                .as_deref()
                .is_some_and(|saved| normalized(saved) == path)
    }
}

/// The revision of a draft that was not changed since it was read.
pub const FIRST_REVISION: u64 = 0;

/// A draft held, behind a lock of its own: a change of one draft never waits
/// for a change of another, and a change that fails costs only its draft.
type Kept = Arc<Mutex<Held>>;

/// How the state of the revision and of saving of a draft looks at a moment:
/// its revision, and whether it has changes that are not saved.
pub type Standing = (u64, bool);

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
/// draft, never while one is changed: a lock of it that a failing thread
/// left behind holds a table that is whole all the same, and is taken up.
#[derive(Debug, Default)]
pub struct DraftSession(Mutex<BTreeMap<DocumentId, Kept>>);

impl DraftSession {
    /// Holds the draft of a document beside the others, unless another draft
    /// was opened from or saved to the same file meanwhile: that one is named
    /// then, and the new draft is let go. Looking and putting in happen under
    /// one lock, so that two requests for one file never hold it twice.
    ///
    /// # Errors
    ///
    /// The identifier of the draft held for the same file.
    pub fn hold(&self, id: DocumentId, held: Held) -> Result<(), DocumentId> {
        let mut drafts = self.drafts();
        if let Some(path) = held.opened_from.clone()
            && let Some(open) = open_at(&drafts, &path)
        {
            return Err(open);
        }
        drafts.insert(id, Arc::new(Mutex::new(held)));
        Ok(())
    }

    /// The draft held for the file at `path`, if one was opened from it or
    /// saved to it last.
    #[must_use]
    pub fn open_at(&self, path: &Path) -> Option<DocumentId> {
        open_at(&self.drafts(), &normalized(path))
    }

    /// The draft held for the file at `path` other than the one named, if
    /// there is one: saving that one there would leave two tabs for one file.
    #[must_use]
    pub fn other_at(&self, id: DocumentId, path: &Path) -> Option<DocumentId> {
        let path = normalized(path);
        let drafts = self.drafts();
        drafts
            .iter()
            .filter(|(each, _)| **each != id)
            .find(|(_, kept)| locked(kept).is_some_and(|held| held.is_at(&path)))
            .map(|(each, _)| *each)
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
        let kept = self.drafts().get(&id).cloned()?;
        let Ok(mut held) = kept.lock() else {
            self.let_go_failed(id, &kept);
            return None;
        };
        Some(change(&mut held))
    }

    /// Lets go of a draft whose lock a failing thread left behind, if it is
    /// still the one held under its identifier.
    fn let_go_failed(&self, id: DocumentId, failed: &Kept) {
        let mut drafts = self.drafts();
        if drafts
            .get(&id)
            .is_some_and(|kept| Arc::ptr_eq(kept, failed))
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

/// The draft lock of `kept`, unless a failing thread left it behind.
fn locked(kept: &Kept) -> Option<MutexGuard<'_, Held>> {
    kept.lock().ok()
}

/// The draft of the table opened from or saved to the file at `path`, as
/// [`normalized`] names it.
fn open_at(drafts: &BTreeMap<DocumentId, Kept>, path: &Path) -> Option<DocumentId> {
    drafts
        .iter()
        .find(|(_, kept)| locked(kept).is_some_and(|held| held.is_at(path)))
        .map(|(id, _)| *id)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io;
    use std::panic;
    use std::sync::Arc;
    use std::thread;

    use doc2einvoice_model::{Draft, Entry, Origin, bt};
    use doc2einvoice_validation::Profile;
    use tempfile::TempDir;

    use super::{DraftSession, FIRST_REVISION, Held};
    use crate::documents::DocumentId;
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
                assert_eq!(session.hold(id, held(name)), Ok(()));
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
        let _changed = session.change(first, Held::count_change);
        assert_eq!(session.standing(first), Some((1, true)));
        assert_eq!(session.standing(second), Some((FIRST_REVISION, false)));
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
            session.hold(first, held("invoice.pdf").opened_from(&file)),
            Ok(())
        );

        let detour = directory.path().join(".").join("invoice.pdf");
        assert_eq!(session.open_at(&detour), Some(first));
        let second = DocumentId::next();
        assert_eq!(
            session.hold(second, held("invoice.pdf").opened_from(&detour)),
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
        assert_eq!(
            session.hold(id, held("invoice.pdf").opened_from(&pdf)),
            Ok(())
        );
        assert_eq!(session.open_at(&saved), None);

        let _saved = session.change(id, |held| held.saved_as = Some(saved.clone()));
        assert_eq!(session.open_at(&saved), Some(id));
        // Saving another draft there would leave two tabs for one file.
        assert_eq!(session.other_at(other, &saved), Some(id));
        assert_eq!(session.other_at(id, &saved), None);
        Ok(())
    }

    #[test]
    fn a_draft_taken_up_from_a_backup_is_at_no_file_of_the_user() {
        let (session, _ids) = holding(&["invoice.pdf"]);
        assert_eq!(session.open_at(std::path::Path::new("invoice.pdf")), None);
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
