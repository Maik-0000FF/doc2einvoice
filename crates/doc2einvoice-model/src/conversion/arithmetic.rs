// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Recalculates the amounts of a draft and names where a written amount
//! differs from what its parts make. A difference is a hint: it never keeps
//! a draft from being saved or made into an invoice, and the rules of the
//! profile keep deciding whether the invoice conforms.
//!
//! The amounts are read as the conversion reads them, and the signs it
//! settles from the totals are settled here by the same functions: where the
//! conversion reverses a sign, the recalculation reckons with the reversed
//! one and names nothing. Of an e-invoice it reverses none, and neither does
//! the recalculation. The amounts are rounded as the standard rounds
//! them, half away from zero to two decimals, sums over the rounded parts,
//! the tax once for each rate, and then compared exactly: a difference of a
//! cent is a difference, also where a rule allows a tolerance.
//!
//! What is recalculated, each where every part of it is in the draft:
//!
//! | Calculation                                                    | Rule           | Named at |
//! |----------------------------------------------------------------|----------------|----------|
//! | quantity × (price / base quantity) + charges − allowances of a line | PEPPOL-EN16931-R120 | BT-131 |
//! | base amount × percentage / 100 of an allowance or a charge     | PEPPOL-EN16931-R040 | BT-92, BT-99, BT-136, BT-141 |
//! | Σ BT-131                                                       | BR-CO-10       | BT-106   |
//! | Σ BT-92                                                        | BR-CO-11       | BT-107   |
//! | Σ BT-99                                                        | BR-CO-12       | BT-108   |
//! | Σ BT-117                                                       | BR-CO-14       | BT-110   |
//! | BT-106 + BT-108, where nothing is taken off                    | BR-CO-13       | BT-109   |
//! | BT-109 + BT-110                                                | BR-CO-15       | BT-112   |
//! | BT-112 + BT-114, where nothing is paid                         | BR-CO-16       | BT-115   |
//! | BT-116 × BT-119 / 100 of a VAT breakdown                       | BR-CO-17       | BT-117   |
//! | the lines, allowances and charges of a category (and rate)     | BR-S-08 and the others | BT-116 |
//!
//! Where an allowance is taken off the total without VAT (BR-CO-13), or a paid
//! amount off the amount due (BR-CO-16), these two are not recalculated: the
//! conversion settles a sign by them, and where neither sign makes them add up
//! it refuses them. A total that differs by a cent is a problem there, never a
//! hint.
//!
//! A total is not held against a part that is named itself: the cause would be
//! named twice, the second time at a total that may be right. It is once the
//! part is put right.

use rust_decimal::{Decimal, RoundingStrategy};

use super::build::{amount_value, deeper};
use super::form;
use super::reader::Reader;
use super::sign::{Sign, sign_by_sum, sign_by_totals, sum_of};
use super::{Problem, ProblemKind, Subject};
use crate::draft::{Draft, DraftSource, Occurrence};
use crate::numbers::{bg, bt};
use crate::values::VatCategory;

/// The decimal places an amount is rounded to.
const AMOUNT_PLACES: u32 = 2;
/// What a percentage is a part of.
const HUNDRED: Decimal = Decimal::ONE_HUNDRED;

/// What a recalculation holds a written amount against, with the parts it
/// was made of where a hint can name them; a sum is named by what it sums.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Calculation {
    /// The net amount of a line: quantity times the price of one unit for
    /// its base quantity, plus its charges, less its allowances.
    LineNetAmount {
        /// The invoiced quantity (BT-129).
        quantity: Decimal,
        /// The net price of one base quantity (BT-146).
        price: Decimal,
        /// The quantity the price is for (BT-149), one where none is given.
        base_quantity: Decimal,
        /// The sum of the charges of the line (BT-141), zero without any.
        charges: Decimal,
        /// The sum of the allowances of the line (BT-136), zero without any.
        allowances: Decimal,
    },
    /// An allowance or a charge: the amount it is taken of, times its
    /// percentage.
    AdjustmentAmount {
        /// The amount it is taken of; of a page without its sign.
        base: Decimal,
        /// Its percentage.
        percentage: Decimal,
    },
    /// The sum of the net amounts of the lines.
    LineNetSum,
    /// The sum of the allowances on document level.
    AllowanceSum,
    /// The sum of the charges on document level.
    ChargeSum,
    /// The amount a VAT category is charged on: its lines, less its
    /// allowances, plus its charges; for a category gathered by rate those
    /// of its rate.
    TaxableAmount {
        /// The VAT category of the breakdown.
        category: VatCategory,
        /// Its rate, for a category gathered by rate.
        rate: Option<Decimal>,
    },
    /// The tax of a VAT category: its taxable amount times its rate.
    TaxAmount {
        /// The taxable amount of the breakdown (BT-116).
        taxable: Decimal,
        /// Its rate (BT-119).
        rate: Decimal,
    },
    /// The sum of the tax of every category.
    VatTotal,
    /// The sum of the lines plus the charges, where nothing is taken off.
    TotalWithoutVat {
        /// The sum of the net amounts of the lines (BT-106).
        lines: Decimal,
        /// The sum of the charges (BT-108), zero without any.
        charges: Decimal,
    },
    /// The total with VAT plus the rounding, where nothing is paid yet.
    AmountDue {
        /// The total with VAT (BT-112).
        with_vat: Decimal,
        /// The rounding amount (BT-114), zero without any.
        rounding: Decimal,
    },
    /// The total without VAT plus the total VAT.
    TotalWithVat {
        /// The total without VAT (BT-109).
        without_vat: Decimal,
        /// The total VAT (BT-110).
        vat: Decimal,
    },
}

/// A written amount that differs from what its parts make.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Difference {
    /// The business term of the written amount.
    pub term: u16,
    /// The occurrences of repeatable groups it stands in.
    pub within: Vec<Occurrence>,
    /// What it was recalculated as.
    pub calculation: Calculation,
    /// What its parts make.
    pub calculated: Decimal,
    /// What the draft holds.
    pub written: Decimal,
}

/// The business terms of an allowance or a charge, and where it stands.
struct AdjustmentTerms {
    group: u16,
    amount: u16,
    base: u16,
    percentage: u16,
}

