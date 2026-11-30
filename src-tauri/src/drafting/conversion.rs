// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Making an invoice of the draft held, for the profile it is written for.
//!
//! The conversion runs after the draft was read and after every change, on a
//! copy of the draft and outside the lock of the session: a fault of the
//! conversion ends this one conversion, never the draft the user is working
//! on.

use std::panic::{AssertUnwindSafe, catch_unwind};

use doc2einvoice_model::{Conversion, Draft, InvoiceProfile, Problem, invoice_from_draft};
use doc2einvoice_validation::Profile;

/// The profile a draft is written for until the user chooses another: EN
/// 16931, the ground every electronic invoice stands on.
pub const DEFAULT_PROFILE: Profile = Profile::En16931;

/// What the conversion made of a draft.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Converted {
    /// The draft becomes an invoice.
    Invoice(Box<Conversion>),
    /// What keeps the draft from becoming an invoice.
    Problems(Vec<Problem>),
    /// The conversion failed for a reason that lies in the program.
    Failed,
}

/// What an invoice written for a profile states that no page prints.
#[must_use]
pub const fn invoice_profile(profile: Profile) -> InvoiceProfile<'static> {
    InvoiceProfile {
        specification: profile.specification_identifier(),
        business_process: profile.business_process(),
    }
}

/// Makes an invoice of a draft for a profile.
///
/// | Draft                                   | Result                       |
/// |-----------------------------------------|------------------------------|
/// | becomes an invoice                      | the invoice and its adjustments |
/// | does not                                | what stands in the way       |
/// | makes the conversion fail in the program | failed: the draft is untouched |
#[must_use]
pub fn convert(draft: &Draft, profile: Profile) -> Converted {
    let converted = catch_unwind(AssertUnwindSafe(|| {
        invoice_from_draft(draft, &invoice_profile(profile))
    }));
    match converted {
        Ok(Ok(conversion)) => Converted::Invoice(Box::new(conversion)),
        Ok(Err(problems)) => Converted::Problems(problems),
        Err(_) => Converted::Failed,
    }
}

#[cfg(test)]
mod tests {
    use doc2einvoice_model::{Draft, Entry, Origin, ProblemKind, Subject, bt};
    use doc2einvoice_validation::Profile;

    use super::{Converted, convert, invoice_profile};

    #[test]
    fn the_profile_gives_what_no_page_prints() {
        for profile in Profile::ALL {
            let given = invoice_profile(profile);

            assert_eq!(given.specification, profile.specification_identifier());
            assert_eq!(given.business_process, profile.business_process());
        }
    }

    #[test]
    fn an_empty_draft_misses_what_the_standard_asks_for() {
        let Converted::Problems(problems) = convert(&Draft::default(), Profile::En16931) else {
            unreachable!("an empty draft is no invoice")
        };

        assert!(problems.iter().any(|problem| {
            problem.subject == Subject::Term(bt::INVOICE_NUMBER)
                && problem.kind == ProblemKind::Missing
        }));
    }

    #[test]
    fn a_business_process_the_profile_gives_is_not_taken_from_the_draft() {
        let draft = Draft {
            entries: vec![Entry::new(
                bt::BUSINESS_PROCESS_TYPE,
                "process",
                Origin::Rule,
            )],
        };
        let given_by = |profile| match convert(&draft, profile) {
            Converted::Problems(problems) => problems.iter().any(|problem| {
                problem.subject == Subject::Term(bt::BUSINESS_PROCESS_TYPE)
                    && problem.kind == ProblemKind::GivenByProfile
            }),
            Converted::Invoice(_) | Converted::Failed => false,
        };

        assert!(given_by(Profile::XRechnung));
        assert!(!given_by(Profile::En16931));
    }
}
