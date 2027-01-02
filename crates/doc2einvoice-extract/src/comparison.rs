// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where the pages of an invoice show another value than the e-invoice
//! that belongs to them states.
//!
//! The reading of a page may be wrong, so that another value read there
//! alone says little. A difference is told only where the value the
//! e-invoice states is not found in the text of the pages either. Whether it
//! is, is not asked of the readers of the extraction: they refuse whatever is
//! ambiguous, as a date whose day and month could be swapped. It is looked
//! for in every form it is usually written in, and counts as printed in
//! doubt: a difference missed is better than one told of a right invoice.
//!
//! Only the text the layout of a page holds is looked through. Text set
//! vertically or at an angle is not in it, nor is text within a picture: a
//! value told as another may stand there all the same. Nor does no difference
//! told mean that the pages show the same.

use std::ops::RangeInclusive;

use chrono::{Datelike, NaiveDate};
use doc2einvoice_model::{DATE_FORMAT, Draft, Entry, bt};
use doc2einvoice_pdf::PageLayout;
use rust_decimal::{Decimal, RoundingStrategy};
use unicode_normalization::UnicodeNormalization;

use crate::labels::{CLOSING_BRACKET, OPENING_BRACKET};
use crate::values::{DAY_DIGITS, GROUP_DIGITS, PERCENT, SEPARATORS, SHORT_YEAR};

/// A value of an e-invoice that its pages show otherwise.
#[derive(Debug, Clone, PartialEq)]
pub struct PageDifference {
    /// The value as the e-invoice states it.
    pub stated: Entry,
    /// The value read on the pages, with its place there.
    pub printed: Entry,
}

impl PageDifference {
    /// Whether `text` is still the value the e-invoice states, in whatever form
    /// that is written. It is held against it as a whole, not as the comparison
    /// with a page does in doubt: a value changed is another one.
    ///
    /// | Stated                | Text             | Still stated |
    /// |-----------------------|------------------|--------------|
    /// | 1234.50               | `1234.5`         | yes          |
    /// | 218.48                | `-218.48`        | no           |
    /// | `RE-17`               | `re-17`          | no           |
    /// | `201/113/40209`       | `20111340209`    | yes          |
    /// | `DE88 2008 … / 4442`  | `DE88 2008 …`    | no           |
    /// | any                   | nothing          | no           |
    #[must_use]
    pub fn still_stated_by(&self, text: &str) -> bool {
        let Some((_, kind)) = COMPARED.iter().find(|(term, _)| *term == self.stated.term) else {
            return false;
        };
        let amount = |text: &str| Decimal::from_str_exact(text).ok();
        match kind {
            Kind::Amount => amount(text).is_some_and(|now| amount(&self.stated.text) == Some(now)),
            // Its parts are one value here.
            Kind::Account => same_value(Kind::Identifier, &self.stated.text, text),
            kind => same_value(*kind, &self.stated.text, text),
        }
    }
}

fn same_value(kind: Kind, one: &str, other: &str) -> bool {
    Value::of(kind, one).is_some_and(|one| Value::of(kind, other) == Some(one))
}

/// How the values of a business term are compared and looked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// The number of a document, as its issuer gave it. Its separators, its
    /// zeros and its letters, large or small, are part of it: the pages and the
    /// e-invoice are one invoice, whose numbers are the same in both. Only white
    /// space and the kind of a dash are not compared, which the setting of a
    /// page may change.
    Number,
    Date,
    Amount,
    /// An identifier whose separators mean nothing.
    Identifier,
    /// The same, which may be written in a long and a short form.
    TaxNumber,
    /// The same, which an e-invoice may state with more behind it.
    Account,
    Currency,
}

/// The business terms compared. Names and addresses are not: they are
/// written in too many ways. Nor are values that repeat, as those of the
/// lines: which one of the page belongs to which is not certain.
const COMPARED: [(u16, Kind); 14] = [
    (bt::INVOICE_NUMBER, Kind::Number),
    (bt::INVOICE_ISSUE_DATE, Kind::Date),
    (bt::INVOICE_CURRENCY_CODE, Kind::Currency),
    (bt::PAYMENT_DUE_DATE, Kind::Date),
    (bt::PURCHASE_ORDER_REFERENCE, Kind::Number),
    (bt::SELLER_VAT_IDENTIFIER, Kind::Identifier),
    (bt::SELLER_TAX_REGISTRATION_IDENTIFIER, Kind::TaxNumber),
    (bt::BUYER_VAT_IDENTIFIER, Kind::Identifier),
    (bt::ACTUAL_DELIVERY_DATE, Kind::Date),
    (bt::PAYMENT_ACCOUNT_IDENTIFIER, Kind::Account),
    (bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, Kind::Amount),
    (bt::INVOICE_TOTAL_VAT_AMOUNT, Kind::Amount),
    (bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, Kind::Amount),
    (bt::AMOUNT_DUE_FOR_PAYMENT, Kind::Amount),
];

/// The hyphen every dash is taken for.
const HYPHEN: char = '-';
/// The other dashes a page or an e-invoice may write: the hyphens and dashes
/// of Unicode, the minus sign and the soft hyphen.
const DASHES: [char; 8] = [
    '\u{2010}', '\u{2011}', '\u{2012}', '\u{2013}', '\u{2014}', '\u{2015}', '\u{2212}', '\u{ad}',
];

/// What joins the parts of the number of a document: with more behind or
/// before it, the number is another one.
const NUMBER_JOINTS: [char; 3] = [HYPHEN, '/', '_'];
/// The same between digits alone: after a letter it ends an abbreviation.
const POINT: char = '.';

/// The most characters a value is compared with. None of a page is as long,
/// while an e-invoice may hold any: the work grows with both.
const LONGEST: usize = 200;

/// How many signs the long form of a German tax number has, which is the same
/// in every state, and how many its short ones, as the states print them.
const LONG_TAX_NUMBER: usize = 13;
const SHORT_TAX_NUMBERS: RangeInclusive<usize> = 10..=11;

/// What groups the thousands of an amount beside its separators and white space.
const APOSTROPHE: char = '\'';
/// The signs printed for it: the quotation marks, the accents and the prime.
const APOSTROPHES: [char; 5] = ['\u{2018}', '\u{2019}', '\u{b4}', '`', '\u{2032}'];
/// How many decimals an amount of an invoice is printed with.
const AMOUNT_DECIMALS: u32 = 2;

