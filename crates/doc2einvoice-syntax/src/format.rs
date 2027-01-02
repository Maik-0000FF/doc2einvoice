// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! How a single value is written: numbers, dates and attached files. Both
//! syntaxes take them from here.

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use chrono::Datelike;
use doc2einvoice_model::{Date, FIRST_YEAR, LAST_YEAR, WHITE_SPACE};
use rust_decimal::Decimal;

/// A date as UBL writes it (xs:date).
const UBL_DATE_PATTERN: &str = "%Y-%m-%d";

/// A date as CII writes it, in the date format named by [`CII_DATE_FORMAT`].
pub(crate) const CII_DATE_PATTERN: &str = "%Y%m%d";

/// The code of UNTDID 2379 for a date written as CCYYMMDD.
pub(crate) const CII_DATE_FORMAT: &str = "102";

/// A number as both syntaxes write it: digits, a point before the decimal
/// places, a minus sign for a negative number, no grouping.
///
/// | Number  | Written |
/// |---------|---------|
/// | 10.25   | 10.25   |
/// | -3.1    | -3.1    |
/// | 0       | 0       |
/// | 1.5000  | 1.5000  (places are kept as given) |
pub(crate) fn number(value: Decimal) -> String {
    value.to_string()
}

/// A date as UBL writes it.
///
/// | Date             | Written    |
/// |------------------|------------|
/// | 21 November 2026 | 2026-11-21 |
/// | 1 January 2027   | 2027-01-01 |
/// | 1 January 0001, 31 December 9999 | 0001-01-01, 9999-12-31 |
/// | a day of the year 0, of a year before it, or of the year 10000 | an error: no year of four digits |
///
/// # Errors
///
/// A day outside the years an invoice is dated in ([`writable_year`]).
pub(crate) fn ubl_date(date: Date) -> std::io::Result<String> {
    writable_year(date)?;
    Ok(date.format(UBL_DATE_PATTERN).to_string())
}

/// A date as CII writes it.
///
/// | Date             | Written  |
/// |------------------|----------|
/// | 21 November 2026 | 20261121 |
/// | 1 January 2027   | 20270101 |
/// | 1 January 0001, 31 December 9999 | 00010101, 99991231 |
/// | a day of the year 0, of a year before it, or of the year 10000 | an error: no year of four digits |
///
/// # Errors
///
/// A day outside the years an invoice is dated in ([`writable_year`]).
pub(crate) fn cii_date(date: Date) -> std::io::Result<String> {
    writable_year(date)?;
    Ok(date.format(CII_DATE_PATTERN).to_string())
}

/// Refuses a day whose year is not written in four digits. Both syntaxes
/// write the year so; another year would be written with a sign or a fifth
/// digit, in a form neither of them has.
fn writable_year(date: Date) -> std::io::Result<()> {
    if (FIRST_YEAR..=LAST_YEAR).contains(&date.year()) {
        Ok(())
    } else {
        Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("a day of the year {} cannot be written", date.year()),
        ))
    }
}

/// The content of an attached file written as Base64; none where it is written
/// otherwise.
///
/// | Written             | Read                                              |
/// |---------------------|---------------------------------------------------|
/// | `YWI=`              | `ab`                                              |
/// | the same in lines   | the same                                          |
/// | nothing             | nothing: an empty content                         |
/// | `YWI`, no padding   | none: XML Schema demands the padding, and without |
/// |                     | it the end may as well be lost                    |
/// | `YW?=`              | none                                              |
pub(crate) fn attached(written: &str) -> Option<Vec<u8>> {
    let written: String = written
        .chars()
        .filter(|each| !WHITE_SPACE.contains(each))
        .collect();
    BASE64.decode(written).ok()
}

/// The content of an attached file, as Base64 with padding.
pub(crate) fn attachment(content: &[u8]) -> String {
    BASE64.encode(content)
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use doc2einvoice_model::Date;
    use rust_decimal::Decimal;

    use super::{attached, attachment, cii_date, number, ubl_date};

    fn date(year: i32, month: u32, day: u32) -> Date {
        Date::from_ymd_opt(year, month, day).unwrap_or_else(|| unreachable!("{year}-{month}-{day}"))
    }

    #[test]
    fn numbers_follow_their_table() {
        for (given, written) in [
            ("10.25", "10.25"),
            ("-3.1", "-3.1"),
            ("0", "0"),
            ("1.5000", "1.5000"),
        ] {
            let value = Decimal::from_str(given).unwrap_or_else(|error| unreachable!("{error}"));
            assert_eq!(number(value), written);
        }
    }

    #[test]
    fn dates_follow_their_tables() {
        for (day, ubl, cii) in [
            (date(2026, 11, 21), "2026-11-21", "20261121"),
            (date(2027, 1, 1), "2027-01-01", "20270101"),
            (date(1, 1, 1), "0001-01-01", "00010101"),
            (date(9999, 12, 31), "9999-12-31", "99991231"),
        ] {
            assert_eq!(ubl_date(day).ok().as_deref(), Some(ubl));
            assert_eq!(cii_date(day).ok().as_deref(), Some(cii));
        }
        for day in [date(0, 12, 31), date(-1, 1, 1), date(10000, 1, 1)] {
            assert!(ubl_date(day).is_err(), "{day}");
            assert!(cii_date(day).is_err(), "{day}");
        }
    }

    #[test]
    fn attachments_are_base64_with_padding() {
        for (written, content) in [
            ("YWI=", Some(&b"ab"[..])),
            (" Y\nWI\r\n= ", Some(b"ab")),
            ("", Some(b"")),
            ("YWI", None),
            ("YW?=", None),
        ] {
            assert_eq!(attached(written).as_deref(), content, "{written}");
        }
        assert_eq!(attachment(b"ab"), "YWI=");
        assert_eq!(attachment(b""), "");
    }
}
