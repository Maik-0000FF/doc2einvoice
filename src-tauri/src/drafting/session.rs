// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The draft the window is working on.
//!
//! The draft lives here, not in the user interface: the interface shows it
//! and asks for changes, so that there is one draft and one place that says
//! where a value came from.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

use doc2einvoice_model::{Draft, Entry};
use doc2einvoice_validation::Profile;

use super::conversion::DEFAULT_PROFILE;
use super::edit::Slot;
use super::pages::Original;
use super::view::DraftPage;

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
}

/// The revision of a draft that was not changed since it was read.
pub const FIRST_REVISION: u64 = 0;

/// The identifier of a draft, from the moment a file was chosen for it.
///
/// Only the latest request decides what is held: on Linux a second file
/// dialog can be opened while the first is still running, and the window
/// shows the answer of the latest one. A change names the draft it is meant
/// for by this identifier, so that it never reaches a draft read after it.
///
/// It counts the files chosen since the program started. The interface holds
/// it as a number of JavaScript, which is exact up to 2^53: far more files
/// than are ever chosen in one run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DraftId(u64);

impl DraftId {
    /// The identifier the interface was given as a number.
    #[must_use]
    pub const fn from_number(number: u64) -> Self {
        Self(number)
    }

    /// The identifier as the interface is given it.
    #[must_use]
    pub const fn number(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Default)]
struct State {
    /// The number of the latest request.
    latest: u64,
    held: Option<Held>,
}

/// The draft that is held, if one is.
///
/// | Request for a draft                         | Held afterwards                    |
/// |---------------------------------------------|------------------------------------|
/// | the dialog is closed without a file         | what was held before               |
/// | a file is chosen and a draft is made        | the new draft                      |
/// | a file is chosen and refused                | nothing: the window shows the refusal, not the draft before |
/// | the dialog returns no path                  | nothing, as for a refused file     |
/// | a file is chosen and the work fails         | nothing: it is let go before the file is read |
/// | a later request began before this one ended | what the later request leaves      |
/// | a thread failed while it held the draft     | nothing: the draft it was changing may be half done |
///
/// | Change of a draft                           | Done                               |
/// |---------------------------------------------|------------------------------------|
/// | for the draft that is held                  | yes                                |
/// | for a draft a later request let go          | no                                 |
/// | while a later request reads its file        | no: nothing is held                |
/// | after the latest file was refused           | no: nothing is held                |
#[derive(Debug, Default)]
pub struct DraftSession(Mutex<State>);

impl DraftSession {
    /// Begins a request for a draft and lets go of the draft that is held:
    /// the window never shows a draft beside a file it was not read from.
    pub fn begin(&self) -> DraftId {
        let mut state = self.state();
        state.latest = state.latest.wrapping_add(1);
        state.held = None;
        DraftId(state.latest)
    }

    /// Whether no request began after this one.
    #[must_use]
    pub fn is_latest(&self, id: DraftId) -> bool {
        self.state().latest == id.0
    }

    /// Holds the draft of a request in place of the one held before, if no
    /// request began after it. Returns whether it is held.
    #[must_use]
    pub fn hold(&self, id: DraftId, held: Held) -> bool {
        let mut state = self.state();
        let latest = state.latest == id.0;
        if latest {
            state.held = Some(held);
        }
        latest
    }

    /// Whether a draft is held: closing the window may lose what was
    /// entered into it.
    #[must_use]
    pub fn holds(&self) -> bool {
        self.state().held.is_some()
    }

    /// The draft that is held, with what names it, if one is.
    #[must_use]
    pub fn latest_held(&self) -> Option<(DraftId, Held)> {
        let state = self.state();
        state.held.clone().map(|held| (DraftId(state.latest), held))
    }

    /// What names the draft held, if one is.
    #[must_use]
    pub fn held_id(&self) -> Option<DraftId> {
        let state = self.state();
        state.held.as_ref().map(|_| DraftId(state.latest))
    }

    /// Lets go of the draft named, if it is the one held: its tab was closed.
    pub fn let_go(&self, id: DraftId) {
        let mut state = self.state();
        if state.latest == id.0 {
            state.held = None;
        }
    }

    /// The draft that is held, if one is.
    #[must_use]
    pub fn held(&self) -> Option<Held> {
        self.state().held.clone()
    }

