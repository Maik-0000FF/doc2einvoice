// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The places at which the tax law of the seller's country demands a value
//! the draft lacks, after the table of that law
//! ([`doc2einvoice_validation::TAX_LAWS`]), and the places of an address
//! the form offers whatever demands them.
//!
//! These places stand beside those the rules of the profile demand
//! ([`super::demands`]): a rule of the profile says whether an invoice
//! conforms to the standard, the law whether it is complete as an invoice.
//! Which law holds is told by the country of the seller (BT-40); a draft
//! that names none, or one whose law the program does not know, is asked for
//! nothing here.

use std::collections::BTreeMap;
use std::str::FromStr;

use doc2einvoice_model::{
    COUNTRY_CODES, Entry, PLACE_TABLE_COUNTRIES, bt, group_chain, term_by_number,
};
use doc2einvoice_validation::{
    CATEGORY_SCOPES, LegalDuty, PREPAYMENT_INVOICE_TYPE, Relief, SMALL_AMOUNT_CURRENCY,
    SMALL_AMOUNT_EXCLUDED_CATEGORIES, SMALL_AMOUNT_LIMIT, SMALL_BUSINESS_PHRASES, Subject,
    tax_law_of,
};
use rust_decimal::Decimal;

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

/// The places at which the law of the seller's country demands a value and
/// none is given, in the order of the places.
///
/// | Draft                                              | Places                         |
/// |----------------------------------------------------|--------------------------------|
/// | no country of the seller                           | none: no law is known to hold  |
/// | a country whose law the program does not know      | none                           |
/// | `DE`, nothing else                                 | the seller's and the buyer's address line, post code and city, the seller's VAT identifier, the delivery date |
/// | `DE`, a value at a demanded place                  | not that place                 |
/// | `DE`, an empty value at a demanded place           | that place still: an empty value gives nothing |
/// | `DE`, the tax number given                         | not the VAT identifier: either meets the provision |
/// | `DE`, the tax number set empty                     | the VAT identifier still       |
/// | `DE`, a period of the invoice, or of any line      | not the delivery date          |
/// | `DE`, a relief holds ([`holds`])                   | not the places it frees        |
#[must_use]
pub fn legal_places(entries: &[Entry]) -> Vec<LegalPlace> {
    let law = entries
        .iter()
        .find(|entry| entry.term == bt::SELLER_COUNTRY_CODE)
        .and_then(|country| tax_law_of(&country.text));
    let Some(law) = law else {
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
        places
            .entry(Slot {
                term,
                within: Vec::new(),
            })
            .or_default()
            .push(duty);
    }
    places
        .into_iter()
        .map(|(slot, demands)| LegalPlace { slot, demands })
        .collect()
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
        .any(|subject| match *subject {
            Subject::Term(term) => given.iter().any(|entry| entry.term == term),
            Subject::Group(group) => given.iter().any(|entry| {
                term_by_number(entry.term).is_some_and(|term| {
                    group_chain(term.group)
                        .iter()
                        .any(|each| each.number == group)
                })
            }),
        })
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
/// | `380`, `381`, `384` | no |
/// | none          | no (the type is not told) |
///
/// A buyer outside the table of places, by the country of the buyer
/// (BT-55):
///
/// | Country       | Holds |
/// |---------------|-------|
/// | `IE`, `us`    | yes   |
/// | `DE`, `FR`    | no    |
/// | empty, spaces | no (no country is told) |
/// | `XX`, `Irland` | no (no code of a country: nothing says where the buyer sits) |
/// | none          | no (the country is not told) |
#[must_use]
pub fn holds(relief: Relief, entries: &[Entry]) -> bool {
    let values = |term: u16| entries.iter().filter(move |entry| entry.term == term);
    match relief {
        Relief::SmallAmount => {
            let in_euro = values(bt::INVOICE_CURRENCY_CODE)
                .next()
                .is_some_and(|currency| code(currency) == SMALL_AMOUNT_CURRENCY);
            let small = values(bt::INVOICE_TOTAL_AMOUNT_WITH_VAT)
                .next()
                .and_then(|total| Decimal::from_str(total.text.trim()).ok())
                .is_some_and(|total| total.abs() <= Decimal::from(SMALL_AMOUNT_LIMIT));
            let excluded = entries.iter().any(|entry| {
                CATEGORY_SCOPES.iter().any(|(_, term)| *term == entry.term)
                    && SMALL_AMOUNT_EXCLUDED_CATEGORIES.contains(&code(entry).as_str())
            });
            in_euro && small && !excluded
        }
        Relief::SmallBusiness => values(bt::VAT_EXEMPTION_REASON_TEXT).any(|reason| {
            let text = compared(&reason.text);
            SMALL_BUSINESS_PHRASES
                .iter()
                .any(|phrase| names(&text, phrase))
        }),
        Relief::PaidBeforeSupply => values(bt::INVOICE_TYPE_CODE)
            .next()
            .is_some_and(|kind| code(kind) == PREPAYMENT_INVOICE_TYPE),
        // Only a country the list of countries holds is one told: an empty
        // code or one that names no country says nothing of where the buyer
        // sits.
        Relief::BuyerOutsidePlaceTable => {
            values(bt::BUYER_COUNTRY_CODE)
                .next()
                .is_some_and(|country| {
                    let country = code(country);
                    COUNTRY_CODES.contains(&country.as_str())
                        && !PLACE_TABLE_COUNTRIES.contains(&country.as_str())
                })
        }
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
    use doc2einvoice_model::{Entry, Occurrence, Origin, bg, bt};
    use doc2einvoice_validation::{Relief, Subject};

    use super::{OFFERED, holds, legal_places, offered_places};

    fn value(term: u16, text: &str) -> Entry {
        Entry::new(term, text, Origin::User)
    }

    fn at_line(term: u16, text: &str, index: usize) -> Entry {
        value(term, text).in_occurrences(vec![Occurrence {
            group: bg::LINE,
            index,
        }])
    }

    /// The terms the law demands of a draft.
    fn demanded(entries: &[Entry]) -> Vec<u16> {
        legal_places(entries)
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
        let places = legal_places(&german(vec![]));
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

    #[test]
    fn the_places_of_an_address_are_offered_at_the_invoice() {
        let places = offered_places();
        assert_eq!(places.len(), OFFERED.len());
        assert!(places.iter().all(|place| place.within.is_empty()));
    }
}
