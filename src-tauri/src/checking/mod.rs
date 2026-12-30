// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checking an invoice the user chose: load the file, validate it on the
//! validation thread, and describe the result for the user interface.
//!
//! - [`document`]: reads the chosen file into memory, within limits.
//! - [`embedded`]: finds the e-invoice embedded in a PDF.
//! - [`checker`]: checks one document; the step every way of checking shares.
//! - [`service`]: the checker on a thread of its own, for the window.
//! - [`session`]: the checks the window shows, one for each tab.
//! - [`lines`]: the XML of a check, or of the e-invoice of a draft, line by
//!   line, for its view.
//! - [`pages`]: the pages of the PDF an invoice is embedded in.
//! - [`batch`]: checks many files for the command line.
//! - [`outcome`]: the result as data for the interface.

pub mod batch;
pub mod checker;
pub mod document;
pub mod embedded;
pub mod lines;
pub mod outcome;
pub mod pages;
pub mod service;
pub mod session;

use std::path::Path;
use std::sync::Arc;

use doc2einvoice_validation::Profile;

use self::outcome::{CheckOutcome, Refusal};
use self::service::ValidationService;
use self::session::CheckSession;
use crate::documents::DocumentId;

/// Loads the file at the given path, checks it and holds it beside the
/// checks open, under an identifier of its own.
///
/// | File                                        | Answer                         |
/// |---------------------------------------------|--------------------------------|
/// | checked                                     | checked, held beside the others |
/// | refused                                     | refused; the checks held stay  |
/// | the file of a check held                    | open: names that check; the    |
/// |                                             | file is not read again         |
#[must_use]
pub fn check_file(
    service: &ValidationService,
    session: &CheckSession,
    path: &Path,
) -> CheckOutcome {
    if let Some(open) = session.open_at(path) {
        return CheckOutcome::Open { id: open.number() };
    }
    let document = match document::load(path) {
        Ok(document) => Arc::new(document),
        Err(refusal) => return CheckOutcome::Refused { refusal },
    };
    let id = DocumentId::next();
    match service.check(Arc::clone(&document), None) {
        Ok(check) => match session.hold(id, path, document) {
            Ok(()) => CheckOutcome::Checked {
                id: id.number(),
                check,
            },
            Err(open) => CheckOutcome::Open { id: open.number() },
        },
        Err(refusal) => CheckOutcome::Refused { refusal },
    }
}

/// Checks the invoice of the check named again, as another profile. One not
/// held is refused: there is nothing to check.
#[must_use]
pub fn check_again(
    service: &ValidationService,
    session: &CheckSession,
    id: DocumentId,
    profile: Profile,
) -> CheckOutcome {
    let Some(document) = session.document(id) else {
        return CheckOutcome::Refused {
            refusal: Refusal::NothingToCheck,
        };
    };
    match service.check(document, Some(profile)) {
        Ok(check) => CheckOutcome::Checked {
            id: id.number(),
            check,
        },
        Err(refusal) => CheckOutcome::Refused { refusal },
    }
}