/// What a year is divided by for its short form.
const CENTURY: i32 = 100;
/// The longest word that may stand between the parts of a date, as in
/// `16th`, `1er` or `16 de septiembre de 2026`, and how many of them.
const FILLER_LETTERS: usize = 3;
const FILLERS: usize = 2;
/// What the names of the months begin with, January first, in German,
/// English, French, Italian, Spanish and Dutch, in lower case.
const MONTHS: [&[&str]; 12] = [
    &["jan", "jän", "jaen", "gen", "ene"],
    &["feb", "fév", "fev"],
    &["mar", "mär", "maer", "mrz", "mrt", "maa"],
    &["apr", "avr", "abr"],
    &["mai", "may", "mag", "mei"],
    &["jun", "juin", "giu"],
    &["jul", "juil", "lug"],
    &["aug", "aoû", "aou", "ago"],
    &["sep", "set"],
    &["oct", "okt", "ott"],
    &["nov"],
    &["dec", "dez", "déc", "dic"],
];

/// What the word for days has in it, in the same languages and in lower case,
/// as in `30 Kalendertage` or `30-tägig`.
const DAY_WORDS: [&str; 8] = ["tag", "täg", "day", "jour", "giorn", "día", "dia", "dag"];
/// The same of the word for weeks.
const WEEK_WORDS: [&str; 7] = [
    "woche", "wöch", "week", "weken", "semaine", "settiman", "semana",
];
const DAYS_OF_A_WEEK: i64 = 7;
/// What stands before a number of days that is given without a word behind it.
const NET: [&str; 2] = ["net", "netto"];

/// How else than by its code a currency is printed, in lower case. A sign
/// several currencies share counts for each of them.
const CURRENCY_FORMS: [(&str, &[&str]); 18] = [
    ("eur", &["€", "euro", "euros"]),
    ("gbp", &["£"]),
    ("usd", &["$"]),
    ("cad", &["$"]),
    ("aud", &["$"]),
    ("nzd", &["$"]),
    ("sgd", &["$"]),
    ("hkd", &["$"]),
    ("chf", &["fr", "sfr", "franken"]),
    ("jpy", &["¥"]),
    ("cny", &["¥"]),
    ("sek", &["kr"]),
    ("dkk", &["kr"]),
    ("nok", &["kr"]),
    ("pln", &["zł"]),
    ("czk", &["kč"]),
    ("huf", &["ft"]),
    ("dem", &["dm"]),
];

/// The numbers of the business terms [`compare`] looks at.
pub fn compared_terms() -> impl Iterator<Item = u16> {
    COMPARED.iter().map(|(term, _)| *term)
}

/// The values of an e-invoice its pages show otherwise, in the order of
/// [`COMPARED`]. `read` is what the extraction read on `pages`, `invoice` the
/// draft of the e-invoice as it was read, without the changes of a user.
///
/// | The e-invoice states  | Read on the page | Printed there as well    | Told |
/// |-----------------------|------------------|--------------------------|------|
/// | nothing, or what does not have the form of its term | any |       | no   |
/// | any                   | nothing          |                          | no   |
/// | two due dates         | another one      |                          | no: several values |
/// | `RE-20`               | `RE-19`          | nothing more             | yes  |
/// | `210111 mit LV`       | `210111`         | `210111 mit LV`          | no   |
/// | `210111 mit LV`       | `210111`         | nothing more             | yes  |
/// | `RE2026-0017`         | `RE-2026-0017`   | nothing more             | yes  |
/// | `4711`                | `0004711`        | nothing more             | yes  |
/// | `RE-17`               | `re-17`          | nothing more             | yes  |
/// | order `0001023`       | `1023`           | nothing more             | yes  |
/// | `20260017`            | `RE-20260017`    | nothing more             | yes  |
/// | a text longer than [`LONGEST`] | any     |                          | no   |
/// | `RE-2026-1`           | `RE-2026-17`     | nothing more             | yes  |
/// | 2026-09-16            | 2026-09-18       | `16. September 2026`     | no   |
/// | 2026-08-05            | 2026-09-18       | `05/08/2026`             | no   |
/// | 2026-09-16            | 2026-09-18       | nothing more             | yes  |
/// | due 2026-10-16, issued 2026-09-16 | 2026-09-26 | `30 Tage`          | no: it may be meant |
/// | 1234.50               | 234.5            | `1 234,50`               | no   |
/// | 571.04                | 1571.04          | nothing more             | yes  |
/// | 1234.567              | 1234.57          |                          | no: the same, rounded |
/// | 218.48                | -218.48          |                          | no: the sign is not compared |
/// | `20111340209`         | `201/113/40209`  |                          | no: the same without separators |
/// | `2181508150`          | `9181081508150`  |                          | no: a long form beside a short one |
/// | `2011134020`          | `201/113/40209`  | nothing more             | yes: a digit is missing |
/// | `DE88 … 00 / 4442`    | `DE88…00`        |                          | no: a part of it, by words |
/// | an IBAN that is wrong | another one      | the wrong one            | no   |
/// | `EUR`                 | `USD`            | `€`                      | no   |
#[must_use]
pub fn compare(pages: &[PageLayout], read: &Draft, invoice: &Draft) -> Vec<PageDifference> {
    let mut text = None;
    COMPARED
        .iter()
        .filter_map(|(term, kind)| {
            let stated = only_value(invoice, *term)?;
            let value = Value::of(*kind, &stated.text)?;
            let mut other = None;
            for entry in read.values_of(*term) {
                if value.may_be(&Value::of(*kind, &entry.text)?) {
                    return None;
                }
                other = other.or(Some(entry));
            }
            let printed = other?;
            let text = text.get_or_insert_with(|| Text::of(pages));
            let in_days = *term == bt::PAYMENT_DUE_DATE
                && days_to_pay(invoice).is_some_and(|days| text.prints_days(days));
            (!in_days && !text.prints(&value)).then(|| PageDifference {
                stated: stated.clone(),
                printed: printed.clone(),
            })
        })
        .collect()
}

/// The value a draft has for `term`; none where it has several that differ.
fn only_value(draft: &Draft, term: u16) -> Option<&Entry> {
    let mut values = draft.values_of(term);
    let first = values.next()?;
    values
        .all(|other| other.text == first.text)
        .then_some(first)
}

/// How many days after its issue an invoice is due, where it states both.
fn days_to_pay(invoice: &Draft) -> Option<i64> {
    let day = |term| match Value::of(Kind::Date, &only_value(invoice, term)?.text)? {
        Value::Date(date) => Some(date),
        _ => None,
    };
    let days = day(bt::PAYMENT_DUE_DATE)? - day(bt::INVOICE_ISSUE_DATE)?;
    Some(days.num_days())
}

