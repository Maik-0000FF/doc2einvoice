// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The places at which the rules of a profile demand a value the draft
//! lacks, after the table of the rules ([`doc2einvoice_validation::DUTIES`]):
//! a value demanded in every invoice, in every occurrence of a group the
//! draft has, or under a condition the draft meets. The form shows each as
//! an empty field, so that what an invoice needs is seen before it is
//! checked.

use std::collections::{BTreeMap, BTreeSet};

use doc2einvoice_model::{
    Entry, Group, Occurrence, amount_value, bt, group_by_number, group_chain, repeatable_groups,
    stands_at, term_by_number,
};
use doc2einvoice_validation::{
    Condition, Duty, Need, Profile, Subject, TAX_LAWS, condition_of, duties_under,
};

use super::edit::Slot;

/// Of the values a rule is met by, the one shown where none is given, before
/// the order of the rule: the seller's VAT identifier (BT-31), which most
/// invoices carry, rather than the seller's identifier or tax number.
const PREFERRED: &[u16] = &[bt::SELLER_VAT_IDENTIFIER];

/// An occurrence of a group in the draft: its number, and the occurrences of
/// the repeatable groups it stands in, itself among them where it repeats.
type Present = (u16, Vec<Occurrence>);

/// Whether every invoice of a profile needs a group that repeats at least
/// once, such as the invoice lines and the VAT breakdown.
#[must_use]
pub fn needed_at_least_once(group: u16, profile: Profile) -> bool {
    group_by_number(group).is_some_and(|group| group.repeatable)
        && duties_under(profile).any(|duty| {
            duty.subject == Subject::Group(group) && duty.need == Need::Always && duty.or.is_empty()
        })
}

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
/// | a value the profile gives itself: BT-24, and  | none: the invoice has one      |
/// | BT-23 under XRechnung                         | without a value of the draft   |
#[must_use]
pub fn demanded_places(entries: &[Entry], profile: Profile) -> Vec<Slot> {
    demanded_places_beside(entries, &[], profile)
}

/// The places of [`demanded_places`] in a draft that has the places `added`
/// as well: the groups they stand in are there though they hold no value.
/// An empty place meets no rule, neither as one of several values nor as a
/// condition; but of several values it is the one shown as lacking.
#[must_use]
pub fn demanded_places_beside(entries: &[Entry], added: &[&Slot], profile: Profile) -> Vec<Slot> {
    let given = given_places(entries);
    let valued = groups_of_values(entries);
    let valued_groups: BTreeSet<u16> = valued.iter().map(|(group, _)| *group).collect();
    let standing = standing_groups(valued, added);
    let mut places = BTreeSet::new();
    for demand in demands(entries, profile, &standing) {
        match demand {
            Demand::Plain(place) => {
                places.insert(place);
            }
            Demand::Either {
                within,
                terms,
                groups,
            } => {
                let met = terms
                    .iter()
                    .any(|each| given.contains(&place_at(*each, &within)))
                    || groups.iter().any(|each| valued_groups.contains(each));
                if !met {
                    places.insert(place_at(chosen(&terms, &within, added), &within));
                }
            }
        }
    }
    places
        .into_iter()
        .filter(|place| !given.contains(place) && !given_by_profile(place.term, profile))
        .collect()
}

/// The groups of a draft that are there: those its values stand in, and
/// those of the places added.
fn standing_groups(valued: BTreeSet<Present>, added: &[&Slot]) -> BTreeSet<Present> {
    let mut standing = valued;
    standing.extend(
        added
            .iter()
            .flat_map(|slot| groups_of_place(slot.term, &slot.within)),
    );
    standing
}

/// The places the conversion alone would ask for
/// ([`ASKED_BY_THE_CONVERSION_ALONE`]) in the groups of the places `added`,
/// where the draft gives none: the conversion itself sees only the groups
/// values stand in.
///
/// | Added, all empty                              | Asked for                      |
/// |-----------------------------------------------|--------------------------------|
/// | the subject of a note                         | the text of that note          |
/// | the text of a note                            | the text                       |
/// | the same, the text of another note given      | the text: each is its own      |
/// | the holder of a payment card                  | its number                     |
/// | a place of another group, or of none          | nothing                        |
#[must_use]
pub fn asked_by_the_conversion_beside(entries: &[Entry], added: &[&Slot]) -> Vec<Slot> {
    let given = given_places(entries);
    let standing = standing_groups(BTreeSet::new(), added);
    ASKED_BY_THE_CONVERSION_ALONE
        .iter()
        .filter_map(|term| Some((*term, term_by_number(*term)?.group?)))
        .flat_map(|(term, group)| {
            standing
                .iter()
                .filter(move |(number, _)| *number == group)
                .map(move |(_, within)| place_at(term, within))
        })
        .filter(|place| !given.contains(place))
        .collect()
}

/// The places holding a value at which a rule of `profile` would demand a
/// value once the values there are removed: the form offers no deleting of
/// such a place, as it would come back empty.
///
/// Removing the values of a place changes what is demanded there only
/// through the rules that can demand it: its own value is no longer given,
/// a condition naming its term may no longer be met, and a group it alone
/// gave a value to may be gone. Where neither of the last two can change
/// what those rules look at ([`conditions_itself`], [`deciding_groups`]),
/// one pass over the rules of the draft as it is answers for every place;
/// elsewhere the draft without the place is judged anew
/// ([`demanded_places`]), so that every answer is the one that judgement
/// would give. A test holds the two to the same answers.
///
/// | The place holding a value                     | Demanded once cleared          |
/// |-----------------------------------------------|--------------------------------|
/// | demanded in every invoice (BT-1)              | yes                            |
/// | demanded in every line, in a line with other  | yes                            |
/// | values (BT-129)                               |                                |
/// | demanded by no rule (BT-10 under EN 16931)    | no                             |
/// | one of several values a rule takes, the one   | yes                            |
/// | shown where none is given (BT-31), none other |                                |
/// | given                                         |                                |
/// | the same, another of them given (BT-29)       | no: the rule is still met      |
/// | one of them not shown where none is given     | no: the rule shows BT-31       |
/// | (BT-29), none other given                     |                                |
/// | demanded under a condition the draft meets    | yes                            |
/// | demanded under a condition its own term takes | judged anew                    |
/// | part in                                       |                                |
/// | the last value of a group whose presence      | judged anew: the group may go  |
/// | decides it (the quantity alone in its line)   | with it                        |
/// | the same, an empty place added beside it      | as with other values: the      |
/// |                                               | group stands                   |
/// | the last value of a group that decides        | as in one pass (the price      |
/// | nothing for it                                | alone in its price details)    |
/// | a value the profile gives itself (BT-24)      | no                             |
#[must_use]
pub fn demanded_once_cleared(
    entries: &[Entry],
    added: &[&Slot],
    profile: Profile,
) -> BTreeSet<Slot> {
    demanded_without_value(entries, added, profile, GroupGoes::WithItsLastValue)
}

/// The places holding a value at which a rule of `profile` demands a value
/// as long as the groups they stand in are there: the fields the form marks
/// as required. Unlike [`demanded_once_cleared`], the last value of a group
/// counts as demanded, as the item name of a new line is: that the line
/// would go with it does not make the name optional.
///
/// | The place holding a value                     | Required                       |
/// |-----------------------------------------------|--------------------------------|
/// | demanded in every invoice (BT-1)              | yes                            |
/// | the item name, alone in a new line            | yes: the line stands while it  |
/// |                                               | is being filled                |
/// | the item name in a line with other values     | yes                            |
/// | demanded by no rule (BT-10 under EN 16931)    | no                             |
/// | one of several values a rule takes, another   | no: the other meets the rule;  |
/// | given (BT-31 beside BT-29)                    | by decision, the form does not |
/// |                                               | mark that BT-29 meets it       |
/// | demanded under a condition its own term takes | judged anew, its group taken   |
/// | part in, alone in its group                   | to go with it: by decision, as |
/// |                                               | no rule of the table does so   |
#[must_use]
pub fn demanded_while_its_group_stands(
    entries: &[Entry],
    added: &[&Slot],
    profile: Profile,
) -> BTreeSet<Slot> {
    demanded_without_value(entries, added, profile, GroupGoes::Never)
}

