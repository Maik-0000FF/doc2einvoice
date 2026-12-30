// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Every example the model shows of a value is one the conversion takes: put
//! into a draft at a place its term can stand, it raises no problem with its
//! own form. The draft lacks everything else, so other problems are expected
//! and not looked at.
//!
//! So that the test does not pass because the conversion never looked at
//! the value, a text that is no value of any kind is put at the same place
//! and has to be refused. The kinds of invoices and the units of measure are
//! the exception: the conversion takes any code there and leaves the list to
//! the validation rules, and that their examples are in their lists is
//! tested beside the lists.

use doc2einvoice_model::{
    CodeList, Draft, DraftSource, Entry, InvoiceProfile, Occurrence, Origin, Problem, ProblemKind,
    Subject, TERMS, code_list, example_of, invoice_from_draft, repeatable_groups,
};
use doc2einvoice_validation::Profile;

/// The problems that say a value is not in its form.
const FORM_PROBLEMS: [ProblemKind; 6] = [
    ProblemKind::Blank,
    ProblemKind::NotADate,
    ProblemKind::NotANumber,
    ProblemKind::TooManyDecimals,
    ProblemKind::UnknownCode,
    ProblemKind::SchemeNotAllowed,
];

/// A text that is no day, no number and no code of any list.
const NO_VALUE: &str = "?";

/// The problems with its own form a value of the term raises at a place it
/// can stand.
#[expect(clippy::disallowed_methods, reason = "a test of the conversion itself")]
fn form_problems(term: u16, group: Option<u16>, text: &str) -> Vec<ProblemKind> {
    let profile = InvoiceProfile {
        specification: Profile::En16931.specification_identifier(),
        business_process: None,
    };
    let within: Vec<Occurrence> = repeatable_groups(group)
        .into_iter()
        .map(|group| Occurrence { group, index: 0 })
        .collect();
    let draft = Draft {
        entries: vec![Entry::new(term, text, Origin::User).in_occurrences(within)],
    };
    let problems: Vec<Problem> = invoice_from_draft(&draft, DraftSource::Pages, &profile)
        .err()
        .unwrap_or_default();
    problems
        .into_iter()
        .filter(|problem| problem.subject == Subject::Term(term))
        .map(|problem| problem.kind)
        .filter(|kind| FORM_PROBLEMS.contains(kind))
        .collect()
}

#[test]
fn the_conversion_takes_every_example_and_refuses_what_is_no_value() {
    let mut shown = 0;
    for term in &TERMS {
        let Some(example) = example_of(term.number) else {
            continue;
        };
        shown += 1;

        assert_eq!(
            form_problems(term.number, term.group, example),
            [],
            "{} {example:?}",
            term.id()
        );
        let unchecked = matches!(
            code_list(term.number),
            Some(CodeList::InvoiceType | CodeList::Unit)
        );
        assert_eq!(
            form_problems(term.number, term.group, NO_VALUE).is_empty(),
            unchecked,
            "{} {NO_VALUE:?}",
            term.id()
        );
    }
    assert!(shown > 0);
}