const DOCUMENT_ALLOWANCE: AdjustmentTerms = AdjustmentTerms {
    group: bg::ALLOWANCE,
    amount: bt::DOCUMENT_LEVEL_ALLOWANCE_AMOUNT,
    base: bt::DOCUMENT_LEVEL_ALLOWANCE_BASE_AMOUNT,
    percentage: bt::DOCUMENT_LEVEL_ALLOWANCE_PERCENTAGE,
};
const DOCUMENT_CHARGE: AdjustmentTerms = AdjustmentTerms {
    group: bg::CHARGE,
    amount: bt::DOCUMENT_LEVEL_CHARGE_AMOUNT,
    base: bt::DOCUMENT_LEVEL_CHARGE_BASE_AMOUNT,
    percentage: bt::DOCUMENT_LEVEL_CHARGE_PERCENTAGE,
};
const LINE_ALLOWANCE: AdjustmentTerms = AdjustmentTerms {
    group: bg::LINE_ALLOWANCE,
    amount: bt::INVOICE_LINE_ALLOWANCE_AMOUNT,
    base: bt::INVOICE_LINE_ALLOWANCE_BASE_AMOUNT,
    percentage: bt::INVOICE_LINE_ALLOWANCE_PERCENTAGE,
};
const LINE_CHARGE: AdjustmentTerms = AdjustmentTerms {
    group: bg::LINE_CHARGE,
    amount: bt::INVOICE_LINE_CHARGE_AMOUNT,
    base: bt::INVOICE_LINE_CHARGE_BASE_AMOUNT,
    percentage: bt::INVOICE_LINE_CHARGE_PERCENTAGE,
};

/// The problems of the conversion that already name a calculation: where
/// one of them stands at a place, no hint is given there as well.
const CALCULATION_PROBLEMS: [ProblemKind; 2] = [
    ProblemKind::TotalsDoNotAddUp,
    ProblemKind::LineSignsDisagree,
];

/// The amounts of the draft that differ from what their parts make, each
/// once, at the written amount. `problems` are those the conversion noted
/// for the draft: no hint stands at a place where one of them already names
/// a calculation.
///
/// | Draft                                                    | Named |
/// |----------------------------------------------------------|-------|
/// | 2 × 10.00, BT-131 20.00                                  | nothing |
/// | 2 × 10.00, BT-131 20.01                                  | BT-131: 20.00, a cent is a difference |
/// | 3 × 3.333, BT-131 10.00                                  | nothing: 9.999 rounds to 10.00 |
/// | price 10.00 for a base quantity of 5, 10 units, BT-131 20.00 | nothing |
/// | 2 × 10.00 with an allowance of 2.00, BT-131 18.00        | nothing |
/// | a line whose quantity is no number                       | nothing for the line                     |
/// | a line whose net amount is no number                     | nothing for the line, nor for the sum of the lines |
/// | a line whose signs the conversion refused                | nothing: the conversion names it |
/// | BT-106 other than the sum of the lines                   | BT-106 |
/// | BT-107 −5.00 for an allowance of 5.00                    | nothing: the conversion reverses it |
/// | BT-107 that adds up with neither sign                    | nothing: the conversion names it |
/// | the same, with an allowance of category S beside a breakdown of S | nothing at BT-116 either: the cause is named once |
/// | BT-117 19.01 for 100.00 at 19 %                          | BT-117: 19.00, though the rule allows ± 1 |
/// | a breakdown without a rate or without its tax            | nothing for that breakdown |
/// | S 19 % lines 100.00 and Z lines 50.00, breakdowns 100.00 and 40.00 | BT-116 of Z: 50.00 |
/// | a line without a category, beside breakdowns             | no taxable amount is recalculated |
/// | a breakdown of category B                                | its taxable amount is not recalculated: no rule asks for it |
/// | a breakdown of an invoice without lines                | its taxable amount is not recalculated |
/// | an allowance of 10 % of 200.00, written 20.00 or −20.00  | nothing |
/// | a credit note with every amount negative                 | as for the invoice: the signs agree |
/// | BT-106 100.00, BT-108 5.00, no BT-107 or one of zero, BT-109 100.00 | BT-109: 105.00 |
/// | the same, BT-107 of 5.00                                 | nothing here: the conversion holds them against each other |
/// | the same, an allowance or a charge without its sum       | nothing: the sum is what is missing |
/// | an allowance of 5.00, BT-107 0.00, BT-109 95.00          | BT-107 alone: 5.00 |
/// | BT-106, BT-107 or BT-108 named                           | nothing at BT-109 |
/// | BT-109 or BT-110 named                                   | nothing at BT-112 |
/// | BT-112 named                                             | nothing at BT-115 |
/// | BT-112 119.00, BT-114 0.01, no BT-113 or one of zero, BT-115 119.00 | BT-115: 119.01 |
/// | the same, BT-113 of 19.00                                | nothing here, as above |
///
/// Of a draft made from an e-invoice:
///
/// | Draft                                                    | Named |
/// |----------------------------------------------------------|-------|
/// | −2 × 10.00, BT-131 20.00                                 | BT-131: −20.00, as the conversion refuses nothing |
/// | BT-107 −5.00 for an allowance of 5.00, BT-109 to match   | BT-107: 5.00 |
/// | BT-107 that adds up with the other sign alone            | nothing: the conversion names it |
/// | an allowance of 10 % of 100.00, stated as −10.00         | BT-92: 10.00 |
#[must_use]
pub fn recalculate(draft: &Draft, source: DraftSource, problems: &[Problem]) -> Vec<Difference> {
    let mut reader = Reader::new(draft);
    let mut found = Vec::new();
    let lines = reader.occurrences(bg::LINE, &[]);
    let line_places: Vec<Vec<Occurrence>> = lines
        .iter()
        .map(|index| deeper(&[], bg::LINE, *index))
        .collect();

    for line in &line_places {
        line_net_amount(&mut reader, line, &mut found);
        for terms in [&LINE_ALLOWANCE, &LINE_CHARGE] {
            adjustment_amounts(&mut reader, source, line, terms, &mut found);
        }
    }
    for terms in [&DOCUMENT_ALLOWANCE, &DOCUMENT_CHARGE] {
        adjustment_amounts(&mut reader, source, &[], terms, &mut found);
    }

    document_sums(&mut reader, source, &line_places, &mut found);

    found.retain(|difference| !named_by_the_conversion(difference, problems));
    found
}