/// Whether a group that holds no other value goes with the last of a place.
#[derive(Clone, Copy, PartialEq, Eq)]
enum GroupGoes {
    /// It goes, as it does when the value is removed.
    WithItsLastValue,
    /// It stands, as while its fields are being filled.
    Never,
}

/// The places holding a value at which a rule demands a value once the
/// values there are gone, the groups they stand in going with them or not.
///
/// The places `added` keep their groups: where one stands beside the last
/// value, the group does not go with that. An added place that holds a value
/// counts by its value alone, as it goes whole when it is removed.
fn demanded_without_value(
    entries: &[Entry],
    added: &[&Slot],
    profile: Profile,
    goes: GroupGoes,
) -> BTreeSet<Slot> {
    let given = given_places(entries);
    let valued = groups_of_values(entries);
    let valued_groups: BTreeSet<u16> = valued.iter().map(|(group, _)| *group).collect();
    let empty: Vec<&Slot> = added
        .iter()
        .copied()
        .filter(|slot| !given.contains(slot))
        .collect();
    let standing = standing_groups(valued, &empty);
    let mut demanded = BTreeSet::new();
    for demand in demands(entries, profile, &standing) {
        match demand {
            Demand::Plain(place) => {
                demanded.insert(place);
            }
            Demand::Either {
                within,
                terms,
                groups,
            } => {
                let held: Vec<u16> = terms
                    .iter()
                    .copied()
                    .filter(|each| given.contains(&place_at(*each, &within)))
                    .collect();
                // Once the one value given goes, the rule shows the value it
                // prefers: the place stays where that is its own.
                if let [only] = held[..]
                    && !groups.iter().any(|each| valued_groups.contains(each))
                    && chosen(&terms, &within, &empty) == only
                {
                    demanded.insert(place_at(only, &within));
                }
            }
        }
    }
    let near = Near::of(entries, &empty, profile);
    let counted = held_per_group(entries, &empty);
    let mut by_place: BTreeMap<Slot, Vec<&Entry>> = BTreeMap::new();
    for entry in entries {
        by_place
            .entry(place_at(entry.term, &entry.within))
            .or_default()
            .push(entry);
    }
    // What decides for a term, once for each term given: whether it takes
    // part in a condition on itself, and which groups decide for it.
    let decided: BTreeMap<u16, (bool, BTreeSet<u16>)> = by_place
        .keys()
        .map(|place| place.term)
        .collect::<BTreeSet<u16>>()
        .into_iter()
        .map(|term| {
            (
                term,
                (
                    conditions_itself(term, profile),
                    deciding_groups(term, profile),
                ),
            )
        })
        .collect();
    by_place
        .into_iter()
        .filter(|(place, _)| !given_by_profile(place.term, profile))
        .filter(|(place, own)| {
            let anew = decided.get(&place.term).is_none_or(|(itself, groups)| {
                *itself
                    || (goes == GroupGoes::WithItsLastValue
                        && alone_in_a_group(own, &counted, groups))
            });
            if anew {
                let (near, empty) = near.beside(place);
                let demanded = demanded_places_beside(&near, &empty, profile);
                asked_of_the_last(demanded, place.within.first(), &near, &empty).contains(place)
            } else {
                demanded.contains(place)
            }
        })
        .map(|(place, _)| place)
        .collect()
}

/// Values and empty places of a draft that stand together.
#[derive(Default)]
struct Together<'a> {
    entries: Vec<&'a Entry>,
    empty: Vec<&'a Slot>,
}

/// The values and the empty places of a draft by the outermost occurrence they
/// stand in, so that judging each of many places anew does not look at all of
/// the draft each time.
///
/// What is demanded within an occurrence is decided by what stands in it, by
/// what stands in the invoice itself, and by what of the other occurrences
/// there is: a rule may demand a value of each occurrence of a group, or of its
/// first where there is none, and under a condition a value anywhere meets.
/// Which one it is does not matter, so that of those alike ([`Seen`]) two
/// stand for all: one is left where the other is the one judged.
struct Near<'a> {
    of_invoice: Together<'a>,
    by_occurrence: BTreeMap<Occurrence, Together<'a>>,
    standing_for_all: Vec<Occurrence>,
}

impl<'a> Near<'a> {
    fn of(entries: &'a [Entry], empty: &[&'a Slot], profile: Profile) -> Self {
        let mut of_invoice = Together::default();
        let mut by_occurrence: BTreeMap<Occurrence, Together<'a>> = BTreeMap::new();
        for entry in entries {
            match entry.within.first() {
                None => of_invoice.entries.push(entry),
                Some(first) => by_occurrence.entry(*first).or_default().entries.push(entry),
            }
        }
        for slot in empty {
            match slot.within.first() {
                None => of_invoice.empty.push(slot),
                Some(first) => by_occurrence.entry(*first).or_default().empty.push(slot),
            }
        }
        let standing_for_all = standing_for_all(
            by_occurrence
                .iter()
                .map(|(at, there)| (*at, there.entries.as_slice())),
            profile,
        );
        Self {
            of_invoice,
            by_occurrence,
            standing_for_all,
        }
    }

    /// What decides at a place, without the values there.
    fn beside(&self, place: &Slot) -> (Vec<Entry>, Vec<&'a Slot>) {
        let own = place.within.first();
        let others = self.standing_for_all.iter().filter(|at| Some(*at) != own);
        let there: Vec<&Together<'a>> = own
            .into_iter()
            .chain(others)
            .filter_map(|at| self.by_occurrence.get(at))
            .collect();
        let all = || std::iter::once(&self.of_invoice).chain(there.iter().copied());
        (
            all()
                .flat_map(|each| &each.entries)
                .filter(|entry| entry.term != place.term || entry.within != place.within)
                .map(|entry| (*entry).clone())
                .collect(),
            all().flat_map(|each| &each.empty).copied().collect(),
        )
    }
}

/// What the rules see of an occurrence from outside it.
///
/// | In the occurrence                             | Seen                           |
/// |-----------------------------------------------|--------------------------------|
/// | a value a condition compares, such as the VAT | its term and its text          |
/// | category of a line                            |                                |
/// | a value a condition asks to be given          | its term                       |
/// | a value in a group that meets a rule as one   | the group                      |
/// | of several values                             |                                |
/// | any other value, and an empty place           | nothing: that the occurrence   |
/// |                                               | is there is all that counts    |
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Seen<'a> {
    Compared(u16, &'a str),
    Given(u16),
    Group(u16),
}

/// The terms and the groups of [`Seen`] under a profile.
struct Watched {
    compared: BTreeSet<u16>,
    given: BTreeSet<u16>,
    groups: BTreeSet<u16>,
}

