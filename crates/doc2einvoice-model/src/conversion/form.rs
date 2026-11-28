// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The forms a draft writes its values in, read strictly.
//!
//! A draft writes a number and a date in one form each. Anything else is
//! refused here, though a reader of numbers or of dates would take it: a
//! value read in a form the draft does not write was not written by what
//! fills a draft, and what it means is not known.

use std::str::FromStr;

use chrono::{Datelike, NaiveDate};
use rust_decimal::Decimal;

use super::ProblemKind;
use crate::draft::{DATE_FORMAT, Scheme};

/// The sign that starts a negative number.
const MINUS: char = '-';
/// The sign between the whole part of a number and its decimal places.
const DECIMAL_POINT: char = '.';

/// Whether a text is a number in the form a draft writes: digits, a decimal
/// point with digits on both sides where there are decimal places, and a
/// minus in front for a negative number.
///
/// | Text        | In the form                                    |
/// |-------------|------------------------------------------------|
/// | `1234.5`    | yes                                            |
/// | `0`         | yes                                            |
/// | `-3.10`     | yes                                            |
/// | `007`       | yes: the same number, written with zeros       |
/// | `5.`        | no: no digit after the point                   |
/// | `.5`        | no: no digit before the point                  |
/// | `1.2.3`     | no: two points                                 |
/// | `+5`        | no: a draft writes no plus                     |
/// | `--5`, `-`  | no                                             |
/// | `5-`        | no                                             |
/// | `1_000`     | no: a draft groups no digits                   |
/// | `1,000`     | no                                             |
/// | `1e3`       | no: a draft writes no exponent                 |
/// | ` 5`, `5 `  | no: a draft writes no space                    |
/// | `٥`         | no: digits are 0 to 9                          |
/// | empty       | no                                             |
fn is_plain_number(text: &str) -> bool {
    let unsigned = text.strip_prefix(MINUS).unwrap_or(text);
    let (whole, decimals) = match unsigned.split_once(DECIMAL_POINT) {
        Some((whole, decimals)) => (whole, Some(decimals)),
        None => (unsigned, None),
    };
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    digits(whole) && decimals.is_none_or(digits)
}

/// The number a draft wrote.
///
/// | Text                                  | Outcome                          |
/// |---------------------------------------|----------------------------------|
/// | a number in the form of a draft       | the number, exactly              |
/// | not in that form                      | refused: not a number            |
/// | more digits than a number can hold    | refused: not a number            |
/// | decimal places a number would round   | refused: not a number            |
pub fn number(text: &str) -> Result<Decimal, ProblemKind> {
    if !is_plain_number(text) {
        return Err(ProblemKind::NotANumber);
    }
    // The exact reader refuses what the usual one rounds without a word.
    let exact = Decimal::from_str_exact(text).map_err(|_| ProblemKind::NotANumber)?;
    // Read a second time the usual way, the number has to be the same: the
    // two agree on every number that fits.
    match Decimal::from_str(text) {
        Ok(usual) if usual == exact => Ok(exact),
        _ => Err(ProblemKind::NotANumber),
    }
}

/// The first and the last year a day of an invoice lies in. A draft writes a
/// year in four digits; the reader of dates also takes the year 0, years
/// before it and years of five digits, which are no year of an invoice.
const FIRST_YEAR: i32 = 1;
const LAST_YEAR: i32 = 9999;

