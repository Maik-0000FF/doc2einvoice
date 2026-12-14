// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the tax law of a country demands of an invoice beyond the rules of
//! the profiles, detail by detail, each with the provision that demands it.
//!
//! An invoice can pass every rule of its profile and still lack a detail tax
//! law demands: of the address of the seller, EN 16931 checks the country
//! code alone. The rules of the profiles stay in [`crate::DUTIES`]; this
//! table holds only what they leave out, so that no detail is demanded twice
//! by two tables.
//!
//! The details are written from the wording of the law, never from memory.
//! What the law demands and an invoice cannot show is left out and named
//! here, not guessed at: that a number is consecutive, that a description is
//! the customary one, the notes of special schemes, and every time limit.
//!
//! A relief names a case in which the law asks less of a whole invoice.
//! Whether a draft is such a case is told where the draft is read, as the
//! conditions of the rules are; only the cases and their provisions stand
//! here.

use doc2einvoice_model::{bg, bt};

use crate::duties::Subject;

/// A case in which the law asks less of an invoice. A relief holds for the
/// invoice as a whole, and only where its case is told by the invoice: a
/// case that cannot be told is none, and the detail is demanded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Relief {
    /// The total of the invoice is small ([`SMALL_AMOUNT_LIMIT`]).
    SmallAmount,
    /// The seller is exempt as a small business.
    SmallBusiness,
    /// The invoice is for a payment received before the supply.
    PaidBeforeSupply,
    /// The buyer sits in a country whose places the program does not know:
    /// not every country has postal codes.
    BuyerOutsidePlaceTable,
}

/// One detail the tax law of a country demands of every invoice that no
/// relief frees from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegalDuty {
    /// The provision that demands it, as it is cited.
    pub source: &'static str,
    /// What it demands.
    pub subject: Subject,
    /// What may stand instead: the provision is met by the subject or by any
    /// of these. A group among them meets it as soon as a value stands in it
    /// anywhere, as a period at one of several lines does: the milder
    /// reading, which demands nothing wrongly.
    pub or: &'static [Subject],
    /// The reliefs under any of which it is not demanded.
    pub unless: &'static [Relief],
}

/// The details the tax law of one country demands, beyond the rules of the
/// profiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TaxLaw {
    /// The country, as the code of the seller's country (BT-40) names it.
    pub country: &'static str,
    /// Its details.
    pub duties: &'static [LegalDuty],
}

/// The total up to which an invoice is one of a small amount, in
/// [`SMALL_AMOUNT_CURRENCY`], whatever its sign.
pub const SMALL_AMOUNT_LIMIT: u32 = 250;

/// The currency the limit of a small amount is stated in. An invoice in
/// another currency is none of a small amount: without a rate nothing says
/// whether its total lies below the limit.
pub const SMALL_AMOUNT_CURRENCY: &str = "EUR";

/// The VAT categories whose invoices are never ones of a small amount:
/// supplies within the Union and those the buyer owes the tax of.
pub const SMALL_AMOUNT_EXCLUDED_CATEGORIES: [&str; 2] = ["K", "AE"];

/// What the reason of an exemption says where the seller is a small
/// business, compared in small letters and without the white space between
/// a section sign and its number: the provision, or the word for it.
pub const SMALL_BUSINESS_PHRASES: [&str; 2] = ["§19", "kleinunternehmer"];

/// The type of an invoice for a payment received before the supply.
pub const PREPAYMENT_INVOICE_TYPE: &str = "386";

impl Relief {
    /// The provision the relief stands in, as it is cited.
    #[must_use]
    pub const fn source(self) -> &'static str {
        match self {
            Self::SmallAmount => SMALL_AMOUNTS,
            Self::SmallBusiness => SMALL_BUSINESSES,
            Self::PaidBeforeSupply => PAYMENT_BEFORE_SUPPLY,
            Self::BuyerOutsidePlaceTable => NAME_AND_ADDRESS,
        }
    }
}

