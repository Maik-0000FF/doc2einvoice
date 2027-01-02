// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the comparison of an e-invoice with its pages tells: the differences
//! of each file, every one to be looked at on its page, and as the test the
//! other way round whether a value made wrong is told.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use chrono::{Days, NaiveDate};
use doc2einvoice_extract::{PageDifference, compare, compared_terms};
use doc2einvoice_model::{DATE_FORMAT, DataType, Draft, term_by_number};
use doc2einvoice_pdf::PageLayout;
use rust_decimal::Decimal;

use crate::{cell, compare as values, label};

/// What an amount made wrong is off by.
const WRONG_BY: Decimal = Decimal::from_parts(137, 0, 0, false, 2);
/// How many days a date made wrong is off by: another month as well.
const WRONG_DAYS: Days = Days::new(40);
/// The code ISO 4217 sets aside for tests.
const TEST_CURRENCY: &str = "XTS";
/// The base digits are counted in.
const DECIMAL: u32 = 10;

/// What the comparison told of one file.
#[derive(Default)]
pub struct Told {
    differences: Vec<PageDifference>,
    /// For each term whose value the page shows as the e-invoice states it,
    /// whether it was told once that was made wrong.
    made_wrong: BTreeMap<u16, bool>,
}

/// Compares an e-invoice with its pages, as it is and with each value that
/// was read there made wrong.
pub fn told(pages: &[PageLayout], read: &Draft, invoice: &Draft) -> Told {
    let made_wrong = compared_terms()
        .filter_map(|term| {
            let wrong = made_wrong(read, invoice, term)?;
            let differences = compare(pages, read, &wrong);
            Some((
                term,
                differences.iter().any(|each| each.stated.term == term),
            ))
        })
        .collect();
    Told {
        differences: compare(pages, read, invoice),
        made_wrong,
    }
}

/// The e-invoice with its value for `term` made wrong; none where the page
/// was not read to show that value.
fn made_wrong(read: &Draft, invoice: &Draft, term: u16) -> Option<Draft> {
    let data_type = term_by_number(term)?.data_type;
    let stated = &invoice.values_of(term).next()?.text;
    let canonical = values::canonical(data_type, stated);
    let shown = read
        .values_of(term)
        .any(|entry| values::same(data_type, &entry.text, &canonical));
    let wrong = shown.then(|| wrong(data_type, stated)).flatten()?;
    let mut invoice = invoice.clone();
    for entry in &mut invoice.entries {
        if entry.term == term {
            entry.text.clone_from(&wrong);
        }
    }
    Some(invoice)
}

/// Another value than `text`, of the same form.
///
/// | Data type  | Text          | Wrong         |
/// |------------|---------------|---------------|
/// | amount     | `10.00`       | `11.37`       |
/// | date       | `2026-09-16`  | `2026-10-26`  |
/// | code       | `EUR`         | `XTS`         |
/// | any other  | `RE-19`       | `RE-10`       |
/// | any other, without a digit | `RE` | none   |
fn wrong(data_type: DataType, text: &str) -> Option<String> {
    match data_type {
        DataType::Amount => Some((Decimal::from_str(text).ok()? + WRONG_BY).to_string()),
        DataType::Date => {
            let date = NaiveDate::parse_from_str(text, DATE_FORMAT).ok()?;
            let wrong = date.checked_add_days(WRONG_DAYS)?;
            Some(wrong.format(DATE_FORMAT).to_string())
        }
        DataType::Code => Some(TEST_CURRENCY.to_owned()),
        _ => {
            let (at, digit) = text
                .char_indices()
                .rev()
                .find_map(|(at, character)| Some((at, character.to_digit(DECIMAL)?)))?;
            let next = (digit + 1) % DECIMAL;
            let (before, after) = (text.get(..at)?, text.get(at + 1..)?);
            Some(format!("{before}{next}{after}"))
        }
    }
}

/// The differences of every file, and for each term how many values made
/// wrong were told.
pub fn report(files: &[(PathBuf, Told)]) -> String {
    let mut out = String::from("\n## Differences to the pages\n\n");
    let differing = |told: &Told| !told.differences.is_empty();
    let _ = writeln!(
        out,
        "{} in {} files.\n\n| File | Term | Stated | On the page |\n|---|---|---|---|",
        files
            .iter()
            .map(|(_, told)| told.differences.len())
            .sum::<usize>(),
        files.iter().filter(|(_, told)| differing(told)).count(),
    );
    for (path, told) in files {
        for each in &told.differences {
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} |",
                cell(&path.display().to_string()),
                label(each.stated.term).0,
                cell(&each.stated.text),
                cell(&each.printed.text)
            );
        }
    }
    let mut counts: BTreeMap<u16, (usize, usize)> = BTreeMap::new();
    let mut missed: Vec<(&Path, u16)> = Vec::new();
    for (path, told) in files {
        for (term, was_told) in &told.made_wrong {
            let (made, told) = counts.entry(*term).or_default();
            *made += 1;
            *told += usize::from(*was_told);
            if !was_told {
                missed.push((path, *term));
            }
        }
    }
    out.push_str("\n| Term | Made wrong | Told |\n|---|---|---|\n");
    for (term, (made, told)) in counts {
        let _ = writeln!(out, "| {} | {made} | {told} |", label(term).0);
    }
    if !missed.is_empty() {
        out.push_str("\nNot told:\n\n");
    }
    for (path, term) in missed {
        let _ = writeln!(out, "- {}: {}", path.display(), label(term).0);
    }
    out
}

#[cfg(test)]
mod tests {
    use doc2einvoice_model::DataType;

    use super::wrong;

    #[test]
    fn values_made_wrong_follow_their_table() {
        let rows = [
            (DataType::Amount, "10.00", Some("11.37")),
            (DataType::Date, "2026-09-16", Some("2026-10-26")),
            (DataType::Code, "EUR", Some("XTS")),
            (DataType::DocumentReference, "RE-19", Some("RE-10")),
            (DataType::DocumentReference, "RE", None),
        ];
        for (data_type, text, expected) in rows {
            assert_eq!(wrong(data_type, text).as_deref(), expected, "{text}");
        }
    }
}