/// A value in the form it is compared in.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Value {
    /// The number of a document without white space, its letters as written.
    Number(String),
    Date(NaiveDate),
    /// An amount without its sign.
    Amount(Decimal),
    /// The letters and digits of an identifier.
    Identifier(String),
    TaxNumber(String),
    /// The letters and digits of each word of an account.
    Account(Vec<String>),
    /// A code in lower case.
    Currency(String),
}

impl Value {
    /// The value a text of a draft stands for; none where it has not the form
    /// of its kind, as a value of an e-invoice may be written wrongly.
    ///
    /// | Kind    | Text              | Value                 |
    /// |---------|-------------------|-----------------------|
    /// | amount  | `1234.50`, `-1234.5` | 1234.5             |
    /// | amount  | `1.234,50`        | none                  |
    /// | date    | `2026-09-16`      | that day              |
    /// | date    | `2026-02-30`, `16.09.2026` | none         |
    /// | any other | white space, or separators alone | none |
    /// | any     | longer than [`LONGEST`] | none            |
    fn of(kind: Kind, text: &str) -> Option<Self> {
        if text.chars().nth(LONGEST).is_some() {
            return None;
        }
        let words = || -> Option<Vec<String>> {
            let words: Vec<String> = text
                .split_whitespace()
                .map(|word| {
                    folded(word)
                        .map(|sign| sign.small)
                        .filter(|sign| sign.is_alphanumeric())
                        .collect()
                })
                .filter(|word: &String| !word.is_empty())
                .collect();
            (!words.is_empty()).then_some(words)
        };
        match kind {
            Kind::Number => {
                let number: String = folded(text)
                    .map(|sign| sign.written)
                    .filter(|sign| !sign.is_whitespace())
                    .collect();
                (!number.is_empty()).then_some(Self::Number(number))
            }
            Kind::Date => NaiveDate::parse_from_str(text, DATE_FORMAT)
                .ok()
                .map(Self::Date),
            Kind::Amount => Decimal::from_str_exact(text)
                .ok()
                .map(|amount| Self::Amount(amount.abs())),
            Kind::Identifier => words().map(|w| Self::Identifier(w.concat())),
            Kind::TaxNumber => words().map(|w| Self::TaxNumber(w.concat())),
            Kind::Account => words().map(Self::Account),
            Kind::Currency => words().map(|w| Self::Currency(w.concat())),
        }
    }

    /// Whether the two may stand for the same. Of two accounts one may be a
    /// part of the other, by whole words: an e-invoice may state the number of
    /// the account behind its IBAN. A tax number in its long form cannot be
    /// compared with a short one, which it holds in another order.
    fn may_be(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Account(one), Self::Account(two)) => {
                holds_words(one, two) || holds_words(two, one)
            }
            (Self::TaxNumber(one), Self::TaxNumber(two)) => {
                let (one_signs, two_signs) = (one.chars().count(), two.chars().count());
                let forms = |long: usize, short: usize| {
                    long == LONG_TAX_NUMBER && SHORT_TAX_NUMBERS.contains(&short)
                };
                one == two || forms(one_signs, two_signs) || forms(two_signs, one_signs)
            }
            _ => self == other,
        }
    }
}

/// Whether some words of `outer` that follow each other make `inner`,
/// however that is divided.
///
/// | Outer                | Inner      | Held |
/// |----------------------|------------|------|
/// | `de88` `2008` `4442` | `de882008` | yes  |
/// | `de88` `2008` `4442` | `de8820`   | no   |
fn holds_words(outer: &[String], inner: &[String]) -> bool {
    let wanted = inner.concat();
    (0..outer.len()).any(|first| {
        let mut made = String::new();
        for word in outer.iter().skip(first) {
            made.push_str(word);
            if made.len() >= wanted.len() {
                return made == wanted;
            }
        }
        false
    })
}

/// A character as it is compared.
#[derive(Debug, Clone, Copy)]
struct Sign {
    /// As it is written, large or small.
    written: char,
    /// In lower case.
    small: char,
}

/// The characters of a text as they are compared: ligatures and wide forms
/// taken apart, every dash as a hyphen and every sign printed for an
/// apostrophe as one. Those are replaced first: taking the accent apart would
/// leave white space.
fn folded(text: &str) -> impl Iterator<Item = Sign> {
    text.chars()
        .map(|sign| {
            if APOSTROPHES.contains(&sign) {
                APOSTROPHE
            } else {
                sign
            }
        })
        .nfkc()
        .map(|sign| if DASHES.contains(&sign) { HYPHEN } else { sign })
        .flat_map(|written| {
            written
                .to_lowercase()
                .map(move |small| Sign { written, small })
        })
}

/// A character of the pages, and whether it follows the one before it
/// without white space between.
#[derive(Debug, Clone, Copy)]
struct Character {
    /// In lower case.
    small: char,
    /// As it is printed.
    written: char,
    joined: bool,
}

/// Digits or letters that stand together.
struct Token {
    text: String,
    digits: bool,
    /// Where it begins among the characters of the text, and where it ends,
    /// the character after its last.
    from: usize,
    to: usize,
}

/// What stands between two numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Between {
    /// White space alone.
    Space,
    /// One character, without white space.
    Mark(char),
    Other,
}

/// The text of all pages in reading order, lines and pages following each
/// other as words do.
struct Text {
    characters: Vec<Character>,
    tokens: Vec<Token>,
}

impl Text {
    fn of(pages: &[PageLayout]) -> Self {
        let words = pages
            .iter()
            .flat_map(|page| &page.blocks)
            .flat_map(|block| &block.lines)
            .flat_map(|line| &line.words);
        let mut characters = Vec::new();
        for word in words {
            let mut joined = false;
            for Sign { written, small } in folded(&word.text) {
                if small.is_whitespace() {
                    joined = false;
                } else {
                    characters.push(Character {
                        small,
                        written,
                        joined,
                    });
                    joined = true;
                }
            }
        }
        let tokens = tokens_of(&characters);
        Self { characters, tokens }
    }

    /// Whether the value is printed in any of the forms it is usually written
    /// in.
    fn prints(&self, value: &Value) -> bool {
        match value {
            Value::Number(number) => self.prints_number(number),
            Value::Date(date) => self.prints_date(*date),
            Value::Amount(amount) => self.prints_amount(*amount),
            Value::Identifier(text) | Value::TaxNumber(text) => self.prints_identifier(text),
            Value::Account(words) => self.prints_identifier(&words.concat()),
            Value::Currency(code) => self.prints_currency(code),
        }
    }

    fn token(&self, index: usize) -> Option<&Token> {
        self.tokens.get(index)
    }