/// The sums of the lines, allowances, charges and taxes, the taxable amount
/// and tax of each VAT breakdown, and the total with VAT.
fn document_sums(
    reader: &mut Reader<'_>,
    source: DraftSource,
    line_places: &[Vec<Occurrence>],
    found: &mut Vec<Difference>,
) {
    let line_nets = sum_of(
        line_places
            .iter()
            .map(|line| amount(reader, bt::INVOICE_LINE_NET_AMOUNT, line)),
    );
    if !line_places.is_empty() {
        against(
            reader,
            bt::SUM_OF_INVOICE_LINE_NET_AMOUNT,
            &[],
            line_nets.map(|sum| (Calculation::LineNetSum, sum)),
            found,
        );
    }

    let allowance_sign = allowance_sign(reader).of(source);
    let allowances = reader.occurrences(bg::ALLOWANCE, &[]);
    // Where the totals settle no sign for the allowances, the conversion
    // refuses them; nothing made of them is reckoned with, so that the same
    // cause is not named a second time at a taxable amount.
    let allowance_parts = if allowance_sign == Sign::Unsettled {
        vec![None; allowances.len()]
    } else {
        settled_allowances(reader, source, &allowances, allowance_sign)
    };
    if !allowances.is_empty() {
        let sum = settled(
            amount(reader, bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL, &[]),
            allowance_sign,
        );
        if let (Some(sum), Some(parts)) = (sum, sum_of(allowance_parts.iter().copied())) {
            note(
                bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL,
                &[],
                Calculation::AllowanceSum,
                parts,
                sum,
                found,
            );
        }
    }
    let charges = reader.occurrences(bg::CHARGE, &[]);
    if !charges.is_empty() {
        let parts = sum_of(charges.iter().map(|index| {
            amount(
                reader,
                bt::DOCUMENT_LEVEL_CHARGE_AMOUNT,
                &deeper(&[], bg::CHARGE, *index),
            )
        }));
        against(
            reader,
            bt::SUM_OF_CHARGES_ON_DOCUMENT_LEVEL,
            &[],
            parts.map(|sum| (Calculation::ChargeSum, sum)),
            found,
        );
    }

    let breakdowns = reader.occurrences(bg::VAT_BREAKDOWN, &[]);
    let mut taxes = Vec::new();
    for index in &breakdowns {
        let place = deeper(&[], bg::VAT_BREAKDOWN, *index);
        tax_amount(reader, &place, found);
        taxable_amount(
            reader,
            &place,
            line_places,
            (&allowances, &allowance_parts),
            &charges,
            found,
        );
        taxes.push(amount(reader, bt::VAT_CATEGORY_TAX_AMOUNT, &place));
    }
    if !breakdowns.is_empty() {
        against(
            reader,
            bt::INVOICE_TOTAL_VAT_AMOUNT,
            &[],
            sum_of(taxes).map(|sum| (Calculation::VatTotal, sum)),
            found,
        );
    }
    total_without_vat(reader, &allowances, &charges, found);
    let (without_vat, vat) = (
        bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT,
        bt::INVOICE_TOTAL_VAT_AMOUNT,
    );
    if !is_named(found, &[without_vat, vat]) {
        let made = (|| {
            let without_vat = amount(reader, without_vat, &[])?;
            let vat = amount(reader, vat, &[])?;
            let sum = without_vat.checked_add(vat)?;
            Some((Calculation::TotalWithVat { without_vat, vat }, sum))
        })();
        against(reader, bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, &[], made, found);
    }
    amount_due(reader, found);
}

/// Whether one of these totals is named already: what is made of it says
/// nothing of another.
fn is_named(found: &[Difference], totals: &[u16]) -> bool {
    found.iter().any(|named| totals.contains(&named.term))
}

/// A total the standard does not ask for: zero where the draft holds none.
fn amount_or_zero(reader: &Reader<'_>, term: u16) -> Option<Decimal> {
    match reader.peek(term, &[]) {
        Some(_) => amount(reader, term, &[]),
        None => Some(Decimal::ZERO),
    }
}

/// The total without VAT where no allowance is taken off it. Where one is, the
/// conversion holds the totals against each other to settle its sign, and names
/// them itself.
fn total_without_vat(
    reader: &Reader<'_>,
    allowances: &[usize],
    charges: &[usize],
    found: &mut Vec<Difference>,
) {
    let taken_off = bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL;
    let added = bt::SUM_OF_CHARGES_ON_DOCUMENT_LEVEL;
    let lines = bt::SUM_OF_INVOICE_LINE_NET_AMOUNT;
    let given = |term| reader.peek(term, &[]).is_some();
    let sums_given =
        (allowances.is_empty() || given(taken_off)) && (charges.is_empty() || given(added));
    let nothing_taken_off = amount_or_zero(reader, taken_off).is_some_and(|sum| sum.is_zero());
    if !sums_given || !nothing_taken_off || is_named(found, &[lines, taken_off, added]) {
        return;
    }
    let made = (|| {
        let lines = amount(reader, lines, &[])?;
        let charges = amount_or_zero(reader, added)?;
        let sum = lines.checked_add(charges)?;
        Some((Calculation::TotalWithoutVat { lines, charges }, sum))
    })();
    let total = bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT;
    against(reader, total, &[], made, found);
}

/// The amount due where nothing is paid; where something is, as
/// [`total_without_vat`].
fn amount_due(reader: &Reader<'_>, found: &mut Vec<Difference>) {
    let with_vat = bt::INVOICE_TOTAL_AMOUNT_WITH_VAT;
    let nothing_paid = amount_or_zero(reader, bt::PAID_AMOUNT).is_some_and(|paid| paid.is_zero());
    if !nothing_paid || is_named(found, &[with_vat]) {
        return;
    }
    let made = (|| {
        let with_vat = amount(reader, with_vat, &[])?;
        let rounding = amount_or_zero(reader, bt::ROUNDING_AMOUNT)?;
        let sum = with_vat.checked_add(rounding)?;
        Some((Calculation::AmountDue { with_vat, rounding }, sum))
    })();
    against(reader, bt::AMOUNT_DUE_FOR_PAYMENT, &[], made, found);
}

/// Whether a problem of the conversion already names a calculation at the
/// place of a difference.
fn named_by_the_conversion(difference: &Difference, problems: &[Problem]) -> bool {
    problems.iter().any(|problem| {
        problem.subject == Subject::Term(difference.term)
            && problem.within == difference.within
            && CALCULATION_PROBLEMS.contains(&problem.kind)
    })
}

/// An amount as the conversion reads it, without taking it up.
fn amount(reader: &Reader<'_>, term: u16, within: &[Occurrence]) -> Option<Decimal> {
    reader.peek(term, within).and_then(amount_value)
}

