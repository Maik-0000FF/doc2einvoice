// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The draft the window is working on.
//!
//! The draft lives here, not in the user interface: the interface shows it
//! and asks for changes, so that there is one draft and one place that says
//! where a value came from.

use std::sync::Mutex;

use doc2einvoice_model::Draft;

/// A draft with the file it was read from.
#[derive(Debug, Clone, PartialEq)]
pub struct Held {
    /// The name of the file, without its directory.
    pub file_name: String,
    /// What was found on its pages, and what was changed since.
    pub draft: Draft,
}

/// The draft could not be reached: a thread failed while it held it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unreachable;

/// The draft that is held, if one is.
///
/// | Request for a draft                       | Held afterwards                    |
/// |-------------------------------------------|------------------------------------|
/// | the dialog is closed without a file       | what was held before               |
/// | a file is chosen and a draft is made      | the new draft                      |
/// | a file is chosen and refused              | nothing: the window shows the refusal, not the draft before |
/// | a file is chosen and the work fails       | nothing: it is let go before the file is read |
#[derive(Debug, Default)]
pub struct DraftSession(Mutex<Option<Held>>);

impl DraftSession {
    /// Lets go of the draft that is held.
    ///
    /// # Errors
    ///
    /// Returns [`Unreachable`] if a thread failed while it held the draft.
    pub fn let_go(&self) -> Result<(), Unreachable> {
        self.0.lock().map_err(|_| Unreachable)?.take();
        Ok(())
    }

    /// Holds a draft in place of the one held before.
    ///
    /// # Errors
    ///
    /// Returns [`Unreachable`] if a thread failed while it held the draft.
    pub fn hold(&self, held: Held) -> Result<(), Unreachable> {
        *self.0.lock().map_err(|_| Unreachable)? = Some(held);
        Ok(())
    }

    /// The draft that is held, if one is.
    ///
    /// # Errors
    ///
    /// Returns [`Unreachable`] if a thread failed while it held the draft.
    pub fn held(&self) -> Result<Option<Held>, Unreachable> {
        Ok(self.0.lock().map_err(|_| Unreachable)?.clone())
    }
}

#[cfg(test)]
mod tests {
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
    fn a_draft_is_held_until_another_takes_its_place_or_it_is_let_go() {
        let session = DraftSession::default();
        assert_eq!(session.held(), Ok(None));

        assert_eq!(session.hold(held("first.pdf")), Ok(()));
        assert_eq!(session.held(), Ok(Some(held("first.pdf"))));

        assert_eq!(session.hold(held("second.pdf")), Ok(()));
        assert_eq!(session.held(), Ok(Some(held("second.pdf"))));

        assert_eq!(session.let_go(), Ok(()));
        assert_eq!(session.held(), Ok(None));
        // Letting go of nothing is no failure.
        assert_eq!(session.let_go(), Ok(()));
    }
}