    fn digits(&self, index: usize) -> Option<&str> {
        self.token(index)
            .filter(|token| token.digits)
            .map(|token| token.text.as_str())
    }

    /// The character at `index`, where it follows the one before it without
    /// white space.
    fn joined(&self, index: usize) -> Option<char> {
        self.characters
            .get(index)
            .filter(|character| character.joined)
            .map(|character| character.small)
    }

    /// The character before the one at `index`, where no white space stands
    /// between.
    fn before(&self, index: usize) -> Option<char> {
        self.joined(index)?;
        let before = self.characters.get(index.checked_sub(1)?)?;
        Some(before.small)
    }

    /// Whether the number of a document is printed, as a whole.
    ///
    /// | Number      | Page                  | Printed |
    /// |-------------|-----------------------|---------|
    /// | `RE-2026-1` | `RE-2026-1`, `Nr.:RE-2026-1`, `RE-2026-1.` | yes |
    /// | `RE-2026-1` | `RE - 2026 - 1`       | yes     |
    /// | `RE-2026-1` | `RE2026-1`, `RE/2026/1`, `re-2026-1` | no |
    /// | `RE-2026-1` | `RE-2026-17`, `RE-2026-1/2`, `RE-2026-1b` | no |
    /// | `4711`      | `Nr.4711`             | yes     |
    /// | `4711`      | `RE-4711`, `2026.4711`, `0004711` | no |
    fn prints_number(&self, number: &str) -> bool {
        let number: Vec<char> = number.chars().collect();
        let goes_on = |joint: char, next: Option<char>| {
            next.is_some_and(|next| {
                (NUMBER_JOINTS.contains(&joint) && next.is_alphanumeric())
                    || (joint == POINT && next.is_ascii_digit())
            })
        };
        self.characters
            .windows(number.len())
            .enumerate()
            .filter(|(_, window)| window.iter().map(|sign| &sign.written).eq(&number))
            .any(|(from, _)| {
                let to = from + number.len();
                let more_before = self.before(from).is_some_and(|before| {
                    before.is_alphanumeric() || goes_on(before, self.before(from - 1))
                });
                let more_after = self.joined(to).is_some_and(|after| {
                    after.is_alphanumeric() || goes_on(after, self.joined(to + 1))
                });
                !more_before && !more_after
            })
    }

    /// Whether the letters and digits of an identifier are printed, with any
    /// separators between them. Digits right beside it make another one.
    ///
    /// | Identifier    | Page                            | Printed |
    /// |---------------|---------------------------------|---------|
    /// | `20111340209` | `201/113/40209`, `201 113 40209` | yes    |
    /// | `de123456789` | `DE 123.456.789`, `UID:DE123456789` | yes |
    /// | `de123456789` | `DE1234567891`                  | no      |
    fn prints_identifier(&self, identifier: &str) -> bool {
        let wanted: Vec<char> = identifier.chars().collect();
        let both_digits = |one: Option<char>, two: Option<&char>| {
            one.is_some_and(|one| one.is_ascii_digit()) && two.is_some_and(char::is_ascii_digit)
        };
        let signs: Vec<(usize, char)> = self
            .characters
            .iter()
            .enumerate()
            .filter(|(_, character)| character.small.is_alphanumeric())
            .map(|(index, character)| (index, character.small))
            .collect();
        signs.windows(wanted.len()).any(|window| {
            let (Some((from, _)), Some((last, _))) = (window.first(), window.last()) else {
                return false;
            };
            window
                .iter()
                .map(|(_, character)| *character)
                .eq(wanted.iter().copied())
                && !both_digits(self.before(*from), wanted.first())
                && !both_digits(self.joined(last + 1), wanted.last())
        })
    }

    /// Whether a currency is printed, by its code or as it is written else.
    ///
    /// | Currency | Page                          | Printed |
    /// |----------|-------------------------------|---------|
    /// | `eur`    | `EUR`, `12,00€`, `5 Euro`     | yes     |
    /// | `chf`    | `SFr. 12.00`                  | yes     |
    /// | `eur`    | `Europa`                      | no      |
    fn prints_currency(&self, code: &str) -> bool {
        let as_word = |form: &str| {
            self.tokens
                .iter()
                .any(|token| !token.digits && token.text == form)
        };
        let as_sign = |form: &str| {
            let mut signs = form.chars();
            let sign = signs.next().filter(|_| signs.next().is_none());
            sign.is_some_and(|sign| self.characters.iter().any(|each| each.small == sign))
        };
        as_word(code)
            || CURRENCY_FORMS
                .iter()
                .filter(|(of, _)| *of == code)
                .flat_map(|(_, forms)| *forms)
                .any(|form| as_word(form) || as_sign(form))
    }

    /// What stands between the token at `index` and the next one.
    fn between(&self, index: usize) -> Between {
        let (Some(one), Some(two)) = (self.token(index), self.token(index + 1)) else {
            return Between::Other;
        };
        let joined = self.joined(two.from).is_some();
        match two.from - one.to {
            0 if !joined => Between::Space,
            1 if joined => self.joined(one.to).map_or(Between::Other, Between::Mark),
            _ => Between::Other,
        }
    }

    /// Whether an amount is printed, whatever its sign. White space may group
    /// its thousands: of `1 234,50` both 1234.50 and 234.50 are printed. One
    /// stated with more decimals than a page shows may be printed rounded.
    ///
    /// | Amount    | Page                                    | Printed |
    /// |-----------|-----------------------------------------|---------|
    /// | 1234.5    | `1234,50`, `1.234,50`, `1,234.50`, `1'234.50`, `1´234.50`, `1 234,50`, `1234,5` | yes |
    /// | 1234.5    | `-1.234,50 €`, `EUR1.234,50`            | yes     |
    /// | 234.5     | `1 234,50`                              | yes, in doubt |
    /// | 234.5     | `1.234,50`, `1234,50`, `234,50.2026`    | no      |
    /// | 234.5     | `234,55`, `234`                         | no      |
    /// | 500       | `500`, `500,00`, `500,-`                | yes     |
    /// | 500       | `500,10`, `1.500`, `2.500,00`, `500.000` | no     |
    /// | 1234      | `12 34`                                 | no      |
    /// | 0         | `0`, `0,00`                             | yes     |
    /// | 0         | `8:00`, `0000`, `10,00`, `A0`, `+49 (0) 89`, `0 %`, `0,00 %` | no |
    /// | 1234.567  | `1.234,57`, `1.234,567`                 | yes     |
    /// | 1234.567  | `1.234,56`                              | no      |
    /// | 0.5       | `0,50`                                  | yes     |
    fn prints_amount(&self, amount: Decimal) -> bool {
        let rounded =
            amount.round_dp_with_strategy(AMOUNT_DECIMALS, RoundingStrategy::MidpointAwayFromZero);
        self.prints_exactly(amount) || (rounded != amount && self.prints_exactly(rounded))
    }

