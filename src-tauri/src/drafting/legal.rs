// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The places at which the tax law checked for a draft demands a value the
//! draft lacks, after the table of that law
//! ([`doc2einvoice_validation::TAX_LAWS`]), and the places of an address
//! the form offers whatever demands them.
//!
//! These places stand beside those the rules of the profile demand
//! ([`super::demands`]): a rule of the profile says whether an invoice
//! conforms to the standard, the law whether it is complete as an invoice.
//! Which law holds the user chooses; by default it is that of the country
//! the draft most likely owes it to ([`detected`]). A draft checked against
//! no law, or against one the program does not hold, is asked for nothing
//! here.

use std::collections::{BTreeMap, BTreeSet};

use doc2einvoice_model::{
    COUNTRY_CODES, Entry, PLACE_TABLE_COUNTRIES, amount_value, bt, group_chain, term_by_number,
};
use doc2einvoice_validation::{
    CATEGORY_SCOPES, LegalDuty, PREPAYMENT_INVOICE_TYPE, Relief, SMALL_AMOUNT_CURRENCY,
    SMALL_AMOUNT_EXCLUDED_CATEGORIES, SMALL_AMOUNT_LIMIT, SMALL_BUSINESS_PHRASES, Subject,
    TAX_LAWS, TaxLaw, tax_law_of,
};
use rust_decimal::Decimal;

use super::demands::{given_places, without};
use super::edit::Slot;

/// The terms of an address the form always offers a field for, at the
/// seller and at the buyer: its line, its post code, its city and the code
/// of its country. An invoice needs the whole address, whichever rule or
/// law demands a part of it; an offered place that nothing demands is no
/// problem while it is empty.
pub const OFFERED: [u16; 8] = [
    bt::SELLER_ADDRESS_LINE_1,
    bt::SELLER_POST_CODE,
    bt::SELLER_CITY,
    bt::SELLER_COUNTRY_CODE,
    bt::BUYER_ADDRESS_LINE_1,
    bt::BUYER_POST_CODE,
    bt::BUYER_CITY,
    bt::BUYER_COUNTRY_CODE,
];

/// A place at which the law demands a value the draft lacks, with the
/// details of the table that demand it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegalPlace {
    /// The place.
    pub slot: Slot,
    /// The details, in the order of the table: each names its provision and
    /// what may stand instead of the value.
    pub demands: Vec<&'static LegalDuty>,
}

/// The places of an address the form offers: each of [`OFFERED`], at the
/// invoice itself, where every one of them stands.
#[must_use]
pub fn offered_places() -> Vec<Slot> {
    OFFERED
        .iter()
        .map(|term| Slot {
            term: *term,
            within: Vec::new(),
        })
        .collect()
}

/// Which tax law the user chose for a draft. It is saved with the draft.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TaxLawChoice {
    /// The law of the country found in the draft ([`detected`]).
    #[default]
    Automatic,
    /// The law of this country, whatever the draft says; only a country
    /// whose law the program holds can be chosen ([`TaxLawChoice::country`]).
    Country(&'static str),
    /// No tax law is checked; the standard is checked all the same.
    Unchecked,
}

impl TaxLawChoice {
    /// The choice of the law of the country `code` names, where the program
    /// holds that law; none for any other code, which cannot be chosen.
    ///
    /// | Code          | Choice              |
    /// |---------------|---------------------|
    /// | `DE`, ` de `  | the law of Germany  |
    /// | `AT`          | none: not held      |
    /// | `XX`, empty   | none                |
    #[must_use]
    pub fn country(code: &str) -> Option<Self> {
        tax_law_of(code).map(|law| Self::Country(law.country))
    }
}

/// The countries the choice of a tax law lists, in their order, each with
/// whether the program holds its law: those of the table of places, whose
/// addresses the program can check, and of which the others follow.
#[must_use]
pub fn listed_countries() -> Vec<(&'static str, bool)> {
    PLACE_TABLE_COUNTRIES
        .iter()
        .map(|country| (*country, tax_law_of(country).is_some()))
        .collect()
}

/// Where the country of a draft's tax law was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoundIn {
    /// The country of the seller (BT-40), read or worked out.
    SellerCountry,
    /// The prefix of the seller's VAT identifier (BT-31).
    SellerVatIdentifier,
    /// The prefix of the VAT identifier of the seller's tax representative
    /// (BT-63).
    TaxRepresentativeVatIdentifier,
}

/// The country the draft most likely owes its tax law to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Detected {
    /// This country, found there.
    Country(String, FoundIn),
    /// Nothing names a country, but the country of the seller holds what is
    /// no code of one: it is named, as it would else switch the check off
    /// unseen.
    NotACountry(String),
    /// Nothing before it names a country, and the term found there holds
    /// values that differ.
    Differs(FoundIn),
    /// Nothing names a country.
    Nothing,
}

/// Every prefix of a VAT identifier, with the country it names and the
/// structures that may follow it, without white space: the structure the
/// European Commission gives for its VAT information exchange system (VIES,
/// version 7.4.0, 19 November 2026), one character of a structure for one of
/// the identifier ([`VAT_SYMBOLS`]). Greece writes `EL`; Northern Ireland
/// writes `XI`, which stays `XI` as at the country of the seller. Spain gives
/// `X9999999X` with first and last not both digits, written here as the two
/// structures that allows.
///
/// The structures are © European Union, licensed under CC BY 4.0
/// (<https://creativecommons.org/licenses/by/4.0/>), as published at
/// <https://ec.europa.eu/taxation_customs/vies/>. Changed: gathered into this
/// table without white space, and the structure of Spain written as two.
const VAT_PREFIXES: [(&str, &str, &[&str]); 28] = [
    ("AT", "AT", &["U99999999"]),
    ("BE", "BE", &["0999999999", "1999999999"]),
    ("BG", "BG", &["999999999", "9999999999"]),
    ("CY", "CY", &["99999999L"]),
    ("CZ", "CZ", &["99999999", "999999999", "9999999999"]),
    ("DE", "DE", &["999999999"]),
    ("DK", "DK", &["99999999"]),
    ("EE", "EE", &["999999999"]),
    ("EL", "GR", &["999999999"]),
    ("ES", "ES", &["L9999999X", "99999999L"]),
    ("FI", "FI", &["99999999"]),
    ("FR", "FR", &["XX999999999"]),
    ("HR", "HR", &["99999999999"]),
    ("HU", "HU", &["99999999"]),
    ("IE", "IE", &["9S99999L", "9999999LL"]),
    ("IT", "IT", &["99999999999"]),
    ("LT", "LT", &["999999999", "999999999999"]),
    ("LU", "LU", &["99999999"]),
    ("LV", "LV", &["99999999999"]),
    ("MT", "MT", &["99999999"]),
    ("NL", "NL", &["SSSSSSSSSSSS"]),
    ("PL", "PL", &["9999999999"]),
    ("PT", "PT", &["999999999"]),
    (
        "RO",
        "RO",
        &[
            "99",
            "999",
            "9999",
            "99999",
            "999999",
            "9999999",
            "99999999",
            "999999999",
            "9999999999",
        ],
    ),
    ("SE", "SE", &["999999999999"]),
    ("SI", "SI", &["99999999"]),
    ("SK", "SK", &["9999999999"]),
    ("XI", "XI", &["999999999", "999999999999", "GD999", "HA999"]),
];

/// What a character of a structure in [`VAT_PREFIXES`] stands for, as VIES
/// names it; any other character stands for itself.
struct VatSymbols {
    /// A digit.
    digit: char,
    /// A letter.
    letter: char,
    /// A letter or a digit.
    letter_or_digit: char,
    /// A letter, a digit or one of [`VAT_NUMBER_SIGNS`].
    any: char,
}

/// The characters of a structure in [`VAT_PREFIXES`].
const VAT_SYMBOLS: VatSymbols = VatSymbols {
    digit: '9',
    letter: 'L',
    letter_or_digit: 'X',
    any: 'S',
};

/// The characters other than letters and digits a VAT identifier may hold
/// after its prefix, where its structure allows them.
const VAT_NUMBER_SIGNS: [char; 2] = ['+', '*'];

/// The letters of a VAT identifier that name its country.
const VAT_PREFIX_LENGTH: usize = 2;

/// The marks that part the items of a list in a value, as two identifiers
/// written `DE123456789, ATU12345678`: an identifier never runs over one.
const VAT_LIST_MARKS: [char; 2] = [',', ';'];

/// The marks that part the words of an item, beside white space: a label
/// often ends with a colon.
const VAT_WORD_MARKS: [char; 1] = [':'];

/// The marks an identifier is often written in groups with, as
/// `BE 0123.456.789`; left out with the white space.
const VAT_GROUP_MARKS: [char; 2] = ['.', '-'];

