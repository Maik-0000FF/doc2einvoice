// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Makes an invoice from a draft.
//!
//! A draft holds texts, each for a business term at a place; an invoice
//! holds typed values in the form the standard gives it. The step between
//! the two can fail, and it fails as a whole: either every entry of the draft
//! finds its place in the invoice, or no invoice is made and everything that
//! stands in the way is named, each with the business term and the place it
//! concerns, so that whoever shows the draft can mark the field.
//!
//! The conversion makes nothing up. A value the standard asks for and the
//! draft does not hold is a problem, not a default; so is a text that is not
//! in the form a draft writes, and so are two entries that say different
//! things about one term. Nothing is dropped either: an entry that stands
//! nowhere in the invoice is a problem.
//!
//! What no page prints does not come from the draft. It is given with the
//! profile the invoice is written for: the identifier of the specification
//! the invoice follows (BT-24), and the business process it belongs to
//! (BT-23) where the profile states one and the draft holds none.
//!
//! What a rule of the standard says about the invoice as a whole, as that
//! its totals add up, is not checked here. The validation rules check it
//! against the written invoice. The totals are asked only where they settle
//! the sign of a value, as told below. A single value is refused here where an
//! invoice cannot hold it or the standard forbids it outright: a code
//! outside its list, an amount with too many decimal places, both ways of
//! naming the day VAT becomes accountable, and a negative price of one unit
//! (BR-27, BR-28).
//!
//! # What the draft was made from
//!
//! All that follows on signs is about the pages of a document. An e-invoice
//! states its values as the standard has them ([`DraftSource`]): none of them
//! is reversed. Totals that add up only with another sign do not add up, and a
//! line whose signs disagree is left to the recalculation ([`recalculate`]),
//! which names the difference, and to the rules.
//!
//! # The sign of a credit note
//!
//! A credit note is often printed with negative amounts, and the standard
//! writes it with positive ones under its own kind of invoice. Every kind
//! the standard takes for a credit note counts
//! ([`crate::CREDIT_NOTE_TYPE_CODES`]), not only the plain one: under each of
//! them the kind carries the sign. Where the draft is such a credit note,
//! the sign of every amount and of every invoiced quantity is reversed, all
//! together, so that the invoice still adds up. Each reversed value is named
//! in the result with its reason: the invoice then states a value the page
//! prints with another sign, and whoever shows it has to be able to say so.
//!
//! A price of one unit is never reversed. A negative one is refused, on a
//! credit note and on every other invoice: nothing printed says which sign
//! was meant, and the conversion does not choose.
//!
//! Whoever has such a price corrected settles what belongs to it as well:
//! with the net price the invoiced quantity, which makes the net amount of
//! the line with it, and with the discount or the gross price the other two
//! prices. A line whose quantity and price make its net amount with the
//! other sign is refused: it was corrected in part. The product is held
//! against the amount with a tolerance, because a page may print a rounded
//! price; whether it gives the amount is left to the validation rules, where
//! the profile has a rule for it. EN 16931 has none, XRechnung warns
//! (PEPPOL-EN16931-R120).
//!
//! # The sign of allowances and of the paid amount
//!
//! Many pages print the sum of allowances (BT-107) and the paid amount
//! (BT-113) with a minus, because they are taken off; the standard states
//! both as what is taken off, without the minus. The totals of the page say
//! which way it means them: the total without VAT is the sum of the lines,
//! less the allowances, plus the charges (BR-CO-13), and the amount due is
//! the total with VAT, less what is paid, plus the rounding amount
//! (BR-CO-16). A value is reversed where the reversed one alone makes its
//! totals add up, and the reversal is named in the result. Where neither
//! sign does, the totals of that sum are refused, all the draft holds of
//! them: one of them is not what the page prints, nothing says which, and
//! such an invoice fails the rule in any case.
//!
//! The single allowances (BT-92) follow their sum: they are reversed all
//! together where that alone makes them give the sum of allowances
//! (BR-CO-11). The amount an allowance is taken of (BT-93) is reversed with
//! it only where the page prints it with the same sign: a page that prints
//! what is taken off with a minus prints what it is taken of without one.

