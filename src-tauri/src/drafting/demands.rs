// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The places at which the rules of a profile demand a value the draft
//! lacks, after the table of the rules ([`doc2einvoice_validation::DUTIES`]):
//! a value demanded in every invoice, or in every occurrence of a group the
//! draft has. The form shows each as an empty field, so that what an invoice
//! needs is seen before it is checked. A demand under a condition is not
//! among them.

use std::collections::BTreeSet;

use doc2einvoice_model::{
    Entry, Occurrence, bt, group_by_number, group_chain, stands_at, term_by_number,
};
use doc2einvoice_validation::{Duty, Need, Profile, Subject, duties_under};

use super::edit::Slot;

/// Of the values a rule is met by, the one shown where none is given, before
/// the order of the rule: the seller's VAT identifier (BT-31), which most
/// invoices carry, rather than the seller's identifier or tax number.
const PREFERRED: &[u16] = &[bt::SELLER_VAT_IDENTIFIER];

/// An occurrence of a group in the draft: its number, and the occurrences of
/// the repeatable groups it stands in, itself among them where it repeats.
type Present = (u16, Vec<Occurrence>);

/// The places of the draft at which a rule of `profile` demands a value and
/// none is given, in the order of the places.
///
/// | Draft and profile                             | Places                         |
/// |-----------------------------------------------|--------------------------------|
/// | empty, EN 16931                               | every term demanded in every   |
/// |                                               | invoice, such as BT-1 and      |
/// |                                               | BT-27; those of a group the    |
/// |                                               | invoice always has (BT-40 in   |
/// |                                               | BG-5)                          |
/// | empty, XRechnung                              | those as well as its own, such |
/// |                                               | as BT-37 and BT-38             |
/// | a value at a demanded place                   | not that place                 |
/// | an occurrence of a repeatable group (a line)  | the terms demanded in it, at   |
/// |                                               | that occurrence                |
/// | no occurrence of a repeatable group           | nothing in it: the lack of the |
/// |                                               | group is a problem of its own  |
/// | a rule met by one of several values, none     | one place: BT-31 where it is   |
/// | given                                         | among them, else the first the |
/// |                                               | rule names                     |
/// | one of those values given                     | none of them                   |
/// | a demand under a condition                    | none                           |
/// | a demand of the other profile alone           | none                           |
#[must_use]
pub fn demanded_places(entries: &[Entry], profile: Profile) -> Vec<Slot> {
    let given: BTreeSet<Slot> = entries
        .iter()
        .map(|entry| Slot {
            term: entry.term,
            within: entry.within.clone(),
        })
        .collect();
    let duties: Vec<&Duty> = duties_under(profile).collect();
    let present = present_groups(entries, &duties);
    let mut places = BTreeSet::new();
    let mut alternatives_seen = BTreeSet::new();
    for duty in &duties {
        let Subject::Term(term) = duty.subject else {
            continue;
        };
        for within in occurrences_of(duty.need, &present) {
            let place = |term: u16| Slot {
                term,
                within: within.clone(),
            };
            if stands_at(term, &within).is_err() {
                continue;
            }
            if duty.or.is_empty() {
                places.insert(place(term));
                continue;
            }
            let Some(mut terms) = terms_of(duty.or) else {
                continue;
            };
            terms.insert(0, term);
            if !alternatives_seen.insert((duty.rule, within.clone()))
                || terms.iter().any(|each| given.contains(&place(*each)))
            {
                continue;
            }
            let chosen = PREFERRED
                .iter()
                .copied()
                .find(|preferred| terms.contains(preferred))
                .unwrap_or(term);
            places.insert(place(chosen));
        }
    }
    places
        .into_iter()
        .filter(|place| !given.contains(place))
        .collect()
}

/// The occurrences a demand holds in: the invoice for a demand in every
/// invoice, each occurrence of its group the draft has for one in a group,
/// none for one under a condition.
fn occurrences_of(need: Need, present: &BTreeSet<Present>) -> Vec<Vec<Occurrence>> {
    match need {
        Need::Always => vec![Vec::new()],
        Need::InGroup(group) => present
            .iter()
            .filter(|(number, _)| *number == group)
            .map(|(_, within)| within.clone())
            .collect(),
        Need::When => Vec::new(),
    }
}

