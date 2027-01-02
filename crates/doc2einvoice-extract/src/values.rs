// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading one value from the words printed after a label, in the form the
//! draft writes it. Each reader takes the words in reading order and tells
//! how many of them the value used, so that its place can be given.
//!
//! A reader refuses what it cannot read without guessing: a date whose day
//! and month could be swapped, or a number whose separator could group
//! thousands or mark decimals.

use std::ops::RangeInclusive;

use chrono::NaiveDate;
use doc2einvoice_model::{Amount, CountryCode, CurrencyCode, DATE_FORMAT};
use iban::{Iban, IbanLike};
use rust_decimal::Decimal;

use crate::labels::{
    self, CLOSING_BRACKET, NUMBER_MARKERS, OPENING_BRACKET, bracketed, normalized,
};

/// A value read from words: its text in the form of the draft, and how many
/// of the words, from the first on, it was read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Read {
    pub text: String,
    /// The words skipped before the value.
    pub skipped: usize,
    /// The words the value was read from, after the skipped ones.
    pub used: usize,
    /// The characters at the end of the last of these words that follow the
    /// value without belonging to it, as a comma or the full stop of a
    /// sentence: its place ends before them.
    pub left_out: usize,
    /// Whether a part of the value does not stand on the page and was worked
    /// out: the century of a year printed with two digits.
    pub worked_out: bool,
}

/// Punctuation that may follow a value without belonging to it.
const TRAILING: &[char] = &[',', ';', ':'];

/// How many characters of such punctuation `word` ends with.
///
/// | Word                     | Characters |
/// |--------------------------|------------|
/// | `100,00`, `19%`, `12€`   | 0          |
/// | `100,00,`, `19%;`        | 1          |
/// | `4711,:`                 | 2          |
/// | `100,00-`                | 0 (the sign belongs to the value) |
/// | `29.10.2015.`            | 0 (the full stop, only [`date`] knows) |
pub fn trailing(word: &str) -> usize {
    word.chars()
        .rev()
        .take_while(|character| TRAILING.contains(character))
        .count()
}

/// The same of the last of `words`, which a value was read from.
fn trailing_last(words: &[&str]) -> usize {
    words.last().map_or(0, |word| trailing(word))
}

/// How a date is printed: the character between its parts, whether the
/// year comes first, and whether the year may have two digits.
struct DateForm {
    separator: char,
    year_first: bool,
    short_year: bool,
    /// Whether day and month could also be read the other way round.
    may_swap: bool,
}

/// The forms dates are read in: day, month and year with dots; the ISO
/// form; day, month and year with slashes, which is also how the month
/// first is printed.
const DATE_FORMS: [DateForm; 3] = [
    DateForm {
        separator: '.',
        year_first: false,
        short_year: true,
        may_swap: false,
    },
    DateForm {
        separator: '-',
        year_first: true,
        short_year: false,
        may_swap: false,
    },
    DateForm {
        separator: '/',
        year_first: false,
        short_year: false,
        may_swap: true,
    },
];

/// The point that ends a sentence, which may follow a date without
/// belonging to it.
const SENTENCE_END: char = '.';

/// The century a year printed with two digits is taken to lie in: an
/// invoice that is read now was most likely written in this one. The year
/// is then worked out, not read.
const CENTURY: i32 = 2000;

/// How many digits a year is printed with.
pub const SHORT_YEAR: usize = 2;
const LONG_YEAR: usize = 4;

/// How many digits a day or month is printed with at most.
pub const DAY_DIGITS: usize = 2;

/// The highest number of a month; a day above it cannot be a month.
const MONTHS: u32 = 12;

/// The signs a number may carry for minus: the hyphen and the minus sign.
const MINUS_SIGNS: [char; 2] = ['-', '\u{2212}'];

/// The separators of a printed number.
pub const SEPARATORS: [char; 2] = ['.', ','];

/// How many digits a group of thousands has.
pub const GROUP_DIGITS: usize = 3;

/// Currency marks that name exactly one currency.
const CURRENCY_SYMBOLS: [(&str, &str); 2] = [("€", "EUR"), ("£", "GBP")];

/// The letters of the country a VAT identifier starts with.
const VAT_COUNTRY_LETTERS: usize = 2;

/// How many words a VAT identifier printed in groups spans at most, as
/// `DE 123 456 789`.
const VAT_WORDS_MOST: usize = 5;

/// How many words an IBAN printed in groups of four spans at most: 34
/// characters.
const IBAN_WORDS_MOST: usize = 9;

/// The lengths a BIC may have: without the code of a branch, and with it.
const BIC_LENGTHS: [usize; 2] = [8, 11];

/// The letters a BIC starts with, which name the bank, and the letters of
/// its country after them.
const BIC_BANK_LETTERS: usize = 4;
const BIC_COUNTRY_LETTERS: usize = 2;

/// How many digits a German tax number has: ten or eleven as a tax office
/// writes it, thirteen in the form of the whole country.
const TAX_NUMBER_DIGITS: RangeInclusive<usize> = 10..=13;

/// What parts the groups of a tax number, as in `201/113/40209`.
const TAX_NUMBER_SEPARATOR: char = '/';

/// The sign of a rate, as in `19 %` or `19%`.
pub const PERCENT: char = '%';

/// How many words after a label a number marker may stand, not counting
/// words in brackets.
const MARKER_REACH: usize = 3;

/// The highest rate of a tax: the whole of what it is charged on.
const RATE_MOST: Decimal = Decimal::ONE_HUNDRED;

/// The identifier the words stand for: the first word, or the word after a
/// number marker among the first few, if it holds a digit and is no date.
///
/// | Words                              | Read                          |
/// |------------------------------------|-------------------------------|
/// | `RE-2026-17`                       | `RE-2026-17`                  |
/// | `471102,` `vom`                    | `471102`                      |
/// | `RE-20190610/507` `issued`         | `RE-20190610/507`             |
/// | `Bau` `(877)` `Nr.` `210113`       | `210113`, three words skipped |
/// | `des` `Versicherers` `Nr.` `4711`  | `4711`, three words skipped   |
/// | `des` `Versicherers` `(575)` `Nr.` `0012`  | `0012` (the code in brackets not counted) |
/// | `(Selbst` `ausgestellte` `Rechnung)` `(389)` `Nr.` `4711` | `4711` |
/// | `a` `b` `c` `Nr.` `4711`           | none (the marker too far)     |
/// | `Nr.` `Kunde:`                     | none (no digit after it)      |
/// | `des` `Versicherers`               | none (no digit)               |
/// | `gemäß` `Bestellung` `vom`         | none                          |
/// | `16.09.2026`, `16.09.2026.`        | none (a date)                 |
/// | `(380)`                            | none (a code in brackets)     |
/// | `Nr.` `16.09.2026`                 | none (a date after the marker) |
/// | nothing                            | none                          |
pub fn identifier(words: &[&str]) -> Option<Read> {
    if let Some(text) = identifier_word(words.first()?) {
        return Some(Read {
            text,
            skipped: 0,
            used: 1,
            left_out: trailing_last(&words[..1]),
            worked_out: false,
        });
    }
    let skipped = after_marker(words)?;
    let text = identifier_word(words.get(skipped)?)?;
    Some(Read {
        text,
        skipped,
        used: 1,
        left_out: trailing_last(&words[..=skipped]),
        worked_out: false,
    })
}

