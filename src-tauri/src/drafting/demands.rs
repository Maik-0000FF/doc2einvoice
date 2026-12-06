// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The places at which the rules of a profile demand a value the draft
//! lacks, after the table of the rules ([`doc2einvoice_validation::DUTIES`]):
//! a value demanded in every invoice, in every occurrence of a group the
//! draft has, or under a condition the draft meets. The form shows each as
//! an empty field, so that what an invoice needs is seen before it is
//! checked.

use std::collections::BTreeSet;

use doc2einvoice_model::{
    Entry, Group, Occurrence, bt, group_by_number, group_chain, repeatable_groups, stands_at,
    term_by_number,
};
use doc2einvoice_validation::{
    Condition, Duty, Need, Profile, Subject, condition_of, duties_under,
};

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
/// | given                                         | among them, else the first     |
/// |                                               | term the rule names            |
/// | one of those values given, or a value in a    | none of them                   |
/// | group among them                              |                                |
/// | a demand under a condition the draft meets    | as a demand without one, at    |
/// |                                               | the occurrence the condition   |
/// |                                               | holds in where the term stands |
/// |                                               | there (see [`contexts_of`])    |
/// | a demand under a condition it does not meet   | none                           |
/// | a demand of the other profile alone           | none                           |
/// | a value the profile gives itself: BT-24, and  | none: the draft holds no value |
/// | BT-23 under XRechnung                         | of its own there               |
#[must_use]
pub fn demanded_places(entries: &[Entry], profile: Profile) -> Vec<Slot> {
    let given: BTreeSet<Slot> = entries
        .iter()
        .map(|entry| Slot {
            term: entry.term,
            within: entry.within.clone(),
        })
        .collect();
    let valued = groups_of_values(entries);
    let duties: Vec<&Duty> = duties_under(profile).collect();
    let present = present_groups(entries, &duties, &valued);
    let valued_groups: BTreeSet<u16> = valued.iter().map(|(group, _)| *group).collect();
    let mut places = BTreeSet::new();
    let mut alternatives_seen = BTreeSet::new();
    for duty in &duties {
        let Subject::Term(term) = duty.subject else {
            continue;
        };
        let contexts = contexts_of(duty, entries, &present);
        let withins: BTreeSet<Vec<Occurrence>> = contexts
            .into_iter()
            .flat_map(|context| places_within(term, context, &present))
            .collect();
        for within in withins {
            let place = |term: u16| Slot {
                term,
                within: within.clone(),
            };
            if duty.or.is_empty() {
                places.insert(place(term));
                continue;
            }
            if !alternatives_seen.insert((duty.rule, within.clone())) {
                continue;
            }
            let mut terms = vec![term];
            let mut groups = Vec::new();
            for alternative in duty.or {
                match alternative {
                    Subject::Term(each) => terms.push(*each),
                    Subject::Group(each) => groups.push(*each),
                }
            }
            let met = terms.iter().any(|each| given.contains(&place(*each)))
                || groups.iter().any(|each| valued_groups.contains(each));
            if met {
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
        .filter(|place| !given.contains(place) && !given_by_profile(place.term, profile))
        .collect()
}

/// Whether the profile gives the value of a term itself, so that the draft
/// holds none of its own: the specification (BT-24) always, the business
/// process (BT-23) where the profile names one.
fn given_by_profile(term: u16, profile: Profile) -> bool {
    term == bt::SPECIFICATION_IDENTIFIER
        || (term == bt::BUSINESS_PROCESS_TYPE && profile.business_process().is_some())
}

/// Where the subject of a demand stands, given the occurrence its demand
/// holds in.
///
/// | The term                                     | Places                     |
/// |----------------------------------------------|----------------------------|
/// | stands in that occurrence                    | there                      |
/// | stands at the invoice itself (a line of      | the invoice                |
/// | category S demands the seller's VAT          |                            |
/// | identifier)                                  |                            |
/// | stands in one group that repeats, which the  | each occurrence of it the  |
/// | occurrence does not name (a credit transfer  | draft has, else its first  |
/// | demands the account of one)                  |                            |
/// | stands deeper                                | none                       |
fn places_within(
    term: u16,
    context: Vec<Occurrence>,
    present: &BTreeSet<Present>,
) -> Vec<Vec<Occurrence>> {
    if stands_at(term, &context).is_ok() {
        return vec![context];
    }
    if stands_at(term, &[]).is_ok() {
        return vec![Vec::new()];
    }
    match repeatable_groups(term_by_number(term).and_then(|term| term.group))[..] {
        [group] => occurrences_or_first(group, present),
        _ => Vec::new(),
    }
}

/// The occurrences of a group that repeats at the invoice itself, as the
/// draft has them; its first where it has none.
fn occurrences_or_first(group: u16, present: &BTreeSet<Present>) -> Vec<Vec<Occurrence>> {
    let occurrences: Vec<Vec<Occurrence>> = present
        .iter()
        .filter(|(number, within)| *number == group && within.len() == 1)
        .map(|(_, within)| within.clone())
        .collect();
    if occurrences.is_empty() {
        vec![vec![Occurrence { group, index: 0 }]]
    } else {
        occurrences
    }
}

/// The occurrences a demand holds in: the invoice for one in every invoice,
/// each occurrence of its group the draft has for one in a group, and for
/// one under a condition each occurrence a value stands in that meets it
/// ([`condition_of`]); none for one under a condition that has none.
fn contexts_of(
    duty: &Duty,
    entries: &[Entry],
    present: &BTreeSet<Present>,
) -> Vec<Vec<Occurrence>> {
    match duty.need {
        Need::Always => vec![Vec::new()],
        Need::InGroup(group) => present
            .iter()
            .filter(|(number, _)| *number == group)
            .map(|(_, within)| within.clone())
            .collect(),
        Need::When => {
            condition_of(duty).map_or_else(Vec::new, |condition| met_at(condition, entries))
        }
    }
}

/// Where a condition is met: the occurrences the values that meet it stand
/// in, once each.
///
/// | Condition                         | Met where a value              |
/// |-----------------------------------|--------------------------------|
/// | coded                             | of one of its terms states one |
/// |                                   | of its codes                   |
/// | coded other                       | of its term states a code not  |
/// |                                   | among its codes                |
/// | given                             | of its term stands             |
///
/// Codes are compared as the rules compare them: without the space around
/// them, in capitals.
fn met_at(condition: Condition, entries: &[Entry]) -> Vec<Vec<Occurrence>> {
    let code = |entry: &Entry| entry.text.trim().to_uppercase();
    let found: BTreeSet<Vec<Occurrence>> = entries
        .iter()
        .filter(|entry| match condition {
            Condition::Coded { terms, codes } => {
                terms.contains(&entry.term) && codes.contains(&code(entry).as_str())
            }
            Condition::CodedOther { term, codes } => {
                entry.term == term && !codes.contains(&code(entry).as_str())
            }
            Condition::Given(term) => entry.term == term,
        })
        .map(|entry| entry.within.clone())
        .collect();
    found.into_iter().collect()
}

/// The occurrences of groups the draft's values stand in, each group of a
/// value's chain with the occurrences of the repeatable ones up to it.
fn groups_of_values(entries: &[Entry]) -> BTreeSet<Present> {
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
    present
}

/// The occurrences of groups the draft has: those its values stand in, and
/// those a rule demands of it, in every invoice or under a condition the
/// draft meets, a group within a group demanded as well. A repeatable group
/// a rule demands in every invoice is not added here: how many it takes is
/// the draft's to say, and its lack is a problem of its own.
fn present_groups(
    entries: &[Entry],
    duties: &[&Duty],
    valued: &BTreeSet<Present>,
) -> BTreeSet<Present> {
    let mut present = valued.clone();
    for duty in duties {
        let (Subject::Group(group), true) = (duty.subject, duty.or.is_empty()) else {
            continue;
        };
        let chain = group_chain(Some(group));
        match duty.need {
            Need::Always if chain.iter().all(|each| !each.repeatable) => {
                present.extend(chain.iter().map(|each| (each.number, Vec::new())));
            }
            Need::When => {
                let met = condition_of(duty)
                    .is_some_and(|condition| !met_at(condition, entries).is_empty());
                if met {
                    present.extend(demanded_group(&chain, valued));
                }
            }
            _ => {}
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

/// The occurrences a group demanded under a condition stands in, with the
/// groups around it: where the chain repeats nowhere, the one occurrence of
/// each; where the group itself repeats at the invoice (a credit transfer),
/// each of its occurrences the draft has, else its first; a chain that
/// repeats elsewhere is the draft's to say.
fn demanded_group(chain: &[&Group], valued: &BTreeSet<Present>) -> Vec<Present> {
    let Some((group, outer)) = chain.split_last() else {
        return Vec::new();
    };
    if outer.iter().any(|each| each.repeatable) {
        return Vec::new();
    }
    let around = outer.iter().map(|each| (each.number, Vec::new()));
    if group.repeatable {
        around
            .chain(
                occurrences_or_first(group.number, valued)
                    .into_iter()
                    .map(|within| (group.number, within)),
            )
            .collect()
    } else {
        around.chain([(group.number, Vec::new())]).collect()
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
        // The profile gives the specification itself.
        assert!(!places.contains(&bt::SPECIFICATION_IDENTIFIER));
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
        // It gives the business process itself, as the specification.
        assert!(!places.contains(&bt::BUSINESS_PROCESS_TYPE));
        assert!(!places.contains(&bt::SPECIFICATION_IDENTIFIER));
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

    fn coded(term: u16, code: &str, within: Vec<Occurrence>) -> Entry {
        Entry::new(term, code, Origin::User).in_occurrences(within)
    }

    fn one(group: u16, index: usize) -> Vec<Occurrence> {
        vec![Occurrence { group, index }]
    }

    /// The terms demanded at an occurrence.
    fn at(places: &[Slot], within: &[Occurrence]) -> Vec<u16> {
        places
            .iter()
            .filter(|place| place.within == within)
            .map(|place| place.term)
            .collect()
    }

    #[test]
    fn a_line_of_a_vat_category_demands_the_seller_vat_identifier() {
        // The seller's identifier meets BR-CO-26; BR-S-02 still demands
        // BT-31, BT-32 or BT-63, and BT-31 is shown.
        let entries = [
            value(bt::SELLER_IDENTIFIER, Vec::new()),
            coded(bt::INVOICED_ITEM_VAT_CATEGORY_CODE, "S", line(0)),
        ];
        let places = of_invoice(&demanded_places(&entries, Profile::En16931));
        assert!(places.contains(&bt::SELLER_VAT_IDENTIFIER));
        // Category O demands no VAT identifier of the seller.
        let entries = [
            value(bt::SELLER_IDENTIFIER, Vec::new()),
            coded(bt::INVOICED_ITEM_VAT_CATEGORY_CODE, "o ", line(0)),
        ];
        let places = of_invoice(&demanded_places(&entries, Profile::En16931));
        assert!(!places.contains(&bt::SELLER_VAT_IDENTIFIER));
    }

    #[test]
    fn a_vat_breakdown_demands_at_itself_what_its_category_needs() {
        let breakdown = one(bg::VAT_BREAKDOWN, 0);
        let exempt = [coded(bt::VAT_CATEGORY_CODE, "E", breakdown.clone())];
        let places = demanded_places(&exempt, Profile::En16931);
        // BR-E-10: an exemption reason, as a code or a text: one is shown.
        assert!(at(&places, &breakdown).contains(&bt::VAT_EXEMPTION_REASON_CODE));
        assert!(!at(&places, &breakdown).contains(&bt::VAT_EXEMPTION_REASON_TEXT));
        // BR-48: a rate, as the invoice is subject to VAT.
        assert!(at(&places, &breakdown).contains(&bt::VAT_CATEGORY_RATE));
        let outside = [coded(bt::VAT_CATEGORY_CODE, "O", breakdown.clone())];
        let places = demanded_places(&outside, Profile::En16931);
        assert!(!at(&places, &breakdown).contains(&bt::VAT_CATEGORY_RATE));
    }

    #[test]
    fn an_accounting_currency_demands_the_vat_in_it() {
        let entries = [coded(bt::VAT_ACCOUNTING_CURRENCY_CODE, "EUR", Vec::new())];
        let places = of_invoice(&demanded_places(&entries, Profile::En16931));
        assert!(places.contains(&bt::INVOICE_TOTAL_VAT_AMOUNT_IN_ACCOUNTING_CURRENCY));
        let places = of_invoice(&demanded_places(&[], Profile::En16931));
        assert!(!places.contains(&bt::INVOICE_TOTAL_VAT_AMOUNT_IN_ACCOUNTING_CURRENCY));
    }

    #[test]
    fn a_credit_transfer_demands_its_account_in_the_first_transfer() {
        let entries = [coded(bt::PAYMENT_MEANS_TYPE_CODE, "58", Vec::new())];
        let places = demanded_places(&entries, Profile::En16931);
        assert!(
            at(&places, &one(bg::CREDIT_TRANSFER, 0)).contains(&bt::PAYMENT_ACCOUNT_IDENTIFIER)
        );
        let cash = [coded(bt::PAYMENT_MEANS_TYPE_CODE, "10", Vec::new())];
        let places = demanded_places(&cash, Profile::En16931);
        assert!(at(&places, &one(bg::CREDIT_TRANSFER, 0)).is_empty());
    }

    #[test]
    fn a_direct_debit_demands_its_mandate_and_accounts_under_xrechnung() {
        let entries = [coded(bt::PAYMENT_MEANS_TYPE_CODE, "59", Vec::new())];
        let places = of_invoice(&demanded_places(&entries, Profile::XRechnung));
        for term in [
            bt::MANDATE_REFERENCE_IDENTIFIER,
            bt::BANK_ASSIGNED_CREDITOR_IDENTIFIER,
            bt::DEBITED_ACCOUNT_IDENTIFIER,
        ] {
            assert!(places.contains(&term), "BT-{term}");
        }
        let places = of_invoice(&demanded_places(&entries, Profile::En16931));
        assert!(!places.contains(&bt::MANDATE_REFERENCE_IDENTIFIER));
    }

    #[test]
    fn a_percentage_demands_its_base_amount_under_xrechnung() {
        let allowance = one(bg::ALLOWANCE, 0);
        let entries = [value(
            bt::DOCUMENT_LEVEL_ALLOWANCE_PERCENTAGE,
            allowance.clone(),
        )];
        let places = demanded_places(&entries, Profile::XRechnung);
        assert!(at(&places, &allowance).contains(&bt::DOCUMENT_LEVEL_ALLOWANCE_BASE_AMOUNT));
        let places = demanded_places(&entries, Profile::En16931);
        assert!(!at(&places, &allowance).contains(&bt::DOCUMENT_LEVEL_ALLOWANCE_BASE_AMOUNT));
    }

    #[test]
    fn a_value_in_a_group_among_the_choices_meets_the_rule() {
        // Under XRechnung a line of category S demands BT-31, BT-32 or a tax
        // representative (BR-DE-16); BR-S-02 takes BT-63 of the
        // representative. Given that, none is demanded.
        let entries = [
            value(bt::SELLER_IDENTIFIER, Vec::new()),
            coded(bt::INVOICED_ITEM_VAT_CATEGORY_CODE, "S", line(0)),
            value(bt::SELLER_TAX_REPRESENTATIVE_VAT_IDENTIFIER, Vec::new()),
        ];
        let places = of_invoice(&demanded_places(&entries, Profile::XRechnung));
        assert!(!places.contains(&bt::SELLER_VAT_IDENTIFIER));
    }
}