/// A number as the conversion reads it, without taking it up.
fn number(reader: &Reader<'_>, term: u16, within: &[Occurrence]) -> Option<Decimal> {
    reader
        .peek(term, within)
        .and_then(|text| form::number(text).ok())
}

/// A value rounded to the places of an amount, as the standard rounds.
fn rounded(value: Decimal) -> Decimal {
    value.round_dp_with_strategy(AMOUNT_PLACES, RoundingStrategy::MidpointAwayFromZero)
}

/// Notes a difference where the calculated amount is not the written one.
fn note(
    term: u16,
    within: &[Occurrence],
    calculation: Calculation,
    calculated: Decimal,
    written: Decimal,
    found: &mut Vec<Difference>,
) {
    if calculated != written {
        found.push(Difference {
            term,
            within: within.to_vec(),
            calculation,
            calculated,
            written,
        });
    }
}

/// Holds the written amount of a term against what was calculated for it,
/// where both are there.
fn against(
    reader: &Reader<'_>,
    term: u16,
    within: &[Occurrence],
    made: Option<(Calculation, Decimal)>,
    found: &mut Vec<Difference>,
) {
    if let (Some((calculation, calculated)), Some(written)) = (made, amount(reader, term, within)) {
        note(
            term,
            within,
            calculation,
            rounded(calculated),
            written,
            found,
        );
    }
}

/// The sum of the allowances or charges of a line, each read as an amount;
/// none where one of them is none.
fn line_adjustments(
    reader: &mut Reader<'_>,
    line: &[Occurrence],
    terms: &AdjustmentTerms,
) -> Option<Decimal> {
    let occurrences = reader.occurrences(terms.group, line);
    sum_of(
        occurrences
            .iter()
            .map(|index| amount(reader, terms.amount, &deeper(line, terms.group, *index))),
    )
}

/// The net amount of a line against its quantity, price, base quantity,
/// charges and allowances (PEPPOL-EN16931-R120).
fn line_net_amount(reader: &mut Reader<'_>, line: &[Occurrence], found: &mut Vec<Difference>) {
    let base = match reader.peek(bt::ITEM_PRICE_BASE_QUANTITY, line) {
        Some(_) => number(reader, bt::ITEM_PRICE_BASE_QUANTITY, line),
        None => Some(Decimal::ONE),
    };
    let allowances = line_adjustments(reader, line, &LINE_ALLOWANCE);
    let charges = line_adjustments(reader, line, &LINE_CHARGE);
    let made = (|| {
        let quantity = number(reader, bt::INVOICED_QUANTITY, line)?;
        let price = number(reader, bt::ITEM_NET_PRICE, line)?;
        let base_quantity = base.filter(|base| !base.is_zero())?;
        let (charges, allowances) = (charges?, allowances?);
        let made = price
            .checked_div(base_quantity)?
            .checked_mul(quantity)?
            .checked_add(charges)?
            .checked_sub(allowances)?;
        let calculation = Calculation::LineNetAmount {
            quantity,
            price,
            base_quantity,
            charges,
            allowances,
        };
        Some((calculation, made))
    })();
    against(reader, bt::INVOICE_LINE_NET_AMOUNT, line, made, found);
}

/// Each allowance or charge at a place against the amount it is taken of
/// and its percentage (PEPPOL-EN16931-R040). Those of a page are compared
/// without their signs: the conversion settles them, and a page prints what is
/// taken off with a minus as often as without one. An e-invoice states both as
/// they are meant.
fn adjustment_amounts(
    reader: &mut Reader<'_>,
    source: DraftSource,
    within: &[Occurrence],
    terms: &AdjustmentTerms,
    found: &mut Vec<Difference>,
) {
    let as_compared = |value: Decimal| match source {
        DraftSource::Pages => value.abs(),
        DraftSource::Invoice => value,
    };
    for index in reader.occurrences(terms.group, within) {
        let place = deeper(within, terms.group, index);
        let made = (|| {
            let base = amount(reader, terms.base, &place)?;
            let percentage = number(reader, terms.percentage, &place)?;
            let base = as_compared(base);
            let made = base.checked_mul(percentage)?.checked_div(HUNDRED)?;
            Some((Calculation::AdjustmentAmount { base, percentage }, made))
        })();
        if let (Some((calculation, made)), Some(written)) =
            (made, amount(reader, terms.amount, &place))
        {
            note(
                terms.amount,
                &place,
                calculation,
                as_compared(rounded(made)),
                as_compared(written),
                found,
            );
        }
    }
}

/// The sign the conversion settles for the sum of allowances by the total
/// without VAT (BR-CO-13).
fn allowance_sign(reader: &Reader<'_>) -> Sign {
    let charges = match reader.peek(bt::SUM_OF_CHARGES_ON_DOCUMENT_LEVEL, &[]) {
        Some(_) => amount(reader, bt::SUM_OF_CHARGES_ON_DOCUMENT_LEVEL, &[]),
        None => Some(Decimal::ZERO),
    };
    sign_by_totals(
        amount(reader, bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, &[]),
        sum_of([
            amount(reader, bt::SUM_OF_INVOICE_LINE_NET_AMOUNT, &[]),
            charges,
        ]),
        amount(reader, bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL, &[]),
    )
}

/// A value with the sign the conversion settled for it; as written where
/// nothing was settled.
fn settled(value: Option<Decimal>, sign: Sign) -> Option<Decimal> {
    match sign {
        Sign::Reversed => value.map(|value| -value),
        Sign::AsWritten | Sign::Unsettled => value,
    }
}

/// The single allowances on document level with the sign the conversion
/// settles for them by their sum (BR-CO-11).
fn settled_allowances(
    reader: &Reader<'_>,
    source: DraftSource,
    occurrences: &[usize],
    total_sign: Sign,
) -> Vec<Option<Decimal>> {
    let written: Vec<Option<Decimal>> = occurrences
        .iter()
        .map(|index| {
            amount(
                reader,
                bt::DOCUMENT_LEVEL_ALLOWANCE_AMOUNT,
                &deeper(&[], bg::ALLOWANCE, *index),
            )
        })
        .collect();
    let sum = settled(
        amount(reader, bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL, &[]),
        total_sign,
    );
    let sign = sign_by_sum(source, sum, sum_of(written.iter().copied()));
    written
        .into_iter()
        .map(|value| settled(value, sign))
        .collect()
}