    /// The same of an amount with just these decimals.
    fn prints_exactly(&self, amount: Decimal) -> bool {
        let amount = amount.normalize().to_string();
        let (whole, decimals) = amount.split_once(POINT).unwrap_or((&amount, ""));
        let whole = whole.trim_start_matches('0');
        if whole.is_empty() && decimals.is_empty() {
            return self.prints_zero();
        }
        (0..self.tokens.len()).any(|first| {
            let goes_on_before = first
                .checked_sub(1)
                .is_some_and(|before| self.digits(before).is_some() && self.is_marked(before));
            if goes_on_before {
                return false;
            }
            let Some(digits) = self.digits(first) else {
                return false;
            };
            let may_be_grouped = digits.len() <= GROUP_DIGITS;
            let mut made = digits.to_owned();
            let mut last = first;
            loop {
                if made.trim_start_matches('0') == whole && self.has_decimals(last, decimals) {
                    return true;
                }
                let next = self
                    .digits(last + 1)
                    .filter(|next| may_be_grouped && next.len() == GROUP_DIGITS)
                    .filter(|_| self.between(last) == Between::Space || self.is_marked(last));
                let Some(next) = next.filter(|_| made.len() < whole.len()) else {
                    return false;
                };
                made.push_str(next);
                last += 1;
            }
        })
    }

    /// Whether zero is printed as an amount: a single zero, with or without
    /// decimals. Zeros stand in many other numbers, as in a percentage or, in
    /// brackets, in a telephone number.
    fn prints_zero(&self) -> bool {
        self.tokens.iter().enumerate().any(|(index, token)| {
            let goes_on_before = index
                .checked_sub(1)
                .is_some_and(|before| self.is_marked(before));
            token.text == "0"
                && !goes_on_before
                && self
                    .before(token.from)
                    .is_none_or(|before| !before.is_alphanumeric())
                && self.has_decimals(index, "")
                && !self.is_bracketed(token)
                && !self.is_percentage(index)
        })
    }

    fn is_bracketed(&self, token: &Token) -> bool {
        self.before(token.from) == Some(OPENING_BRACKET)
            && self.joined(token.to) == Some(CLOSING_BRACKET)
    }

    /// Whether the number that begins with the token at `index` is followed by
    /// a percent sign, its decimals between them.
    fn is_percentage(&self, index: usize) -> bool {
        let last = if self.is_marked(index) {
            index + 1
        } else {
            index
        };
        self.token(last)
            .and_then(|token| self.characters.get(token.to))
            .is_some_and(|after| after.small == PERCENT)
    }

    /// Whether a number of days is printed, as a term of payment gives it, in
    /// days or in whole weeks. Months are not looked for: how many days one has
    /// is not certain.
    ///
    /// | Days | Page                                            | Printed |
    /// |------|-------------------------------------------------|---------|
    /// | 30   | `30 Tage netto`, `30 Kalendertagen`, `30-tägig`, `within 30 days` | yes |
    /// | 30   | `net 30`, `netto 30`                            | yes     |
    /// | 28   | `4 Wochen`, `within 4 weeks`                    | yes     |
    /// | 30   | `30,00 €`, `netto 30,00 €`, `14 Tage`, `30 Stück`, `4 Wochen` | no |
    fn prints_days(&self, days: i64) -> bool {
        let word = |at: Option<usize>| {
            at.and_then(|at| self.token(at))
                .filter(|token| !token.digits)
                .map_or("", |token| token.text.as_str())
        };
        let of = |index: usize, words: &[&str]| {
            let after = word(Some(index + 1));
            words.iter().any(|each| after.contains(each))
        };
        let weeks = (days % DAYS_OF_A_WEEK == 0).then(|| (days / DAYS_OF_A_WEEK).to_string());
        let days = days.to_string();
        (0..self.tokens.len()).any(|index| {
            let number = self.digits(index);
            let in_days = number == Some(&days)
                && (of(index, &DAY_WORDS)
                    || (NET.contains(&word(index.checked_sub(1))) && !self.is_marked(index)));
            in_days || (weeks.is_some() && number == weeks.as_deref() && of(index, &WEEK_WORDS))
        })
    }

    /// Whether a mark of numbers joins the token at `index` with the next one.
    fn is_marked(&self, index: usize) -> bool {
        matches!(self.between(index), Between::Mark(mark)
            if SEPARATORS.contains(&mark) || mark == APOSTROPHE)
    }

    /// Whether the number whose whole part ends with the token at `index` has
    /// these decimals, and ends with them.
    fn has_decimals(&self, index: usize, decimals: &str) -> bool {
        let Some(next) = self.digits(index + 1).filter(|_| self.is_marked(index)) else {
            return decimals.is_empty();
        };
        let marks_decimals =
            matches!(self.between(index), Between::Mark(mark) if SEPARATORS.contains(&mark));
        // Three zeros group thousands rather than being decimals.
        let groups = decimals.is_empty() && next.len() == GROUP_DIGITS;
        let goes_on = self.digits(index + 2).is_some() && self.is_marked(index + 1);
        marks_decimals && !groups && !goes_on && next.trim_end_matches('0') == decimals
    }