mod arithmetic;
mod build;
mod form;
mod reader;
mod sign;

use rust_decimal::Decimal;

pub use self::arithmetic::{Calculation, Difference, recalculate};
use self::build::Builder;
pub use self::build::{amount_value, check_value};
use self::reader::Reader;
use crate::draft::{Draft, DraftSource, Occurrence};
use crate::invoice::Invoice;
use crate::numbers::bt;
use crate::values::CREDIT_NOTE_TYPE_CODES;

/// What a problem is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subject {
    /// A business term, by its number: 27 for BT-27.
    Term(u16),
    /// A business group, by its number: 25 for BG-25.
    Group(u16),
}

/// Why a draft does not become an invoice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProblemKind {
    /// The standard asks for the term or the group, and the draft holds no
    /// value for it.
    Missing,
    /// The draft holds entries that say different things about a term that
    /// occurs once.
    Conflict,
    /// The value is empty or only spaces.
    Blank,
    /// The value or its scheme holds a character no e-invoice can hold, such
    /// as a control character.
    ForbiddenCharacter,
    /// The text is not a day in the form a draft writes.
    NotADate,
    /// The text is not a number in the form a draft writes.
    NotANumber,
    /// The amount has more decimal places than an amount may have.
    TooManyDecimals,
    /// A price of one unit is negative: the net price, the gross price, or
    /// the discount between the two. Whoever has it corrected settles what
    /// belongs to it as well: with the net price the invoiced quantity, with
    /// the discount or the gross price the other two prices.
    NegativePrice,
    /// The quantity a price of one unit is for (BT-149) is zero or negative.
    BaseQuantityNotPositive,
    /// The invoiced quantity and the price of a line make its net amount
    /// with the other sign. It is noted for the quantity and for the net
    /// amount: one of the two has the wrong sign.
    LineSignsDisagree,
    /// The totals do not add up, whichever sign the value taken off them
    /// has: the total without VAT is not the sum of the lines less the
    /// allowances (BT-107) plus the charges, or the amount due is not the
    /// total with VAT less what is paid (BT-113) plus the rounding amount. It
    /// is noted for every total of the sum the draft holds: one of them is
    /// not what the page prints, and nothing says which.
    TotalsDoNotAddUp,
    /// The code is not one its list holds, or not in the form of its list.
    UnknownCode,
    /// The standard asks for the scheme of the identifier, and none is
    /// stated.
    SchemeMissing,
    /// A scheme is stated for a value that has none.
    SchemeNotAllowed,
    /// The scheme or its version is empty or only spaces.
    SchemeBlank,
    /// A version of the scheme is stated where the standard knows none.
    SchemeVersionNotAllowed,
    /// The draft holds a value the profile gives: the identifier of the
    /// specification (BT-24).
    GivenByProfile,
    /// The draft names the code of a day and the day itself for the time VAT
    /// becomes accountable; the standard allows one of the two.
    BothVatPoints,
    /// The number is no business term of the standard.
    UnknownTerm,
    /// The entry names occurrences of groups its term does not stand in.
    Misplaced,
    /// The occurrences of a group are not counted without a gap: the one
    /// named is the first that is missing, and a later one is there. A gap is
    /// named once, however many occurrences are missing in it.
    Gap,
    /// The term is not converted yet: an attached file (BT-125) does not fit
    /// into the text of a draft.
    NotSupported,
    /// No part of the invoice took the entry up.
    NotTakenUp,
    /// No invoice was made though nothing else stands in the way: a fault of
    /// the conversion itself.
    Unfinished,
}