/// The tax of a VAT breakdown against its taxable amount and rate
/// (BR-CO-17), exactly, though the rule allows ± 1.
fn tax_amount(reader: &Reader<'_>, place: &[Occurrence], found: &mut Vec<Difference>) {
    let made = (|| {
        let taxable = amount(reader, bt::VAT_CATEGORY_TAXABLE_AMOUNT, place)?;
        let rate = number(reader, bt::VAT_CATEGORY_RATE, place)?;
        let made = taxable.checked_mul(rate)?.checked_div(HUNDRED)?;
        Some((Calculation::TaxAmount { taxable, rate }, made))
    })();
    against(reader, bt::VAT_CATEGORY_TAX_AMOUNT, place, made, found);
}

/// How the taxable amount of a category is gathered: for each rate, or for
/// the category as a whole; none for a category no rule gathers it for.
///
/// | Category        | Rule      | Gathered      |
/// |-----------------|-----------|---------------|
/// | S               | BR-S-08   | for each rate |
/// | L (IGIC)        | BR-IG-08  | for each rate |
/// | M (IPSI)        | BR-IP-08  | for each rate |
/// | Z, E, AE, K, G, O | BR-Z-08, BR-E-08, BR-AE-08, BR-IC-08, BR-G-08, BR-O-08 | for the category |
/// | B               | none      | not gathered  |
const fn by_rate(category: VatCategory) -> Option<bool> {
    match category {
        VatCategory::StandardRate | VatCategory::CanaryIslands | VatCategory::CeutaAndMelilla => {
            Some(true)
        }
        VatCategory::ZeroRated
        | VatCategory::Exempt
        | VatCategory::ReverseCharge
        | VatCategory::IntraCommunitySupply
        | VatCategory::Export
        | VatCategory::NotSubjectToVat => Some(false),
        VatCategory::TransferredVat => None,
    }
}

/// Whether a line, allowance or charge belongs to a breakdown: the same
/// category, and for a category gathered by rate the same rate. None where
/// its category or rate cannot be read: then nothing can be gathered.
fn belongs(
    reader: &Reader<'_>,
    (category_term, rate_term): (u16, u16),
    place: &[Occurrence],
    category: VatCategory,
    rate: Option<Decimal>,
    gathered_by_rate: bool,
) -> Option<bool> {
    let own = VatCategory::from_code(reader.peek(category_term, place)?).ok()?;
    if own != category {
        return Some(false);
    }
    if !gathered_by_rate {
        return Some(true);
    }
    Some(number(reader, rate_term, place)? == rate?)
}

/// The taxable amount of a VAT breakdown against the lines, allowances and
/// charges of its category, and for a category gathered by rate of its rate
/// (BR-S-08 and the others): their net amounts, less the allowances, plus
/// the charges.
fn taxable_amount(
    reader: &mut Reader<'_>,
    place: &[Occurrence],
    lines: &[Vec<Occurrence>],
    (allowances, allowance_amounts): (&[usize], &[Option<Decimal>]),
    charges: &[usize],
    found: &mut Vec<Difference>,
) {
    let Some(category) = reader
        .peek(bt::VAT_CATEGORY_CODE, place)
        .and_then(|code| VatCategory::from_code(code).ok())
    else {
        return;
    };
    let Some(gathered_by_rate) = by_rate(category) else {
        return;
    };
    // Without lines nothing is gathered: an invoice without them states its
    // breakdown alone.
    if lines.is_empty() {
        return;
    }
    let rate = number(reader, bt::VAT_CATEGORY_RATE, place);
    let made = (|| {
        let mut sum = Decimal::ZERO;
        for line in lines {
            let terms = (
                bt::INVOICED_ITEM_VAT_CATEGORY_CODE,
                bt::INVOICED_ITEM_VAT_RATE,
            );
            if belongs(reader, terms, line, category, rate, gathered_by_rate)? {
                sum = sum.checked_add(amount(reader, bt::INVOICE_LINE_NET_AMOUNT, line)?)?;
            }
        }
        for (index, allowance) in allowances.iter().zip(allowance_amounts) {
            let at = deeper(&[], bg::ALLOWANCE, *index);
            let terms = (
                bt::DOCUMENT_LEVEL_ALLOWANCE_VAT_CATEGORY_CODE,
                bt::DOCUMENT_LEVEL_ALLOWANCE_VAT_RATE,
            );
            if belongs(reader, terms, &at, category, rate, gathered_by_rate)? {
                sum = sum.checked_sub((*allowance)?)?;
            }
        }
        for index in charges {
            let at = deeper(&[], bg::CHARGE, *index);
            let terms = (
                bt::DOCUMENT_LEVEL_CHARGE_VAT_CATEGORY_CODE,
                bt::DOCUMENT_LEVEL_CHARGE_VAT_RATE,
            );
            if belongs(reader, terms, &at, category, rate, gathered_by_rate)? {
                sum = sum.checked_add(amount(reader, bt::DOCUMENT_LEVEL_CHARGE_AMOUNT, &at)?)?;
            }
        }
        let calculation = Calculation::TaxableAmount {
            category,
            rate: rate.filter(|_| gathered_by_rate),
        };
        Some((calculation, sum))
    })();
    against(reader, bt::VAT_CATEGORY_TAXABLE_AMOUNT, place, made, found);
}

#[cfg(test)]
mod tests {
    use rust_decimal::Decimal;

    use super::{Calculation, recalculate};
    use crate::conversion::{Problem, ProblemKind, Subject};
    use crate::draft::{Draft, DraftSource, Entry, Occurrence, Origin};
    use crate::numbers::{bg, bt};

    fn decimal(text: &str) -> Decimal {
        let Ok(number) = text.parse() else {
            unreachable!("{text} is no number")
        };
        number
    }

    fn at(group: u16, index: usize) -> Occurrence {
        Occurrence { group, index }
    }

    fn value(term: u16, within: &[Occurrence], text: &str) -> Entry {
        Entry::new(term, text, Origin::User).in_occurrences(within.to_vec())
    }

    /// A line of a quantity, a net price and a net amount.
    fn line(index: usize, quantity: &str, price: &str, net: &str) -> Vec<Entry> {
        let place = [at(bg::LINE, index)];
        vec![
            value(bt::INVOICED_QUANTITY, &place, quantity),
            value(bt::ITEM_NET_PRICE, &place, price),
            value(bt::INVOICE_LINE_NET_AMOUNT, &place, net),
        ]
    }

    /// What is named: the term, the calculation and the calculated amount.
    fn named(entries: Vec<Entry>, problems: &[Problem]) -> Vec<(u16, Calculation, String)> {
        named_of(entries, DraftSource::Pages, problems)
    }

