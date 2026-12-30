// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The signs of the values a page prints with a minus or without one, as
//! the totals of the page settle them: the sum of allowances, the paid
//! amount, the single allowances and what each is taken of. The builder
//! reads an invoice with them, and the recalculation reckons with the same
//! signs, so that the two never settle a value apart.

use rust_decimal::Decimal;

use crate::draft::DraftSource;

/// What the totals say about the sign of a value they are made with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Sign {
    /// The value stands as the draft holds it.
    AsWritten,
    /// The value stands with the other sign.
    Reversed,
    /// Neither sign makes the totals add up.
    Unsettled,
}

impl Sign {
    /// The sign settled by the totals, as the source of the draft lets it
    /// stand: a value of an e-invoice is never taken with another sign, so
    /// totals that add up with that one alone do not add up.
    ///
    /// | Settled by the totals | Pages      | E-invoice  |
    /// |-----------------------|------------|------------|
    /// | as written            | as written | as written |
    /// | reversed              | reversed   | unsettled  |
    /// | unsettled             | unsettled  | unsettled  |
    pub(super) const fn of(self, source: DraftSource) -> Self {
        match (source, self) {
            (DraftSource::Invoice, Self::Reversed) => Self::Unsettled,
            (DraftSource::Invoice | DraftSource::Pages, sign) => sign,
        }
    }
}

/// The sign of a value that is taken off a sum, settled by the result the
/// page prints: `result = sum - value`.
///
/// Many pages print the sum of allowances and the paid amount with a minus,
/// and the standard takes both off as positive values. Which way a page
/// means its value is read from its own totals, and from nothing else: the
/// value is reversed only where the reversed one alone makes them add up.
/// Each number is given as the draft holds it, before the signs of a credit
/// note are reversed; reversing all of them leaves the outcome as it is.
///
/// | Value        | Adds up as written | Adds up reversed | Sign       |
/// |--------------|--------------------|------------------|------------|
/// | zero         | either             | either           | as written |
/// | not zero     | yes                | no               | as written |
/// | not zero     | no                 | yes              | reversed   |
/// | not zero     | no                 | no               | unsettled  |
/// | not zero     | yes                | yes              | cannot be: the two differ by twice the value |
/// | none         | not asked          | not asked        | as written: nothing to settle |
/// | any, without a result or a sum | not asked | not asked | as written: what is missing is named where it is read |
/// | any, one of the three being no amount | not asked | not asked | as written: it is named where it is read |
/// | any, the sum less or plus the value being beyond what a number holds | not asked | not asked | as written: nothing is settled |
pub(super) fn sign_by_totals(
    result: Option<Decimal>,
    sum: Option<Decimal>,
    value: Option<Decimal>,
) -> Sign {
    let (Some(result), Some(sum), Some(value)) = (result, sum, value) else {
        return Sign::AsWritten;
    };
    if value.is_zero() {
        return Sign::AsWritten;
    }
    let (Some(as_written), Some(reversed)) = (sum.checked_sub(value), sum.checked_add(value))
    else {
        return Sign::AsWritten;
    };
    if result == as_written {
        Sign::AsWritten
    } else if result == reversed {
        Sign::Reversed
    } else {
        Sign::Unsettled
    }
}

/// The sum of numbers a draft holds: none where one of them is none, and
/// none where the sum is beyond what a number holds. A draft may hold any
/// number, and what cannot be reckoned with settles nothing.
pub(super) fn sum_of(numbers: impl IntoIterator<Item = Option<Decimal>>) -> Option<Decimal> {
    numbers
        .into_iter()
        .try_fold(Decimal::ZERO, |sum, number| sum.checked_add(number?))
}