    /// The file the draft named was read from, if that draft is held and
    /// kept it. It is shared, so that pages are drawn outside the lock.
    #[must_use]
    pub fn original(&self, id: DraftId) -> Option<Arc<Original>> {
        let state = self.state();
        if state.latest != id.0 {
            return None;
        }
        state.held.as_ref().and_then(|held| held.original.clone())
    }

    /// Changes the draft named, if it is the one held, and answers what
    /// `change` answers; nothing if that draft is not held any more. The
    /// change is made under the lock: no request and no other change comes
    /// between finding the draft and changing it.
    pub fn change<Answer>(
        &self,
        id: DraftId,
        change: impl FnOnce(&mut Held) -> Answer,
    ) -> Option<Answer> {
        let mut state = self.state();
        if state.latest != id.0 {
            return None;
        }
        state.held.as_mut().map(change)
    }

    /// The state, also after a thread failed while it held it. The draft is
    /// let go then, and the requests that follow work as before.
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|poisoned| {
            self.0.clear_poison();
            let mut state = poisoned.into_inner();
            state.held = None;
            state
        })
    }
}

#[cfg(test)]
mod tests {
    use std::panic;
    use std::thread;

    use doc2einvoice_model::{Draft, Entry, Origin, bt};

    use doc2einvoice_validation::Profile;

    use std::sync::Arc;

    use super::{DraftSession, FIRST_REVISION, Held};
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

    /// The name of the file of the draft held, as a change sees it.
    fn changed_name(session: &DraftSession, id: super::DraftId) -> Option<String> {
        session.change(id, |held| held.file_name.clone())
    }

    #[test]
    fn a_draft_is_held_until_another_request_begins() {
        let session = DraftSession::default();
        assert_eq!(session.held(), None);

        let first = session.begin();
        assert!(session.hold(first, held("first.pdf")));
        assert_eq!(session.held(), Some(held("first.pdf")));

        let second = session.begin();
        assert_eq!(session.held(), None);
        assert!(session.hold(second, held("second.pdf")));
        assert_eq!(session.held(), Some(held("second.pdf")));
    }

    #[test]
    fn only_the_latest_request_decides_what_is_held() {
        let session = DraftSession::default();
        let first = session.begin();
        let second = session.begin();

        assert!(session.hold(second, held("second.pdf")));
        assert!(!session.is_latest(first));
        assert!(!session.hold(first, held("first.pdf")));

        assert!(session.is_latest(second));
        assert_eq!(session.held(), Some(held("second.pdf")));
    }

    #[test]
    fn a_change_reaches_only_the_draft_it_names() {
        let session = DraftSession::default();
        let first = session.begin();
        assert!(session.hold(first, held("first.pdf")));
        assert_eq!(changed_name(&session, first), Some("first.pdf".to_owned()));

        // A later request reads its file: nothing is held meanwhile.
        let second = session.begin();
        assert_eq!(changed_name(&session, first), None);
        assert_eq!(changed_name(&session, second), None);

        assert!(session.hold(second, held("second.pdf")));
        assert_eq!(changed_name(&session, first), None);
        assert_eq!(
            changed_name(&session, second),
            Some("second.pdf".to_owned())
        );
    }

    #[test]
    fn a_change_after_a_refused_file_finds_no_draft() {
        let session = DraftSession::default();
        let first = session.begin();
        assert!(session.hold(first, held("first.pdf")));

        // The next file is refused: its request holds nothing.
        let refused = session.begin();

        assert_eq!(changed_name(&session, first), None);
        assert_eq!(changed_name(&session, refused), None);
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
    fn a_thread_that_failed_while_holding_the_draft_leaves_nothing_held() {
        let session = DraftSession::default();
        let id = session.begin();
        assert!(session.hold(id, held("invoice.pdf")));

        let failed = thread::scope(|scope| {
            scope
                .spawn(|| {
                    let _state = session.0.lock();
                    panic::resume_unwind(Box::new(()));
                })
                .join()
        });
        assert!(failed.is_err());
        assert!(session.0.is_poisoned());

        assert_eq!(session.held(), None);
        assert_eq!(changed_name(&session, id), None);
        assert!(!session.0.is_poisoned());
        let next = session.begin();
        assert!(session.hold(next, held("next.pdf")));
        assert_eq!(session.held(), Some(held("next.pdf")));
    }
}