    fn named_of(
        entries: Vec<Entry>,
        source: DraftSource,
        problems: &[Problem],
    ) -> Vec<(u16, Calculation, String)> {
        recalculate(&Draft { entries }, source, problems)
            .into_iter()
            .map(|difference| {
                (
                    difference.term,
                    difference.calculation,
                    difference.calculated.to_string(),
                )
            })
            .collect()
    }

    #[test]
    fn a_line_is_its_quantity_times_its_price() {
        let rows: [(&str, &str, &str, Option<&str>); 4] = [
            ("2", "10.00", "20.00", None),
            ("2", "10.00", "20.01", Some("20.00")),
            ("2", "10.00", "25.00", Some("20.00")),
            ("3", "3.333", "10.00", None),
        ];
        for (quantity, price, net, expected) in rows {
            let found = named(line(0, quantity, price, net), &[]);
            let expected: Vec<_> = expected
                .map(|made| {
                    let calculation = Calculation::LineNetAmount {
                        quantity: decimal(quantity),
                        price: decimal(price),
                        base_quantity: Decimal::ONE,
                        charges: Decimal::ZERO,
                        allowances: Decimal::ZERO,
                    };
                    (bt::INVOICE_LINE_NET_AMOUNT, calculation, made.to_owned())
                })
                .into_iter()
                .collect();
            assert_eq!(found, expected, "{quantity} × {price} = {net}");
        }
    }

    #[test]
    fn a_line_reckons_with_its_base_quantity_and_its_allowances() {
        let place = [at(bg::LINE, 0)];
        let mut based = line(0, "10", "10.00", "20.00");
        based.push(value(bt::ITEM_PRICE_BASE_QUANTITY, &place, "5"));
        assert_eq!(named(based, &[]), []);

        let mut reduced = line(0, "2", "10.00", "18.00");
        reduced.push(value(
            bt::INVOICE_LINE_ALLOWANCE_AMOUNT,
            &[at(bg::LINE, 0), at(bg::LINE_ALLOWANCE, 0)],
            "2.00",
        ));
        assert_eq!(named(reduced, &[]), []);
    }

    #[test]
    fn what_cannot_be_read_is_not_reckoned_with() {
        assert_eq!(named(line(0, "zwei", "10.00", "25.00"), &[]), []);

        let mut entries = line(0, "2", "10.00", "abc");
        entries.extend(line(1, "1", "5.00", "5.00"));
        entries.push(value(bt::SUM_OF_INVOICE_LINE_NET_AMOUNT, &[], "99.00"));
        assert_eq!(named(entries, &[]), []);
    }

    #[test]
    fn a_calculation_the_conversion_names_is_not_named_again() {
        let refused = Problem {
            subject: Subject::Term(bt::INVOICE_LINE_NET_AMOUNT),
            within: vec![at(bg::LINE, 0)],
            kind: ProblemKind::LineSignsDisagree,
        };
        assert_eq!(named(line(0, "2", "10.00", "-20.00"), &[refused]), []);
    }

    #[test]
    fn the_sums_are_held_against_their_parts() {
        let mut entries = line(0, "1", "10.00", "10.00");
        entries.extend(line(1, "1", "5.00", "5.00"));
        entries.push(value(bt::SUM_OF_INVOICE_LINE_NET_AMOUNT, &[], "16.00"));
        assert_eq!(
            named(entries, &[]),
            [(
                bt::SUM_OF_INVOICE_LINE_NET_AMOUNT,
                Calculation::LineNetSum,
                "15.00".to_owned()
            )]
        );
    }

