// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The draft the window is working on.
//!
//! The draft lives here, not in the user interface: the interface shows it
//! and asks for changes, so that there is one draft and one place that says
//! where a value came from.

use std::sync::{Mutex, MutexGuard};

use doc2einvoice_model::Draft;

/// A draft with the file it was read from.
#[derive(Debug, Clone, PartialEq)]
pub struct Held {
    /// The name of the file, without its directory.
    pub file_name: String,
    /// What was found on its pages, and what was changed since.
    pub draft: Draft,
}

/// A request for a draft, from the moment a file was chosen for it.
///
/// Only the latest request decides what is held: on Linux a second file
/// dialog can be opened while the first is still running, and the window
/// shows the answer of the latest one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Request(u64);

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
#[derive(Debug, Default)]
pub struct DraftSession(Mutex<State>);

impl DraftSession {
    /// Begins a request for a draft and lets go of the draft that is held:
    /// the window never shows a draft beside a file it was not read from.
    pub fn begin(&self) -> Request {
        let mut state = self.state();
        state.latest = state.latest.wrapping_add(1);
        state.held = None;
        Request(state.latest)
    }

    /// Whether no request began after this one.
    #[must_use]
    pub fn is_latest(&self, request: Request) -> bool {
        self.state().latest == request.0
    }

    /// Holds the draft of a request in place of the one held before, if no
    /// request began after it. Returns whether it is held.
    #[must_use]
    pub fn hold(&self, request: Request, held: Held) -> bool {
        let mut state = self.state();
        let latest = state.latest == request.0;
        if latest {
            state.held = Some(held);
        }
        latest
    }

    /// The draft that is held, if one is.
    #[must_use]
    pub fn held(&self) -> Option<Held> {
        self.state().held.clone()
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

    use super::{DraftSession, Held};

    fn held(file_name: &str) -> Held {
        Held {
            file_name: file_name.to_owned(),
            draft: Draft {
                entries: vec![Entry::new(bt::INVOICE_NUMBER, file_name, Origin::Rule)],
            },
        }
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
    fn a_thread_that_failed_while_holding_the_draft_leaves_nothing_held() {
        let session = DraftSession::default();
        let request = session.begin();
        assert!(session.hold(request, held("invoice.pdf")));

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
        assert!(!session.0.is_poisoned());
        let next = session.begin();
        assert!(session.hold(next, held("next.pdf")));
        assert_eq!(session.held(), Some(held("next.pdf")));
    }
}