/// Whether a character of an identifier fits a character of its structure.
fn fits(symbol: char, sign: char) -> bool {
    let VatSymbols {
        digit,
        letter,
        letter_or_digit,
        any,
    } = VAT_SYMBOLS;
    match symbol {
        _ if symbol == digit => sign.is_ascii_digit(),
        _ if symbol == letter => sign.is_ascii_alphabetic(),
        _ if symbol == letter_or_digit => sign.is_ascii_alphanumeric(),
        _ if symbol == any => sign.is_ascii_alphanumeric() || VAT_NUMBER_SIGNS.contains(&sign),
        _ => sign == symbol,
    }
}

/// The country a VAT identifier names, as it stands in capitals without
/// white space or marks of groups: a prefix of [`VAT_PREFIXES`], then the
/// whole of what follows fits one structure of its country, with a digit
/// among it.
///
/// The digit is asked beyond VIES, whose structure of the Netherlands
/// (`SSSSSSSSSSSS`) needs none: a word of letters that begins with `NL`
/// would else name the Netherlands. The tax authority of the Netherlands
/// gives every identifier as 9 digits, the letter `B` and 2 digits, so none
/// that is given is refused: only a value of letters names no country, and
/// no country is better than a wrong one. Every other structure holds a
/// digit already.
fn vat_number_country(number: &str) -> Option<&'static str> {
    let prefix: String = number.chars().take(VAT_PREFIX_LENGTH).collect();
    let rest: Vec<char> = number.chars().skip(VAT_PREFIX_LENGTH).collect();
    let (_, country, structures) = VAT_PREFIXES
        .iter()
        .find(|(written, _, _)| *written == prefix)?;
    let fits_one = structures.iter().any(|structure| {
        structure.chars().count() == rest.len()
            && structure
                .chars()
                .zip(rest.iter())
                .all(|(symbol, sign)| fits(symbol, *sign))
    });
    (fits_one && rest.iter().any(char::is_ascii_digit)).then_some(*country)
}