    /// The total without VAT and the amount due, of a page and of an e-invoice
    /// alike, where nothing is taken off them.
    #[test]
    fn a_total_nothing_is_taken_off_is_held_against_its_parts() {
        let without_vat = bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT;
        let due = bt::AMOUNT_DUE_FOR_PAYMENT;
        let net = [
            (bt::SUM_OF_INVOICE_LINE_NET_AMOUNT, "100.00"),
            (bt::SUM_OF_CHARGES_ON_DOCUMENT_LEVEL, "5.00"),
            (without_vat, "100.00"),
        ];
        let gross = [
            (bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, "119.00"),
            (bt::ROUNDING_AMOUNT, "0.01"),
            (due, "119.00"),
        ];
        let allowances = bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL;
        let paid = bt::PAID_AMOUNT;
        let of = |values: &[(u16, &str)], more: &[Entry]| {
            let values = values.iter().map(|(term, text)| value(*term, &[], text));
            let entries: Vec<Entry> = values.chain(more.iter().cloned()).collect();
            let page = named_of(entries.clone(), DraftSource::Pages, &[]);
            assert_eq!(page, named_of(entries, DraftSource::Invoice, &[]));
            page
        };
        let none = Vec::new();
        let net_differs = vec![(
            without_vat,
            Calculation::TotalWithoutVat {
                lines: decimal("100.00"),
                charges: decimal("5.00"),
            },
            "105.00".to_owned(),
        )];
        let due_differs = vec![(
            due,
            Calculation::AmountDue {
                with_vat: decimal("119.00"),
                rounding: decimal("0.01"),
            },
            "119.01".to_owned(),
        )];
        assert_eq!(of(&net, &[]), net_differs);
        assert_eq!(of(&gross, &[]), due_differs);
        for zero in ["0", "0.00"] {
            assert_eq!(of(&net, &[value(allowances, &[], zero)]), net_differs);
            assert_eq!(of(&gross, &[value(paid, &[], zero)]), due_differs);
        }
        // Something taken off, or what is no amount.
        for text in ["5.00", "abc"] {
            assert_eq!(of(&net, &[value(allowances, &[], text)]), none);
            assert_eq!(of(&gross, &[value(paid, &[], text)]), none);
        }
        // They add up, with the other parts or without.
        let right = |mut values: [(u16, &'static str); 3], total| {
            values[2].1 = total;
            values
        };
        assert_eq!(of(&right(net, "105"), &[]), none);
        assert_eq!(of(&right(gross, "119.01"), &[]), none);
        assert_eq!(of(&[net[0], net[2]], &[]), none);
        assert_eq!(of(&[gross[0], gross[2]], &[]), none);
        // A part missing that the sum is made of.
        assert_eq!(of(&net[1..], &[]), none);
        assert_eq!(of(&gross[1..], &[]), none);
        let allowance = value(
            bt::DOCUMENT_LEVEL_ALLOWANCE_AMOUNT,
            &[at(bg::ALLOWANCE, 0)],
            "5.00",
        );
        assert_eq!(of(&net, &[allowance]), none);
        let charge = value(
            bt::DOCUMENT_LEVEL_CHARGE_AMOUNT,
            &[at(bg::CHARGE, 0)],
            "5.00",
        );
        assert_eq!(of(&[net[0], (without_vat, "105.00")], &[charge]), none);
    }

    /// A wrong part is named alone: the totals made of it may be right, and are
    /// held against their parts again once it is put right.
    #[test]
    fn a_total_is_not_held_against_a_part_that_is_named() {
        let terms = |entries: Vec<Entry>| -> Vec<u16> {
            named(entries, &[])
                .into_iter()
                .map(|(term, ..)| term)
                .collect()
        };
        let sum_of_lines = bt::SUM_OF_INVOICE_LINE_NET_AMOUNT;
        let allowances = bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL;
        let charges = bt::SUM_OF_CHARGES_ON_DOCUMENT_LEVEL;
        let without_vat = bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT;
        let vat = bt::INVOICE_TOTAL_VAT_AMOUNT;
        let with_vat = bt::INVOICE_TOTAL_AMOUNT_WITH_VAT;
        let due = bt::AMOUNT_DUE_FOR_PAYMENT;
        let top = |values: &[(u16, &str)]| -> Vec<Entry> {
            let values = values.iter();
            values.map(|(term, text)| value(*term, &[], text)).collect()
        };
        let beside = |more: Vec<Entry>, values: &[(u16, &str)]| [more, top(values)].concat();
        let allowance = vec![value(
            bt::DOCUMENT_LEVEL_ALLOWANCE_AMOUNT,
            &[at(bg::ALLOWANCE, 0)],
            "5.00",
        )];
        let charge = vec![value(
            bt::DOCUMENT_LEVEL_CHARGE_AMOUNT,
            &[at(bg::CHARGE, 0)],
            "5.00",
        )];
        let of_allowance = [
            (sum_of_lines, "100"),
            (allowances, "0"),
            (without_vat, "95"),
        ];
        assert_eq!(terms(beside(allowance, &of_allowance)), [allowances]);
        let of_charge = [(sum_of_lines, "100"), (charges, "0"), (without_vat, "105")];
        assert_eq!(terms(beside(charge, &of_charge)), [charges]);
        let of_lines = [(sum_of_lines, "100"), (without_vat, "95")];
        let lines = line(0, "1", "95", "95");
        assert_eq!(terms(beside(lines.clone(), &of_lines)), [sum_of_lines]);
        // The part put right, the total is held against it again.
        let right = [(sum_of_lines, "95"), (without_vat, "100")];
        assert_eq!(terms(beside(lines, &right)), [without_vat]);
        // The same of the totals above it.
        let net = (without_vat, "90");
        let tax = (vat, "19");
        let gross = (with_vat, "119");
        assert_eq!(
            terms(top(&[(sum_of_lines, "100"), net, tax, gross])),
            [without_vat]
        );
        assert_eq!(
            terms(top(&[
                (without_vat, "100"),
                tax,
                (with_vat, "120"),
                (due, "119")
            ])),
            [with_vat]
        );
        assert_eq!(terms(top(&[gross, (due, "120")])), [due]);
    }

    #[test]
    fn an_allowance_printed_with_a_minus_is_reckoned_as_the_conversion_settles_it() {
        let mut entries = line(0, "1", "100.00", "100.00");
        entries.extend([
            value(bt::SUM_OF_INVOICE_LINE_NET_AMOUNT, &[], "100.00"),
            value(bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL, &[], "-5.00"),
            value(bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, &[], "95.00"),
            value(
                bt::DOCUMENT_LEVEL_ALLOWANCE_AMOUNT,
                &[at(bg::ALLOWANCE, 0)],
                "5.00",
            ),
        ]);
        assert_eq!(named(entries, &[]), []);
    }

    #[test]
    fn allowances_whose_sign_stays_open_are_not_reckoned_with() {
        let mut entries = line(0, "1", "100.00", "100.00");
        let first = [at(bg::LINE, 0)];
        let allowance = [at(bg::ALLOWANCE, 0)];
        let breakdown = [at(bg::VAT_BREAKDOWN, 0)];
        entries.extend([
            value(bt::INVOICED_ITEM_VAT_CATEGORY_CODE, &first, "S"),
            value(bt::INVOICED_ITEM_VAT_RATE, &first, "19"),
            value(bt::SUM_OF_INVOICE_LINE_NET_AMOUNT, &[], "100.00"),
            value(bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL, &[], "5.00"),
            value(bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, &[], "97.00"),
            value(bt::DOCUMENT_LEVEL_ALLOWANCE_AMOUNT, &allowance, "5.00"),
            value(
                bt::DOCUMENT_LEVEL_ALLOWANCE_VAT_CATEGORY_CODE,
                &allowance,
                "S",
            ),
            value(bt::DOCUMENT_LEVEL_ALLOWANCE_VAT_RATE, &allowance, "19"),
            value(bt::VAT_CATEGORY_CODE, &breakdown, "S"),
            value(bt::VAT_CATEGORY_RATE, &breakdown, "19"),
            value(bt::VAT_CATEGORY_TAXABLE_AMOUNT, &breakdown, "97.00"),
            value(bt::VAT_CATEGORY_TAX_AMOUNT, &breakdown, "18.43"),
        ]);
        let refused = Problem {
            subject: Subject::Term(bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL),
            within: Vec::new(),
            kind: ProblemKind::TotalsDoNotAddUp,
        };
        assert_eq!(named(entries, &[refused]), []);
    }

    #[test]
    fn the_tax_of_a_rate_is_held_exactly() {
        let place = [at(bg::VAT_BREAKDOWN, 0)];
        let breakdown = |tax: &str| {
            vec![
                value(bt::VAT_CATEGORY_TAXABLE_AMOUNT, &place, "100.00"),
                value(bt::VAT_CATEGORY_RATE, &place, "19"),
                value(bt::VAT_CATEGORY_TAX_AMOUNT, &place, tax),
            ]
        };
        assert_eq!(named(breakdown("19.00"), &[]), []);
        assert_eq!(
            named(breakdown("19.01"), &[]),
            [(
                bt::VAT_CATEGORY_TAX_AMOUNT,
                Calculation::TaxAmount {
                    taxable: decimal("100.00"),
                    rate: decimal("19"),
                },
                "19.00".to_owned()
            )]
        );
        let without_rate = vec![
            value(bt::VAT_CATEGORY_TAXABLE_AMOUNT, &place, "100.00"),
            value(bt::VAT_CATEGORY_TAX_AMOUNT, &place, "7.00"),
        ];
        assert_eq!(named(without_rate, &[]), []);
    }

    /// Two lines of two categories, and a breakdown of each.
    fn two_categories(zero_rated_taxable: &str, second_line_category: Option<&str>) -> Vec<Entry> {
        let mut entries = line(0, "1", "100.00", "100.00");
        entries.extend(line(1, "1", "50.00", "50.00"));
        let first = [at(bg::LINE, 0)];
        let second = [at(bg::LINE, 1)];
        entries.extend([
            value(bt::INVOICED_ITEM_VAT_CATEGORY_CODE, &first, "S"),
            value(bt::INVOICED_ITEM_VAT_RATE, &first, "19"),
            value(bt::INVOICED_ITEM_VAT_RATE, &second, "0"),
        ]);
        if let Some(category) = second_line_category {
            entries.push(value(
                bt::INVOICED_ITEM_VAT_CATEGORY_CODE,
                &second,
                category,
            ));
        }
        for (index, (category, rate, taxable, tax)) in [
            ("S", "19", "100.00", "19.00"),
            ("Z", "0", zero_rated_taxable, "0.00"),
        ]
        .into_iter()
        .enumerate()
        {
            let place = [at(bg::VAT_BREAKDOWN, index)];
            entries.extend([
                value(bt::VAT_CATEGORY_CODE, &place, category),
                value(bt::VAT_CATEGORY_RATE, &place, rate),
                value(bt::VAT_CATEGORY_TAXABLE_AMOUNT, &place, taxable),
                value(bt::VAT_CATEGORY_TAX_AMOUNT, &place, tax),
            ]);
        }
        entries
    }

    // The table of a draft made from an e-invoice, row by row.
    #[test]
    fn no_sign_of_an_e_invoice_is_taken_otherwise() {
        let of = |entries| -> Vec<(u16, String)> {
            named_of(entries, DraftSource::Invoice, &[])
                .into_iter()
                .map(|(term, _, calculated)| (term, calculated))
                .collect()
        };
        assert_eq!(
            of(line(0, "-2", "10.00", "20.00")),
            [(bt::INVOICE_LINE_NET_AMOUNT, "-20.00".to_owned())]
        );
        let allowed = |sum: &str, without_vat: &str| {
            let place = [at(bg::ALLOWANCE, 0)];
            vec![
                value(bt::SUM_OF_INVOICE_LINE_NET_AMOUNT, &[], "100.00"),
                value(bt::DOCUMENT_LEVEL_ALLOWANCE_AMOUNT, &place, "5.00"),
                value(bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL, &[], sum),
                value(bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, &[], without_vat),
            ]
        };
        assert_eq!(of(allowed("5.00", "95.00")), []);
        assert_eq!(
            of(allowed("-5.00", "105.00")),
            [(bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL, "5.00".to_owned())]
        );
        assert_eq!(of(allowed("-5.00", "95.00")), []);
        let taken_of = |base: &str, amount: &str| {
            let place = [at(bg::ALLOWANCE, 0)];
            vec![
                value(bt::DOCUMENT_LEVEL_ALLOWANCE_BASE_AMOUNT, &place, base),
                value(bt::DOCUMENT_LEVEL_ALLOWANCE_PERCENTAGE, &place, "10"),
                value(bt::DOCUMENT_LEVEL_ALLOWANCE_AMOUNT, &place, amount),
            ]
        };
        assert_eq!(of(taken_of("100.00", "10.00")), []);
        assert_eq!(of(taken_of("-100.00", "-10.00")), []);
        assert_eq!(
            of(taken_of("100.00", "-10.00")),
            [(bt::DOCUMENT_LEVEL_ALLOWANCE_AMOUNT, "10.00".to_owned())]
        );
        assert_eq!(named(taken_of("100.00", "-10.00"), &[]), []);
    }

    #[test]
    fn the_taxable_amount_of_a_category_is_the_sum_of_its_lines() {
        assert_eq!(named(two_categories("50.00", Some("Z")), &[]), []);
        let found = recalculate(
            &Draft {
                entries: two_categories("40.00", Some("Z")),
            },
            DraftSource::Pages,
            &[],
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].term, bt::VAT_CATEGORY_TAXABLE_AMOUNT);
        assert_eq!(found[0].within, [at(bg::VAT_BREAKDOWN, 1)]);
        assert_eq!(found[0].calculated.to_string(), "50.00");
        // A line without a category: nothing can be gathered.
        assert_eq!(named(two_categories("40.00", None), &[]), []);
    }