    /// Whether a day is printed, in any order of its parts and with any
    /// separators.
    ///
    /// | Day        | Page                                            | Printed |
    /// |------------|-------------------------------------------------|---------|
    /// | 2026-09-16 | `16.09.2026`, `16. 9. 26`, `16-09-2026`, `2026-09-16`, `20260916`, `16092026` | yes |
    /// | 2026-08-05 | `05/08/2026`, `08/05/2026`                      | yes     |
    /// | 2026-09-16 | `16. September 2026`, `16-Sep-26`, `September 16th, 2026`, `16 de septiembre de 2026` | yes |
    /// | 2026-09-16 | `16.10.2026`, `16. Oktober 2026`, `116.09.2026` | no      |
    fn prints_date(&self, date: NaiveDate) -> bool {
        let (day, month, year) = (date.day(), date.month(), date.year());
        let solid = [
            format!("{year:04}{month:02}{day:02}"),
            format!("{day:02}{month:02}{year:04}"),
            format!("{month:02}{day:02}{year:04}"),
        ];
        let names = usize::try_from(month)
            .ok()
            .and_then(|month| MONTHS.get(month.checked_sub(1)?))
            .copied()
            .unwrap_or_default();
        let is = |index: usize, number: u32| {
            self.digits(index).is_some_and(|digits| {
                digits.len() <= DAY_DIGITS && digits.parse::<u32>().is_ok_and(|is| is == number)
            })
        };
        let is_year = |index: usize| {
            self.digits(index).is_some_and(|digits| {
                digits == format!("{year:04}")
                    || (digits.len() == SHORT_YEAR
                        && digits == format!("{:02}", year.rem_euclid(CENTURY)))
            })
        };
        let is_name = |index: usize| {
            self.token(index).is_some_and(|token| {
                !token.digits && names.iter().any(|name| token.text.starts_with(name))
            })
        };
        // The tokens that may follow the one at `index`, past short words.
        let following = |index: usize| {
            let fillers = (1..=FILLERS)
                .take_while(|ahead| {
                    self.token(index + ahead).is_some_and(|token| {
                        !token.digits && token.text.chars().count() <= FILLER_LETTERS
                    })
                })
                .count();
            (1..=fillers + 1).map(move |ahead| index + ahead)
        };
        (0..self.tokens.len()).any(|at| {
            self.digits(at)
                .is_some_and(|digits| solid.iter().any(|form| form == digits))
                || (is_year(at + 2)
                    && ((is(at, day) && is(at + 1, month)) || (is(at, month) && is(at + 1, day))))
                || (is_year(at) && is(at + 1, month) && is(at + 2, day))
                || (is(at, day)
                    && following(at).any(|name| is_name(name) && following(name).any(is_year)))
                || (is_name(at)
                    && following(at).any(|next| is(next, day) && following(next).any(is_year)))
        })
    }
}

/// The digits and letters of a text that stand together, each run apart.
fn tokens_of(characters: &[Character]) -> Vec<Token> {
    let mut tokens: Vec<Token> = Vec::new();
    for (index, Character { small, joined, .. }) in characters.iter().copied().enumerate() {
        let digits = small.is_ascii_digit();
        if !digits && !small.is_alphabetic() {
            continue;
        }
        match tokens.last_mut() {
            Some(last) if joined && last.to == index && last.digits == digits => {
                last.text.push(small);
                last.to = index + 1;
            }
            _ => tokens.push(Token {
                text: small.to_string(),
                digits,
                from: index,
                to: index + 1,
            }),
        }
    }
    tokens
}

#[cfg(test)]
mod tests {
    use doc2einvoice_model::{Draft, Entry, Origin, bt};
    use doc2einvoice_pdf::{Block, Line, PageLayout, Word};

    use super::{Kind, LONGEST, PageDifference, Text, Value, compare};

    /// A page that shows each text as a line of its own.
    fn page(lines: &[&str]) -> PageLayout {
        let word = |text: &str| Word {
            text: text.to_owned(),
            left: 0.0,
            right: 0.0,
            ends: vec![0.0; text.chars().count()],
            baseline: 0.0,
            font_size: 10.0,
            extent: None,
        };
        let lines = lines.iter().map(|line| Line {
            words: line.split(' ').map(word).collect(),
        });
        PageLayout {
            blocks: vec![Block {
                lines: lines.collect(),
            }],
            off_axis_glyphs: 0,
            copied_glyphs: 0,
        }
    }

    fn draft(values: &[(u16, &str)], origin: Origin) -> Draft {
        Draft {
            entries: values
                .iter()
                .map(|(term, text)| Entry::new(*term, *text, origin))
                .collect(),
        }
    }

    /// Whether a page with this text prints the value.
    fn printed(kind: Kind, value: &str, text: &str) -> bool {
        let value = Value::of(kind, value).unwrap_or_else(|| unreachable!("{value}: no value"));
        Text::of(&[page(&[text])]).prints(&value)
    }

    fn all_follow(rows: &[(Kind, &str, &[&str], bool)]) {
        for (kind, value, texts, expected) in rows {
            for text in *texts {
                assert_eq!(
                    printed(*kind, value, text),
                    *expected,
                    "{value} in {text:?}"
                );
            }
        }
    }

    #[test]
    fn the_numbers_of_documents_printed_follow_their_table() {
        all_follow(&[
            (
                Kind::Number,
                "RE-2026-1",
                &[
                    "RE-2026-1",
                    "Nr.:RE-2026-1",
                    "RE-2026-1.",
                    "RE - 2026 - 1",
                    "RE\u{2011}2026\u{2011}1",
                    "(RE-2026-1)",
                ],
                true,
            ),
            (
                Kind::Number,
                "RE-2026-1",
                &[
                    "RE-2026-17",
                    "RE-2026-1/2",
                    "RE-2026-1b",
                    "RE-2026",
                    "RE2026-1",
                    "re-2026-1",
                    "RE/2026/1",
                ],
                false,
            ),
            (Kind::Number, "4711", &["Nr.4711", "4711"], true),
            (Kind::Number, "0004711", &["0004711"], true),
            (Kind::Number, "0004711", &["4711", "04711"], false),
            (
                Kind::Number,
                "4711",
                &["RE-4711", "2026.4711", "14711", "0004711", "RE-0004711"],
                false,
            ),
        ]);
    }

    #[test]
    fn the_identifiers_printed_follow_their_table() {
        all_follow(&[
            (
                Kind::TaxNumber,
                "20111340209",
                &["201/113/40209", "201 113 40209", "St.-Nr. 201/113/40209."],
                true,
            ),
            (
                Kind::Identifier,
                "DE123456789",
                &["DE 123.456.789", "UID:DE123456789", "DE123456789"],
                true,
            ),
            (
                Kind::Identifier,
                "DE123456789",
                &["DE1234567891", "DE12345678"],
                false,
            ),
            (
                Kind::Account,
                "DE00 1203 0000",
                &["IBAN: DE00 1203 0000", "DE0012030000"],
                true,
            ),
        ]);
    }

    #[test]
    fn the_currencies_printed_follow_their_table() {
        all_follow(&[
            (Kind::Currency, "EUR", &["EUR", "12,00€", "5 Euro"], true),
            (Kind::Currency, "CHF", &["SFr. 12.00", "CHF12.00"], true),
            (Kind::Currency, "EUR", &["Europa", "$"], false),
            (Kind::Currency, "XAF", &["€"], false),
        ]);
    }