/// The countries of every VAT identifier a value holds, wherever it stands
/// in it: no label needs to be known, as no list of labels is ever whole.
/// The value is read in items parted by a comma or a semicolon, and each in
/// words parted by white space and a colon. An identifier begins a word with
/// its prefix and takes in every word after it that begins with a digit, as
/// it is often written in groups; dots and hyphens between groups are left
/// out. Only the whole of that is compared with the structures of VIES: a
/// longer number, as an IBAN, is none, nor is a word that merely begins
/// with the letters of a prefix. A value that holds none names no country,
/// as a wrong country is worse than none.
///
/// | Value                      | Countries                             |
/// |----------------------------|---------------------------------------|
/// | `DE123456789`, `de123456789` | `DE`                                |
/// | `DE 123 456 789`, `BE 0123 456 789` | `DE`, `BE`: every group taken |
/// | `BE 0123.456.789`, `DE-123456789` | `BE`, `DE`: marks of groups left out |
/// | `ATU12345678`              | `AT`                                  |
/// | `FRXX999999999`, `FR 12 345678901` | `FR`                          |
/// | `NL123456789B01`, `NL12345678+*01` | `NL`                          |
/// | `ESA1234567B`, `ES12345678Z` | `ES`                                |
/// | `CY12345678L`, `IE1S23456A`, `IE1234567WA` | `CY`, `IE`, `IE`      |
/// | `EL123456789`              | `GR`: Greece writes `EL`              |
/// | `XI123456789`, `XI123456789012`, `XIGD999` | `XI`                  |
/// | `RO12`, `RO1234567890`     | `RO`                                  |
/// | `USt-IdNr. DE123456789`, `VAT number: DE 123 456 789` | `DE`: found behind any label |
/// | `UID ATU12345678`, `N° de TVA FRXX999999999` | `AT`, `FR`          |
/// | `DE:123456789`             | `DE`: the colon parts words           |
/// | `DE123456789 GmbH`         | `DE`: a word of letters is not taken  |
/// | `DE123456789, 2024`        | `DE`: the comma ends the identifier   |
/// | `DE123456789, ATU12345678`, `DE123456789 / ATU12345678` | `DE` and `AT` |
/// | `DE123456789 DE 987 654 321` | `DE` and `DE`                       |
/// | `Seller VAT 12345`, `Firma 12345`, `ESt-Nr. 123456` | none: a word that only begins with a prefix |
/// | `BE68 5390 0754 7034`, `PL61 1090 1014 0000 0712 1981 2874`, `CZ65 0800 0000 1920 0014 5399` | none: an IBAN, longer than any structure |
/// | `DE123456789 2024`         | none: the group after it is taken in  |
/// | `USt-IdNr. 123456789`      | none: no prefix                       |
/// | `USt-IdNr.DE123456789`     | none: no word begins with the prefix  |
/// | `DE/123456789`             | none: a sign that is none of its own  |
/// | `ATU1`, `AT12`, `DE12345678` | none: too short for its country     |
/// | `DE1234567890`             | none: too long for its country        |
/// | `AT123456789`, `BE2123456789`, `ES123456789`, `CY123456789` | none: no structure of its country |
/// | `DE`, `D`, empty           | none                                  |
/// | `DEABCDEFGHI`              | none: no digit where its country has one |
/// | `NLABCDEFGHIJKL`, `NL+*ABCDEFGHIJ` | none: no digit, though VIES asks none |
/// | `123456789`                | none: no prefix                       |
/// | `QQ123456789`, `US12345678`, `CHE123456789` | none: no prefix of a VAT identifier |
/// | `GR123456789`              | none: Greece writes `EL`              |
fn vat_countries(written: &str) -> Vec<&'static str> {
    let upper = written.to_uppercase();
    upper
        .split(|sign: char| VAT_LIST_MARKS.contains(&sign))
        .flat_map(|item| {
            let words: Vec<&str> = item
                .split(|sign: char| sign.is_whitespace() || VAT_WORD_MARKS.contains(&sign))
                .filter(|word| !word.is_empty())
                .collect();
            (0..words.len())
                .filter_map(|first| {
                    let groups = words[first + 1..]
                        .iter()
                        .take_while(|word| word.starts_with(|sign: char| sign.is_ascii_digit()));
                    let joined: String = std::iter::once(&words[first])
                        .chain(groups)
                        .flat_map(|word| word.chars())
                        .filter(|sign| !VAT_GROUP_MARKS.contains(sign))
                        .collect();
                    vat_number_country(&joined)
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The code of the list of countries a value names, compared as the rules
/// compare codes: without the space around it, in capitals.
///
/// | Value              | Code   |
/// |--------------------|--------|
/// | `DE`, ` de `       | `DE`   |
/// | `XI`               | `XI`   |
/// | `XX`, `Deutschland`, empty | none |
#[must_use]
pub fn country_code(written: &str) -> Option<&'static str> {
    let written = written.trim().to_uppercase();
    COUNTRY_CODES
        .iter()
        .copied()
        .find(|country| *country == written)
}

/// What a term that occurs once says, where the draft holds values of it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Says {
    /// No value is given.
    Nothing,
    /// One value, as it was given without the space around it: every value
    /// given is the same code.
    One(String),
    /// Values that differ: taking the first would decide by the order of
    /// the values; the conversion names them as a conflict.
    Differs,
}

/// What a term that occurs once says, its values compared by what they
/// mean for the term (`meaning`), an empty value passed over. A value that
/// means nothing beside one that means something is a contradiction as
/// well: passing it over could leave a wrong value standing, as `100` for a
/// total read as `5000,00`, and a wrong value is worse than none. The value
/// said is the first, as it was given without the space around it. VAT
/// identifiers are compared otherwise ([`vat_says`]).
///
/// | Term                              | Compared by                         |
/// |-----------------------------------|-------------------------------------|
/// | a code (BT-40, BT-55, BT-5, BT-3) | the code, in capitals ([`says`]); every value means one |
/// | an amount (BT-112)                | the number, as the conversion reads it ([`amount_value`]); nothing where it is none |
///
/// | Values                                    | Says                         |
/// |-------------------------------------------|------------------------------|
/// | `DE`; ` de `                              | `DE`; `de`                   |
/// | `DE` and ` de `                           | `DE`: the same code          |
/// | `DE` and `AT`, `XX` and `DE`              | they differ                  |
/// | empty and `DE`                            | `DE`: an empty value says nothing |
/// | `Deutschland`                             | `Deutschland`                |
/// | `100` and `100.00`, `100` and `100.0`     | the first: the same number   |
/// | `100` and ` 100.0 `                       | they differ: a draft writes no space, so the second is no number |
/// | `100` and `100.01`                        | they differ                  |
/// | `100` and `abc`, `5000,00` and `100`      | they differ: a number and none |
/// | empty, none                               | nothing                      |
fn says_by<K: PartialEq>(
    entries: &[Entry],
    term: u16,
    meaning: impl Fn(&str) -> Option<K>,
) -> Says {
    let mut given = entries
        .iter()
        .filter(|entry| entry.term == term && gives(entry));
    let Some(first) = given.next() else {
        return Says::Nothing;
    };
    let meant = meaning(&first.text);
    if given.all(|entry| meaning(&entry.text) == meant) {
        Says::One(first.text.trim().to_owned())
    } else {
        Says::Differs
    }
}

/// What a term of a code that occurs once says ([`says_by`]): its values
/// compared as the rules compare codes.
fn says(entries: &[Entry], term: u16) -> Says {
    says_by(entries, term, |written| Some(written.trim().to_uppercase()))
}

/// What the VAT identifiers of a term that occurs once say: the country
/// every identifier in its values names ([`vat_countries`]), in one value
/// or in several. A value that holds no VAT identifier says nothing, as an
/// empty one: a label this program does not know must not make one; only
/// two countries are a contradiction. The country is said as its code.
///
/// | Values                                    | Says                         |
/// |-------------------------------------------|------------------------------|
/// | `DE123456789`                             | `DE`                         |
/// | `DE123456789` and `DE 123 456 789`        | `DE`: both name it           |
/// | `DE123456789` and `DE987654321`           | `DE`: both name it           |
/// | `DE123456789 DE987654321` in one value    | `DE`: both name it           |
/// | `DE123456789` and `VAT number: DE123456789` | `DE`: both name it         |
/// | `DE123456789` and `12/345/67890`          | `DE`: the second names no country and says nothing |
/// | `DE123456789` and `ATU12345678`           | they differ: `DE` and `AT`   |
/// | `DE123456789, ATU12345678` in one value   | they differ: `DE` and `AT`   |
/// | `123` and `456`, empty, none              | nothing                      |
fn vat_says(entries: &[Entry], term: u16) -> Says {
    let mut countries = entries
        .iter()
        .filter(|entry| entry.term == term)
        .flat_map(|entry| vat_countries(&entry.text));
    let Some(first) = countries.next() else {
        return Says::Nothing;
    };
    if countries.all(|country| country == first) {
        Says::One(first.to_owned())
    } else {
        Says::Differs
    }
}

/// The country of the seller (BT-40), where it says one code of a country
/// ([`says`]).
///
/// | Country of the seller | Code    |
/// |-----------------------|---------|
/// | `DE`, ` de `          | `DE`    |
/// | `DE` and `AT`         | none    |
/// | `XX`, `Deutschland`   | none    |
/// | empty, none           | none    |
#[must_use]
pub fn seller_country(entries: &[Entry]) -> Option<&'static str> {
    match says(entries, bt::SELLER_COUNTRY_CODE) {
        Says::One(written) => country_code(&written),
        Says::Nothing | Says::Differs => None,
    }
}

/// The country a draft most likely owes its tax law to, by what it says,
/// in this order: the prefix of the tax representative's VAT identifier,
/// the country of the seller, the prefix of the seller's VAT identifier. A
/// tax representative is named where a seller from elsewhere owes tax in
/// one country, whose law then holds for the invoice; so it comes first.
/// An empty value says nothing, and so does a VAT identifier that names no
/// country; values of one term that differ decide nothing. Where nothing
/// names a country, a country of the seller that is no code is named first,
/// as it is mended in the draft and, once a code, decides; else the values
/// that differ, in the order the terms are asked.
///
/// | BT-63          | BT-40          | BT-31          | Detected                       |
/// |----------------|----------------|----------------|--------------------------------|
/// | `DE123456789`  | `CH`           | anything       | `DE`, by the representative    |
/// | `DE…` and `AT…` | `DE`         | anything       | `DE`: the representative's differ, the seller's country decides |
/// | `DE…` and `AT…` | none          | none           | that the representative's differ |
/// | `DE…` and `12/345/67890` | `CH` | anything      | `DE`: the second names no country |
/// | `123456789`    | `CH`           | anything       | `CH`: no VAT identifier, the country follows |
/// | none           | `DE`, ` de `   | anything       | `DE`, by the seller's country  |
/// | none           | `IE`           | `DE123456789`  | `IE`: the country comes before the seller's identifier |
/// | none           | none, empty    | `DE123456789`  | `DE`, by the VAT identifier    |
/// | none           | none           | `DE…` and `AT…` | that the seller's identifiers differ |
/// | none           | `Deutschland`  | `DE…` and `AT…` | no code of a country, `Deutschland`: mended, it decides |
/// | `DE…` and `AT…` | `Deutschland` | anything       | no code of a country, `Deutschland`: mended, it decides |
/// | none           | none           | `DE…` and `DE …` | `DE`: both name it            |
/// | none           | none           | `EL123456789`  | `GR`                           |
/// | none           | none           | `XI123456789`  | `XI`, as at the seller's country |
/// | none           | `XX`           | `DE123456789`  | `DE`, by the VAT identifier    |
/// | none           | `XX`, ` Deutschland ` | none, `QQ1` | no code of a country, named as it stands, without the space around it |
/// | none           | `DE` and `AT`  | `DE123456789`  | `DE`, by the VAT identifier: the countries differ |
/// | none           | `XX` and `DE`  | none           | that the countries differ      |
/// | none           | none           | none           | nothing                        |
#[must_use]
pub fn detected(entries: &[Entry]) -> Detected {
    let representative = vat_says(entries, bt::SELLER_TAX_REPRESENTATIVE_VAT_IDENTIFIER);
    if let Says::One(country) = &representative {
        return Detected::Country(country.clone(), FoundIn::TaxRepresentativeVatIdentifier);
    }
    // What the country of the seller says, as it was given: compared as a
    // code, but named, where it is none, as it stands.
    let seller = says(entries, bt::SELLER_COUNTRY_CODE);
    if let Says::One(written) = &seller
        && let Some(country) = country_code(written)
    {
        return Detected::Country(country.to_owned(), FoundIn::SellerCountry);
    }
    let identifier = vat_says(entries, bt::SELLER_VAT_IDENTIFIER);
    if let Says::One(country) = &identifier {
        return Detected::Country(country.clone(), FoundIn::SellerVatIdentifier);
    }
    // Nothing names a country: what keeps it from it is said, one thing at
    // a time, a country that is no code first, as mending it decides.
    match (representative, seller, identifier) {
        (_, Says::One(written), _) => Detected::NotACountry(written),
        (Says::Differs, _, _) => Detected::Differs(FoundIn::TaxRepresentativeVatIdentifier),
        (_, Says::Differs, _) => Detected::Differs(FoundIn::SellerCountry),
        (_, _, Says::Differs) => Detected::Differs(FoundIn::SellerVatIdentifier),
        _ => Detected::Nothing,
    }
}

/// Whether the tax law of a country is checked for a draft, and if it is
/// not, why: what is not checked is never passed over in silence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LawCheck {
    /// The law of this country is checked.
    Checked(&'static TaxLaw),
    /// The user chose to check none.
    Unchecked,
    /// Chosen automatically, and nothing names a country.
    NoCountry,
    /// Chosen automatically, and the country of the seller is no code of a
    /// country ([`Detected::NotACountry`]).
    NotACountry,
    /// Chosen automatically, and a term that names the country holds values
    /// that differ ([`Detected::Differs`]).
    Differs(FoundIn),
    /// The country chosen or found is one whose law the program does not
    /// hold.
    NotHeld(&'static str),
    /// Chosen automatically, nothing names a country now, and the law of
    /// the country found last is checked on: deleting the country does not
    /// switch the check off unseen.
    Kept(&'static TaxLaw),
}

/// Which tax law is checked for a draft, by the choice of the user and what
/// was found in the draft. A country whose law is not held cannot be chosen
/// through the interface ([`TaxLawChoice::country`]); chosen all the same, it
/// is named as found.
///
/// | Choice     | Detected            | Checked                       |
/// |------------|---------------------|-------------------------------|
/// | automatic  | `DE`                | the law of Germany            |
/// | automatic  | `AT`, `IE`          | none: its law is not held, named |
/// | automatic  | no code of a country | none: no code of a country   |
/// | automatic  | nothing             | none: no country              |
/// | automatic  | values that differ  | none: they differ, and where   |
/// | automatic  | nothing, `DE` found last | the law of Germany, kept |
/// | automatic  | nothing, `AT` found last | none: no country          |
/// | `DE`       | anything            | the law of Germany            |
/// | `AT`       | anything            | none: its law is not held, named |
/// | unchecked  | anything            | none: so chosen               |
#[must_use]
pub fn law_check(choice: TaxLawChoice, detected: &Detected, kept: Option<&str>) -> LawCheck {
    let country: &str = match choice {
        TaxLawChoice::Unchecked => return LawCheck::Unchecked,
        TaxLawChoice::Country(country) => country,
        TaxLawChoice::Automatic => match detected {
            Detected::Country(country, _) => country,
            Detected::NotACountry(_) => return LawCheck::NotACountry,
            Detected::Differs(found) => return LawCheck::Differs(*found),
            Detected::Nothing => {
                return kept
                    .and_then(tax_law_of)
                    .map_or(LawCheck::NoCountry, LawCheck::Kept);
            }
        },
    };
    tax_law_of(country).map_or_else(
        || country_code(country).map_or(LawCheck::NotACountry, LawCheck::NotHeld),
        LawCheck::Checked,
    )
}

/// The places holding a value at which the tax law would demand a value
/// once the values there are removed, each with the provisions that demand
/// it. The law is judged anew on the draft without them, as they may decide
/// which law holds (the seller's VAT identifier names a country) or whether a
/// relief does; only a place some law names as its subject is judged, as no
/// other can be demanded by one. A law demands nothing in a group, so a
/// place stays demanded whether its group goes with it or not.
///
/// | The place holding a value                          | Demanded once cleared        |
/// |----------------------------------------------------|------------------------------|
/// | the seller's city, seller in Germany               | yes, by its provision        |
/// | the seller's VAT identifier, seller in Germany     | yes                          |
/// | the same, the tax number given                     | no: it meets the provision   |
/// | the seller's VAT identifier, no country but its    | no: without it no country is |
/// | own prefix                                         | found, no law checked        |
/// | the same, its country found last (`kept`)          | yes: that law is checked on  |
/// | the seller's city, no law checked                  | no                           |
/// | the buyer reference, named by no law               | no                           |
#[must_use]
pub fn demanded_by_law_once_cleared(
    entries: &[Entry],
    added: &[&Slot],
    choice: TaxLawChoice,
    kept: Option<&str>,
) -> BTreeMap<Slot, Vec<&'static LegalDuty>> {
    let named: BTreeSet<u16> = TAX_LAWS
        .iter()
        .flat_map(|law| law.duties)
        .filter_map(|duty| match duty.subject {
            Subject::Term(term) => Some(term),
            Subject::Group(_) => None,
        })
        .collect();
    let given = given_places(entries);
    let empty: Vec<&Slot> = added
        .iter()
        .copied()
        .filter(|slot| !given.contains(slot))
        .collect();
    given
        .iter()
        .filter(|place| named.contains(&place.term))
        .cloned()
        .filter_map(|place| {
            let rest = without(entries, &place);
            legal_places(&rest, &empty, law_check(choice, &detected(&rest), kept))
                .into_iter()
                .find(|legal| legal.slot == place)
                .map(|legal| (place, legal.demands))
        })
        .collect()
}

/// The places at which the law checked demands a value and none is given,
/// in the order of the places.
///
/// | Draft                                              | Places                         |
/// |----------------------------------------------------|--------------------------------|
/// | no law checked                                     | none                           |
/// | Germany, nothing else                              | the seller's and the buyer's address line, post code and city, the seller's VAT identifier, the delivery date |
/// | Germany, a value at a demanded place               | not that place                 |
/// | Germany, an empty value at a demanded place        | that place still: an empty value gives nothing |
/// | Germany, the tax number given                      | not the VAT identifier: either meets the provision |
/// | Germany, the tax number set empty                  | the VAT identifier still       |
/// | Germany, a period of the invoice, or of any line   | not the delivery date          |
/// | Germany, a relief holds ([`holds`])                | not the places it frees        |
/// | Germany, the tax number added and still empty      | the tax number, in place of the VAT identifier: the user means to fill that |
/// | Germany, the start of a period added, still empty  | that, in place of the delivery date |
#[must_use]
pub fn legal_places(entries: &[Entry], added: &[&Slot], check: LawCheck) -> Vec<LegalPlace> {
    let (LawCheck::Checked(law) | LawCheck::Kept(law)) = check else {
        return Vec::new();
    };
    let mut places: BTreeMap<Slot, Vec<&'static LegalDuty>> = BTreeMap::new();
    for duty in law.duties {
        let relieved = duty.unless.iter().any(|relief| holds(*relief, entries));
        let Subject::Term(term) = duty.subject else {
            continue;
        };
        if relieved || met(duty, entries) {
            continue;
        }
        let place = added_for(duty, added).cloned().unwrap_or(Slot {
            term,
            within: Vec::new(),
        });
        places.entry(place).or_default().push(duty);
    }
    places
        .into_iter()
        .map(|(slot, demands)| LegalPlace { slot, demands })
        .collect()
}

/// The place the user added that would meet a provision, where there is one:
/// the subject, a term that may stand instead, or a place in a group that
/// may. It is the one to fill, as a rule of the profile marks it as well.
fn added_for<'a>(duty: &LegalDuty, added: &[&'a Slot]) -> Option<&'a Slot> {
    core::iter::once(&duty.subject)
        .chain(duty.or)
        .find_map(|subject| {
            added
                .iter()
                .copied()
                .find(|slot| stands_for(*subject, slot.term))
        })
}