/// The provisions of German VAT law cited here.
const NAME_AND_ADDRESS: &str = "§ 14 Abs. 4 Satz 1 Nr. 1 UStG";
const TAX_NUMBER: &str = "§ 14 Abs. 4 Satz 1 Nr. 2 UStG";
const TIME_OF_SUPPLY: &str = "§ 14 Abs. 4 Satz 1 Nr. 6 UStG";
const PAYMENT_BEFORE_SUPPLY: &str = "§ 14 Abs. 5 UStG";
const SMALL_AMOUNTS: &str = "§ 33 UStDV";
const SMALL_BUSINESSES: &str = "§ 34a UStDV";

const fn detail(source: &'static str, term: u16, unless: &'static [Relief]) -> LegalDuty {
    LegalDuty {
        source,
        subject: Subject::Term(term),
        or: &[],
        unless,
    }
}

/// What German VAT law demands beyond the rules of the profiles.
///
/// | Provision | Detail | Demanded here | Not demanded |
/// |---|---|---|---|
/// | § 14 (4) no. 1 | name and address of the seller | address line, post code, city | name and country code: the rules of every profile demand them |
/// | § 14 (4) no. 1 | name and address of the buyer | address line, post code, city | the same; all three under a small amount, the post code where the buyer's country is none the table of places holds |
/// | § 14 (4) no. 2 | tax number or VAT identifier | one of the two | under a small amount |
/// | § 14 (4) no. 6 | time of the supply | the delivery date, or a period of the invoice or of a line | under a small amount, for a small business, for a payment before the supply |
/// | § 14 (4) no. 3, 4, 5, 7, 8 | date, number, quantity and kind, amounts by rate, rate and tax | nothing: the rules of every profile demand them |
/// | § 14 (4) no. 9, 10; § 14a (4), (6), (7) | notes of special cases | nothing: the invoice does not say that the case is given |
///
/// A credit note and a corrected invoice are asked for all of it, as any
/// invoice: that is decided, though the law lets a correction state the
/// missing details alone.
const GERMANY: TaxLaw = TaxLaw {
    country: "DE",
    duties: &[
        detail(NAME_AND_ADDRESS, bt::SELLER_ADDRESS_LINE_1, &[]),
        detail(NAME_AND_ADDRESS, bt::SELLER_POST_CODE, &[]),
        detail(NAME_AND_ADDRESS, bt::SELLER_CITY, &[]),
        detail(
            NAME_AND_ADDRESS,
            bt::BUYER_ADDRESS_LINE_1,
            &[Relief::SmallAmount],
        ),
        detail(
            NAME_AND_ADDRESS,
            bt::BUYER_POST_CODE,
            &[Relief::SmallAmount, Relief::BuyerOutsidePlaceTable],
        ),
        detail(NAME_AND_ADDRESS, bt::BUYER_CITY, &[Relief::SmallAmount]),
        LegalDuty {
            source: TAX_NUMBER,
            subject: Subject::Term(bt::SELLER_VAT_IDENTIFIER),
            or: &[Subject::Term(bt::SELLER_TAX_REGISTRATION_IDENTIFIER)],
            unless: &[Relief::SmallAmount],
        },
        LegalDuty {
            source: TIME_OF_SUPPLY,
            subject: Subject::Term(bt::ACTUAL_DELIVERY_DATE),
            or: &[
                Subject::Group(bg::INVOICING_PERIOD),
                Subject::Group(bg::LINE_PERIOD),
            ],
            unless: &[
                Relief::SmallAmount,
                Relief::SmallBusiness,
                Relief::PaidBeforeSupply,
            ],
        },
    ],
};

/// The tax laws the program knows, one for each country it checks.
pub static TAX_LAWS: &[TaxLaw] = &[GERMANY];