    #[test]
    fn the_amounts_printed_follow_their_table() {
        all_follow(&[
            (
                Kind::Amount,
                "1234.50",
                &[
                    "1234,50",
                    "1.234,50",
                    "1,234.50",
                    "1'234.50",
                    "1\u{b4}234.50",
                    "1\u{2018}234.50",
                    "1\u{2019}234.50",
                    "1`234.50",
                    "1 234,50",
                    "1\u{a0}234,50",
                    "1\u{202f}234,50",
                    "1234,5",
                    "-1.234,50 €",
                    "EUR1.234,50",
                    "1.234,50.",
                ],
                true,
            ),
            (Kind::Amount, "-1234.5", &["1.234,50"], true),
            (Kind::Amount, "234.50", &["1 234,50", "234,50€"], true),
            (
                Kind::Amount,
                "234.50",
                &[
                    "1.234,50",
                    "1'234.50",
                    "1234,50",
                    "234,50.2026",
                    "234,55",
                    "234",
                ],
                false,
            ),
            (Kind::Amount, "500.00", &["500", "500,00", "500,-"], true),
            (
                Kind::Amount,
                "500",
                &["500,10", "1.500", "2.500,00", "500.000", "500'000"],
                false,
            ),
            (
                Kind::Amount,
                "1234567.89",
                &["1.234.567,89", "1 234 567,89"],
                true,
            ),
            (Kind::Amount, "1234", &["12 34", "12.34"], false),
            (
                Kind::Amount,
                "0.00",
                &["0,00", "0", "0.00 €", "-0,00", "0 % 0,00 €"],
                true,
            ),
            (
                Kind::Amount,
                "0.00",
                &[
                    "8:00 Uhr",
                    "DE12 0000 0000",
                    "10,00",
                    "A0",
                    "0,01",
                    "+49 (0) 89",
                    "0 %",
                    "0%",
                    "0,00 %",
                ],
                false,
            ),
            (Kind::Amount, "1234.567", &["1.234,57", "1.234,567"], true),
            (Kind::Amount, "1234.567", &["1.234,56", "1.234,5"], false),
            (Kind::Amount, "0.5", &["0,50"], true),
            (Kind::Amount, "16.09", &["16.09.2026"], false),
        ]);
    }

    #[test]
    fn the_days_printed_follow_their_table() {
        all_follow(&[
            (
                Kind::Date,
                "2026-09-16",
                &[
                    "16.09.2026",
                    "16. 9. 26",
                    "16-09-2026",
                    "2026-09-16",
                    "20260916",
                    "16092026",
                    "16. September 2026",
                    "16-Sep-26",
                    "September 16th, 2026",
                    "16 de septiembre de 2026",
                    "16th of September 2026",
                    "16 septembre 2026",
                ],
                true,
            ),
            (
                Kind::Date,
                "2026-08-05",
                &["05/08/2026", "08/05/2026"],
                true,
            ),
            (
                Kind::Date,
                "2026-05-01",
                &["1er mai 2026", "May 1, 2026"],
                true,
            ),
            (
                Kind::Date,
                "2026-03-02",
                &["2. März 2026", "2 Ma\u{308}rz 2026"],
                true,
            ),
            (
                Kind::Date,
                "2026-09-16",
                &[
                    "16.10.2026",
                    "16. Oktober 2026",
                    "116.09.2026",
                    "16.09.2025",
                    "16. September",
                ],
                false,
            ),
        ]);
    }

    /// The day of a page that breaks it over two lines is printed as well.
    #[test]
    fn a_value_goes_on_in_the_next_line() {
        let text = Text::of(&[page(&["am 16. September", "2026 in Bonn"])]);
        let day = Value::of(Kind::Date, "2026-09-16");
        assert!(day.is_some_and(|day| text.prints(&day)));
    }

    #[test]
    fn a_text_of_another_form_is_no_value() {
        for (kind, text) in [
            (Kind::Amount, "1.234,50"),
            (Kind::Amount, ""),
            (Kind::Date, "2026-02-30"),
            (Kind::Date, "16.09.2026"),
            (Kind::Number, " "),
            (Kind::TaxNumber, "//"),
            (Kind::Account, "-"),
        ] {
            assert_eq!(Value::of(kind, text), None, "{text:?}");
        }
    }

    /// Each row: what the e-invoice states, what was read, what the page
    /// prints, and whether the difference is told.
    fn all_told(term: u16, rows: &[(&str, &str, &str, bool)]) {
        for (stated, read, text, told) in rows {
            let invoice = draft(&[(term, stated)], Origin::Invoice);
            let found = draft(&[(term, read)], Origin::Rule);
            let differences = compare(&[page(&[text])], &found, &invoice);
            let texts: Vec<_> = differences
                .iter()
                .map(|each| (each.stated.text.as_str(), each.printed.text.as_str()))
                .collect();
            let expected: Vec<_> = told.then_some((*stated, *read)).into_iter().collect();
            assert_eq!(texts, expected, "BT-{term}: {stated} beside {read}");
        }
    }

    #[test]
    fn the_numbers_and_identifiers_told_follow_the_table() {
        all_told(
            bt::INVOICE_NUMBER,
            &[
                ("RE-20", "RE-19", "RE-19", true),
                ("RE-20", "RE-20", "", false),
                ("RE-20", "re-20", "re-20", true),
                ("RE-20", "re-20", "re-20 RE-20", false),
                ("RE-20", "RE \u{2212} 20", "", false),
                ("210111 mit LV", "210111", "210111 mit LV", false),
                ("210111 mit LV", "210111", "210111", true),
                ("0004711", "0004711", "", false),
                ("RE-2026-1", "RE-2026-17", "RE-2026-17", true),
                ("RE2026-0017", "RE-2026-0017", "RE-2026-0017", true),
                ("20260017", "2026/0017", "2026/0017", true),
                ("4711", "0004711", "0004711", true),
                ("20260017", "RE-20260017", "RE-20260017", true),
            ],
        );
        all_told(
            bt::PURCHASE_ORDER_REFERENCE,
            &[
                ("0001023", "1023", "1023", true),
                ("2013-47", "2018-47", "2013-47 2018-47", false),
            ],
        );
        all_told(
            bt::SELLER_TAX_REGISTRATION_IDENTIFIER,
            &[
                ("20111340209", "201/113/40209", "", false),
                ("2181508150", "9181081508150", "", false),
                ("20111340209", "201/113/40208", "201/113/40208", true),
                ("2011134020", "201/113/40209", "201/113/40209", true),
                ("201113402090", "201/113/40209", "201/113/40209", true),
            ],
        );
        all_told(
            bt::SELLER_VAT_IDENTIFIER,
            &[("DE 123 456 789", "DE123456789", "", false)],
        );
        all_told(
            bt::BUYER_VAT_IDENTIFIER,
            &[("DE123456789", "DE999999999", "DE999999999", true)],
        );
        let iban = "DE88200800000970375700";
        let other = "DE02120300000000202051";
        let wrong = "DE00200800000970375700";
        all_told(
            bt::PAYMENT_ACCOUNT_IDENTIFIER,
            &[
                ("DE88 2008 0000 0970 3757 00 / 4442", iban, iban, false),
                (iban, other, other, true),
                (wrong, other, "DE00 2008 0000 0970 3757 00", false),
            ],
        );
    }