/// Whether a value of a term is one of a subject: the term itself, or one in
/// the group.
fn stands_for(subject: Subject, term: u16) -> bool {
    match subject {
        Subject::Term(named) => named == term,
        Subject::Group(group) => term_by_number(term).is_some_and(|term| {
            group_chain(term.group)
                .iter()
                .any(|each| each.number == group)
        }),
    }
}

/// Whether an entry gives a value: one that is empty or only spaces gives
/// none. The conversion names such a value blank at its own place.
fn gives(entry: &Entry) -> bool {
    !entry.text.trim().is_empty()
}

/// Whether the draft gives what a provision demands: a value of its subject
/// or of one of the terms that may stand instead, or any value in one of the
/// groups that may.
fn met(duty: &LegalDuty, entries: &[Entry]) -> bool {
    let given: Vec<&Entry> = entries.iter().filter(|entry| gives(entry)).collect();
    core::iter::once(&duty.subject)
        .chain(duty.or)
        .any(|subject| given.iter().any(|entry| stands_for(*subject, entry.term)))
}

/// A code as the rules compare it: without the space around it, in
/// capitals.
fn code(entry: &Entry) -> String {
    entry.text.trim().to_uppercase()
}

/// Whether a relief holds for the draft. A case that the draft does not
/// tell is none: the detail is then demanded.
///
/// A small amount, by the total with VAT (BT-112), the currency (BT-5) and
/// the VAT categories anywhere in the draft:
///
/// | Total   | Currency | Categories       | Holds |
/// |---------|----------|------------------|-------|
/// | `250`, `250.00` | `EUR` | `S`         | yes   |
/// | `250.01`| `EUR`    | `S`              | no    |
/// | `-100`  | `EUR`    | `S`              | yes (a credit of a small amount) |
/// | `-1000` | `EUR`    | `S`              | no (the amount counts, not its sign) |
/// | `100`   | `CHF`    | `S`              | no (the limit is stated in euro) |
/// | `100`   | none     | `S`              | no    |
/// | none    | `EUR`    | `S`              | no    |
/// | `abc`   | `EUR`    | `S`              | no (no number) |
/// | `100`   | `EUR`    | `K` at a line    | no    |
/// | `100`   | `EUR`    | `AE` in the VAT breakdown | no |
/// | `100`   | ` eur `  | none             | yes   |
/// | `100`   | empty, then `EUR` | `S`     | yes (an empty value says nothing) |
/// | `100`   | `EUR` and `CHF` | `S`       | no (values that differ tell nothing) |
///
/// A small business, by the reason of an exemption (BT-120), in small
/// letters and without the white space after a section sign:
///
/// | Reason                                                    | Holds |
/// |-----------------------------------------------------------|-------|
/// | `Kein Ausweis von Umsatzsteuer, da Kleinunternehmer gemäß § 19 UStG` | yes |
/// | `gemäß §19 UStG`, `§ 19 Abs. 1 UStG`                      | yes   |
/// | `KLEINUNTERNEHMERREGELUNG`                                | yes   |
/// | `steuerfrei nach § 4 Nr. 19 UStG`                         | no    |
/// | `§ 190`, `§ 19a`                                          | no (another provision) |
/// | none                                                      | no    |
///
/// A payment before the supply, by the type of the invoice (BT-3):
///
/// | Type          | Holds |
/// |---------------|-------|
/// | `386`, ` 386 `| yes   |
/// | empty, then `386` | yes |
/// | `386` and `380` | no (values that differ tell nothing) |
/// | `380`, `381`, `384` | no |
/// | none          | no (the type is not told) |
///
/// A buyer outside the table of places, by the country of the buyer
/// (BT-55):
///
/// | Country       | Holds |
/// |---------------|-------|
/// | `IE`, `us`    | yes   |
/// | empty, then `IE` | yes (an empty value says nothing) |
/// | `IE` and `DE`, either order | no (values that differ tell nothing) |
/// | `DE`, `FR`    | no    |
/// | empty, spaces | no (no country is told) |
/// | `XX`, `Irland` | no (no code of a country: nothing says where the buyer sits) |
/// | none          | no (the country is not told) |
#[must_use]
pub fn holds(relief: Relief, entries: &[Entry]) -> bool {
    // The one value a term that occurs once gives ([`says`]): an empty one
    // is passed over, and values that differ tell nothing, so that the
    // relief does not hold and the detail is demanded.
    let one = |term: u16| match says(entries, term) {
        Says::One(written) => Some(written),
        Says::Nothing | Says::Differs => None,
    };
    match relief {
        Relief::SmallAmount => {
            let in_euro = one(bt::INVOICE_CURRENCY_CODE)
                .is_some_and(|currency| currency.to_uppercase() == SMALL_AMOUNT_CURRENCY);
            // The total compared as a number: `100` and `100.00` are one.
            let small = match says_by(entries, bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, amount_value) {
                Says::One(total) => amount_value(&total),
                Says::Nothing | Says::Differs => None,
            }
            .is_some_and(|total| total.abs() <= Decimal::from(SMALL_AMOUNT_LIMIT));
            let excluded = entries.iter().any(|entry| {
                CATEGORY_SCOPES.iter().any(|(_, term)| *term == entry.term)
                    && SMALL_AMOUNT_EXCLUDED_CATEGORIES.contains(&code(entry).as_str())
            });
            in_euro && small && !excluded
        }
        Relief::SmallBusiness => entries
            .iter()
            .filter(|entry| entry.term == bt::VAT_EXEMPTION_REASON_TEXT && gives(entry))
            .any(|reason| {
                let text = compared(&reason.text);
                SMALL_BUSINESS_PHRASES
                    .iter()
                    .any(|phrase| names(&text, phrase))
            }),
        Relief::PaidBeforeSupply => one(bt::INVOICE_TYPE_CODE)
            .is_some_and(|kind| kind.to_uppercase() == PREPAYMENT_INVOICE_TYPE),
        // Only a country the list of countries holds is one told: an empty
        // code or one that names no country says nothing of where the buyer
        // sits.
        Relief::BuyerOutsidePlaceTable => one(bt::BUYER_COUNTRY_CODE)
            .and_then(|country| country_code(&country))
            .is_some_and(|country| !PLACE_TABLE_COUNTRIES.contains(&country)),
    }
}