/// The day a draft wrote.
///
/// | Text                            | Outcome                                     |
/// |---------------------------------|---------------------------------------------|
/// | `2026-11-21`                    | the day                                     |
/// | `0001-01-01`, `9999-12-31`      | the day: the first and the last year        |
/// | `0000-01-01`                    | refused: no year 0                          |
/// | `-0001-01-01`                   | refused: no year before the first           |
/// | `10000-01-01`, `+10000-01-01`   | refused: a year has four digits             |
/// | `2026-1-5`                      | refused: a draft writes two digits          |
/// | `21.11.2026`                    | refused: the form of a page, not of a draft |
/// | `2026-02-30`                    | refused: no such day                        |
/// | `2026-11-21 `                   | refused                                     |
/// | `+2026-11-21`                   | refused                                     |
/// | empty                           | refused                                     |
pub fn date(text: &str) -> Result<NaiveDate, ProblemKind> {
    let day = NaiveDate::parse_from_str(text, DATE_FORMAT).map_err(|_| ProblemKind::NotADate)?;
    // The reader of dates takes more than the one form; written back, a day
    // in that form is the text itself.
    let in_the_form = day.format(DATE_FORMAT).to_string() == text;
    if in_the_form && (FIRST_YEAR..=LAST_YEAR).contains(&day.year()) {
        Ok(day)
    } else {
        Err(ProblemKind::NotADate)
    }
}

/// What the standard says about a scheme beside a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchemeUse {
    /// The value has none.
    None,
    /// The value may name one.
    Optional,
    /// The value has to name one.
    Required,
    /// The value has to name one, and may name its version.
    RequiredWithVersion,
}