/// The terms among `subjects`, if all are terms: a choice that takes a group
/// is left to the user.
fn terms_of(subjects: &[Subject]) -> Option<Vec<u16>> {
    subjects
        .iter()
        .map(|subject| match subject {
            Subject::Term(term) => Some(*term),
            Subject::Group(_) => None,
        })
        .collect()
}

/// The occurrences of groups the draft has: those its values stand in, and
/// those a rule demands of it, a group within a group demanded as well. A
/// repeatable group is never demanded here: how many it takes is the
/// draft's to say, and its lack is a problem of its own.
fn present_groups(entries: &[Entry], duties: &[&Duty]) -> BTreeSet<Present> {
    let mut present = BTreeSet::new();
    for entry in entries {
        let Some(term) = term_by_number(entry.term) else {
            continue;
        };
        let mut repeated = 0;
        for group in group_chain(term.group) {
            if group.repeatable {
                repeated += 1;
            }
            if let Some(within) = entry.within.get(..repeated) {
                present.insert((group.number, within.to_vec()));
            }
        }
    }
    for duty in duties {
        if let (Need::Always, Subject::Group(group), true) =
            (duty.need, duty.subject, duty.or.is_empty())
        {
            let chain = group_chain(Some(group));
            if chain.iter().all(|each| !each.repeatable) {
                present.extend(chain.iter().map(|each| (each.number, Vec::new())));
            }
        }
    }
    // A group demanded in a group the draft has stands where that one does;
    // it may in turn hold one, so this goes on until nothing is added.
    loop {
        let added: Vec<Present> = duties
            .iter()
            .filter(|duty| duty.or.is_empty())
            .filter_map(|duty| match (duty.need, duty.subject) {
                (Need::InGroup(outer), Subject::Group(inner)) => Some((outer, inner)),
                _ => None,
            })
            .filter(|(_, inner)| group_by_number(*inner).is_some_and(|group| !group.repeatable))
            .flat_map(|(outer, inner)| {
                present
                    .iter()
                    .filter(move |(number, _)| *number == outer)
                    .map(move |(_, within)| (inner, within.clone()))
            })
            .filter(|occurrence| !present.contains(occurrence))
            .collect();
        if added.is_empty() {
            return present;
        }
        present.extend(added);
    }
}

#[cfg(test)]
mod tests {
    use doc2einvoice_model::{Entry, Occurrence, Origin, bg, bt};
    use doc2einvoice_validation::Profile;

    use super::{Slot, demanded_places};

    /// The terms of the places at the invoice itself.
    fn of_invoice(places: &[Slot]) -> Vec<u16> {
        places
            .iter()
            .filter(|place| place.within.is_empty())
            .map(|place| place.term)
            .collect()
    }

    fn line(index: usize) -> Vec<Occurrence> {
        vec![Occurrence {
            group: bg::LINE,
            index,
        }]
    }

    fn value(term: u16, within: Vec<Occurrence>) -> Entry {
        Entry::new(term, "value", Origin::User).in_occurrences(within)
    }

    #[test]
    fn an_empty_draft_lacks_what_every_invoice_needs() {
        let places = of_invoice(&demanded_places(&[], Profile::En16931));
        for term in [
            bt::INVOICE_NUMBER,
            bt::INVOICE_ISSUE_DATE,
            bt::INVOICE_TYPE_CODE,
            bt::INVOICE_CURRENCY_CODE,
            bt::SPECIFICATION_IDENTIFIER,
            bt::SELLER_NAME,
            bt::BUYER_NAME,
            bt::SUM_OF_INVOICE_LINE_NET_AMOUNT,
            bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT,
            bt::INVOICE_TOTAL_AMOUNT_WITH_VAT,
            bt::AMOUNT_DUE_FOR_PAYMENT,
        ] {
            assert!(places.contains(&term), "BT-{term}");
        }
        // The seller's and the buyer's address are always there: their
        // country is demanded in them.
        assert!(places.contains(&bt::SELLER_COUNTRY_CODE));
        assert!(places.contains(&bt::BUYER_COUNTRY_CODE));
        // What only XRechnung demands is not demanded under EN 16931.
        assert!(!places.contains(&bt::SELLER_CITY));
        assert!(!places.contains(&bt::BUYER_REFERENCE));
    }