/// The word after a number marker that stands within the first few words,
/// not counting words in brackets.
fn after_marker(words: &[&str]) -> Option<usize> {
    let mut depth = 0_usize;
    let mut counted = 0;
    for (index, word) in words.iter().enumerate() {
        let opens = word.starts_with(OPENING_BRACKET);
        let inside = depth > 0 || opens;
        if opens {
            depth += 1;
        }
        if word.ends_with(CLOSING_BRACKET) {
            depth = depth.saturating_sub(1);
        }
        if inside {
            continue;
        }
        if NUMBER_MARKERS.contains(&normalized(word).as_str()) {
            return Some(index + 1);
        }
        counted += 1;
        if counted == MARKER_REACH {
            return None;
        }
    }
    None
}

/// The word as an identifier, if it holds a digit and is neither a date nor
/// a code in brackets.
fn identifier_word(word: &str) -> Option<String> {
    let word = word.trim_end_matches(TRAILING);
    let usable = bracketed(word).is_none()
        && word.chars().any(|c| c.is_ascii_digit())
        && date(&[word]).is_none();
    usable.then(|| word.to_owned())
}

/// The date the first word stands for.
///
/// | Words           | Read         |
/// |-----------------|--------------|
/// | `16.09.2026`    | `2026-09-16` |
/// | `6.9.2026`      | `2026-09-06` |
/// | `16.09.26`      | `2026-09-16`, worked out: the century is not printed |
/// | `16.09.99`      | `2099-09-16`, worked out: every such year lies in this century |
/// | `2026-09-16`    | `2026-09-16` |
/// | `16/11/2017`    | `2017-11-16` |
/// | `05/08/2026`    | none (day and month could be swapped) |
/// | `05/05/2026`    | `2026-05-05` (both readings agree) |
/// | `16.09.2026,`   | `2026-09-16` |
/// | `16.09.2026.`, `2026-09-16.` | `2026-09-16` (the point ends the sentence) |
/// | `16.09.2026.,`  | `2026-09-16` (likewise, then a comma) |
/// | `16.09.2026..`  | none         |
/// | `31.02.2026`, `29.02.2026`, `0.9.2026`, `16.13.2026` | none (no such day) |
/// | `16.09.026`, `16.09.20266`, `016.09.2026`, `26-09-16` | none |
/// | `16-09-2026`, `16.09`, `16.09.`, `16/11/17` | none |
/// | `١٦.٠٩.٢٠٢٦` (digits of another script) | none |
/// | `2.7`, `Datum`, `.`  | none      |
pub fn date(words: &[&str]) -> Option<Read> {
    let word = words.first()?.trim_end_matches(TRAILING);
    let read = |word: &str| DATE_FORMS.iter().find_map(|form| dated(word, form));
    let (parsed, worked_out, ended) =
        read(word)
            .map(|(day, century)| (day, century, 0))
            .or_else(|| {
                let (day, century) = read(word.strip_suffix(SENTENCE_END)?)?;
                Some((day, century, 1))
            })?;
    Some(Read {
        text: parsed.format(DATE_FORMAT).to_string(),
        skipped: 0,
        used: 1,
        left_out: trailing_last(&words[..1]) + ended,
        worked_out,
    })
}

/// The date `word` stands for in `form`, if it has the shape of the form,
/// and whether its century was worked out.
fn dated(word: &str, form: &DateForm) -> Option<(NaiveDate, bool)> {
    let parts: Vec<&str> = word.split(form.separator).collect();
    let [first, second, third] = parts.as_slice() else {
        return None;
    };
    let (year, day, month) = if form.year_first {
        (*first, *third, *second)
    } else {
        (*third, *first, *second)
    };
    let digits = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit());
    if !digits(year) || !digits(day) || !digits(month) {
        return None;
    }
    if day.len() > DAY_DIGITS || month.len() > DAY_DIGITS {
        return None;
    }
    let short = match year.len() {
        SHORT_YEAR if form.short_year => true,
        LONG_YEAR => false,
        _ => return None,
    };
    let year: i32 = year.parse().ok()?;
    let (day, month): (u32, u32) = (day.parse().ok()?, month.parse().ok()?);
    let parsed = NaiveDate::from_ymd_opt(if short { CENTURY + year } else { year }, month, day)?;
    let unambiguous = !form.may_swap || day > MONTHS || day == month;
    unambiguous.then_some((parsed, short))
}

/// The amount the first word after any currency marks and rates stands
/// for.
///
/// | Words                     | Read                       |
/// |---------------------------|----------------------------|
/// | `571,04` `€`              | `571.04`                   |
/// | `1.234,50`                | `1234.5`                   |
/// | `1,234.50`                | `1234.5`                   |
/// | `12.345.678,90`           | `12345678.9`               |
/// | `1.234.567`               | `1234567`                  |
/// | `1234,567`                | `1234.567` (no group has four digits) |
/// | `EUR` `-1,12`             | `-1.12`, one word skipped  |
/// | `€` `571.04`              | `571.04`, one word skipped |
/// | `19` `%` `11,20`          | `11.2`, two words skipped (a rate before it) |
/// | `19%` `11,20`             | `11.2`, one word skipped   |
/// | `EUR` `19,00%` `11,20`    | `11.2`, two words skipped  |
/// | `571,04€`, `€571.04`      | `571.04`                   |
/// | `−7,67` (minus sign)      | `-7.67`                    |
/// | `218,48-`                 | `-218.48`                  |
/// | `0,025`                   | `0.025`                    |
/// | `100`                     | `100`                      |
/// | `0,` and 29 decimal places, 30 digits | none (more than a number holds: never rounded) |
/// | `1.234`, `1,234`          | none (thousands or decimals) |
/// | `1.23.4`, `1,2,3`, `1.234.5` | none (groups out of place) |
/// | `1,234,5.0`, `1.0,5`      | none                       |
/// | `12,5%`, `19` `%`         | none (only a rate)         |
/// | `(19` `%)` `11,20`        | `11.2` (a rate in brackets passed over) |
/// | `119%` `11,20`, `-5%` `11,20` | none (no rate to pass over, and no number) |
/// | `1` `234,50` (two words)  | `1` (a space may part columns as well as groups) |
/// | `in` `EUR`                | none                       |
pub fn amount(words: &[&str]) -> Option<Read> {
    let (skipped, value) = number_after_marks(words)?;
    Some(Read {
        text: value.normalize().to_string(),
        skipped,
        used: 1,
        left_out: trailing_last(&words[..=skipped]),
        worked_out: false,
    })
}

/// A monetary amount, as a total is: an amount with at most the decimal
/// places the model allows.
///
/// | Words       | Read     |
/// |-------------|----------|
/// | `571,04`    | `571.04` |
/// | `1.234,50`  | `1234.5` |
/// | `1234,567`  | none (three decimal places) |
/// | `0,025`     | none     |
/// | `19` `%` `11,20` | `11.2` |
pub fn monetary(words: &[&str]) -> Option<Read> {
    let (skipped, value) = number_after_marks(words)?;
    let amount = Amount::new(value).ok()?;
    Some(Read {
        text: amount.value().to_string(),
        skipped,
        used: 1,
        left_out: trailing_last(&words[..=skipped]),
        worked_out: false,
    })
}