/// The sign a provision is cited with, as in `§ 19`.
const SECTION_SIGN: char = '§';

/// A reason as it is compared with the phrases of a small business: in
/// small letters, and without the white space between a section sign and
/// its number, so that `§ 19` and `§19` are the same. The white space
/// elsewhere stays: it ends the number of a provision.
fn compared(reason: &str) -> String {
    let mut compared = String::with_capacity(reason.len());
    let mut after_sign = false;
    for letter in reason.to_lowercase().chars() {
        if after_sign && letter.is_whitespace() {
            continue;
        }
        after_sign = letter == SECTION_SIGN;
        compared.push(letter);
    }
    compared
}

/// Whether `text`, as [`compared`] gives it, names `phrase`. A phrase that
/// ends in a digit is the number of a provision: a letter or digit directly
/// after it makes it another one, as the `0` of `§ 190` and the `a` of
/// `§ 19a` do.
fn names(text: &str, phrase: &str) -> bool {
    let numbered = phrase.ends_with(|c: char| c.is_ascii_digit());
    text.match_indices(phrase).any(|(at, found)| {
        let after = text[at + found.len()..].chars().next();
        !numbered || !after.is_some_and(char::is_alphanumeric)
    })
}

#[cfg(test)]
mod tests {
    use doc2einvoice_model::{EU_COUNTRY_CODES, Entry, Occurrence, Origin, amount_value, bg, bt};
    use doc2einvoice_validation::{Relief, Subject, TAX_LAWS, tax_law_of};

    use super::{
        Detected, FoundIn, LawCheck, LegalPlace, OFFERED, Says, TaxLawChoice, VAT_PREFIXES,
        country_code, detected, holds, law_check, legal_places, listed_countries, offered_places,
        says, says_by, seller_country, vat_countries, vat_says,
    };
    use crate::drafting::edit::Slot;

    fn value(term: u16, text: &str) -> Entry {
        Entry::new(term, text, Origin::User)
    }

    fn at_line(term: u16, text: &str, index: usize) -> Entry {
        value(term, text).in_occurrences(vec![Occurrence {
            group: bg::LINE,
            index,
        }])
    }

    /// The places the law of the country found demands of a draft.
    fn automatic(entries: &[Entry]) -> Vec<LegalPlace> {
        legal_places(
            entries,
            &[],
            law_check(TaxLawChoice::Automatic, &detected(entries), None),
        )
    }

    /// The terms the law demands of a draft.
    fn demanded(entries: &[Entry]) -> Vec<u16> {
        automatic(entries)
            .iter()
            .map(|place| place.slot.term)
            .collect()
    }

    fn german(mut entries: Vec<Entry>) -> Vec<Entry> {
        entries.push(value(bt::SELLER_COUNTRY_CODE, "DE"));
        entries
    }

    /// What German law demands of a draft that holds nothing but its
    /// country, in the order of the places.
    const ALL: [u16; 8] = [
        bt::SELLER_VAT_IDENTIFIER,
        bt::SELLER_ADDRESS_LINE_1,
        bt::SELLER_CITY,
        bt::SELLER_POST_CODE,
        bt::BUYER_ADDRESS_LINE_1,
        bt::BUYER_CITY,
        bt::BUYER_POST_CODE,
        bt::ACTUAL_DELIVERY_DATE,
    ];

    fn without(left_out: &[u16]) -> Vec<u16> {
        ALL.iter()
            .copied()
            .filter(|term| !left_out.contains(term))
            .collect()
    }

    #[test]
    fn the_places_of_the_law_follow_their_table() {
        assert!(demanded(&[]).is_empty());
        assert!(demanded(&[value(bt::SELLER_COUNTRY_CODE, "AT")]).is_empty());
        assert!(demanded(&[value(bt::SELLER_COUNTRY_CODE, "XX")]).is_empty());
        assert_eq!(demanded(&german(vec![])), ALL);
        assert_eq!(
            demanded(&german(vec![value(bt::SELLER_CITY, "Hof")])),
            without(&[bt::SELLER_CITY])
        );
        assert_eq!(
            demanded(&german(vec![value(
                bt::SELLER_TAX_REGISTRATION_IDENTIFIER,
                "201/113/40209"
            )])),
            without(&[bt::SELLER_VAT_IDENTIFIER])
        );
        assert_eq!(
            demanded(&german(vec![value(
                bt::INVOICING_PERIOD_START_DATE,
                "2026-01-01"
            )])),
            without(&[bt::ACTUAL_DELIVERY_DATE])
        );
        // A period at one of several lines meets the provision: the milder
        // reading.
        assert_eq!(
            demanded(&german(vec![
                at_line(bt::INVOICE_LINE_PERIOD_END_DATE, "2026-01-31", 1),
                at_line(bt::ITEM_NAME, "Strom", 0),
            ])),
            without(&[bt::ACTUAL_DELIVERY_DATE])
        );
    }

    #[test]
    fn every_place_names_its_provision_and_what_may_stand_instead() {
        let places = automatic(&german(vec![]));
        assert!(places.iter().all(|place| place.demands.len() == 1));
        let demand_of = |term: u16| {
            places
                .iter()
                .find(|place| place.slot.term == term)
                .and_then(|place| place.demands.first())
                .map(|demand| (demand.source, demand.or.to_vec()))
        };
        assert_eq!(
            demand_of(bt::SELLER_CITY),
            Some(("§ 14 Abs. 4 Satz 1 Nr. 1 UStG", vec![]))
        );
        assert_eq!(
            demand_of(bt::SELLER_VAT_IDENTIFIER),
            Some((
                "§ 14 Abs. 4 Satz 1 Nr. 2 UStG",
                vec![Subject::Term(bt::SELLER_TAX_REGISTRATION_IDENTIFIER)]
            ))
        );
        assert_eq!(
            demand_of(bt::ACTUAL_DELIVERY_DATE),
            Some((
                "§ 14 Abs. 4 Satz 1 Nr. 6 UStG",
                vec![
                    Subject::Group(bg::INVOICING_PERIOD),
                    Subject::Group(bg::LINE_PERIOD)
                ]
            ))
        );
    }

    #[test]
    fn an_empty_value_gives_nothing() {
        for blank in ["", "   "] {
            assert_eq!(
                demanded(&german(vec![value(bt::SELLER_CITY, blank)])),
                ALL,
                "{blank:?}"
            );
            assert_eq!(
                demanded(&german(vec![value(
                    bt::SELLER_TAX_REGISTRATION_IDENTIFIER,
                    blank
                )])),
                ALL,
                "{blank:?}"
            );
            assert_eq!(
                demanded(&german(vec![at_line(
                    bt::INVOICE_LINE_PERIOD_END_DATE,
                    blank,
                    0
                )])),
                ALL,
                "{blank:?}"
            );
        }
    }