impl Watched {
    fn under(profile: Profile) -> Self {
        let mut watched = Self {
            compared: BTreeSet::new(),
            given: BTreeSet::new(),
            groups: BTreeSet::new(),
        };
        for duty in duties_under(profile) {
            match condition_of(duty) {
                Some(Condition::Coded { terms, .. }) => watched.compared.extend(terms),
                Some(Condition::CodedOther { term, .. }) => {
                    watched.compared.insert(term);
                }
                Some(Condition::Differ(one, other) | Condition::CodedApart(one, other)) => {
                    watched.compared.extend([one, other]);
                }
                Some(Condition::Given(term)) => {
                    watched.given.insert(term);
                }
                None => {}
            }
            if !duty.or.is_empty() {
                let choices = std::iter::once(&duty.subject).chain(duty.or);
                watched.groups.extend(choices.filter_map(|each| match each {
                    Subject::Group(group) => Some(*group),
                    Subject::Term(_) => None,
                }));
            }
        }
        watched
    }

    fn seen_of<'a>(&self, entries: &[&'a Entry]) -> BTreeSet<Seen<'a>> {
        let mut seen = BTreeSet::new();
        for entry in entries {
            if self.compared.contains(&entry.term) {
                seen.insert(Seen::Compared(entry.term, &entry.text));
            }
            if self.given.contains(&entry.term) {
                seen.insert(Seen::Given(entry.term));
            }
            let groups = groups_of_value(entry).into_iter().map(|(group, _)| group);
            seen.extend(
                groups
                    .filter(|group| self.groups.contains(group))
                    .map(Seen::Group),
            );
        }
        seen
    }
}

/// The first two of the occurrences that look alike to the rules ([`Seen`]),
/// for each way they look, in the order given.
pub(super) fn standing_for_all<'a: 'p, 'p>(
    occurrences: impl Iterator<Item = (Occurrence, &'p [&'a Entry])>,
    profile: Profile,
) -> Vec<Occurrence> {
    let watched = Watched::under(profile);
    let mut looks: BTreeMap<(u16, BTreeSet<Seen<'a>>), usize> = BTreeMap::new();
    occurrences
        .filter(|(at, entries)| {
            let alike = looks
                .entry((at.group, watched.seen_of(entries)))
                .or_default();
            *alike += 1;
            *alike <= 2
        })
        .map(|(at, _)| at)
        .collect()
}

/// The terms the conversion asks for in their group though no rule of a
/// profile does: the text of a note (BT-22) beside its subject, and the
/// number of a payment card (BT-87) beside its holder. A test compares them
/// with what the conversion reports.
const ASKED_BY_THE_CONVERSION_ALONE: &[u16] =
    &[bt::INVOICE_NOTE, bt::PAYMENT_CARD_PRIMARY_ACCOUNT_NUMBER];

/// The places holding a value the conversion alone would ask for once the
/// values there are removed ([`ASKED_BY_THE_CONVERSION_ALONE`]): those whose
/// group holds another value, as it goes with its last one.
///
/// | The place holding a value                     | Asked for once cleared         |
/// |-----------------------------------------------|--------------------------------|
/// | the text of a note with a subject             | yes                            |
/// | the text of a note without one                | no: the note goes with it      |
/// | the same, its subject added and still empty   | yes: the note stands           |
/// | the same, another note has a subject          | no: each note is its own       |
/// | the number of a card with its holder          | yes                            |
/// | the number of a card without one, other       | no: the card goes with it      |
/// | payment values given                          |                                |
/// | the subject of a note, the holder of a card   | no                             |
/// | a term a rule of the profile demands          | no: [`demanded_once_cleared`]  |
/// |                                               | names it                       |
#[must_use]
pub fn asked_by_the_conversion_once_cleared(entries: &[Entry], added: &[&Slot]) -> BTreeSet<Slot> {
    let given = given_places(entries);
    let empty: Vec<&Slot> = added
        .iter()
        .copied()
        .filter(|slot| !given.contains(slot))
        .collect();
    let counted = held_per_group(entries, &empty);
    let mut own: BTreeMap<Slot, usize> = BTreeMap::new();
    for entry in entries
        .iter()
        .filter(|entry| ASKED_BY_THE_CONVERSION_ALONE.contains(&entry.term))
    {
        *own.entry(place_at(entry.term, &entry.within)).or_default() += 1;
    }
    own.into_iter()
        .filter(|(place, values)| {
            term_by_number(place.term)
                .and_then(|term| term.group)
                .and_then(|group| counted.get(&(group, place.within.clone())))
                .is_some_and(|all| all > values)
        })
        .map(|(place, _)| place)
        .collect()
}

/// What a rule demands at one occurrence it holds in.
enum Demand {
    /// A value at this place.
    Plain(Slot),
    /// A value of one of `terms` at `within`, or any value in one of
    /// `groups`: one place for a rule met by any of several values.
    Either {
        within: Vec<Occurrence>,
        terms: Vec<u16>,
        groups: Vec<u16>,
    },
}

/// Each demand of the rules of `profile` on the draft, at each occurrence
/// it holds in; a rule met by any of several values once for each of them.
fn demands(entries: &[Entry], profile: Profile, valued: &BTreeSet<Present>) -> Vec<Demand> {
    let duties: Vec<&Duty> = duties_under(profile).collect();
    let present = present_groups(entries, &duties, valued);
    let mut alternatives_seen = BTreeSet::new();
    let mut demands = Vec::new();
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
            if duty.or.is_empty() {
                demands.push(Demand::Plain(place_at(term, &within)));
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
            demands.push(Demand::Either {
                within,
                terms,
                groups,
            });
        }
    }
    demands
}

/// The place of a term at the occurrences named.
fn place_at(term: u16, within: &[Occurrence]) -> Slot {
    Slot {
        term,
        within: within.to_vec(),
    }
}

/// The places the draft holds values at.
pub(super) fn given_places(entries: &[Entry]) -> BTreeSet<Slot> {
    entries
        .iter()
        .map(|entry| place_at(entry.term, &entry.within))
        .collect()
}

/// Of the values a rule is met by, the one shown where none is given: one
/// the user added there, such as the end of a period, before the one most
/// invoices carry.
fn chosen(terms: &[u16], within: &[Occurrence], added: &[&Slot]) -> u16 {
    let wanted = terms.iter().copied().find(|term| {
        added
            .iter()
            .any(|slot| slot.term == *term && slot.within == within)
    });
    if let Some(wanted) = wanted {
        return wanted;
    }
    PREFERRED
        .iter()
        .copied()
        .find(|preferred| terms.contains(preferred))
        .or_else(|| terms.first().copied())
        .unwrap_or_default()
}

/// The terms that would do as well as this one: those of every rule of a
/// profile and of every tax law that takes a value of this one or of one of
/// them, itself among them; none where no rule does.
#[must_use]
pub fn alternatives(term: u16, profile: Profile) -> BTreeSet<u16> {
    let rules = duties_under(profile).map(|duty| (duty.subject, duty.or));
    let laws = TAX_LAWS.iter().flat_map(|law| law.duties);
    rules
        .chain(laws.map(|duty| (duty.subject, duty.or)))
        .filter(|(_, or)| !or.is_empty())
        .map(|(subject, or)| {
            std::iter::once(&subject)
                .chain(or)
                .filter_map(|subject| match subject {
                    Subject::Term(each) => Some(*each),
                    Subject::Group(_) => None,
                })
                .collect::<BTreeSet<u16>>()
        })
        .filter(|terms| terms.contains(&term))
        .flatten()
        .collect()
}

/// The draft without the values at a place.
pub(super) fn without(entries: &[Entry], place: &Slot) -> Vec<Entry> {
    entries
        .iter()
        .filter(|entry| entry.term != place.term || entry.within != place.within)
        .cloned()
        .collect()
}