/// A total after its label: a monetary amount, unless the word after it
/// could be a further group of the same number. A page that groups
/// thousands with a space prints `1 234,50`; whether `1` is the amount or its
/// first group, nothing in the words says, so neither is read.
///
/// In the columns of a line the same two words are mostly two values, a
/// quantity and a price; there [`monetary`] reads the first.
///
/// | Words                 | Read     |
/// |-----------------------|----------|
/// | `571,04` `€`          | `571.04` |
/// | `1` `234,50` `€`      | none (one amount in two groups, or two) |
/// | `1` `234` `567,89`    | none     |
/// | `12` `345`, `-1` `234,50`, `1` `234,50,` | none |
/// | `1` `234,50-`, `1` `234-`  | none (the minus behind is that of the whole number) |
/// | `1` `-234,50`           | `1` (a number of its own follows) |
/// | `EUR` `1` `234,50`    | none (after the mark as well) |
/// | `1` `23,50`, `1` `2345,50` | `1` (no group of three digits follows) |
/// | `1,00` `234,50`       | `1` (an amount with decimals is whole) |
/// | `1234` `567,00`       | `1234` (four digits are no first group) |
/// | `1` `€` `234,50`      | `1` (the mark ends the amount) |
/// | `19` `%` `119,00`     | `119` (a rate before it) |
/// | `1`                   | `1`      |
pub fn total(words: &[&str]) -> Option<Read> {
    let read = monetary(words)?;
    let word = strip_currency(words.get(read.skipped)?.trim_end_matches(TRAILING));
    let next = words.get(read.skipped + read.used);
    let first_group = is_first_group(signed(word).1);
    (!(first_group && next.is_some_and(|next| is_further_group(next)))).then_some(read)
}

/// Whether `digits` could be the first group of a number grouped by
/// thousands: one to three digits and nothing else.
fn is_first_group(digits: &str) -> bool {
    (1..=GROUP_DIGITS).contains(&digits.len()) && digits.chars().all(|c| c.is_ascii_digit())
}

/// Whether `word` could go on a number grouped by thousands: three digits,
/// then nothing or a separator and decimals, and after them the minus of a
/// number that carries its sign behind.
///
/// | Word                              | Further group |
/// |-----------------------------------|---------------|
/// | `234`, `234,50`, `234.50`         | yes           |
/// | `234,50,`, `234,`, `234,50€`      | yes (a comma behind is punctuation) |
/// | `234,50-`, `234-`, `234,50−`      | yes (the sign of the whole number) |
/// | `-234,50`                         | no (a number of its own) |
/// | `23,50`, `2345,50`, `234,5x`      | no            |
/// | `2٣4`, `€`, nothing               | no            |
fn is_further_group(word: &str) -> bool {
    let word = strip_currency(word.trim_end_matches(TRAILING));
    let word = word.strip_suffix(MINUS_SIGNS).unwrap_or(word);
    let (group, rest) = word.split_at_checked(GROUP_DIGITS).unwrap_or((word, ""));
    let digits = |text: &str| !text.is_empty() && text.chars().all(|c| c.is_ascii_digit());
    let decimals = rest.strip_prefix(SEPARATORS).is_some_and(&digits);
    group.len() == GROUP_DIGITS && digits(group) && (rest.is_empty() || decimals)
}

/// The number of the first word after currency marks and rates, and how
/// many words were skipped before it.
fn number_after_marks(words: &[&str]) -> Option<(usize, Decimal)> {
    let mut skipped = 0;
    loop {
        let word = words.get(skipped)?.trim_end_matches(TRAILING);
        if currency_mark(word).is_some() {
            skipped += 1;
        } else if let Some(rate) = rate(&words[skipped..]) {
            skipped += rate.used;
        } else {
            return Some((skipped, number(strip_currency(word))?));
        }
    }
}

/// A rate with its sign, joined to it or as the next word, in brackets or
/// not.
///
/// | Words               | Read                 |
/// |---------------------|----------------------|
/// | `19%`               | `19`                 |
/// | `19` `%`            | `19`, two words      |
/// | `19,00` `%`         | `19`, two words      |
/// | `20,0%`, `5.5%`     | `20`, `5.5`          |
/// | `(19` `%)`          | `19`, two words      |
/// | `(19%)`, `19%,`     | `19`                 |
/// | `0%`, `100%`        | `0`, `100`           |
/// | `19`, `19` `EUR`    | none (no sign)       |
/// | `%`, `(%)`          | none (no number)     |
/// | `%` `19`            | none (the sign first) |
/// | `-5%`, `5-%`        | none (below nothing) |
/// | `119%`              | none (above the whole) |
/// | `1.234%`            | none (thousands or decimals) |
/// | `MwSt%`             | none                 |
/// | nothing             | none                 |
pub fn rate(words: &[&str]) -> Option<Read> {
    let closed = |word: &str| -> String {
        word.trim_end_matches(TRAILING)
            .trim_end_matches(CLOSING_BRACKET)
            .to_owned()
    };
    let head = closed(words.first()?.trim_start_matches(OPENING_BRACKET));
    let sign_follows = words
        .get(1)
        .is_some_and(|next| closed(next) == PERCENT.to_string());
    let (digits, used) = match head.strip_suffix(PERCENT) {
        Some(digits) => (digits, 1),
        None if sign_follows => (head.as_str(), 2),
        None => return None,
    };
    let value = number(digits).filter(|value| may_be_rate(*value))?;
    Some(Read {
        text: value.normalize().to_string(),
        skipped: 0,
        used,
        left_out: trailing_last(&words[..used]),
        worked_out: false,
    })
}

/// Whether a number can be the rate of a tax: from nothing to the whole.
pub fn may_be_rate(value: Decimal) -> bool {
    (Decimal::ZERO..=RATE_MOST).contains(&value)
}

/// The word without a currency symbol at its start or end.
fn strip_currency(word: &str) -> &str {
    CURRENCY_SYMBOLS.iter().fold(word, |text, (symbol, _)| {
        text.trim_start_matches(symbol).trim_end_matches(symbol)
    })
}

/// Whether `text` carries a sign for minus, in front or behind, and what
/// stands beside it.
fn signed(text: &str) -> (bool, &str) {
    match (
        text.strip_prefix(MINUS_SIGNS),
        text.strip_suffix(MINUS_SIGNS),
    ) {
        (Some(rest), _) | (None, Some(rest)) => (true, rest),
        (None, None) => (false, text),
    }
}

/// The number `text` stands for, a sign in front or behind. A number with
/// more digits than a number holds is none: it would be rounded, and what is
/// read is never changed.
fn number(text: &str) -> Option<Decimal> {
    let (negative, digits) = signed(text);
    let value = Decimal::from_str_exact(&plain_digits(digits)?).ok()?;
    Some(if negative { -value } else { value })
}

