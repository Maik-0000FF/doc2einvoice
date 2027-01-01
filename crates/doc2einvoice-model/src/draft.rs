// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! An invoice as it is being put together: values found on a page, given by
//! a model or typed by the user, each with where it came from, before the
//! invoice is complete.
//!
//! A draft holds text, not typed values: turning text into an amount or a
//! date is a step of its own that can fail. The text is written in one form
//! per data type, whatever the page printed, so that every later step reads
//! it the same way:
//!
//! | Data type                                  | Form          | Page may print |
//! |--------------------------------------------|---------------|----------------|
//! | date                                       | `2026-11-21`  | 21.11.2026     |
//! | amount, unit price, quantity, percentage   | `1234.5`      | 1.234,50 €     |
//! | code, identifier, reference, text          | as printed    |                |
//!
//! An identifier may be formed after a scheme. The scheme is not part of the
//! text: it stands beside it, as the standard holds it.
//!
//! The form of a date is [`DATE_FORMAT`].
//!
//! Nothing in a draft is required; what an invoice requires is checked when
//! it is made from the draft.

use std::sync::Arc;

/// The form a draft writes a date in, as a `chrono` format: `2026-11-21`.
pub const DATE_FORMAT: &str = "%Y-%m-%d";

/// Where a value came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// Found on the page by a rule of the extraction.
    Rule,
    /// Worked out by a rule of the extraction from values found on the page,
    /// which bear it out: the page does not print the value itself. Whatever
    /// shows a draft has to tell the user so.
    Derived,
    /// Proposed by a language model.
    Model,
    /// Typed or confirmed by the user.
    User,
    /// Stated by an e-invoice the draft was made from.
    Invoice,
}

/// What a draft was made from. It settles how its values are meant, those the
/// user changed as well: beside values of a page, one of the user is read as
/// the page is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DraftSource {
    /// The printed pages of a document. A page may print a value with another
    /// sign than the standard states it with.
    Pages,
    /// An e-invoice. It states each value as the standard has it, so that none
    /// is ever taken with another sign: one that is wrong is shown as wrong.
    Invoice,
}

/// Where on a page a value was found, in points from the top left corner of
/// the page as it is shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Location {
    /// The page, counted from zero.
    pub page: usize,
    /// The left edge.
    pub left: f64,
    /// The top edge.
    pub top: f64,
    /// The right edge.
    pub right: f64,
    /// The bottom edge.
    pub bottom: f64,
}

/// One occurrence of a repeated business group, such as the second invoice
/// line: the number of the group and the place of the occurrence, counted
/// from zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Occurrence {
    /// The number of the business group, 25 for BG-25.
    pub group: u16,
    /// The place of this occurrence among those of the group.
    pub index: usize,
}

/// The scheme an identifier is formed after, such as the code of the register
/// a register number is taken from.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Scheme {
    /// The identifier of the scheme, a code of the list the business term
    /// names.
    pub identifier: String,
    /// The version of the scheme. Only the classification of an item
    /// (BT-158) states one.
    pub version: Option<String>,
}

/// One value of a draft.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// The number of the business term, 27 for BT-27.
    pub term: u16,
    /// The occurrences of repeated groups the value stands in, outermost
    /// first: none for a term of the invoice itself, the line for a term of
    /// an invoice line.
    pub within: Vec<Occurrence>,
    /// The value as text.
    pub text: String,
    /// The scheme the value is formed after, for an identifier that states
    /// one. The standard asks for it with some identifiers, as the electronic
    /// addresses (BT-34, BT-49), and allows it with others; a value of any
    /// other kind has none.
    pub scheme: Option<Scheme>,
    /// Where it came from.
    pub origin: Origin,
    /// Where it was found on a page, if it was.
    pub location: Option<Location>,
    /// Where the e-invoice it was read from states it, as the findings of a
    /// check name a place: `/Invoice[1]/InvoiceLine[2]/ID[1]`. It is shared:
    /// a draft is copied again and again while it is edited.
    pub stated_at: Option<Arc<str>>,
}

impl Entry {
    /// A value of a business term of the invoice itself: it stands in no
    /// repeated group, is formed after no scheme and was found at no place of
    /// a page or of an e-invoice. What differs is added with the methods below,
    /// so that a new part of an entry changes only the places that set it.
    pub fn new(term: u16, text: impl Into<String>, origin: Origin) -> Self {
        Self {
            term,
            within: Vec::new(),
            text: text.into(),
            scheme: None,
            origin,
            location: None,
            stated_at: None,
        }
    }

    /// The value, standing in the given occurrences of repeated groups,
    /// outermost first.
    #[must_use]
    pub fn in_occurrences(mut self, within: Vec<Occurrence>) -> Self {
        self.within = within;
        self
    }

    /// The value, formed after the given scheme.
    #[must_use]
    pub fn formed_after(mut self, scheme: Scheme) -> Self {
        self.scheme = Some(scheme);
        self
    }

    /// The value, found at the given place of a page, if it was found at
    /// one.
    #[must_use]
    pub fn found_at(mut self, location: Option<Location>) -> Self {
        self.location = location;
        self
    }