/// Whether a value of `term` takes part in a condition that decides whether
/// a value of `term` is demanded: one of a rule that can demand it, as its
/// subject or as one of its values, or of a rule that demands a group it
/// stands in, whose presence decides what is demanded in it.
fn conditions_itself(term: u16, profile: Profile) -> bool {
    let chain: Vec<u16> = group_chain(term_by_number(term).and_then(|each| each.group))
        .iter()
        .map(|group| group.number)
        .collect();
    duties_under(profile)
        .filter(|duty| match duty.subject {
            Subject::Group(group) => chain.contains(&group),
            Subject::Term(subject) => subject == term || duty.or.contains(&Subject::Term(term)),
        })
        .filter_map(condition_of)
        .any(|condition| match condition {
            Condition::Coded { terms, .. } => terms.contains(&term),
            Condition::CodedOther { term: named, .. } | Condition::Given(named) => named == term,
            Condition::Differ(one, other) | Condition::CodedApart(one, other) => {
                one == term || other == term
            }
        })
}

/// How many values and empty places added stand in each occurrence of a
/// group: what is left of it once the values of one place go.
fn held_per_group(entries: &[Entry], empty: &[&Slot]) -> BTreeMap<Present, usize> {
    let mut counted = values_per_group(entries);
    for slot in empty {
        for present in groups_of_place(slot.term, &slot.within) {
            *counted.entry(present).or_default() += 1;
        }
    }
    counted
}

/// How many values stand in each occurrence of a group.
fn values_per_group(entries: &[Entry]) -> BTreeMap<Present, usize> {
    let mut counted = BTreeMap::new();
    for entry in entries {
        for present in groups_of_value(entry) {
            *counted.entry(present).or_default() += 1;
        }
    }
    counted
}

/// Whether the values at a place are all an occurrence of a group has whose
/// presence decides whether the place is demanded ([`deciding_groups`]), so
/// that its going may change that.
fn alone_in_a_group(
    own: &[&Entry],
    counted: &BTreeMap<Present, usize>,
    deciding: &BTreeSet<u16>,
) -> bool {
    own.first().is_some_and(|first| {
        groups_of_value(first).iter().any(|present| {
            deciding.contains(&present.0) && counted.get(present) == Some(&own.len())
        })
    })
}

/// The groups whose presence in the draft decides whether a value of `term`
/// is demanded: each group a rule that can demand it holds in, with the
/// groups around that one, as a group within goes with them; each group it
/// repeats in, as the occurrences a rule looks for it in are those the
/// draft has; and each group that may stand for it in a rule, as a value
/// there meets the rule.
fn deciding_groups(term: u16, profile: Profile) -> BTreeSet<u16> {
    let mut deciding: BTreeSet<u16> =
        repeatable_groups(term_by_number(term).and_then(|each| each.group))
            .into_iter()
            .collect();
    for duty in duties_under(profile).filter(|duty| {
        duty.subject == Subject::Term(term) || duty.or.contains(&Subject::Term(term))
    }) {
        if let Need::InGroup(group) = duty.need {
            deciding.extend(group_chain(Some(group)).iter().map(|each| each.number));
        }
        deciding.extend(duty.or.iter().filter_map(|alternative| match alternative {
            Subject::Group(group) => Some(*group),
            Subject::Term(_) => None,
        }));
    }
    deciding
}

/// Whether the profile gives the value of a term itself, so that the draft
/// lacks none without one of its own: the specification (BT-24) always, the
/// business process (BT-23) where the profile names one.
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

/// The places demanded once an occurrence is gone, those of its group named at
/// it where it was the last: without any occurrence left the group is demanded
/// in its first ([`occurrences_or_first`]), which need not be the one that was
/// there. `entries` and `added` are what is left.
///
/// | Gone                        | Left                | Demanded in the first is named |
/// |-----------------------------|---------------------|--------------------------------|
/// | the second credit transfer  | none                | at the second                  |
/// | the first one               | none                | at the first                   |
/// | the second one              | the first, or empty | at the first                   |
/// |                             | places of it        |                                |
/// | a place of the invoice      | any                 | as it is                       |
#[must_use]
pub fn asked_of_the_last(
    demanded: Vec<Slot>,
    gone: Option<&Occurrence>,
    entries: &[Entry],
    added: &[&Slot],
) -> Vec<Slot> {
    let Some(gone) = gone else {
        return demanded;
    };
    let first = [Occurrence {
        group: gone.group,
        index: 0,
    }];
    let of_group = |within: &[Occurrence]| within.first().is_some_and(|at| at.group == gone.group);
    let left = entries.iter().any(|entry| of_group(&entry.within))
        || added.iter().any(|slot| of_group(&slot.within));
    if left {
        return demanded;
    }
    demanded
        .into_iter()
        .map(|slot| {
            if slot.within == first {
                place_at(slot.term, &[*gone])
            } else {
                slot
            }
        })
        .collect()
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
/// | differ                            | of its first term is an amount |
/// |                                   | other than one of its second   |
/// |                                   | term beside it                 |
/// | coded apart                       | of its first term states a     |
/// |                                   | code no value of its second    |
/// |                                   | term beside it states          |
///
/// Codes are compared as the rules compare them: without the space around
/// them, in capitals. Amounts are compared by their value: 100 is 100.00. A
/// text that is no amount differs from none, as the conversion names it.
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
            Condition::Differ(term, beside) => {
                entry.term == term
                    && amount_value(&entry.text).is_some_and(|amount| {
                        entries
                            .iter()
                            .filter(|other| other.term == beside && other.within == entry.within)
                            .filter_map(|other| amount_value(&other.text))
                            .any(|other| other != amount)
                    })
            }
            Condition::CodedApart(term, beside) => {
                entry.term == term
                    && !entries
                        .iter()
                        .filter(|other| other.term == beside && other.within == entry.within)
                        .any(|other| code(other) == code(entry))
            }
        })
        .map(|entry| entry.within.clone())
        .collect();
    found.into_iter().collect()
}

/// The occurrences of groups the draft's values stand in, each group of a
/// value's chain with the occurrences of the repeatable ones up to it.
fn groups_of_values(entries: &[Entry]) -> BTreeSet<Present> {
    entries.iter().flat_map(groups_of_value).collect()
}

/// The occurrences of groups one value stands in: each group of its chain
/// with the occurrences of the repeatable ones up to it.
fn groups_of_value(entry: &Entry) -> Vec<Present> {
    groups_of_place(entry.term, &entry.within)
}