/// The two numbers a word can stand for whose one separator could group
/// thousands or mark decimals: first read as thousands, then as decimals.
/// Which one is meant, only what stands around the word can tell.
///
/// | Word                 | As thousands | As decimals |
/// |----------------------|--------------|-------------|
/// | `1.000`, `1,000`     | 1000         | 1.000       |
/// | `12.345`             | 12345        | 12.345      |
/// | `-1.000`, `1.000-`   | -1000        | -1.000      |
/// | `1.000,`, `€1.000`   | 1000         | 1.000       |
/// | `0.025`              | none (decimals)            | |
/// | `1.234,50`, `1.000.000` | none (not open)         | |
/// | `1234`, `1.23`, `1.2345` | none (not open)        | |
/// | `Stk`, nothing       | none                       | |
pub fn open_number(word: &str) -> Option<(Decimal, Decimal)> {
    let (negative, digits) = signed(strip_currency(word.trim_end_matches(TRAILING)));
    let at = digits.find(SEPARATORS)?;
    let (whole, rest) = digits.split_at(at);
    let fraction = &rest[rest.chars().next()?.len_utf8()..];
    let digits_only = |text: &str| !text.is_empty() && text.chars().all(|c| c.is_ascii_digit());
    let open = digits_only(whole)
        && digits_only(fraction)
        && fraction.len() == GROUP_DIGITS
        && whole.len() <= GROUP_DIGITS
        && whole != "0";
    if !open {
        return None;
    }
    let thousands = Decimal::from_str_exact(&format!("{whole}{fraction}")).ok()?;
    let decimals = Decimal::from_str_exact(&format!("{whole}.{fraction}")).ok()?;
    let sign = |value: Decimal| if negative { -value } else { value };
    Some((sign(thousands), sign(decimals)))
}

/// The digits with a point for decimals and no separators of thousands, by
/// the separators `digits` holds:
///
/// - none: the digits;
/// - both: the last one marks decimals, the other groups thousands;
/// - one, more than once: it groups thousands;
/// - one, once: it marks decimals, unless three digits follow it and the
///   digits before it could be a first group of thousands, which leaves it
///   open.
fn plain_digits(digits: &str) -> Option<String> {
    if !digits
        .chars()
        .all(|c| c.is_ascii_digit() || SEPARATORS.contains(&c))
    {
        return None;
    }
    let Some(last) = digits.rfind(SEPARATORS) else {
        return (!digits.is_empty()).then(|| digits.to_owned());
    };
    let mark = digits[last..].chars().next()?;
    let (whole, fraction) = (&digits[..last], &digits[last + mark.len_utf8()..]);
    let other = SEPARATORS
        .into_iter()
        .find(|separator| *separator != mark)?;
    if whole.contains(mark) && !whole.contains(other) {
        return ungrouped(digits, mark);
    }
    let open = !whole.contains(other)
        && fraction.len() == GROUP_DIGITS
        && whole.len() <= GROUP_DIGITS
        && whole != "0";
    if open || fraction.is_empty() || whole.contains(mark) {
        return None;
    }
    Some(format!("{}.{fraction}", ungrouped(whole, other)?))
}

/// `text` without its separators of thousands, if each group after the
/// first has three digits and the first one to three.
fn ungrouped(text: &str, separator: char) -> Option<String> {
    let mut groups = text.split(separator);
    let first = groups.next()?;
    let grouped = text.contains(separator);
    let first_fits = !first.is_empty() && (!grouped || first.len() <= GROUP_DIGITS);
    let rest_fit = groups.all(|group| group.len() == GROUP_DIGITS);
    (first_fits && rest_fit && text.chars().all(|c| c.is_ascii_digit() || c == separator))
        .then(|| text.replace(separator, ""))
}

/// The currency a word marks: a symbol that names one currency, or a code
/// the standard allows.
///
/// | Word   | Currency |
/// |--------|----------|
/// | `€`    | `EUR`    |
/// | `£`    | `GBP`    |
/// | `EUR`  | `EUR`    |
/// | `CHF`  | `CHF`    |
/// | `$`    | none (several currencies use it) |
/// | `VAT`, `NET`, `GLN` | none (three capitals, but no currency) |
/// | `Eur`, `EURO` | none |
pub fn currency_mark(word: &str) -> Option<String> {
    if let Some((_, code)) = CURRENCY_SYMBOLS.iter().find(|(symbol, _)| *symbol == word) {
        return Some((*code).to_owned());
    }
    CurrencyCode::new(word)
        .ok()
        .map(|code| code.as_str().to_owned())
}

/// Whether a word is an amount printed with decimals, as currency marks
/// stand beside.
///
/// | Word      | Decimals |
/// |-----------|----------|
/// | `571,04`  | yes      |
/// | `€571.04` | yes      |
/// | `372876`  | no       |
/// | `1.234`   | no (not an amount) |
pub fn has_decimals(word: &str) -> bool {
    word.contains(SEPARATORS) && amount(&[word]).is_some()
}

/// The currency of a symbol joined to an amount with decimals, as in
/// `€571.04` or `571,04€`.
///
/// | Word       | Currency |
/// |------------|----------|
/// | `€571.04`  | `EUR`    |
/// | `571,04€`  | `EUR`    |
/// | `€`        | none (no amount) |
/// | `€100`     | none (no decimals) |
pub fn joined_symbol(word: &str) -> Option<String> {
    let (_, code) = CURRENCY_SYMBOLS.iter().find(|(symbol, _)| {
        word != *symbol && (word.starts_with(symbol) || word.ends_with(symbol))
    })?;
    has_decimals(word).then(|| (*code).to_owned())
}

/// The VAT identifier the first words stand for, whether printed in one or
/// in groups: the words from the first on that start with the two letters of
/// a country and have the form of a VAT identifier of that country, as the
/// library for VAT identifiers checks it. Only the form is checked, not the
/// check digit: an identifier that is printed wrong is better questioned in
/// the form than left out.
///
/// Some countries have identifiers of several lengths. Printed in groups,
/// such an identifier has the form of one before its last group: it goes on
/// as long as groups of digits follow that leave it the form of one.
///
/// A VAT identifier is written in the capital letters and digits of ASCII.
/// Words with anything else are no identifier and are not handed to the
/// library: it writes small letters as capitals, which would change what is
/// read, and it takes a digit of another script for a digit and then stops
/// the program when it calculates with it.
///
/// | Words                         | Read            |
/// |-------------------------------|-----------------|
/// | `DE123456789`                 | `DE123456789`   |
/// | `DE` `123` `456` `789`        | `DE123456789`, four words |
/// | `ATU12345678`                 | `ATU12345678`   |
/// | `FR11999999998`               | `FR11999999998` |
/// | `DE123456789,`                | `DE123456789`   |
/// | `RO` `12` `345` `678`         | `RO12345678`, four words (not `RO12`) |
/// | `RO12` `345` `Seite`          | `RO12345`, two words |
/// | `RO12,` `345`                 | `RO12` (the comma ends it) |
/// | `RO12` `3A5`                  | `RO12` (no group of digits follows) |
/// | `DE` `123` `456` `789` `12`   | `DE123456789`, four words (no German identifier has eleven digits) |
/// | `DE012345678`                 | none (no German identifier starts with 0) |
/// | `DE12345678`                  | none (eight digits) |
/// | `DE`                          | none            |
/// | `123456789`                   | none (no country) |
/// | `DEUTSCHLAND`                 | none            |
/// | `de123456789`                 | none            |
/// | `ATu12345678`                 | none (a small letter) |
/// | `DE12345678٣`                 | none (a digit of another script) |
/// | `PT12345678٣`, `LU1234567٣`   | none (the same, other countries) |
/// | `DE` `123` `456` `78٣`        | none (the same, in groups) |
pub fn vat_identifier(words: &[&str]) -> Option<Read> {
    let first = words.first()?;
    let country = first.get(..VAT_COUNTRY_LETTERS)?;
    if !country.chars().all(|c| c.is_ascii_uppercase()) {
        return None;
    }
    let most = VAT_WORDS_MOST.min(words.len());
    let mut found = None;
    for used in 1..=most {
        let word = words[used - 1];
        let group = word.trim_end_matches(TRAILING);
        if found.is_some() && !group.chars().all(|c| c.is_ascii_digit()) {
            break;
        }
        if let Some(text) = vat_form(&words[..used], country) {
            found = Some(Read {
                text,
                skipped: 0,
                used,
                left_out: trailing_last(&words[..used]),
                worked_out: false,
            });
        }
        if found.is_some() && group != word {
            break;
        }
    }
    found
}