    #[test]
    fn reliefs_free_the_places_their_table_names() {
        let small = german(vec![
            value(bt::INVOICE_CURRENCY_CODE, "EUR"),
            value(bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, "100"),
        ]);
        assert_eq!(
            demanded(&small),
            [
                bt::SELLER_ADDRESS_LINE_1,
                bt::SELLER_CITY,
                bt::SELLER_POST_CODE
            ]
        );
        let small_business = german(vec![value(
            bt::VAT_EXEMPTION_REASON_TEXT,
            "Kein Ausweis von Umsatzsteuer, da Kleinunternehmer gemäß § 19 UStG",
        )]);
        assert_eq!(
            demanded(&small_business),
            without(&[bt::ACTUAL_DELIVERY_DATE])
        );
        let prepaid = german(vec![value(bt::INVOICE_TYPE_CODE, "386")]);
        assert_eq!(demanded(&prepaid), without(&[bt::ACTUAL_DELIVERY_DATE]));
        // A credit note and a corrected invoice are asked for all of it.
        for kind in ["381", "384"] {
            let corrected = german(vec![value(bt::INVOICE_TYPE_CODE, kind)]);
            assert_eq!(demanded(&corrected), ALL, "{kind}");
        }
        let abroad = german(vec![value(bt::BUYER_COUNTRY_CODE, "IE")]);
        assert_eq!(demanded(&abroad), without(&[bt::BUYER_POST_CODE]));
    }