/// The scheme of a value, checked against what the standard says about it.
/// The identifier of the scheme and its version are given back as stated.
///
/// | The standard says        | Scheme stated                    | Outcome                       |
/// |--------------------------|----------------------------------|-------------------------------|
/// | none                     | none                             | none                          |
/// | none                     | any                              | refused: not allowed          |
/// | may name one             | none                             | none                          |
/// | may name one             | an identifier                    | the identifier                |
/// | has to name one          | none                             | refused: missing              |
/// | has to name one          | an identifier                    | the identifier                |
/// | may or has to name one   | a blank identifier               | refused: blank                |
/// | may or has to name one   | a version                        | refused: version not allowed  |
/// | may name its version     | an identifier and a version      | both                          |
/// | may name its version     | a blank version                  | refused: blank                |
pub fn scheme(
    stated: Option<&Scheme>,
    allowed: SchemeUse,
) -> Result<Option<(String, Option<String>)>, ProblemKind> {
    let Some(scheme) = stated else {
        return match allowed {
            SchemeUse::None | SchemeUse::Optional => Ok(None),
            SchemeUse::Required | SchemeUse::RequiredWithVersion => Err(ProblemKind::SchemeMissing),
        };
    };
    if allowed == SchemeUse::None {
        return Err(ProblemKind::SchemeNotAllowed);
    }
    let blank = |text: &String| text.trim().is_empty();
    if blank(&scheme.identifier) || scheme.version.as_ref().is_some_and(blank) {
        return Err(ProblemKind::SchemeBlank);
    }
    if scheme.version.is_some() && allowed != SchemeUse::RequiredWithVersion {
        return Err(ProblemKind::SchemeVersionNotAllowed);
    }
    Ok(Some((scheme.identifier.clone(), scheme.version.clone())))
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use chrono::NaiveDate;
    use rust_decimal::Decimal;

    use super::{SchemeUse, date, is_plain_number, number, scheme};
    use crate::conversion::ProblemKind;
    use crate::draft::Scheme;

    #[test]
    fn the_form_of_a_number_follows_its_table() {
        let table = [
            ("1234.5", true),
            ("0", true),
            ("-3.10", true),
            ("007", true),
            ("5.", false),
            (".5", false),
            ("1.2.3", false),
            ("+5", false),
            ("--5", false),
            ("-", false),
            ("5-", false),
            ("1_000", false),
            ("1,000", false),
            ("1e3", false),
            (" 5", false),
            ("5 ", false),
            ("٥", false),
            ("", false),
        ];
        for (text, expected) in table {
            assert_eq!(is_plain_number(text), expected, "{text}");
        }
    }

    #[test]
    fn a_number_is_read_exactly_or_not_at_all() -> Result<(), rust_decimal::Error> {
        assert_eq!(number("1234.5"), Ok(Decimal::from_str("1234.5")?));
        assert_eq!(number("-3.10"), Ok(Decimal::from_str("-3.1")?));
        assert_eq!(number("007"), Ok(Decimal::from_str("7")?));
        // The usual reader takes each of these.
        for text in ["+5", "1_000", ".5", "5.", "1e3"] {
            assert!(Decimal::from_str(text).is_ok(), "{text}");
            assert_eq!(number(text), Err(ProblemKind::NotANumber), "{text}");
        }
        // More digits than a number holds.
        assert_eq!(
            number("79228162514264337593543950336"),
            Err(ProblemKind::NotANumber)
        );
        // The usual reader rounds this one to five.
        let rounded = "5.00000000000000000000000000000000001";
        assert_eq!(Decimal::from_str(rounded), Ok(Decimal::from_str("5")?));
        assert_eq!(number(rounded), Err(ProblemKind::NotANumber));
        Ok(())
    }

    #[test]
    fn a_day_follows_its_table() {
        let day = NaiveDate::from_ymd_opt(2026, 11, 21);

        assert_eq!(date("2026-11-21").ok(), day);
        assert_eq!(date("0001-01-01").ok(), NaiveDate::from_ymd_opt(1, 1, 1));
        assert_eq!(
            date("9999-12-31").ok(),
            NaiveDate::from_ymd_opt(9999, 12, 31)
        );
        for text in [
            "0000-01-01",
            "-0001-01-01",
            "10000-01-01",
            "+10000-01-01",
            "2026-1-5",
            "21.11.2026",
            "2026-02-30",
            "2026-11-21 ",
            "+2026-11-21",
            "",
        ] {
            assert_eq!(date(text), Err(ProblemKind::NotADate), "{text}");
        }
    }

    #[test]
    fn a_scheme_follows_its_table() {
        let named = |identifier: &str, version: Option<&str>| Scheme {
            identifier: identifier.to_owned(),
            version: version.map(str::to_owned),
        };
        let plain = named("0088", None);
        let versioned = named("STI", Some("2.0"));
        let read = |identifier: &str, version: Option<&str>| {
            Ok(Some((identifier.to_owned(), version.map(str::to_owned))))
        };
        let table = [
            (None, SchemeUse::None, Ok(None)),
            (
                Some(&plain),
                SchemeUse::None,
                Err(ProblemKind::SchemeNotAllowed),
            ),
            (None, SchemeUse::Optional, Ok(None)),
            (Some(&plain), SchemeUse::Optional, read("0088", None)),
            (None, SchemeUse::Required, Err(ProblemKind::SchemeMissing)),
            (Some(&plain), SchemeUse::Required, read("0088", None)),
            (
                None,
                SchemeUse::RequiredWithVersion,
                Err(ProblemKind::SchemeMissing),
            ),
            (
                Some(&versioned),
                SchemeUse::RequiredWithVersion,
                read("STI", Some("2.0")),
            ),
            (
                Some(&plain),
                SchemeUse::RequiredWithVersion,
                read("0088", None),
            ),
            (
                Some(&versioned),
                SchemeUse::Optional,
                Err(ProblemKind::SchemeVersionNotAllowed),
            ),
            (
                Some(&versioned),
                SchemeUse::Required,
                Err(ProblemKind::SchemeVersionNotAllowed),
            ),
        ];
        for (stated, allowed, expected) in table {
            assert_eq!(scheme(stated, allowed), expected, "{stated:?} {allowed:?}");
        }
        for blank in [named(" ", None), named("STI", Some(""))] {
            for allowed in [
                SchemeUse::Optional,
                SchemeUse::Required,
                SchemeUse::RequiredWithVersion,
            ] {
                assert_eq!(
                    scheme(Some(&blank), allowed),
                    Err(ProblemKind::SchemeBlank),
                    "{blank:?} {allowed:?}"
                );
            }
        }
    }
}