/// The words joined, if they have the form of a VAT identifier of
/// `country` and are written as one.
fn vat_form(words: &[&str], country: &str) -> Option<String> {
    let joined: String = words
        .iter()
        .map(|word| word.trim_end_matches(TRAILING))
        .collect();
    if !joined.is_ascii() || joined.chars().any(|c| c.is_ascii_lowercase()) {
        return None;
    }
    let checked = vat_id_validator::check_vat(&joined);
    let text = checked.value.filter(|_| checked.is_valid_format)?;
    text.starts_with(country).then_some(text)
}

/// The IBAN the first words stand for, whether printed in one or in groups
/// of four, as the library for IBANs checks it: the fewest words from the
/// first on that form a valid IBAN. It is written in its electronic form.
///
/// | Words                                    | Read                      |
/// |------------------------------------------|---------------------------|
/// | `DE02120300000000202051`                 | that, one word            |
/// | `DE02` `1203` `0000` `0000` `2020` `51`  | `DE02120300000000202051`, six words |
/// | the same, then `BIC:`                    | the same                  |
/// | `DE02` `1203` `0000` `0000` `2020` `52`  | none (wrong check digits) |
/// | `4711`                                   | none                      |
pub fn iban(words: &[&str]) -> Option<Read> {
    (1..=IBAN_WORDS_MOST.min(words.len())).find_map(|used| {
        let joined: String = words[..used]
            .iter()
            .map(|word| word.trim_end_matches(TRAILING))
            .collect();
        let parsed = joined.parse::<Iban>().ok()?;
        Some(Read {
            text: parsed.electronic_str().to_owned(),
            skipped: 0,
            used,
            left_out: trailing_last(&words[..used]),
            worked_out: false,
        })
    })
}

/// The BIC the first word stands for: capitals and digits in one of its two
/// lengths, four letters of the bank, then the code of a country.
///
/// | Words                 | Read          |
/// |-----------------------|---------------|
/// | `COBADEFFXXX`         | `COBADEFFXXX` |
/// | `COBADEFF`            | `COBADEFF`    |
/// | `BYLADEM1001,`        | `BYLADEM1001` |
/// | `COBADEFFXX`          | none (ten characters) |
/// | `COBAZZFF`            | none (no country) |
/// | `C0BADEFF`            | none (a digit in the letters of the bank) |
/// | `cobadeffxxx`         | none (small letters) |
/// | `COBA` `DEFF` `XXX`   | none (printed in groups, which is not put together) |
/// | `COBADEFFÄXX`         | none (a letter outside the alphabet of a BIC) |
/// | `Musterbank`          | none          |
/// | `POSTBANK`            | `POSTBANK`: a word of capitals in the form of a BIC is taken for one. Nothing but a list of the banks could tell them apart, and it is read only after its label. That is decided, not left open. |
/// | nothing               | none          |
pub fn bic(words: &[&str]) -> Option<Read> {
    let word = words.first()?.trim_end_matches(TRAILING);
    let formed = word
        .chars()
        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        && BIC_LENGTHS.contains(&word.len());
    if !formed {
        return None;
    }
    let (bank, rest) = word.split_at(BIC_BANK_LETTERS);
    let country = rest.get(..BIC_COUNTRY_LETTERS)?;
    let known = bank.chars().all(|c| c.is_ascii_uppercase()) && CountryCode::new(country).is_ok();
    known.then(|| Read {
        text: word.to_owned(),
        skipped: 0,
        used: 1,
        left_out: trailing_last(&words[..1]),
        worked_out: false,
    })
}

/// The German tax number the first word stands for: digits, in groups parted
/// by strokes or in one, as many as a tax number has. It is taken as
/// printed.
///
/// | Words                       | Read            |
/// |-----------------------------|-----------------|
/// | `201/113/40209`             | `201/113/40209` |
/// | `12/345/67890,`             | `12/345/67890`  |
/// | `2011340209`                | `2011340209`    |
/// | `201/113/40209` `Seite`     | `201/113/40209` |
/// | `201` `113` `40209`         | none (printed in groups, which is not put together) |
/// | `2011340209` `12`           | none (the same: digits follow) |
/// | `201/113`                   | none (too few digits) |
/// | `201//11340209`             | none (an empty group) |
/// | `/2011340209`               | none (the same) |
/// | `12345678901234`            | none (too many digits) |
/// | `16.09.2026`                | none (a date)   |
/// | `DE123456789`               | none (a VAT identifier) |
/// | `201/113/4020٣`             | none (a digit of another script) |
/// | nothing                     | none            |
pub fn tax_number(words: &[&str]) -> Option<Read> {
    let word = words.first()?.trim_end_matches(TRAILING);
    let all_digits = |group: &str| !group.is_empty() && group.chars().all(|c| c.is_ascii_digit());
    let digits = word.chars().filter(char::is_ascii_digit).count();
    let formed =
        word.split(TAX_NUMBER_SEPARATOR).all(all_digits) && TAX_NUMBER_DIGITS.contains(&digits);
    let in_groups = words
        .get(1)
        .is_some_and(|next| all_digits(next.trim_end_matches(TRAILING)));
    (formed && !in_groups).then(|| Read {
        text: word.to_owned(),
        skipped: 0,
        used: 1,
        left_out: trailing_last(&words[..1]),
        worked_out: false,
    })
}

/// A text as printed: all the words, one space between each, if one of
/// them holds a letter.
///
/// | Words                       | Read                    |
/// |-----------------------------|-------------------------|
/// | `MUSTERLIEFERANT` `GMBH`    | `MUSTERLIEFERANT GMBH`  |
/// | `Kunden` `AG` `Mitte`       | `Kunden AG Mitte`       |
/// | `4711`                      | none (no letter)        |
/// | nothing                     | none                    |
pub fn text(words: &[&str]) -> Option<Read> {
    let has_letter = words
        .iter()
        .any(|word| word.chars().any(char::is_alphabetic));
    has_letter.then(|| Read {
        text: words.join(" "),
        skipped: 0,
        used: words.len(),
        left_out: 0,
        worked_out: false,
    })
}