    /// The total, the currency, a VAT category at its term, and whether the
    /// relief holds.
    type SmallAmountRow = (
        Option<&'static str>,
        Option<&'static str>,
        Option<(u16, &'static str)>,
        bool,
    );

    #[test]
    fn a_small_amount_follows_its_table() {
        let rows: [SmallAmountRow; 12] = [
            (Some("250"), Some("EUR"), Some((151, "S")), true),
            (Some("250.00"), Some("EUR"), Some((151, "S")), true),
            (Some("250.01"), Some("EUR"), Some((151, "S")), false),
            (Some("-100"), Some("EUR"), Some((151, "S")), true),
            (Some("-1000"), Some("EUR"), Some((151, "S")), false),
            (Some("100"), Some("CHF"), Some((151, "S")), false),
            (Some("100"), None, Some((151, "S")), false),
            (None, Some("EUR"), Some((151, "S")), false),
            (Some("abc"), Some("EUR"), Some((151, "S")), false),
            (Some("100"), Some("EUR"), Some((151, "K")), false),
            (Some("100"), Some("EUR"), Some((118, "AE")), false),
            (Some("100"), Some(" eur "), None, true),
        ];
        for (total, currency, category, expected) in rows {
            let mut entries = Vec::new();
            entries.extend(total.map(|text| value(bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, text)));
            entries.extend(currency.map(|text| value(bt::INVOICE_CURRENCY_CODE, text)));
            entries.extend(category.map(|(term, text)| value(term, text)));
            assert_eq!(
                holds(Relief::SmallAmount, &entries),
                expected,
                "{total:?} {currency:?} {category:?}"
            );
        }
    }

    // The table of says_by, row by row, for each kind of term.
    #[test]
    fn values_are_compared_as_their_table_says() {
        let two =
            |term: u16, first: &str, second: &str| vec![value(term, first), value(term, second)];
        let one = |written: &str| Says::One(written.to_owned());
        let country = bt::SELLER_COUNTRY_CODE;
        assert_eq!(says(&[value(country, " de ")], country), one("de"));
        assert_eq!(says(&two(country, "DE", " de "), country), one("DE"));
        assert_eq!(says(&two(country, "DE", "AT"), country), Says::Differs);
        assert_eq!(says(&two(country, "XX", "DE"), country), Says::Differs);
        assert_eq!(says(&two(country, "  ", "DE"), country), one("DE"));
        assert_eq!(
            says(&[value(country, "Deutschland")], country),
            one("Deutschland")
        );
        assert_eq!(says(&[], country), Says::Nothing);
        let vat = bt::SELLER_VAT_IDENTIFIER;
        let by_vat = |first: &str, second: &str| vat_says(&two(vat, first, second), vat);
        assert_eq!(vat_says(&[value(vat, "DE123456789")], vat), one("DE"));
        let in_one = |written: &str| vat_says(&[value(vat, written)], vat);
        assert_eq!(in_one("DE123456789 DE987654321"), one("DE"));
        assert_eq!(in_one("DE123456789, ATU12345678"), Says::Differs);
        let rows = [
            ("DE123456789", "DE 123 456 789", one("DE")),
            ("DE123456789", "DE987654321", one("DE")),
            ("DE123456789", "VAT number: DE123456789", one("DE")),
            ("DE123456789", "12/345/67890", one("DE")),
            ("DE123456789", "ATU12345678", Says::Differs),
            ("123", "456", Says::Nothing),
            ("  ", "", Says::Nothing),
        ];
        for (first, second, said) in rows {
            assert_eq!(by_vat(first, second), said, "{first} and {second}");
        }
        assert_eq!(vat_says(&[], vat), Says::Nothing);
        let total = bt::INVOICE_TOTAL_AMOUNT_WITH_VAT;
        let by_amount =
            |first: &str, second: &str| says_by(&two(total, first, second), total, amount_value);
        let rows = [
            ("100", "100.00", one("100")),
            ("100", "100.0", one("100")),
            // A draft writes no space: a number beside none, as the conversion reads it.
            ("100", " 100.0 ", Says::Differs),
            ("100", "100.01", Says::Differs),
            ("100", "abc", Says::Differs),
            ("5000,00", "100", Says::Differs),
        ];
        for (first, second, said) in rows {
            assert_eq!(by_amount(first, second), said, "{first} and {second}");
        }
    }

    // One total written two ways, and two VAT identifiers of one country,
    // tell one value: the small amount holds, and the country is found.
    #[test]
    fn values_written_two_ways_tell_one() {
        let mut small = vec![
            value(bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, "100"),
            value(bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, "100.00"),
            value(bt::INVOICE_CURRENCY_CODE, "EUR"),
        ];
        assert!(holds(Relief::SmallAmount, &small));
        small.push(value(bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, "100.01"));
        assert!(!holds(Relief::SmallAmount, &small));
        for term in [
            bt::SELLER_VAT_IDENTIFIER,
            bt::SELLER_TAX_REPRESENTATIVE_VAT_IDENTIFIER,
        ] {
            let labelled = vec![
                value(term, "USt-IdNr. DE123456789"),
                value(term, "DE123456789"),
            ];
            assert!(
                matches!(detected(&labelled), Detected::Country(country, _) if country == "DE"),
                "BT-{term} labelled"
            );
            let entries = vec![value(term, "DE123456789"), value(term, "DE 987 654 321")];
            assert!(
                matches!(detected(&entries), Detected::Country(country, _) if country == "DE"),
                "BT-{term}"
            );
        }
    }

    // Values of a term that occurs once that differ tell nothing: the relief
    // does not hold, whichever comes first.
    #[test]
    fn values_that_differ_hold_no_relief() {
        let differing =
            |term: u16, first: &str, second: &str| vec![value(term, first), value(term, second)];
        let mut small = differing(bt::INVOICE_CURRENCY_CODE, "EUR", "CHF");
        small.push(value(bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, "100"));
        assert!(!holds(Relief::SmallAmount, &small));
        assert!(!holds(
            Relief::PaidBeforeSupply,
            &differing(bt::INVOICE_TYPE_CODE, "386", "380")
        ));
        for (first, second) in [("IE", "DE"), ("DE", "IE")] {
            assert!(!holds(
                Relief::BuyerOutsidePlaceTable,
                &differing(bt::BUYER_COUNTRY_CODE, first, second)
            ));
        }
        assert!(holds(
            Relief::BuyerOutsidePlaceTable,
            &differing(bt::BUYER_COUNTRY_CODE, "IE", " ie ")
        ));
    }

    // An empty value read first and a value typed after it: the empty one
    // says nothing, and the typed one counts.
    #[test]
    fn an_empty_value_is_passed_over_by_every_relief() {
        let with_empty_first = |term: u16, text: &str| vec![value(term, "  "), value(term, text)];
        let mut small = with_empty_first(bt::INVOICE_CURRENCY_CODE, "EUR");
        small.push(value(bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, "100"));
        assert!(holds(Relief::SmallAmount, &small));
        let mut total_after_empty = with_empty_first(bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, "100");
        total_after_empty.push(value(bt::INVOICE_CURRENCY_CODE, "EUR"));
        assert!(holds(Relief::SmallAmount, &total_after_empty));
        assert!(holds(
            Relief::PaidBeforeSupply,
            &with_empty_first(bt::INVOICE_TYPE_CODE, "386")
        ));
        assert!(holds(
            Relief::BuyerOutsidePlaceTable,
            &with_empty_first(bt::BUYER_COUNTRY_CODE, "IE")
        ));
    }

    #[test]
    fn a_small_business_follows_its_table() {
        let rows = [
            (
                Some("Kein Ausweis von Umsatzsteuer, da Kleinunternehmer gemäß § 19 UStG"),
                true,
            ),
            (Some("gemäß §19 UStG"), true),
            (Some("§\u{a0}19 Abs. 1 UStG"), true),
            (Some("KLEINUNTERNEHMERREGELUNG"), true),
            (Some("steuerfrei nach § 4 Nr. 19 UStG"), false),
            (Some("§ 190"), false),
            (Some("§ 19a"), false),
            (None, false),
        ];
        for (reason, expected) in rows {
            let entries: Vec<Entry> = reason
                .map(|text| value(bt::VAT_EXEMPTION_REASON_TEXT, text))
                .into_iter()
                .collect();
            assert_eq!(
                holds(Relief::SmallBusiness, &entries),
                expected,
                "{reason:?}"
            );
        }
    }

    #[test]
    fn the_type_and_the_buyers_country_follow_their_tables() {
        let one = |term: u16, text: Option<&str>| -> Vec<Entry> {
            text.map(|text| value(term, text)).into_iter().collect()
        };
        let types = [
            (Some("386"), true),
            (Some(" 386 "), true),
            (Some("380"), false),
            (Some("381"), false),
            (Some("384"), false),
            (None, false),
        ];
        for (kind, expected) in types {
            assert_eq!(
                holds(Relief::PaidBeforeSupply, &one(bt::INVOICE_TYPE_CODE, kind)),
                expected,
                "{kind:?}"
            );
        }
        let countries = [
            (Some("IE"), true),
            (Some("us"), true),
            (Some("DE"), false),
            (Some("FR"), false),
            (Some(""), false),
            (Some("  "), false),
            (Some("XX"), false),
            (Some("Irland"), false),
            (None, false),
        ];
        for (country, expected) in countries {
            assert_eq!(
                holds(
                    Relief::BuyerOutsidePlaceTable,
                    &one(bt::BUYER_COUNTRY_CODE, country)
                ),
                expected,
                "{country:?}"
            );
        }
    }

    // The table of vat_countries, row by row.
    #[test]
    fn the_vat_prefixes_name_every_member_state_and_northern_ireland() {
        let mut named: Vec<&str> = VAT_PREFIXES
            .iter()
            .map(|(_, country, _)| *country)
            .collect();
        named.sort_unstable();
        let mut expected: Vec<&str> = EU_COUNTRY_CODES.iter().copied().chain(["XI"]).collect();
        expected.sort_unstable();
        assert_eq!(named, expected);
    }

    #[test]
    fn the_vat_identifiers_of_a_value_follow_their_table() {
        let rows: [(&str, &[&str]); 72] = [
            ("DE123456789", &["DE"]),
            ("de123456789", &["DE"]),
            ("DE 123 456 789", &["DE"]),
            ("BE 0123 456 789", &["BE"]),
            ("BE 0123.456.789", &["BE"]),
            ("DE-123456789", &["DE"]),
            ("ATU12345678", &["AT"]),
            ("FRXX999999999", &["FR"]),
            ("FR 12 345678901", &["FR"]),
            ("NL123456789B01", &["NL"]),
            ("NL12345678+*01", &["NL"]),
            ("ESA1234567B", &["ES"]),
            ("ES12345678Z", &["ES"]),
            ("CY12345678L", &["CY"]),
            ("IE1S23456A", &["IE"]),
            ("IE1234567WA", &["IE"]),
            ("EL123456789", &["GR"]),
            ("XI123456789", &["XI"]),
            ("XI123456789012", &["XI"]),
            ("XIGD999", &["XI"]),
            ("RO12", &["RO"]),
            ("RO1234567890", &["RO"]),
            ("USt-IdNr. DE123456789", &["DE"]),
            ("VAT number: DE 123 456 789", &["DE"]),
            ("UID ATU12345678", &["AT"]),
            ("N° de TVA FRXX999999999", &["FR"]),
            ("DE:123456789", &["DE"]),
            ("DE123456789 GmbH", &["DE"]),
            ("DE123456789, 2024", &["DE"]),
            ("DE123456789, ATU12345678", &["DE", "AT"]),
            ("DE123456789 / ATU12345678", &["DE", "AT"]),
            ("DE123456789 DE 987 654 321", &["DE", "DE"]),
            ("Seller VAT 12345", &[]),
            ("Firma 12345", &[]),
            ("ESt-Nr. 123456", &[]),
            ("BE68 5390 0754 7034", &[]),
            ("PL61 1090 1014 0000 0712 1981 2874", &[]),
            ("CZ65 0800 0000 1920 0014 5399", &[]),
            ("DE123456789 2024", &[]),
            ("USt-IdNr. 123456789", &[]),
            ("USt-IdNr.DE123456789", &[]),
            ("DE/123456789", &[]),
            ("ATU1", &[]),
            ("AT12", &[]),
            ("DE12345678", &[]),
            ("DE1234567890", &[]),
            ("AT123456789", &[]),
            ("BE2123456789", &[]),
            ("ES123456789", &[]),
            ("CY123456789", &[]),
            ("DE", &[]),
            ("D", &[]),
            ("", &[]),
            ("DEABCDEFGHI", &[]),
            ("NLABCDEFGHIJKL", &[]),
            ("NL+*ABCDEFGHIJ", &[]),
            ("123456789", &[]),
            ("QQ123456789", &[]),
            ("US12345678", &[]),
            ("CHE123456789", &[]),
            ("GR123456789", &[]),
            // Every structure of the table of prefixes at its length.
            ("BG123456789", &["BG"]),
            ("BG1234567890", &["BG"]),
            ("CZ12345678", &["CZ"]),
            ("CZ1234567890", &["CZ"]),
            ("DK12 34 56 78", &["DK"]),
            ("HR12345678901", &["HR"]),
            ("LT123456789012", &["LT"]),
            ("PL1234567890", &["PL"]),
            ("SE123456789012", &["SE"]),
            ("SK1234567890", &["SK"]),
            ("XIHA999", &["XI"]),
        ];
        for (text, countries) in rows {
            assert_eq!(vat_countries(text), countries, "{text}");
        }
    }

    #[test]
    fn the_country_detected_follows_its_table() {
        let of = |seller: Option<&str>, vat: Option<&str>, representative: Option<&str>| {
            let entries: Vec<Entry> = [
                (bt::SELLER_COUNTRY_CODE, seller),
                (bt::SELLER_VAT_IDENTIFIER, vat),
                (bt::SELLER_TAX_REPRESENTATIVE_VAT_IDENTIFIER, representative),
            ]
            .into_iter()
            .filter_map(|(term, text)| text.map(|text| value(term, text)))
            .collect();
            detected(&entries)
        };
        let found = |country: &str, found: FoundIn| Detected::Country(country.to_owned(), found);
        let seller = FoundIn::SellerCountry;
        let vat = FoundIn::SellerVatIdentifier;
        let representative = FoundIn::TaxRepresentativeVatIdentifier;
        assert_eq!(of(Some("DE"), Some("ATU1"), None), found("DE", seller));
        assert_eq!(of(Some(" de "), None, None), found("DE", seller));
        assert_eq!(
            of(Some("CH"), None, Some("DE123456789")),
            found("DE", representative)
        );
        assert_eq!(of(Some("CH"), None, Some("123456789")), found("CH", seller));
        assert_eq!(
            of(Some("IE"), Some("DE123456789"), None),
            found("IE", seller)
        );
        assert_eq!(of(None, Some("DE123456789"), Some("AT1")), found("DE", vat));
        assert_eq!(of(Some(" "), Some("DE123456789"), None), found("DE", vat));
        assert_eq!(of(None, Some("EL123456789"), None), found("GR", vat));
        assert_eq!(of(None, Some("XI123456789"), None), found("XI", vat));
        assert_eq!(
            of(None, Some("123456789"), Some("ATU12345678")),
            found("AT", representative)
        );
        assert_eq!(
            of(None, Some("D"), Some("ATU12345678")),
            found("AT", representative)
        );
        assert_eq!(of(Some("XX"), Some("DE123456789"), None), found("DE", vat));
        assert_eq!(
            of(Some("XX"), None, None),
            Detected::NotACountry("XX".to_owned())
        );
        assert_eq!(
            of(Some("Deutschland"), Some("QQ1"), None),
            Detected::NotACountry("Deutschland".to_owned())
        );
        assert_eq!(
            of(Some(" xx "), None, None),
            Detected::NotACountry("xx".to_owned())
        );
        assert_eq!(of(None, None, None), Detected::Nothing);
    }

    #[test]
    fn the_law_checked_follows_its_table() -> Result<(), &'static str> {
        let germany = tax_law_of("DE").ok_or("the law of Germany is held")?;
        let country = |code: &str| Detected::Country(code.to_owned(), FoundIn::SellerCountry);
        let rows = [
            (
                TaxLawChoice::Automatic,
                country("DE"),
                LawCheck::Checked(germany),
            ),
            (
                TaxLawChoice::Automatic,
                country("AT"),
                LawCheck::NotHeld("AT"),
            ),
            (
                TaxLawChoice::Automatic,
                country("IE"),
                LawCheck::NotHeld("IE"),
            ),
            (
                TaxLawChoice::Automatic,
                Detected::NotACountry("XX".to_owned()),
                LawCheck::NotACountry,
            ),
            (
                TaxLawChoice::Automatic,
                Detected::Nothing,
                LawCheck::NoCountry,
            ),
            (
                TaxLawChoice::Country("DE"),
                country("AT"),
                LawCheck::Checked(germany),
            ),
            (
                TaxLawChoice::Country("DE"),
                Detected::Nothing,
                LawCheck::Checked(germany),
            ),
            (
                TaxLawChoice::Country("AT"),
                country("DE"),
                LawCheck::NotHeld("AT"),
            ),
            (TaxLawChoice::Unchecked, country("DE"), LawCheck::Unchecked),
        ];
        for (choice, detected, expected) in rows {
            assert_eq!(
                law_check(choice, &detected, None),
                expected,
                "{choice:?}, {detected:?}"
            );
        }
        Ok(())
    }