    #[test]
    fn a_breakdown_of_transferred_vat_is_not_gathered() {
        let place = [at(bg::VAT_BREAKDOWN, 0)];
        let entries = vec![
            value(bt::VAT_CATEGORY_CODE, &place, "B"),
            value(bt::VAT_CATEGORY_TAXABLE_AMOUNT, &place, "70.00"),
        ];
        assert_eq!(named(entries, &[]), []);
    }

    #[test]
    fn an_allowance_is_its_base_amount_times_its_percentage_whatever_its_sign() {
        let place = [at(bg::ALLOWANCE, 0)];
        for written in ["20.00", "-20.00"] {
            let entries = vec![
                value(bt::DOCUMENT_LEVEL_ALLOWANCE_AMOUNT, &place, written),
                value(bt::DOCUMENT_LEVEL_ALLOWANCE_BASE_AMOUNT, &place, "200.00"),
                value(bt::DOCUMENT_LEVEL_ALLOWANCE_PERCENTAGE, &place, "10"),
            ];
            assert_eq!(named(entries, &[]), [], "{written}");
        }
    }

    #[test]
    fn a_credit_note_with_every_amount_negative_adds_up_as_the_invoice() {
        let mut entries = line(0, "-2", "10.00", "-20.00");
        entries.extend([
            value(bt::SUM_OF_INVOICE_LINE_NET_AMOUNT, &[], "-20.00"),
            value(bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, &[], "-20.00"),
            value(bt::INVOICE_TOTAL_VAT_AMOUNT, &[], "-3.80"),
            value(bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, &[], "-23.80"),
        ]);
        assert_eq!(named(entries, &[]), []);
    }
}