/// The name an account runs under: a text that does not start with what an
/// account or its bank is told by, which stand beside and below the name.
///
/// | Words                              | Read             |
/// |------------------------------------|------------------|
/// | `Max` `Mustermann`                 | `Max Mustermann` |
/// | `Kunden` `AG`                      | `Kunden AG`      |
/// | `DE02120300000000202051`           | none (an IBAN)   |
/// | `DE02` `1203` `0000` `0000` `2020` `51` | none (an IBAN in groups) |
/// | `COBADEFFXXX`                      | none (a BIC)     |
/// | `Kontoname` `:` `Kunden` `AG`      | none (a line with its label, not the value of another) |
/// | `IBAN:` `DE02120300000000202051`   | none (the same)  |
/// | `4711`                             | none (no letter) |
/// | nothing                            | none             |
pub fn account_name(words: &[&str]) -> Option<Read> {
    let told_by = iban(words).is_some() || bic(words).is_some();
    let labelled = labels::find(words)
        .first()
        .is_some_and(|found| found.first == 0);
    text(words).filter(|_| !told_by && !labelled)
}

/// The currency the first word names.
///
/// | Words  | Read  |
/// |--------|-------|
/// | `EUR`  | `EUR` |
/// | `€`    | `EUR` |
/// | `Euro` | none  |
pub fn currency(words: &[&str]) -> Option<Read> {
    let code = currency_mark(words.first()?.trim_end_matches(TRAILING))?;
    Some(Read {
        text: code,
        skipped: 0,
        used: 1,
        left_out: trailing_last(&words[..1]),
        worked_out: false,
    })
}

#[cfg(test)]
mod tests {
    use rust_decimal::Decimal;

    use super::{
        Read, account_name, amount, bic, currency, currency_mark, date, has_decimals, iban,
        identifier, is_further_group, joined_symbol, may_be_rate, monetary, open_number, rate,
        tax_number, text as text_of, total, vat_identifier,
    };

    fn text(read: Option<super::Read>) -> Option<String> {
        read.map(|read| read.text)
    }

    #[test]
    fn identifiers_follow_their_table() {
        let rows: [Row; 16] = [
            (&["RE-2026-17"], Some(("RE-2026-17", 0))),
            (&["471102,", "vom"], Some(("471102", 0))),
            (&["RE-20190610/507", "issued"], Some(("RE-20190610/507", 0))),
            (&["Bau", "(877)", "Nr.", "210113"], Some(("210113", 3))),
            (&["des", "Versicherers", "Nr.", "4711"], Some(("4711", 3))),
            (
                &["des", "Versicherers", "(575)", "Nr.", "0012"],
                Some(("0012", 4)),
            ),
            (
                &[
                    "(Selbst",
                    "ausgestellte",
                    "Rechnung)",
                    "(389)",
                    "Nr.",
                    "4711",
                ],
                Some(("4711", 5)),
            ),
            (&["a", "b", "c", "Nr.", "4711"], None),
            (&["Nr.", "Kunde:"], None),
            (&["des", "Versicherers"], None),
            (&["gemäß", "Bestellung", "vom"], None),
            (&["16.09.2026"], None),
            (&["16.09.2026."], None),
            (&["(380)"], None),
            (&[], None),
            (&["Nr.", "16.09.2026"], None),
        ];
        for (words, expected) in rows {
            let read = identifier(words).map(|read| (read.text, read.skipped));
            let expected = expected.map(|(text, skipped)| (text.to_owned(), skipped));
            assert_eq!(read, expected, "{words:?}");
        }
    }

    /// What reads one kind of value.
    type Reader = fn(&[&str]) -> Option<Read>;

    #[test]
    fn what_follows_a_value_is_told_from_it() {
        // The reader, the words, and the characters at their end that do not
        // belong to the value.
        let rows: [(Reader, &[&str], usize); 21] = [
            (date, &["29.10.2015"], 0),
            (date, &["29.10.2015."], 1),
            (date, &["29.10.2015,"], 1),
            (date, &["29.10.2015.,"], 2),
            (date, &["2015-10-29."], 1),
            (monetary, &["100,00"], 0),
            (monetary, &["100,00,"], 1),
            (monetary, &["100,00€;"], 1),
            (monetary, &["100,00-"], 0),
            (amount, &["EUR", "1.234,50:"], 1),
            (total, &["571,04,", "zahlbar"], 1),
            (rate, &["19%,"], 1),
            (rate, &["19", "%"], 0),
            (rate, &["19", "%;"], 1),
            (identifier, &["471102,", "vom"], 1),
            (identifier, &["Bau", "(877)", "Nr.", "210113,"], 1),
            (vat_identifier, &["DE123456789,"], 1),
            (iban, &["DE02", "1203", "0000", "0000", "2020", "51,"], 1),
            (bic, &["COBADEFFXXX;"], 1),
            (tax_number, &["12/345/67890,"], 1),
            (text_of, &["Kunden", "AG,"], 0),
        ];
        for (reader, words, left_out) in rows {
            assert_eq!(
                reader(words).map(|read| read.left_out),
                Some(left_out),
                "{words:?}"
            );
        }
    }

    #[test]
    fn dates_follow_their_table() {
        // The word, the date read, and whether its century was worked out.
        let read = |day: &'static str| Some((day, false));
        let worked_out = |day: &'static str| Some((day, true));
        let rows = [
            ("16.09.2026", read("2026-09-16")),
            ("6.9.2026", read("2026-09-06")),
            ("16.09.26", worked_out("2026-09-16")),
            ("16.09.99", worked_out("2099-09-16")),
            ("16.09.00", worked_out("2000-09-16")),
            ("29.02.24", worked_out("2024-02-29")),
            ("2026-09-16", read("2026-09-16")),
            ("16/11/2017", read("2017-11-16")),
            ("05/08/2026", None),
            ("05/05/2026", read("2026-05-05")),
            ("16.09.2026,", read("2026-09-16")),
            ("16.09.2026.", read("2026-09-16")),
            ("2026-09-16.", read("2026-09-16")),
            ("16.09.26.", worked_out("2026-09-16")),
            ("16.09.2026..", None),
            ("16.09.2026.,", read("2026-09-16")),
            ("31.02.2026", None),
            ("29.02.2026", None),
            ("29.02.25", None),
            ("0.9.2026", None),
            ("16.13.2026", None),
            ("16.09.026", None),
            ("16.09.20266", None),
            ("016.09.2026", None),
            ("26-09-16", None),
            ("16-09-2026", None),
            ("16.09", None),
            ("16.09.", None),
            ("16/11/17", None),
            ("١٦.٠٩.٢٠٢٦", None),
            ("+6.9.2026", None),
            ("2.7", None),
            ("Datum", None),
            (".", None),
            ("", None),
        ];
        for (word, expected) in rows {
            let found = date(&[word]).map(|read| (read.text, read.worked_out));
            let expected = expected.map(|(day, worked_out)| (day.to_owned(), worked_out));
            assert_eq!(found, expected, "{word}");
        }
    }