    #[test]
    fn only_a_country_whose_law_is_held_can_be_chosen() {
        assert_eq!(
            TaxLawChoice::country("DE"),
            Some(TaxLawChoice::Country("DE"))
        );
        assert_eq!(
            TaxLawChoice::country(" de "),
            Some(TaxLawChoice::Country("DE"))
        );
        assert_eq!(TaxLawChoice::country("AT"), None);
        assert_eq!(TaxLawChoice::country("XX"), None);
        assert_eq!(TaxLawChoice::country(""), None);
        assert_eq!(
            listed_countries(),
            vec![("AT", false), ("CH", false), ("DE", true), ("FR", false)]
        );
    }

    /// The place the user added is the one to fill, where it would meet the
    /// provision; another one changes nothing.
    #[test]
    fn a_place_added_takes_the_place_of_the_one_the_law_names() {
        let draft = german(vec![]);
        let check = law_check(TaxLawChoice::Automatic, &detected(&draft), None);
        let places = |added: &[&Slot]| -> Vec<u16> {
            legal_places(&draft, added, check)
                .iter()
                .map(|place| place.slot.term)
                .collect()
        };
        let slot = |term: u16| Slot {
            term,
            within: Vec::new(),
        };
        let plain = places(&[]);
        for (added, instead) in [
            (
                bt::SELLER_TAX_REGISTRATION_IDENTIFIER,
                bt::SELLER_VAT_IDENTIFIER,
            ),
            (bt::INVOICING_PERIOD_START_DATE, bt::ACTUAL_DELIVERY_DATE),
        ] {
            assert!(plain.contains(&instead));
            let now = places(&[&slot(added)]);
            assert!(now.contains(&added) && !now.contains(&instead), "{added}");
            assert_eq!(now.len(), plain.len());
        }
        assert_eq!(places(&[&slot(bt::BUYER_REFERENCE)]), plain);
    }

    #[test]
    fn a_law_chosen_or_switched_off_decides_the_places() {
        let austrian = vec![value(bt::SELLER_COUNTRY_CODE, "AT")];
        let found = detected(&austrian);
        assert!(
            legal_places(
                &austrian,
                &[],
                law_check(TaxLawChoice::Automatic, &found, None)
            )
            .is_empty()
        );
        assert!(
            !legal_places(
                &austrian,
                &[],
                law_check(TaxLawChoice::Country("DE"), &found, None)
            )
            .is_empty()
        );
        let german = german(vec![]);
        assert!(
            legal_places(
                &german,
                &[],
                law_check(TaxLawChoice::Unchecked, &detected(&german), None)
            )
            .is_empty()
        );
    }

    #[test]
    fn the_country_of_the_seller_is_a_code_of_a_country() {
        let of = |text: &str| seller_country(&[value(bt::SELLER_COUNTRY_CODE, text)]);
        assert_eq!(of("DE"), Some("DE"));
        assert_eq!(of(" de "), Some("DE"));
        assert_eq!(of("XX"), None);
        assert_eq!(of("Deutschland"), None);
        assert_eq!(of("  "), None);
        assert_eq!(seller_country(&[]), None);
        let both = |first: &str, second: &str| {
            vec![
                value(bt::SELLER_COUNTRY_CODE, first),
                value(bt::SELLER_COUNTRY_CODE, second),
            ]
        };
        assert_eq!(seller_country(&both("DE", " de ")), Some("DE"));
        assert_eq!(seller_country(&both("  ", "DE")), Some("DE"));
        assert_eq!(seller_country(&both("DE", "AT")), None);
        assert_eq!(seller_country(&both("XX", "DE")), None);
        let mut with_vat = both("DE", "AT");
        with_vat.push(value(bt::SELLER_VAT_IDENTIFIER, "DE123456789"));
        assert_eq!(
            detected(&with_vat),
            Detected::Country("DE".to_owned(), FoundIn::SellerVatIdentifier)
        );
        let seller = FoundIn::SellerCountry;
        assert_eq!(detected(&both("XX", "DE")), Detected::Differs(seller));
        assert_eq!(
            law_check(TaxLawChoice::Automatic, &Detected::Differs(seller), None),
            LawCheck::Differs(seller)
        );
        let vats = |term: u16| vec![value(term, "DE123456789"), value(term, "ATU12345678")];
        assert_eq!(
            detected(&vats(bt::SELLER_VAT_IDENTIFIER)),
            Detected::Differs(FoundIn::SellerVatIdentifier)
        );
        let mut representatives = vats(bt::SELLER_TAX_REPRESENTATIVE_VAT_IDENTIFIER);
        assert_eq!(
            detected(&representatives),
            Detected::Differs(FoundIn::TaxRepresentativeVatIdentifier)
        );
        // Where identifiers differ, a country of the seller that is no code
        // is named first: mended, it decides.
        let not_a_code = || Detected::NotACountry("Deutschland".to_owned());
        let mut sellers = vats(bt::SELLER_VAT_IDENTIFIER);
        sellers.push(value(bt::SELLER_COUNTRY_CODE, "Deutschland"));
        assert_eq!(detected(&sellers), not_a_code());
        let mut named = representatives.clone();
        named.push(value(bt::SELLER_COUNTRY_CODE, "Deutschland"));
        assert_eq!(detected(&named), not_a_code());
        // Where the representative's differ, a clear country of the seller
        // decides.
        representatives.push(value(bt::SELLER_COUNTRY_CODE, "DE"));
        assert_eq!(
            detected(&representatives),
            Detected::Country("DE".to_owned(), FoundIn::SellerCountry)
        );
        assert_eq!(country_code(" de "), Some("DE"));
        assert_eq!(country_code("Deutschland"), None);
    }

    /// Checked automatically, a draft that names no country now is checked
    /// by the law of the country found last, where the program holds it.
    #[test]
    fn the_law_found_last_is_kept_while_no_country_is_named() -> Result<(), &'static str> {
        let germany = tax_law_of("DE").ok_or("the law of Germany is held")?;
        assert_eq!(
            law_check(TaxLawChoice::Automatic, &Detected::Nothing, Some("DE")),
            LawCheck::Kept(germany)
        );
        assert_eq!(
            law_check(TaxLawChoice::Automatic, &Detected::Nothing, Some("AT")),
            LawCheck::NoCountry
        );
        assert_eq!(
            law_check(TaxLawChoice::Unchecked, &Detected::Nothing, Some("DE")),
            LawCheck::Unchecked
        );
        assert!(!legal_places(&[], &[], LawCheck::Kept(germany)).is_empty());
        Ok(())
    }

    #[test]
    fn every_tax_law_held_can_be_chosen() {
        let listed = listed_countries();
        for law in TAX_LAWS {
            assert!(
                listed.contains(&(law.country, true)),
                "the law of {} is not offered",
                law.country
            );
        }
    }

    #[test]
    fn the_places_of_an_address_are_offered_at_the_invoice() {
        let places = offered_places();
        assert_eq!(places.len(), OFFERED.len());
        assert!(places.iter().all(|place| place.within.is_empty()));
    }
}