/// The tax law of the country `code` names, if the program knows it. The
/// code is compared as the rules compare codes: without the space around it,
/// in capitals.
///
/// | Code           | Law      |
/// |----------------|----------|
/// | `DE`           | Germany  |
/// | ` de `         | Germany  |
/// | `AT`, `FR`     | none yet |
/// | `XX`, empty    | none     |
#[must_use]
pub fn tax_law_of(code: &str) -> Option<&'static TaxLaw> {
    let code = code.trim().to_uppercase();
    TAX_LAWS.iter().find(|law| law.country == code)
}

#[cfg(test)]
mod tests {
    use doc2einvoice_model::{
        COUNTRY_CODES, PLACE_TABLE_COUNTRIES, group_by_number, term_by_number,
    };

    use super::{LegalDuty, Relief, Subject, TAX_LAWS, tax_law_of};
    use crate::{DUTIES, Need, Profile};

    fn subjects(duty: &LegalDuty) -> Vec<Subject> {
        core::iter::once(duty.subject)
            .chain(duty.or.iter().copied())
            .collect()
    }

    #[test]
    fn laws_are_found_by_their_country() {
        let rows = [
            ("DE", Some("DE")),
            (" de ", Some("DE")),
            ("AT", None),
            ("FR", None),
            ("XX", None),
            ("", None),
        ];
        for (code, country) in rows {
            assert_eq!(tax_law_of(code).map(|law| law.country), country, "{code:?}");
        }
    }

    #[test]
    fn every_law_is_of_a_country_the_place_table_holds() {
        for law in TAX_LAWS {
            assert!(COUNTRY_CODES.contains(&law.country), "{}", law.country);
            assert!(
                PLACE_TABLE_COUNTRIES.contains(&law.country),
                "{}",
                law.country
            );
        }
    }

    #[test]
    fn every_detail_names_a_term_or_group_and_its_provision() {
        for duty in TAX_LAWS.iter().flat_map(|law| law.duties) {
            assert!(!duty.source.is_empty());
            for subject in subjects(duty) {
                let known = match subject {
                    Subject::Term(term) => term_by_number(term).is_some(),
                    Subject::Group(group) => group_by_number(group).is_some(),
                };
                assert!(known, "{subject:?}");
            }
            for relief in duty.unless {
                assert!(!relief.source().is_empty(), "{relief:?}");
            }
        }
    }

    /// A detail every profile demands in every invoice already has no place
    /// here: it would be demanded twice, by two tables.
    #[test]
    fn no_detail_repeats_a_rule_of_the_base_profile() {
        for duty in TAX_LAWS.iter().flat_map(|law| law.duties) {
            if !duty.or.is_empty() {
                continue;
            }
            let repeated = DUTIES.iter().any(|rule| {
                rule.profile == Profile::En16931
                    && rule.subject == duty.subject
                    && rule.or.is_empty()
                    && rule.need == Need::Always
            });
            assert!(!repeated, "{:?}", duty.subject);
        }
    }

    #[test]
    fn the_reliefs_of_germany_follow_their_table() {
        let germany = tax_law_of("DE").map(|law| law.duties).unwrap_or_default();
        let freed_under = |relief: Relief| -> Vec<Subject> {
            germany
                .iter()
                .filter(|duty| duty.unless.contains(&relief))
                .map(|duty| duty.subject)
                .collect()
        };
        assert_eq!(
            freed_under(Relief::SmallAmount),
            [
                Subject::Term(50),
                Subject::Term(53),
                Subject::Term(52),
                Subject::Term(31),
                Subject::Term(72)
            ]
        );
        assert_eq!(freed_under(Relief::SmallBusiness), [Subject::Term(72)]);
        assert_eq!(freed_under(Relief::PaidBeforeSupply), [Subject::Term(72)]);
        assert_eq!(
            freed_under(Relief::BuyerOutsidePlaceTable),
            [Subject::Term(53)]
        );
    }
}