    /// Words, and the amount read with the words skipped before it.
    type Row = (&'static [&'static str], Option<(&'static str, usize)>);

    #[test]
    fn amounts_follow_their_table() {
        let rows: [Row; 33] = [
            (&["(19", "%)", "11,20"], Some(("11.2", 2))),
            (&["0,00000000000000000000000000001"], None),
            (&["123456789012345678901234567890"], None),
            (&["119%", "11,20"], None),
            (&["-5%", "11,20"], None),
            (&["19", "%", "11,20"], Some(("11.2", 2))),
            (&["19%", "11,20"], Some(("11.2", 1))),
            (&["EUR", "19,00%", "11,20"], Some(("11.2", 2))),
            (&["19", "%"], None),
            (&["571,04", "€"], Some(("571.04", 0))),
            (&["1.234,50"], Some(("1234.5", 0))),
            (&["1,234.50"], Some(("1234.5", 0))),
            (&["12.345.678,90"], Some(("12345678.9", 0))),
            (&["1.234.567"], Some(("1234567", 0))),
            (&["1234,567"], Some(("1234.567", 0))),
            (&["EUR", "-1,12"], Some(("-1.12", 1))),
            (&["€", "571.04"], Some(("571.04", 1))),
            (&["571,04€"], Some(("571.04", 0))),
            (&["€571.04"], Some(("571.04", 0))),
            (&["\u{2212}7,67"], Some(("-7.67", 0))),
            (&["218,48-"], Some(("-218.48", 0))),
            (&["0,025"], Some(("0.025", 0))),
            (&["100"], Some(("100", 0))),
            (&["1.234"], None),
            (&["1,234"], None),
            (&["1.23.4"], None),
            (&["1,2,3"], None),
            (&["1.234.5"], None),
            (&["1,234,5.0"], None),
            (&["1.0,5"], None),
            (&["12,5%"], None),
            (&["1", "234,50"], Some(("1", 0))),
            (&["in", "EUR"], None),
        ];
        for (words, expected) in rows {
            let read = amount(words).map(|read| (read.text, read.skipped));
            let expected = expected.map(|(text, skipped)| (text.to_owned(), skipped));
            assert_eq!(read, expected, "{words:?}");
        }
    }

    #[test]
    fn further_groups_follow_their_table() {
        for word in [
            "234",
            "234,50",
            "234.50",
            "234,50,",
            "234,",
            "234,50€",
            "234,50-",
            "234-",
            "234,50\u{2212}",
        ] {
            assert!(is_further_group(word), "{word}");
        }
        for word in ["-234,50", "23,50", "2345,50", "234,5x", "2٣4", "€", ""] {
            assert!(!is_further_group(word), "{word}");
        }
    }

    #[test]
    fn monetary_amounts_follow_their_table() {
        let rows: [Row; 6] = [
            (&["571,04"], Some(("571.04", 0))),
            (&["1.234,50"], Some(("1234.5", 0))),
            (&["1234,567"], None),
            (&["0,025"], None),
            (&["19", "%", "11,20"], Some(("11.2", 2))),
            (&["1", "234,50"], Some(("1", 0))),
        ];
        for (words, expected) in rows {
            let read = monetary(words).map(|read| (read.text, read.skipped));
            let expected = expected.map(|(text, skipped)| (text.to_owned(), skipped));
            assert_eq!(read, expected, "{words:?}");
        }
    }

    #[test]
    fn totals_follow_their_table() {
        let rows: [Row; 20] = [
            (&["571,04", "€"], Some(("571.04", 0))),
            (&["1", "234,50-"], None),
            (&["1", "234-"], None),
            (&["1", "234,50\u{2212}"], None),
            (&["1", "-234,50"], Some(("1", 0))),
            (&["1", "234,50", "€"], None),
            (&["1", "234", "567,89"], None),
            (&["12", "345"], None),
            (&["-1", "234,50"], None),
            (&["1", "234,50,"], None),
            (&["1", "234.50"], None),
            (&["EUR", "1", "234,50"], None),
            (&["1", "23,50"], Some(("1", 0))),
            (&["1", "2345,50"], Some(("1", 0))),
            (&["1,00", "234,50"], Some(("1", 0))),
            (&["1234", "567,00"], Some(("1234", 0))),
            (&["1", "€", "234,50"], Some(("1", 0))),
            (&["19", "%", "119,00"], Some(("119", 2))),
            (&["1"], Some(("1", 0))),
            (&["1234,567"], None),
        ];
        for (words, expected) in rows {
            let read = total(words).map(|read| (read.text, read.skipped));
            let expected = expected.map(|(text, skipped)| (text.to_owned(), skipped));
            assert_eq!(read, expected, "{words:?}");
        }
    }

    #[test]
    fn vat_identifiers_follow_their_table() {
        let rows: [Row; 23] = [
            (&["DE123456789"], Some(("DE123456789", 1))),
            (&["RO", "12", "345", "678"], Some(("RO12345678", 4))),
            (&["RO12", "345", "Seite"], Some(("RO12345", 2))),
            (&["RO12,", "345"], Some(("RO12", 1))),
            (&["RO12", "3A5"], Some(("RO12", 1))),
            (&["DE", "123", "456", "789", "12"], Some(("DE123456789", 4))),
            (&["ATu12345678"], None),
            (&["DE", "123", "456", "789", "x"], Some(("DE123456789", 4))),
            (
                &["RO12", "345", "678", "901", "234"],
                Some(("RO12345678", 3)),
            ),
            (&["DE", "123", "456", "789"], Some(("DE123456789", 4))),
            (&["ATU12345678"], Some(("ATU12345678", 1))),
            (&["FR11999999998"], Some(("FR11999999998", 1))),
            (&["DE123456789,"], Some(("DE123456789", 1))),
            (&["DE012345678"], None),
            (&["DE12345678"], None),
            (&["DE"], None),
            (&["123456789"], None),
            (&["DEUTSCHLAND"], None),
            (&["de123456789"], None),
            (&["DE12345678٣"], None),
            (&["PT12345678٣"], None),
            (&["LU1234567٣"], None),
            (&["DE", "123", "456", "78٣"], None),
        ];
        for (words, expected) in rows {
            let read = vat_identifier(words).map(|read| (read.text, read.used));
            let expected = expected.map(|(text, used)| (text.to_owned(), used));
            assert_eq!(read, expected, "{words:?}");
        }
    }

    #[test]
    fn ibans_follow_their_table() {
        let grouped = ["DE02", "1203", "0000", "0000", "2020", "51", "BIC:"];
        let read = iban(&grouped).map(|read| (read.text, read.used));
        assert_eq!(read, Some(("DE02120300000000202051".to_owned(), 6)));
        assert_eq!(
            text(iban(&["DE02120300000000202051"])).as_deref(),
            Some("DE02120300000000202051")
        );
        assert_eq!(iban(&["DE02", "1203", "0000", "0000", "2020", "52"]), None);
        assert_eq!(iban(&["4711"]), None);
    }

    #[test]
    fn bics_follow_their_table() {
        let rows: [Row; 12] = [
            (&["COBADEFFXXX"], Some(("COBADEFFXXX", 1))),
            (&["COBADEFF"], Some(("COBADEFF", 1))),
            (&["BYLADEM1001,"], Some(("BYLADEM1001", 1))),
            (&["COBADEFFXX"], None),
            (&["COBAZZFF"], None),
            (&["C0BADEFF"], None),
            (&["cobadeffxxx"], None),
            (&["COBA", "DEFF", "XXX"], None),
            (&["COBADEFFÄXX"], None),
            (&["Musterbank"], None),
            (&["POSTBANK"], Some(("POSTBANK", 1))),
            (&[], None),
        ];
        for (words, expected) in rows {
            let read = bic(words).map(|read| (read.text, read.used));
            let expected = expected.map(|(text, used)| (text.to_owned(), used));
            assert_eq!(read, expected, "{words:?}");
        }
    }

    #[test]
    fn tax_numbers_follow_their_table() {
        let rows: [Row; 14] = [
            (&["201/113/40209"], Some(("201/113/40209", 1))),
            (&["12/345/67890,"], Some(("12/345/67890", 1))),
            (&["2011340209"], Some(("2011340209", 1))),
            (&["201/113/40209", "Seite"], Some(("201/113/40209", 1))),
            (&["201", "113", "40209"], None),
            (&["2011340209", "12"], None),
            (&["201/113"], None),
            (&["201//11340209"], None),
            (&["/2011340209"], None),
            (&["12345678901234"], None),
            (&["16.09.2026"], None),
            (&["DE123456789"], None),
            (&["201/113/4020٣"], None),
            (&[], None),
        ];
        for (words, expected) in rows {
            let read = tax_number(words).map(|read| (read.text, read.used));
            let expected = expected.map(|(text, used)| (text.to_owned(), used));
            assert_eq!(read, expected, "{words:?}");
        }
    }

    #[test]
    fn account_names_follow_their_table() {
        let rows: [Row; 9] = [
            (&["Max", "Mustermann"], Some(("Max Mustermann", 2))),
            (&["Kunden", "AG"], Some(("Kunden AG", 2))),
            (&["DE02120300000000202051"], None),
            (&["DE02", "1203", "0000", "0000", "2020", "51"], None),
            (&["COBADEFFXXX"], None),
            (&["Kontoname", ":", "Kunden", "AG"], None),
            (&["IBAN:", "DE02120300000000202051"], None),
            (&["4711"], None),
            (&[], None),
        ];
        for (words, expected) in rows {
            let read = account_name(words).map(|read| (read.text, read.used));
            let expected = expected.map(|(text, used)| (text.to_owned(), used));
            assert_eq!(read, expected, "{words:?}");
        }
    }

    #[test]
    fn texts_follow_their_table() {
        assert_eq!(
            text(text_of(&["MUSTERLIEFERANT", "GMBH"])).as_deref(),
            Some("MUSTERLIEFERANT GMBH")
        );
        assert_eq!(
            text(text_of(&["Kunden", "AG", "Mitte"])).as_deref(),
            Some("Kunden AG Mitte")
        );
        assert_eq!(text_of(&["4711"]), None);
        assert_eq!(text_of(&[]), None);
    }

    #[test]
    fn currencies_follow_their_table() {
        assert_eq!(currency_mark("€").as_deref(), Some("EUR"));
        assert_eq!(currency_mark("£").as_deref(), Some("GBP"));
        assert_eq!(currency_mark("EUR").as_deref(), Some("EUR"));
        assert_eq!(currency_mark("CHF").as_deref(), Some("CHF"));
        for word in ["$", "VAT", "NET", "GLN", "Eur", "EURO"] {
            assert_eq!(currency_mark(word), None, "{word}");
        }
        assert_eq!(text(currency(&["EUR"])).as_deref(), Some("EUR"));
        assert_eq!(text(currency(&["€"])).as_deref(), Some("EUR"));
        assert_eq!(currency(&["Euro"]), None);
    }

    #[test]
    fn rates_follow_their_table() {
        let rows: [Row; 21] = [
            (&["19%"], Some(("19", 1))),
            (&["19", "%"], Some(("19", 2))),
            (&["19,00", "%"], Some(("19", 2))),
            (&["20,0%"], Some(("20", 1))),
            (&["5.5%"], Some(("5.5", 1))),
            (&["(19", "%)"], Some(("19", 2))),
            (&["(19%)"], Some(("19", 1))),
            (&["19%,"], Some(("19", 1))),
            (&["0%"], Some(("0", 1))),
            (&["100%"], Some(("100", 1))),
            (&["19"], None),
            (&["19", "EUR"], None),
            (&["%"], None),
            (&["(%)"], None),
            (&["%", "19"], None),
            (&["-5%"], None),
            (&["5-%"], None),
            (&["119%"], None),
            (&["1.234%"], None),
            (&["MwSt%"], None),
            (&[], None),
        ];
        for (words, expected) in rows {
            let read = rate(words);
            let got = read.as_ref().map(|read| (read.text.as_str(), read.used));
            assert_eq!(got, expected, "{words:?}");
        }
        assert!(may_be_rate(Decimal::ZERO));
        assert!(may_be_rate(Decimal::ONE_HUNDRED));
        assert!(!may_be_rate(Decimal::NEGATIVE_ONE));
        assert!(!may_be_rate(Decimal::ONE_THOUSAND));
    }

    #[test]
    fn open_numbers_follow_their_table() {
        let both = |thousands: &str, decimals: &str| {
            Some((
                Decimal::from_str_exact(thousands).unwrap_or_default(),
                Decimal::from_str_exact(decimals).unwrap_or_default(),
            ))
        };
        let table = [
            ("1.000", both("1000", "1.000")),
            ("1,000", both("1000", "1.000")),
            ("12.345", both("12345", "12.345")),
            ("-1.000", both("-1000", "-1.000")),
            ("1.000-", both("-1000", "-1.000")),
            ("1.000,", both("1000", "1.000")),
            ("€1.000", both("1000", "1.000")),
            ("0.025", None),
            ("1.234,50", None),
            ("1.000.000", None),
            ("1234", None),
            ("1.23", None),
            ("1.2345", None),
            ("Stk", None),
            ("", None),
        ];
        for (word, expected) in table {
            assert_eq!(open_number(word), expected, "{word}");
            // A word that is open is no number on its own.
            assert!(expected.is_none() || amount(&[word]).is_none(), "{word}");
        }
    }

    #[test]
    fn marked_amounts_follow_their_table() {
        assert!(has_decimals("571,04"));
        assert!(has_decimals("€571.04"));
        assert!(!has_decimals("372876"));
        assert!(!has_decimals("1.234"));
        assert_eq!(joined_symbol("€571.04").as_deref(), Some("EUR"));
        assert_eq!(joined_symbol("571,04€").as_deref(), Some("EUR"));
        assert_eq!(joined_symbol("€"), None);
        assert_eq!(joined_symbol("€100"), None);
    }
}