    #[test]
    fn the_dates_amounts_and_currencies_told_follow_the_table() {
        let (stated, read) = ("2026-09-16", "2026-09-18");
        all_told(
            bt::INVOICE_ISSUE_DATE,
            &[
                (stated, read, "16. September 2026 18.09.2026", false),
                ("2026-08-05", read, "05/08/2026 18/09/2026", false),
                (stated, read, "18.09.2026", true),
                ("20260916", read, "18.09.2026", false),
            ],
        );
        all_told(
            bt::INVOICE_TOTAL_AMOUNT_WITH_VAT,
            &[
                ("1234.50", "234.5", "1 234,50 € 234,50 €", false),
                ("571.04", "1571.04", "1.571,04", true),
                ("39077.22", "37763.7", "37.763,70", true),
                ("218.48", "-218.48", "", false),
                ("1234.567", "1234.57", "1.234,57", false),
            ],
        );
        all_told(
            bt::INVOICE_CURRENCY_CODE,
            &[
                ("EUR", "USD", "USD 12,00 €", false),
                ("EUR", "USD", "USD", true),
            ],
        );
        // Names are not compared.
        all_told(
            bt::SELLER_NAME,
            &[("Muster GmbH", "Beispiel AG", "Beispiel AG", false)],
        );
    }

    #[test]
    fn a_value_still_stated_follows_its_table() {
        let account = "DE88 2008 0000 0970 3757 00 / 4442";
        for (term, stated, text, still) in [
            (bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, "1234.50", "1234.5", true),
            (
                bt::INVOICE_TOTAL_AMOUNT_WITH_VAT,
                "218.48",
                "-218.48",
                false,
            ),
            (bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, "218.48", "", false),
            (bt::INVOICE_NUMBER, "RE-17", "RE-17", true),
            (bt::INVOICE_NUMBER, "RE-17", "re-17", false),
            (bt::INVOICE_NUMBER, "RE-17", "", false),
            (bt::INVOICE_ISSUE_DATE, "2026-09-16", "2026-09-16", true),
            (bt::INVOICE_ISSUE_DATE, "2026-09-16", "2026-09-17", false),
            (
                bt::SELLER_TAX_REGISTRATION_IDENTIFIER,
                "201/113/40209",
                "20111340209",
                true,
            ),
            (
                bt::SELLER_TAX_REGISTRATION_IDENTIFIER,
                "2181508150",
                "9181081508150",
                false,
            ),
            (
                bt::PAYMENT_ACCOUNT_IDENTIFIER,
                account,
                "DE88200800000970375700/4442",
                true,
            ),
            (
                bt::PAYMENT_ACCOUNT_IDENTIFIER,
                account,
                "DE88200800000970375700",
                false,
            ),
        ] {
            let difference = PageDifference {
                stated: Entry::new(term, stated, Origin::Invoice),
                printed: Entry::new(term, "other", Origin::Rule),
            };
            assert_eq!(
                difference.still_stated_by(text),
                still,
                "{stated}, {text:?}"
            );
        }
    }

    /// A date of payment given in days from the issue is meant by them.
    #[test]
    fn a_due_date_printed_in_days_is_not_told() {
        let invoice = draft(
            &[
                (bt::INVOICE_ISSUE_DATE, "2026-09-16"),
                (bt::PAYMENT_DUE_DATE, "2026-10-16"),
            ],
            Origin::Invoice,
        );
        let read = draft(&[(bt::PAYMENT_DUE_DATE, "2026-09-26")], Origin::Rule);
        let told = |text: &str| !compare(&[page(&[text])], &read, &invoice).is_empty();
        for days in [
            "bis 26.09.2026 mit 2 % Skonto oder in 30 Tagen netto",
            "30 Kalendertage",
            "30-tägig",
            "within 30 days",
            "net 30",
            "netto 30",
        ] {
            assert!(!told(days), "{days}");
        }
        for other in [
            "bis 26.09.2026",
            "30,00 €",
            "netto 30,00 €",
            "14 Tage",
            "30 Stück",
            "4 Wochen",
        ] {
            assert!(told(other), "{other}");
        }
    }

    #[test]
    fn days_printed_as_weeks_are_found() {
        let text = |text: &str| Text::of(&[page(&[text])]);
        for weeks in ["in 4 Wochen", "within 4 weeks", "4-wöchig"] {
            assert!(text(weeks).prints_days(28), "{weeks}");
            assert!(!text(weeks).prints_days(30), "{weeks}");
            assert!(!text(weeks).prints_days(21), "{weeks}");
        }
    }

    /// An e-invoice may hold a text of any length: the work for it stays small.
    #[test]
    fn a_very_long_value_is_not_compared() {
        let long = "a ".repeat(LONGEST * LONGEST);
        for (kind, text) in [(Kind::Number, &long), (Kind::Account, &long)] {
            assert_eq!(Value::of(kind, text), None);
        }
        let longest = "a".repeat(LONGEST);
        assert!(Value::of(Kind::Number, &longest).is_some());
        assert_eq!(Value::of(Kind::Number, &format!("{longest}a")), None);
    }

    #[test]
    fn a_value_one_side_lacks_or_several_are_not_told() {
        let due = bt::PAYMENT_DUE_DATE;
        let one = draft(&[(due, "2026-10-01")], Origin::Rule);
        let none = Draft::default();
        let several = draft(&[(due, "2026-11-01"), (due, "2026-12-01")], Origin::Invoice);
        let pages = [page(&["01.10.2026"])];
        for (read, invoice) in [(&one, &none), (&none, &one), (&one, &several)] {
            assert_eq!(compare(&pages, read, invoice), Vec::new());
        }
        // The same value twice is one.
        let twice = draft(&[(due, "2026-11-01"), (due, "2026-11-01")], Origin::Invoice);
        assert_eq!(compare(&pages, &one, &twice).len(), 1);
        // One of several values read on the page is enough.
        let read = draft(&[(due, "2026-10-01"), (due, "2026-11-01")], Origin::Rule);
        assert_eq!(compare(&pages, &read, &twice), Vec::new());
    }
}