/// One thing that keeps a draft from becoming an invoice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// The business term or group it is about.
    pub subject: Subject,
    /// The occurrences of repeatable groups it stands in, outermost first:
    /// the line for a term of an invoice line. For a gap, the last one is
    /// the occurrence that is missing.
    pub within: Vec<Occurrence>,
    /// What is wrong.
    pub kind: ProblemKind,
}

/// Why the invoice states a value otherwise than the draft holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdjustmentReason {
    /// The draft is a credit note printed with negative amounts; the invoice
    /// states it with the signs reversed.
    CreditNoteSign,
    /// The page prints an allowance, the sum of allowances or the paid
    /// amount with the other sign, and its totals add up only with the sign
    /// the invoice states.
    SignByTotals,
}

/// A value the invoice states otherwise than the draft holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Adjustment {
    /// The number of the business term.
    pub term: u16,
    /// The occurrences of repeatable groups the value stands in.
    pub within: Vec<Occurrence>,
    /// Why it was changed.
    pub reason: AdjustmentReason,
    /// The value as the draft holds it.
    pub written: String,
}

/// An invoice made from a draft.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conversion {
    /// The invoice.
    pub invoice: Invoice,
    /// Every value it states otherwise than the draft holds it.
    pub adjustments: Vec<Adjustment>,
}

/// Whether the signs of a draft are reversed.
///
/// The total with VAT decides, and nothing is reversed without it: a credit
/// note printed with positive amounts stays as it is, and so does one with
/// lines of both signs, whose total says which way the whole goes.
///
/// | Kind of invoice (BT-3) | Total with VAT (BT-112) as written | Reversed |
/// |------------------------|------------------------------------|----------|
/// | 381, a credit note     | negative                           | yes      |
/// | 396, 261, 81 and every other kind of credit note | negative | yes      |
/// | 381                    | positive                           | no       |
/// | 381                    | zero                               | no       |
/// | 381                    | missing, or not a number           | no       |
/// | 380, an invoice        | negative                           | no       |
/// | 384, a correction      | negative                           | no       |
/// | 389, a self-billed invoice | negative                       | no       |
/// | ` 381`, `0381`, empty  | negative                           | no: not the code as its list writes it |
/// | missing                | negative                           | no       |
fn reverses(kind: Option<&str>, total_with_vat: Option<Decimal>) -> bool {
    kind.is_some_and(|kind| CREDIT_NOTE_TYPE_CODES.contains(&kind))
        && total_with_vat.is_some_and(|total| total.is_sign_negative() && !total.is_zero())
}

/// What an invoice is written for and no page prints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvoiceProfile<'a> {
    /// The identifier of the specification the invoice follows (BT-24).
    pub specification: &'a str,
    /// The business process the invoice belongs to (BT-23), where the
    /// profile states one. A specification may name a value to use unless
    /// the buyer asks for another: a value of the draft goes before it.
    pub business_process: Option<&'a str>,
}