/// The sign of the single allowances, settled by their sum: the sum of
/// allowances is the sum of every allowance (BR-CO-11).
///
/// A page that prints its sum of allowances with a minus mostly prints each
/// allowance the same way. They are reversed all together, and only where
/// that alone makes them give their sum, taken with the sign the totals
/// settled for it. Both numbers are given as the draft holds them.
///
/// | Sum of allowances | The allowances sum to          | Sign       |
/// |-------------------|--------------------------------|------------|
/// | a number          | the same                       | as written |
/// | a number          | the same with the other sign   | reversed   |
/// | zero              | zero                           | as written |
/// | a number          | another amount                 | as written: left to the rule |
/// | none              | anything                       | as written: nothing to hold them against |
/// | any               | nothing, one of them being no amount | as written: it is named where it is read |
/// | any               | nothing, their sum being beyond what a number holds | as written: nothing is settled |
/// | any, of an e-invoice | anything                    | as written: a sum with the other sign is named as differing |
pub(super) fn sign_by_sum(
    source: DraftSource,
    sum: Option<Decimal>,
    parts: Option<Decimal>,
) -> Sign {
    match (sum, parts) {
        (Some(sum), Some(parts))
            if source == DraftSource::Pages && parts != sum && -parts == sum =>
        {
            Sign::Reversed
        }
        _ => Sign::AsWritten,
    }
}