    /// The value, stated at the given place of an e-invoice, if it was read
    /// from one.
    #[must_use]
    pub fn stated_at(mut self, place: Option<Arc<str>>) -> Self {
        self.stated_at = place;
        self
    }

    /// Whether both are the same value, wherever an e-invoice states them: that
    /// place only leads there, and says nothing of the value.
    #[must_use]
    pub fn says_same_as(&self, other: &Self) -> bool {
        let Self {
            term,
            within,
            text,
            scheme,
            origin,
            location,
            stated_at: _,
        } = self;
        *term == other.term
            && *within == other.within
            && *text == other.text
            && *scheme == other.scheme
            && *origin == other.origin
            && *location == other.location
    }
}

/// An invoice being put together.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Draft {
    /// The values, in the order they were found or given.
    pub entries: Vec<Entry>,
}

impl Draft {
    /// The values of the business term `term`, in every occurrence.
    pub fn values_of(&self, term: u16) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(move |entry| entry.term == term)
    }
}

#[cfg(test)]
mod tests {
    use super::{Draft, Entry, Location, Occurrence, Origin, Scheme};
    use crate::numbers::{bg, bt};

    fn entry(term: u16, within: Vec<Occurrence>, text: &str) -> Entry {
        Entry::new(term, text, Origin::Rule).in_occurrences(within)
    }

    #[test]
    fn a_new_entry_holds_only_what_it_is_given() {
        let made = Entry::new(bt::SELLER_NAME, "Sample Seller", Origin::User);

        assert_eq!(
            made,
            Entry {
                term: bt::SELLER_NAME,
                within: Vec::new(),
                text: "Sample Seller".to_owned(),
                scheme: None,
                origin: Origin::User,
                location: None,
                stated_at: None,
            }
        );
    }

    #[test]
    fn what_is_added_to_an_entry_changes_only_that_part() {
        let line = Occurrence {
            group: bg::LINE,
            index: 1,
        };
        let scheme = Scheme {
            identifier: "0160".to_owned(),
            version: None,
        };
        let place = Location {
            page: 0,
            left: 1.0,
            top: 2.0,
            right: 3.0,
            bottom: 4.0,
        };
        let plain = Entry::new(bt::ITEM_STANDARD_IDENTIFIER, "4012345000009", Origin::Rule);

        assert_eq!(
            plain.clone().in_occurrences(vec![line]),
            Entry {
                within: vec![line],
                ..plain.clone()
            }
        );
        assert_eq!(
            plain.clone().formed_after(scheme.clone()),
            Entry {
                scheme: Some(scheme),
                ..plain.clone()
            }
        );
        assert_eq!(
            plain.clone().found_at(Some(place)),
            Entry {
                location: Some(place),
                ..plain.clone()
            }
        );
        assert_eq!(plain.clone().found_at(None), plain);
        let stated = plain.clone().stated_at(Some("/Invoice[1]/ID[1]".into()));
        assert_eq!(
            stated,
            Entry {
                stated_at: Some("/Invoice[1]/ID[1]".into()),
                ..plain.clone()
            }
        );
        assert_eq!(stated.stated_at(None), plain);
    }

    #[test]
    fn a_value_is_the_same_wherever_an_e_invoice_states_it() {
        let line = Occurrence {
            group: bg::LINE,
            index: 0,
        };
        let value = Entry::new(bt::ITEM_NAME, "Apfel", Origin::Invoice);
        let elsewhere = value.clone().stated_at(Some("/Invoice[1]".into()));
        assert!(value.says_same_as(&elsewhere));
        let scheme = Scheme {
            identifier: "0160".to_owned(),
            version: None,
        };
        let place = Location {
            page: 0,
            left: 1.0,
            top: 2.0,
            right: 3.0,
            bottom: 4.0,
        };
        for other in [
            Entry::new(bt::ITEM_DESCRIPTION, "Apfel", Origin::Invoice),
            Entry::new(bt::ITEM_NAME, "Birne", Origin::Invoice),
            Entry::new(bt::ITEM_NAME, "Apfel", Origin::User),
            value.clone().in_occurrences(vec![line]),
            value.clone().formed_after(scheme),
            value.clone().found_at(Some(place)),
        ] {
            assert!(!value.says_same_as(&other), "{other:?}");
        }
    }

    #[test]
    fn the_values_of_a_term_are_found_in_every_occurrence() {
        let draft = Draft {
            entries: vec![
                entry(bt::INVOICE_NUMBER, Vec::new(), "RE-1"),
                entry(
                    bt::ITEM_NAME,
                    vec![Occurrence {
                        group: bg::LINE,
                        index: 0,
                    }],
                    "Apfel",
                ),
                entry(
                    bt::ITEM_NAME,
                    vec![Occurrence {
                        group: bg::LINE,
                        index: 1,
                    }],
                    "Birne",
                ),
            ],
        };
        let names: Vec<&str> = draft
            .values_of(bt::ITEM_NAME)
            .map(|entry| entry.text.as_str())
            .collect();
        assert_eq!(names, ["Apfel", "Birne"]);
        assert_eq!(draft.values_of(bt::INVOICE_ISSUE_DATE).count(), 0);
    }
}