/// Makes an invoice from a draft, for the profile the invoice is written
/// for.
///
/// # Errors
///
/// Everything that keeps the draft from becoming an invoice, in the order it
/// was found. The list is never empty.
///
/// | Draft                                                        | Outcome                     |
/// |--------------------------------------------------------------|-----------------------------|
/// | holds every value the standard asks for, each readable       | the invoice                 |
/// | lacks a value the standard asks for                          | refused: missing            |
/// | holds a group in part, without what the group asks for       | refused: missing            |
/// | holds no invoice line, or no row of the VAT breakdown        | refused: missing, the group |
/// | says two different things about one term                     | refused: conflict           |
/// | says the same thing twice                                    | the invoice                 |
/// | holds a text that is empty or not in its form                | refused, by its kind        |
/// | holds a negative price of one unit, on any kind of invoice   | refused: negative price     |
/// | holds a price base quantity that is zero or negative         | refused: base quantity not positive |
/// | holds a line whose quantity and price make its net amount with the other sign | refused: line signs disagree |
/// | counts lines 0 and 2 without 1                               | refused: gap                |
/// | counts a line with a number far beyond any count             | refused: one gap            |
/// | holds an entry where its term cannot stand, or an unknown one | refused                    |
/// | holds the identifier of the specification                    | refused: given by profile   |
/// | holds an attached file                                       | refused: not supported      |
/// | is a credit note with a negative total                       | the invoice, signs reversed |
/// | prints allowances or the paid amount with a minus, and the totals add up without it | the invoice, that sign reversed |
/// | holds allowances or a paid amount that add up with neither sign | refused: totals do not add up |
/// | holds neither allowances nor a paid amount, or zero for them, and totals that do not add up | the invoice: the totals are asked only for a sign, the rules check them |
/// | is given a blank specification                               | refused: missing            |
/// | holds the business process, and so does the profile          | the invoice, with that of the draft |
/// | holds none, and is given a blank one                         | refused: blank              |
///
/// Of a draft made from an e-invoice, no sign is reversed:
///
/// | Draft of an e-invoice                                        | Outcome                     |
/// |--------------------------------------------------------------|-----------------------------|
/// | a credit note with a negative total                          | the invoice, as written     |
/// | allowances or a paid amount that add up with the other sign alone | refused: totals do not add up |
/// | a line whose quantity and price make its net amount with the other sign | the invoice: the recalculation names it |
pub fn invoice_from_draft(
    draft: &Draft,
    source: DraftSource,
    profile: &InvoiceProfile<'_>,
) -> Result<Conversion, Vec<Problem>> {
    let reader = Reader::new(draft);
    let total = reader
        .peek(bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, &[])
        .and_then(|text| form::number(text).ok());
    let reverse =
        source == DraftSource::Pages && reverses(reader.peek(bt::INVOICE_TYPE_CODE, &[]), total);

    let mut builder = Builder::new(reader, source, reverse);
    let invoice = builder.invoice(profile);
    let (mut problems, adjustments) = builder.finish();
    match invoice {
        Some(invoice) if problems.is_empty() => Ok(Conversion {
            invoice,
            adjustments,
        }),
        _ => {
            if problems.is_empty() {
                problems.push(Problem {
                    subject: Subject::Term(bt::INVOICE_TYPE_CODE),
                    within: Vec::new(),
                    kind: ProblemKind::Unfinished,
                });
            }
            Err(problems)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use rust_decimal::Decimal;

    use super::reverses;
    use crate::values::{CREDIT_NOTE_TYPE_CODES, INVOICE_TYPE_CODES};

    #[test]
    fn whether_the_signs_are_reversed_follows_its_table() -> Result<(), rust_decimal::Error> {
        let negative = Some(Decimal::from_str("-119")?);
        let positive = Some(Decimal::from_str("119")?);
        let zero = Some(Decimal::from_str("-0.00")?);
        let table = [
            (Some("381"), negative, true),
            (Some("381"), positive, false),
            (Some("381"), zero, false),
            (Some("381"), None, false),
            (Some("380"), negative, false),
            (Some("384"), negative, false),
            (Some("389"), negative, false),
            (Some(" 381"), negative, false),
            (Some("0381"), negative, false),
            (Some(""), negative, false),
            (None, negative, false),
        ];
        for (kind, total, expected) in table {
            assert_eq!(reverses(kind, total), expected, "{kind:?} {total:?}");
        }
        Ok(())
    }

    #[test]
    fn every_kind_of_credit_note_reverses_and_no_other_kind_does() -> Result<(), rust_decimal::Error>
    {
        let negative = Some(Decimal::from_str("-119")?);
        for kind in INVOICE_TYPE_CODES {
            assert_eq!(
                reverses(Some(kind), negative),
                CREDIT_NOTE_TYPE_CODES.contains(&kind),
                "{kind}"
            );
        }
        for kind in CREDIT_NOTE_TYPE_CODES {
            assert!(INVOICE_TYPE_CODES.contains(&kind), "{kind}");
        }
        Ok(())
    }
}