/// The sign of the amount an allowance is taken of, given the sign settled
/// for the allowance: it is reversed with its allowance only where the page
/// prints both with the same sign. Both numbers are given as the draft holds
/// them.
///
/// | Allowance says | Allowance | Taken of | Sign of what it is taken of |
/// |----------------|-----------|----------|-----------------------------|
/// | reversed       | -10       | -100     | reversed: printed like its allowance |
/// | reversed       | -10       | 100      | as written: it carries no minus to take away |
/// | reversed       | 10        | -100     | as written: likewise, the other way round |
/// | reversed       | -10       | 0        | as written: zero has no sign |
/// | reversed       | none      | 100      | as written: nothing to hold it against |
/// | reversed       | -10       | none     | as written: there is none |
/// | as written     | any       | any      | as written                  |
/// | unsettled      | any       | any      | unsettled, which is read as written |
pub(super) fn base_sign(allowance: Sign, amount: Option<Decimal>, base: Option<Decimal>) -> Sign {
    let alike = matches!(
        (amount, base),
        (Some(amount), Some(base))
            if !amount.is_zero()
                && !base.is_zero()
                && amount.is_sign_negative() == base.is_sign_negative()
    );
    match allowance {
        Sign::Reversed if !alike => Sign::AsWritten,
        sign => sign,
    }
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use rust_decimal::Decimal;

    use super::{Sign, base_sign, sign_by_sum, sign_by_totals, sum_of};
    use crate::draft::DraftSource;

    fn decimal(text: &str) -> Option<Decimal> {
        Decimal::from_str(text).ok()
    }

    #[test]
    fn the_sign_a_value_takes_from_its_totals_follows_its_table() {
        // The result, the sum the value is taken off, the value.
        let table = [
            (("100", "100", "0"), Sign::AsWritten),
            (("90", "100", "-0.00"), Sign::AsWritten),
            (("90", "100", "10"), Sign::AsWritten),
            (("90", "100", "-10"), Sign::Reversed),
            (("110", "100", "-10"), Sign::AsWritten),
            (("110", "100", "10"), Sign::Reversed),
            (("-90", "-100", "-10"), Sign::AsWritten),
            (("-90", "-100", "10"), Sign::Reversed),
            (("95", "100", "10"), Sign::Unsettled),
            (("95", "100", "-10"), Sign::Unsettled),
            (("90.00", "100", "10.0"), Sign::AsWritten),
            (("90", "100", "10.001"), Sign::Unsettled),
        ];
        for ((result, sum, value), expected) in table {
            assert_eq!(
                sign_by_totals(decimal(result), decimal(sum), decimal(value)),
                expected,
                "{result} = {sum} - {value}"
            );
        }
        // A sum less or plus its value that no number holds settles nothing,
        // also where the other of the two would give the result.
        let most = Some(Decimal::MAX);
        let least = Some(Decimal::MIN);
        assert_eq!(sign_by_totals(decimal("0"), most, most), Sign::AsWritten);
        assert_eq!(sign_by_totals(decimal("0"), least, most), Sign::AsWritten);
        assert_eq!(sign_by_totals(decimal("0"), most, least), Sign::AsWritten);
        // Nothing is settled without all three numbers.
        let ten = decimal("10");
        assert_eq!(sign_by_totals(None, ten, ten), Sign::AsWritten);
        assert_eq!(sign_by_totals(ten, None, ten), Sign::AsWritten);
        assert_eq!(sign_by_totals(ten, ten, None), Sign::AsWritten);
    }

    #[test]
    fn a_sign_stands_as_the_source_of_the_draft_lets_it() {
        for (settled, of_invoice) in [
            (Sign::AsWritten, Sign::AsWritten),
            (Sign::Reversed, Sign::Unsettled),
            (Sign::Unsettled, Sign::Unsettled),
        ] {
            assert_eq!(settled.of(DraftSource::Pages), settled);
            assert_eq!(settled.of(DraftSource::Invoice), of_invoice);
        }
    }

    #[test]
    fn a_sum_is_none_where_a_number_is_missing_or_it_holds_no_number() {
        let most = Some(Decimal::MAX);
        assert_eq!(sum_of([decimal("1"), decimal("2.5")]), decimal("3.5"));
        assert_eq!(sum_of([]), decimal("0"));
        assert_eq!(sum_of([decimal("1"), None]), None);
        assert_eq!(sum_of([most, decimal("1")]), None);
        assert_eq!(sum_of([most, most]), None);
        assert_eq!(sum_of([Some(Decimal::MIN), Some(Decimal::MIN)]), None);
        // What is beyond a number in between is none, whatever follows.
        assert_eq!(sum_of([most, most, Some(Decimal::MIN)]), None);
    }

    #[test]
    fn the_sign_allowances_take_from_their_sum_follows_its_table() {
        // The sum of allowances, what the allowances sum to.
        let table = [
            ((Some("10"), Some("10")), Sign::AsWritten),
            ((Some("10"), Some("-10")), Sign::Reversed),
            ((Some("-10"), Some("10")), Sign::Reversed),
            ((Some("-10"), Some("-10")), Sign::AsWritten),
            ((Some("0"), Some("0")), Sign::AsWritten),
            ((Some("0"), Some("-0.00")), Sign::AsWritten),
            ((Some("10"), Some("4")), Sign::AsWritten),
            ((Some("10"), Some("-4")), Sign::AsWritten),
            ((None, Some("-10")), Sign::AsWritten),
            ((Some("10"), None), Sign::AsWritten),
        ];
        for ((sum, parts), expected) in table {
            assert_eq!(
                sign_by_sum(
                    DraftSource::Pages,
                    sum.and_then(decimal),
                    parts.and_then(decimal)
                ),
                expected,
                "{sum:?} {parts:?}"
            );
            assert_eq!(
                sign_by_sum(
                    DraftSource::Invoice,
                    sum.and_then(decimal),
                    parts.and_then(decimal)
                ),
                Sign::AsWritten,
                "{sum:?} {parts:?}"
            );
        }
    }

    #[test]
    fn the_sign_of_what_an_allowance_is_taken_of_follows_its_table() {
        // What the allowance says, the allowance, what it is taken of.
        let table = [
            ((Sign::Reversed, Some("-10"), Some("-100")), Sign::Reversed),
            ((Sign::Reversed, Some("10"), Some("100")), Sign::Reversed),
            ((Sign::Reversed, Some("-10"), Some("100")), Sign::AsWritten),
            ((Sign::Reversed, Some("10"), Some("-100")), Sign::AsWritten),
            ((Sign::Reversed, Some("-10"), Some("0")), Sign::AsWritten),
            (
                (Sign::Reversed, Some("-10"), Some("-0.00")),
                Sign::AsWritten,
            ),
            ((Sign::Reversed, None, Some("100")), Sign::AsWritten),
            ((Sign::Reversed, Some("-10"), None), Sign::AsWritten),
            (
                (Sign::AsWritten, Some("-10"), Some("-100")),
                Sign::AsWritten,
            ),
            ((Sign::AsWritten, Some("-10"), Some("100")), Sign::AsWritten),
            (
                (Sign::Unsettled, Some("-10"), Some("-100")),
                Sign::Unsettled,
            ),
            ((Sign::Unsettled, Some("-10"), Some("100")), Sign::Unsettled),
        ];
        for ((allowance, amount, base), expected) in table {
            assert_eq!(
                base_sign(allowance, amount.and_then(decimal), base.and_then(decimal)),
                expected,
                "{allowance:?} {amount:?} {base:?}"
            );
        }
    }
}