    #[test]
    fn xrechnung_demands_its_own_as_well() {
        let places = of_invoice(&demanded_places(&[], Profile::XRechnung));
        for term in [
            bt::SELLER_CITY,
            bt::SELLER_POST_CODE,
            bt::SELLER_CONTACT_POINT,
            bt::SELLER_CONTACT_TELEPHONE_NUMBER,
            bt::SELLER_CONTACT_EMAIL_ADDRESS,
            bt::BUYER_CITY,
            bt::BUYER_POST_CODE,
            bt::BUYER_REFERENCE,
            bt::SELLER_ELECTRONIC_ADDRESS,
            bt::BUYER_ELECTRONIC_ADDRESS,
            bt::SELLER_NAME,
            bt::SELLER_COUNTRY_CODE,
        ] {
            assert!(places.contains(&term), "BT-{term}");
        }
        // Its payment instructions are always there, and their means demanded.
        assert!(places.contains(&bt::PAYMENT_MEANS_TYPE_CODE));
    }

    #[test]
    fn a_place_that_holds_a_value_is_not_demanded() {
        let entries = [value(bt::SELLER_NAME, Vec::new())];
        let places = of_invoice(&demanded_places(&entries, Profile::En16931));
        assert!(!places.contains(&bt::SELLER_NAME));
    }

    #[test]
    fn of_several_values_one_is_shown_and_the_vat_identifier_first() {
        let places = of_invoice(&demanded_places(&[], Profile::En16931));
        assert!(places.contains(&bt::SELLER_VAT_IDENTIFIER));
        assert!(!places.contains(&bt::SELLER_IDENTIFIER));
        assert!(!places.contains(&bt::SELLER_LEGAL_REGISTRATION_IDENTIFIER));
        // Once one of them is given, none is demanded.
        let given = [value(bt::SELLER_IDENTIFIER, Vec::new())];
        let places = of_invoice(&demanded_places(&given, Profile::En16931));
        assert!(!places.contains(&bt::SELLER_VAT_IDENTIFIER));
        assert!(!places.contains(&bt::SELLER_IDENTIFIER));
    }

    #[test]
    fn a_line_demands_its_terms_at_that_line_alone() {
        let entries = [value(bt::ITEM_NAME, line(0))];
        let places = demanded_places(&entries, Profile::En16931);
        let at = |within: Vec<Occurrence>| -> Vec<u16> {
            places
                .iter()
                .filter(|place| place.within == within)
                .map(|place| place.term)
                .collect()
        };
        for term in [
            bt::INVOICE_LINE_IDENTIFIER,
            bt::INVOICED_QUANTITY,
            bt::INVOICED_QUANTITY_UNIT_OF_MEASURE_CODE,
            bt::INVOICE_LINE_NET_AMOUNT,
            bt::ITEM_NET_PRICE,
            bt::INVOICED_ITEM_VAT_CATEGORY_CODE,
        ] {
            assert!(at(line(0)).contains(&term), "BT-{term}");
        }
        assert!(!at(line(0)).contains(&bt::ITEM_NAME));
        assert!(at(line(1)).is_empty());
    }

    #[test]
    fn no_repeatable_group_is_demanded_where_the_draft_has_none() {
        let places = demanded_places(&[], Profile::En16931);
        assert!(places.iter().all(|place| place.within.is_empty()));
    }

    #[test]
    fn a_demand_under_a_condition_is_not_among_them() {
        // A line of category S: BR-S-02 demands the seller's VAT identifier,
        // under a condition; BR-CO-26 demands one of three in every invoice.
        // Given the seller's identifier, only the condition would demand BT-31.
        let entries = [
            value(bt::SELLER_IDENTIFIER, Vec::new()),
            value(bt::ITEM_NAME, line(0)),
            value(bt::INVOICED_ITEM_VAT_CATEGORY_CODE, line(0)),
        ];
        let places = of_invoice(&demanded_places(&entries, Profile::En16931));
        assert!(!places.contains(&bt::SELLER_VAT_IDENTIFIER));
    }
}