/// The occurrences of groups a place stands in, as those of a value there.
fn groups_of_place(term: u16, within: &[Occurrence]) -> Vec<Present> {
    let Some(term) = term_by_number(term) else {
        return Vec::new();
    };
    let mut repeated = 0;
    let mut present = Vec::new();
    for group in group_chain(term.group) {
        if group.repeatable {
            repeated += 1;
        }
        if let Some(within) = within.get(..repeated) {
            present.push((group.number, within.to_vec()));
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
    use std::collections::{BTreeMap, BTreeSet};
    use std::sync::Arc;

    use doc2einvoice_model::{
        Draft, Entry, GROUPS, Occurrence, Origin, ProblemKind, Subject, TERMS, bg, bt,
        repeatable_groups, term_by_number,
    };
    use doc2einvoice_validation::{Condition, DUTIES, Profile, condition_of};

    use super::{
        ASKED_BY_THE_CONVERSION_ALONE, Near, Slot, alone_in_a_group, alternatives,
        asked_by_the_conversion_beside, asked_by_the_conversion_once_cleared, asked_of_the_last,
        deciding_groups, demanded_once_cleared, demanded_places, demanded_places_beside,
        demanded_while_its_group_stands, given_by_profile, given_places, needed_at_least_once,
        place_at, values_per_group, without,
    };
    use crate::drafting::conversion::{Converted, judge};
    use crate::drafting::session::Held;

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
        // In the currency of the invoice it is the total of the invoice.
        for (currency, demanded) in [("SEK", true), ("eur ", false)] {
            let entries = [
                coded(bt::INVOICE_CURRENCY_CODE, currency, Vec::new()),
                coded(bt::VAT_ACCOUNTING_CURRENCY_CODE, "EUR", Vec::new()),
            ];
            let places = of_invoice(&demanded_places(&entries, Profile::En16931));
            assert_eq!(
                places.contains(&bt::INVOICE_TOTAL_VAT_AMOUNT_IN_ACCOUNTING_CURRENCY),
                demanded,
                "{currency}"
            );
        }
    }

    /// The totals without and with VAT, and whether the VAT total is demanded.
    #[test]
    fn totals_that_differ_demand_the_vat_between_them() {
        for (without_vat, with_vat, demanded) in [
            (Some("100.00"), Some("119.00"), true),
            (Some("-100.00"), Some("-119.00"), true),
            (Some("100.00"), Some("100.00"), false),
            // The same amount, written in another way.
            (Some("100"), Some("100.00"), false),
            (Some("0"), Some("0.00"), false),
            // Without one of the two nothing can be said yet.
            (Some("100.00"), None, false),
            (None, Some("119.00"), false),
            (None, None, false),
            // No amount: the conversion says so.
            (Some("100.00"), Some("119,00 EUR"), false),
            (Some(""), Some("119.00"), false),
        ] {
            let entries: Vec<Entry> = [
                (bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT, without_vat),
                (bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, with_vat),
            ]
            .into_iter()
            .filter_map(|(term, text)| text.map(|text| coded(term, text, Vec::new())))
            .collect();
            for profile in Profile::ALL {
                assert_eq!(
                    of_invoice(&demanded_places(&entries, profile))
                        .contains(&bt::INVOICE_TOTAL_VAT_AMOUNT),
                    demanded,
                    "{without_vat:?} {with_vat:?}"
                );
            }
        }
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

    /// What a place holding a value is demanded as once cleared, judged the
    /// slow way: the draft without its values, judged anew.
    fn once_cleared_slowly(entries: &[Entry], profile: Profile) -> BTreeSet<Slot> {
        given_places(entries)
            .into_iter()
            .filter(|place| {
                let left = without(entries, place);
                let demanded = demanded_places(&left, profile);
                asked_of_the_last(demanded, place.within.first(), &left, &[]).contains(place)
            })
            .collect()
    }

    /// A line, an allowance and a charge on the document each demand their
    /// VAT rate where their category asks for one (BR-S-05 to 07 and the
    /// like), and none where they are not subject to VAT (BR-O-05 to 07
    /// forbid one).
    #[test]
    fn a_line_an_allowance_and_a_charge_demand_their_vat_rate_by_category() {
        let scopes = [
            (
                bt::INVOICED_ITEM_VAT_CATEGORY_CODE,
                bt::INVOICED_ITEM_VAT_RATE,
                line(0),
            ),
            (
                bt::DOCUMENT_LEVEL_ALLOWANCE_VAT_CATEGORY_CODE,
                bt::DOCUMENT_LEVEL_ALLOWANCE_VAT_RATE,
                one(bg::ALLOWANCE, 0),
            ),
            (
                bt::DOCUMENT_LEVEL_CHARGE_VAT_CATEGORY_CODE,
                bt::DOCUMENT_LEVEL_CHARGE_VAT_RATE,
                one(bg::CHARGE, 0),
            ),
        ];
        for (category, rate, within) in scopes {
            let rate_lacks = |code: &str, given: Option<&str>| {
                let mut entries = vec![coded(category, code, within.clone())];
                if let Some(given) = given {
                    entries.push(coded(rate, given, within.clone()));
                }
                demanded_places(&entries, Profile::En16931).contains(&Slot {
                    term: rate,
                    within: within.clone(),
                })
            };
            for code in ["S", "Z", "E", "AE", "K", "G", "L", "M"] {
                assert!(rate_lacks(code, None), "BT-{rate}, {code}");
            }
            assert!(!rate_lacks("S", Some("19")), "BT-{rate}");
            assert!(!rate_lacks("O", None), "BT-{rate}");
        }
    }

    // The table of demanded_once_cleared, row by row.
    #[test]
    fn a_place_demanded_once_cleared_is_named_as_its_table_says() {
        let cleared = |entries: &[Entry], term: u16, within: Vec<Occurrence>| {
            demanded_once_cleared(entries, &[], Profile::En16931).contains(&Slot { term, within })
        };
        let at_invoice = |term: u16| value(term, Vec::new());

        assert!(cleared(
            &[at_invoice(bt::INVOICE_NUMBER)],
            bt::INVOICE_NUMBER,
            Vec::new()
        ));
        let line_values = [
            value(bt::ITEM_NAME, line(0)),
            value(bt::INVOICED_QUANTITY, line(0)),
        ];
        assert!(cleared(&line_values, bt::INVOICED_QUANTITY, line(0)));
        assert!(!cleared(
            &[at_invoice(bt::BUYER_REFERENCE)],
            bt::BUYER_REFERENCE,
            Vec::new()
        ));
        let vat = at_invoice(bt::SELLER_VAT_IDENTIFIER);
        assert!(cleared(
            std::slice::from_ref(&vat),
            bt::SELLER_VAT_IDENTIFIER,
            Vec::new()
        ));
        let identifier = at_invoice(bt::SELLER_IDENTIFIER);
        assert!(!cleared(
            &[vat, identifier.clone()],
            bt::SELLER_VAT_IDENTIFIER,
            Vec::new()
        ));
        assert!(!cleared(&[identifier], bt::SELLER_IDENTIFIER, Vec::new()));
        // A credit transfer (BR-61) demands the account it is paid to.
        let transfer = [
            coded(bt::PAYMENT_MEANS_TYPE_CODE, "30", Vec::new()),
            value(bt::PAYMENT_ACCOUNT_IDENTIFIER, one(bg::CREDIT_TRANSFER, 0)),
        ];
        assert!(cleared(
            &transfer,
            bt::PAYMENT_ACCOUNT_IDENTIFIER,
            one(bg::CREDIT_TRANSFER, 0)
        ));
        // The quantity alone in its line: the line goes with it.
        let alone = [value(bt::INVOICED_QUANTITY, line(0))];
        assert_eq!(
            cleared(&alone, bt::INVOICED_QUANTITY, line(0)),
            once_cleared_slowly(&alone, Profile::En16931).contains(&Slot {
                term: bt::INVOICED_QUANTITY,
                within: line(0),
            })
        );
        assert!(!cleared(
            &[at_invoice(bt::SPECIFICATION_IDENTIFIER)],
            bt::SPECIFICATION_IDENTIFIER,
            Vec::new()
        ));
    }

    /// The codes that meet or fail the conditions of the rules, for each
    /// term a condition looks at, so that the drafts made below meet them
    /// and fail them.
    fn condition_codes() -> BTreeMap<u16, Vec<&'static str>> {
        let mut codes: BTreeMap<u16, Vec<&'static str>> = BTreeMap::new();
        for duty in DUTIES {
            match condition_of(duty) {
                Some(Condition::Coded { terms, codes: met }) => {
                    for term in terms {
                        codes.entry(*term).or_default().extend(met);
                    }
                }
                Some(Condition::CodedOther { term, codes: met }) => {
                    codes.entry(term).or_default().extend(met);
                    codes.entry(term).or_default().push(OTHER_CODE);
                }
                Some(Condition::Given(term)) => {
                    codes.entry(term).or_default().push(ANY_VALUE);
                }
                Some(Condition::Differ(one, other)) => {
                    let [first, second] = DIFFERENT_AMOUNTS;
                    codes.entry(one).or_default().push(first);
                    codes.entry(other).or_default().extend([second, first]);
                }
                Some(Condition::CodedApart(one, other)) => {
                    codes.entry(one).or_default().push(OTHER_CODE);
                    codes.entry(one).or_default().push(ANY_VALUE);
                    codes.entry(other).or_default().push(ANY_VALUE);
                }
                None => {}
            }
        }
        // Several rules name the same code.
        for met in codes.values_mut() {
            let mut seen = BTreeSet::new();
            met.retain(|code| seen.insert(*code));
        }
        codes
    }

    /// A code no condition names.
    const OTHER_CODE: &str = "ZZZ";
    /// A value that is no code.
    const ANY_VALUE: &str = "value";
    /// Two amounts that differ.
    const DIFFERENT_AMOUNTS: [&str; 2] = ["100.00", "119.00"];
    /// How many occurrences of each repeatable group the drafts below use.
    const OCCURRENCES: usize = 2;
    /// How many of each outermost one the drafts of many occurrences use.
    const MANY_OCCURRENCES: usize = 5;
    /// How many of the values in a hundred a draft holds, in turn: sparse ones,
    /// where a value is often the last of its group, and full ones.
    const DENSITIES: [u64; 4] = [5, 15, 40, 80];

    /// A value of every term at every occurrence the drafts use, so many of the
    /// outermost groups and of those within each. The codes a condition looks
    /// at are dealt out to the occurrences in turn, beginning with the one at
    /// `first`: a term that stands once has another one with each, so that two
    /// terms also state the same code.
    fn every_value(first: usize, outermost: usize, within_those: usize) -> Vec<Entry> {
        let codes = condition_codes();
        let mut entries = Vec::new();
        for term in &TERMS {
            let repeated = repeatable_groups(term.group);
            let mut withins: Vec<Vec<Occurrence>> = vec![Vec::new()];
            for (depth, group) in repeated.into_iter().enumerate() {
                let occurrences = if depth == 0 { outermost } else { within_those };
                withins = withins
                    .into_iter()
                    .flat_map(|within| {
                        (0..occurrences).map(move |index| {
                            let mut deeper = within.clone();
                            deeper.push(Occurrence { group, index });
                            deeper
                        })
                    })
                    .collect();
            }
            let texts = codes.get(&term.number).cloned().unwrap_or(vec![ANY_VALUE]);
            for (index, within) in withins.into_iter().enumerate() {
                let text = texts[(first + index) % texts.len()];
                entries.push(coded(term.number, text, within));
            }
        }
        entries
    }

    /// Picks values of a pool by a sequence of numbers that repeats with the
    /// seed, about `percent` of them: the same drafts on every run.
    fn some_of(pool: &[Entry], seed: u64, percent: u64) -> Vec<Entry> {
        // The multiplier and increment of a common linear congruential
        // generator (Knuth's MMIX).
        const MULTIPLIER: u64 = 6_364_136_223_846_793_005;
        const INCREMENT: u64 = 1_442_695_040_888_963_407;
        const PERCENT: u64 = 100;
        let mut state = seed;
        pool.iter()
            .filter(|_| {
                state = state.wrapping_mul(MULTIPLIER).wrapping_add(INCREMENT);
                (state >> 33) % PERCENT < percent
            })
            .cloned()
            .collect()
    }

    /// The drafts made of values of every term, each with the number it is
    /// picked by.
    ///
    /// Each code of a condition has its turn at every occurrence, with every
    /// density.
    fn drafts_of_every_term() -> impl Iterator<Item = (u64, Vec<Entry>)> {
        let turns = condition_codes().values().map(Vec::len).max().unwrap_or(1);
        (0..turns)
            .flat_map(|first| DENSITIES.map(|percent| (first, percent)))
            .zip(0..)
            .map(|((first, percent), seed)| {
                (
                    seed,
                    some_of(&every_value(first, OCCURRENCES, OCCURRENCES), seed, percent),
                )
            })
    }

    /// Among those drafts are both answers to the conditions that compare two
    /// terms, and every code of a means of payment a rule asks for.
    #[test]
    fn the_drafts_meet_each_condition_and_fail_it() {
        let drafts: Vec<Vec<Entry>> = drafts_of_every_term().map(|(_, entries)| entries).collect();
        let text = |entries: &[Entry], term: u16| {
            let entry = entries.iter().find(|entry| entry.term == term)?;
            Some(entry.text.clone())
        };
        for (one, other) in [
            (bt::VAT_ACCOUNTING_CURRENCY_CODE, bt::INVOICE_CURRENCY_CODE),
            (
                bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT,
                bt::INVOICE_TOTAL_AMOUNT_WITH_VAT,
            ),
        ] {
            let equal: BTreeSet<bool> = drafts
                .iter()
                .filter_map(|entries| Some(text(entries, one)? == text(entries, other)?))
                .collect();
            assert_eq!(equal, BTreeSet::from([false, true]), "BT-{one}, BT-{other}");
        }
        let means: BTreeSet<String> = drafts
            .iter()
            .filter_map(|entries| text(entries, bt::PAYMENT_MEANS_TYPE_CODE))
            .collect();
        for code in &condition_codes()[&bt::PAYMENT_MEANS_TYPE_CODE] {
            assert!(means.contains(*code), "{code}");
        }
    }

    /// The quick judgement answers as the slow one, for every place of many
    /// drafts made of values of every term, under both profiles: sparse ones,
    /// where a value is often the last of its group, and full ones.
    #[test]
    fn the_quick_judgement_once_cleared_answers_as_judging_anew() {
        for (seed, entries) in drafts_of_every_term() {
            for profile in Profile::ALL {
                assert_eq!(
                    demanded_once_cleared(&entries, &[], profile),
                    once_cleared_slowly(&entries, profile),
                    "draft {seed} under {profile:?}"
                );
            }
        }
    }

    /// The same for drafts of more occurrences than stand for all: only there
    /// some are left out.
    #[test]
    fn the_quick_judgement_answers_the_same_for_many_occurrences() {
        let turns = condition_codes().values().map(Vec::len).max().unwrap_or(1);
        let mut left_out = 0;
        for (first, seed) in (0..turns).zip(0..) {
            for percent in DENSITIES {
                let entries = some_of(&every_value(first, MANY_OCCURRENCES, 1), seed, percent);
                for profile in Profile::ALL {
                    let near = Near::of(&entries, &[], profile);
                    left_out += near.by_occurrence.len() - near.standing_for_all.len();
                    assert_eq!(
                        demanded_once_cleared(&entries, &[], profile),
                        once_cleared_slowly(&entries, profile),
                        "draft {seed}, {percent} percent, under {profile:?}"
                    );
                }
            }
        }
        assert!(left_out > 0, "all were looked at");
    }

    /// Lines that differ only in what no rule looks at from outside them look
    /// alike, however many ways they differ.
    #[test]
    fn lines_with_different_fields_look_alike_to_the_rules() {
        let fields = [
            bt::ITEM_NAME,
            bt::INVOICED_QUANTITY,
            bt::INVOICE_LINE_NOTE,
            bt::ITEM_DESCRIPTION,
        ];
        let mut entries = Vec::new();
        for index in 0..1 << fields.len() {
            let category = if index % 2 == 0 { "S" } else { "Z" };
            entries.push(coded(
                bt::INVOICED_ITEM_VAT_CATEGORY_CODE,
                category,
                line(index),
            ));
            for (bit, term) in fields.into_iter().enumerate() {
                if index >> bit & 1 == 1 {
                    entries.push(value(term, line(index)));
                }
            }
        }
        for profile in Profile::ALL {
            let near = Near::of(&entries, &[], profile);
            let all: Vec<usize> = near.standing_for_all.iter().map(|at| at.index).collect();
            // Two of each category.
            assert_eq!(all, [0, 1, 2, 3], "{profile:?}");
        }
    }

    /// The same for drafts of few values, where what another occurrence holds
    /// decides: each value a condition looks at, beside a value of a group that
    /// repeats, alone in one occurrence of it or in two.
    #[test]
    fn the_quick_judgement_minds_the_other_occurrences_of_a_group() {
        let conditions: Vec<Entry> = condition_codes()
            .into_iter()
            .flat_map(|(term, codes)| {
                let within: Vec<Occurrence> =
                    repeatable_groups(term_by_number(term).and_then(|term| term.group))
                        .into_iter()
                        .map(|group| Occurrence { group, index: 2 })
                        .collect();
                codes
                    .into_iter()
                    .map(move |code| coded(term, code, within.clone()))
            })
            .collect();
        for term in &TERMS {
            let groups = repeatable_groups(term.group);
            if groups.is_empty() {
                continue;
            }
            let of = |first: usize| {
                let within = groups.iter().enumerate().map(|(depth, group)| Occurrence {
                    group: *group,
                    index: if depth == 0 { first } else { 0 },
                });
                value(term.number, within.collect())
            };
            for condition in &conditions {
                for others in [vec![of(0)], vec![of(1)], vec![of(0), of(1)]] {
                    let mut entries = vec![condition.clone()];
                    entries.extend(others);
                    for profile in Profile::ALL {
                        assert_eq!(
                            demanded_once_cleared(&entries, &[], profile),
                            once_cleared_slowly(&entries, profile),
                            "{entries:?} under {profile:?}"
                        );
                    }
                }
            }
        }
    }

    /// The account of the first of two credit transfers can go: the other is
    /// paid to then. That of the only one stays demanded.
    #[test]
    fn an_account_is_demanded_only_where_it_is_the_last() {
        let account = |index: usize| {
            value(
                bt::PAYMENT_ACCOUNT_IDENTIFIER,
                one(bg::CREDIT_TRANSFER, index),
            )
        };
        let means = coded(bt::PAYMENT_MEANS_TYPE_CODE, "58", Vec::new());
        let demanded = |entries: &[Entry], index: usize| {
            demanded_once_cleared(entries, &[], Profile::En16931).contains(&Slot {
                term: bt::PAYMENT_ACCOUNT_IDENTIFIER,
                within: one(bg::CREDIT_TRANSFER, index),
            })
        };
        assert!(demanded(&[means.clone(), account(0)], 0));
        // The one left is the second, once the first is gone.
        assert!(demanded(&[means.clone(), account(1)], 1));
        let two = [means, account(0), account(1)];
        assert!(!demanded(&two, 0));
        assert!(!demanded(&two, 1));
    }

    /// Required as long as its group stands is cleared demand and more: a
    /// place differs from it only where its values are all its group has,
    /// as the group would go with them, on every draft of the test above.
    #[test]
    fn required_while_its_group_stands_differs_only_for_the_last_value_of_a_group() {
        for (seed, entries) in drafts_of_every_term() {
            let counted = values_per_group(&entries);
            for profile in Profile::ALL {
                let cleared = demanded_once_cleared(&entries, &[], profile);
                let standing = demanded_while_its_group_stands(&entries, &[], profile);
                assert!(
                    cleared.is_subset(&standing),
                    "draft {seed} under {profile:?}"
                );
                for place in standing.difference(&cleared) {
                    let own: Vec<&Entry> = entries
                        .iter()
                        .filter(|entry| entry.term == place.term && entry.within == place.within)
                        .collect();
                    let deciding = deciding_groups(place.term, profile);
                    assert!(
                        alone_in_a_group(&own, &counted, &deciding),
                        "draft {seed} under {profile:?}: BT-{}",
                        place.term
                    );
                }
            }
        }
    }

    // The table of demanded_while_its_group_stands, row by row.
    #[test]
    fn a_place_required_while_its_group_stands_is_named_as_its_table_says() {
        let required = |entries: &[Entry], term: u16, within: Vec<Occurrence>| {
            demanded_while_its_group_stands(entries, &[], Profile::En16931)
                .contains(&Slot { term, within })
        };
        let at_invoice = |term: u16| value(term, Vec::new());

        assert!(required(
            &[at_invoice(bt::INVOICE_NUMBER)],
            bt::INVOICE_NUMBER,
            Vec::new()
        ));
        let alone = [value(bt::ITEM_NAME, line(0))];
        assert!(required(&alone, bt::ITEM_NAME, line(0)));
        assert!(
            !demanded_once_cleared(&alone, &[], Profile::En16931).contains(&Slot {
                term: bt::ITEM_NAME,
                within: line(0),
            })
        );
        let with_other = [
            value(bt::ITEM_NAME, line(0)),
            value(bt::INVOICED_QUANTITY, line(0)),
        ];
        assert!(required(&with_other, bt::ITEM_NAME, line(0)));
        assert!(!required(
            &[at_invoice(bt::BUYER_REFERENCE)],
            bt::BUYER_REFERENCE,
            Vec::new()
        ));
        let both = [
            at_invoice(bt::SELLER_VAT_IDENTIFIER),
            at_invoice(bt::SELLER_IDENTIFIER),
        ];
        assert!(!required(&both, bt::SELLER_VAT_IDENTIFIER, Vec::new()));
    }

    // The table of asked_by_the_conversion_once_cleared, row by row.
    #[test]
    fn a_place_the_conversion_alone_asks_for_is_named_as_its_table_says() {
        let asked = |entries: &[Entry], term: u16, within: Vec<Occurrence>| {
            asked_by_the_conversion_once_cleared(entries, &[]).contains(&Slot { term, within })
        };
        let note = |index: usize| one(bg::NOTE, index);
        let text = value(bt::INVOICE_NOTE, note(0));
        let subject = value(bt::INVOICE_NOTE_SUBJECT_CODE, note(0));
        let with_subject = [text.clone(), subject];
        assert!(asked(&with_subject, bt::INVOICE_NOTE, note(0)));
        assert!(!asked(
            &with_subject,
            bt::INVOICE_NOTE_SUBJECT_CODE,
            note(0)
        ));
        assert!(!asked(
            std::slice::from_ref(&text),
            bt::INVOICE_NOTE,
            note(0)
        ));
        let beside_another = [text, value(bt::INVOICE_NOTE_SUBJECT_CODE, note(1))];
        assert!(!asked(&beside_another, bt::INVOICE_NOTE, note(0)));

        let number = value(bt::PAYMENT_CARD_PRIMARY_ACCOUNT_NUMBER, Vec::new());
        let holder = value(bt::PAYMENT_CARD_HOLDER_NAME, Vec::new());
        let means = value(bt::PAYMENT_MEANS_TYPE_CODE, Vec::new());
        let with_holder = [number.clone(), holder];
        assert!(asked(
            &with_holder,
            bt::PAYMENT_CARD_PRIMARY_ACCOUNT_NUMBER,
            Vec::new()
        ));
        assert!(!asked(
            &with_holder,
            bt::PAYMENT_CARD_HOLDER_NAME,
            Vec::new()
        ));
        assert!(!asked(
            &[number, means],
            bt::PAYMENT_CARD_PRIMARY_ACCOUNT_NUMBER,
            Vec::new()
        ));
        let line_values = [
            value(bt::ITEM_NAME, line(0)),
            value(bt::INVOICED_QUANTITY, line(0)),
        ];
        assert!(!asked(&line_values, bt::ITEM_NAME, line(0)));
    }

    /// The places the conversion misses a value at.
    fn missed_by_the_conversion(entries: Vec<Entry>, profile: Profile) -> BTreeSet<Slot> {
        let mut draft = Held::read_from(
            "invoice.pdf".to_owned(),
            Arc::default(),
            Vec::new(),
            Draft { entries },
        );
        draft.write_for(profile);
        match judge(&draft).converted() {
            Converted::Problems(problems) => problems
                .iter()
                .filter(|problem| problem.kind == ProblemKind::Missing)
                .filter_map(|problem| match problem.subject {
                    Subject::Term(term) => Some(place_at(term, &problem.within)),
                    Subject::Group(_) => None,
                })
                .collect(),
            Converted::Invoice(_) | Converted::Failed => BTreeSet::new(),
        }
    }

    /// The places foreseen to stay are those the conversion then asks for, on
    /// drafts made of values of every term: a term it comes to ask for later
    /// without a rule is found here.
    #[test]
    fn what_the_conversion_asks_for_once_cleared_is_foreseen() {
        let mut met = BTreeSet::new();
        for (seed, entries) in drafts_of_every_term() {
            let alone = asked_by_the_conversion_once_cleared(&entries, &[]);
            met.extend(alone.iter().map(|place| place.term));
            for profile in Profile::ALL {
                let by_rules = demanded_once_cleared(&entries, &[], profile);
                for place in given_places(&entries) {
                    if by_rules.contains(&place) {
                        continue;
                    }
                    let missed = missed_by_the_conversion(without(&entries, &place), profile);
                    assert_eq!(
                        alone.contains(&place),
                        missed.contains(&place),
                        "draft {seed} under {profile:?}: BT-{} at {:?}",
                        place.term,
                        place.within
                    );
                }
            }
        }
        assert_eq!(
            met,
            ASKED_BY_THE_CONVERSION_ALONE.iter().copied().collect(),
            "a term of the table no draft of this test holds"
        );
    }

    #[test]
    fn every_invoice_needs_a_line_and_a_row_of_the_vat_breakdown() {
        for profile in Profile::ALL {
            let needed: Vec<u16> = GROUPS
                .iter()
                .map(|group| group.number)
                .filter(|group| needed_at_least_once(*group, profile))
                .collect();
            assert_eq!(needed, [bg::VAT_BREAKDOWN, bg::LINE]);
        }
    }

    /// Whether a value of a term decides by itself what else is demanded.
    fn decides(term: u16) -> bool {
        DUTIES
            .iter()
            .filter_map(condition_of)
            .any(|condition| match condition {
                Condition::Coded { terms, .. } => terms.contains(&term),
                Condition::CodedOther { term: named, .. } | Condition::Given(named) => {
                    named == term
                }
                Condition::Differ(one, other) | Condition::CodedApart(one, other) => {
                    one == term || other == term
                }
            })
    }

    /// Every field of the standard added alone: its groups demand what they
    /// demand with a value there, and the field itself where it is demanded.
    /// So every group that can be added is marked by its rules, under each
    /// profile, the groups within others and each occurrence included.
    #[test]
    fn an_added_place_makes_its_groups_demand_what_a_value_would() {
        let mut in_groups = 0;
        for profile in [Profile::En16931, Profile::XRechnung] {
            for term in TERMS {
                let within: Vec<Occurrence> = repeatable_groups(term.group)
                    .into_iter()
                    .map(|group| Occurrence { group, index: 1 })
                    .collect();
                let place = Slot {
                    term: term.number,
                    within: within.clone(),
                };
                let found: BTreeSet<Slot> = demanded_places_beside(&[], &[&place], profile)
                    .into_iter()
                    .collect();
                if decides(term.number) || given_by_profile(term.number, profile) {
                    // A value there sets off more; the group itself still
                    // demands what it does beside any other place.
                    continue;
                }
                let value = [Entry::new(term.number, "x", Origin::User).in_occurrences(within)];
                let mut wanted: BTreeSet<Slot> =
                    demanded_places(&value, profile).into_iter().collect();
                wanted.extend(demanded_while_its_group_stands(&value, &[], profile));
                // A value may meet a rule that takes one of several: an empty
                // place never does.
                wanted.extend(demanded_places(&[], profile));
                // Of several values that meet a rule, the one added is the
                // one that lacks, in place of the one shown otherwise.
                let others = alternatives(term.number, profile);
                if !others.is_empty() && found.contains(&place) && !wanted.contains(&place) {
                    wanted.retain(|slot| !others.contains(&slot.term));
                    wanted.insert(place.clone());
                }
                assert_eq!(found, wanted, "{} under {profile:?}", term.number);
                in_groups += usize::from(term.group.is_some() && found.contains(&place));
            }
        }
        assert!(in_groups > 0, "some field of a group is demanded");
    }

    // The table of asked_by_the_conversion_beside, row by row.
    #[test]
    fn a_note_and_a_card_added_lack_what_the_conversion_asks_for() {
        let note = |index: usize| {
            vec![Occurrence {
                group: bg::NOTE,
                index,
            }]
        };
        let slot = |term: u16, within: Vec<Occurrence>| Slot { term, within };
        let asked =
            |entries: &[Entry], added: &Slot| asked_by_the_conversion_beside(entries, &[added]);
        let text = slot(bt::INVOICE_NOTE, note(0));
        let subject = slot(bt::INVOICE_NOTE_SUBJECT_CODE, note(0));
        assert_eq!(asked(&[], &subject), std::slice::from_ref(&text));
        assert_eq!(asked(&[], &text), std::slice::from_ref(&text));
        let other = Entry::new(bt::INVOICE_NOTE, "x", Origin::User).in_occurrences(note(1));
        assert_eq!(asked(&[other], &text), std::slice::from_ref(&text));
        let same = Entry::new(bt::INVOICE_NOTE, "x", Origin::User).in_occurrences(note(0));
        assert_eq!(asked(&[same], &subject), []);
        let holder = slot(bt::PAYMENT_CARD_HOLDER_NAME, Vec::new());
        let number = slot(bt::PAYMENT_CARD_PRIMARY_ACCOUNT_NUMBER, Vec::new());
        assert_eq!(asked(&[], &holder), [number]);
        assert_eq!(asked(&[], &slot(bt::BUYER_REFERENCE, Vec::new())), []);
    }

    /// A value beside an empty place added: the group stays once the value
    /// goes, so that a demanded one would come back empty.
    #[test]
    fn an_empty_place_added_keeps_the_group_of_the_last_value() {
        let line = vec![Occurrence {
            group: bg::LINE,
            index: 0,
        }];
        let name = Entry::new(bt::ITEM_NAME, "x", Origin::User).in_occurrences(line.clone());
        let place = Slot {
            term: bt::ITEM_NAME,
            within: line.clone(),
        };
        let quantity = Slot {
            term: bt::INVOICED_QUANTITY,
            within: line,
        };
        let stays = |added: &[&Slot]| {
            demanded_once_cleared(std::slice::from_ref(&name), added, Profile::En16931)
                .contains(&place)
        };
        assert!(!stays(&[]));
        assert!(stays(&[&quantity]));
        // Added itself, it goes whole.
        assert!(!stays(&[&place]));
    }
}
