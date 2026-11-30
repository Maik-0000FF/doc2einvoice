// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! A draft read from a PDF, as the user interface receives it.
//!
//! Everything here is data and identifiers. The only wording is the name the
//! standard gives a business term, in English. What the interface says about
//! a draft, it says in its own language files.
//!
//! The entries come in the order they are shown in: which group stands in
//! which is known here, and the interface only draws.

use doc2einvoice_model::{
    DataType, Draft, Entry, Location, Occurrence, Origin, Scheme, group_by_number, group_id,
    stands_at, term_by_number,
};
use doc2einvoice_pdf::{Page, PageLayout, PdfError};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::edit::{EditError, SlotState};
use super::session::{DraftId, FIRST_REVISION};
use crate::file::FileRefusal;

/// How a request to read an invoice from a PDF ended.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum DraftOutcome {
    /// The user closed the file dialog without choosing a file.
    Cancelled,
    /// The file is a PDF with text, and what was found on it is the draft.
    Drafted {
        /// What was found.
        draft: InvoiceDraft,
    },
    /// The file could not be read.
    Refused {
        /// Why not.
        refusal: DraftRefusal,
    },
    /// A file was chosen for a later request before this one ended. The
    /// later one decides the draft, and this answer is not shown.
    Superseded,
}

/// Why no draft was made from a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "reason", rename_all = "camelCase")]
#[ts(export)]
pub enum DraftRefusal {
    /// The path leads to a directory, a device or anything else but a file.
    NotAFile,
    /// The file does not exist or may not be read.
    Unreadable,
    /// The file is larger than what is read.
    #[serde(rename_all = "camelCase")]
    TooLarge {
        /// The largest size that is read, in bytes.
        #[ts(type = "number")]
        limit_bytes: u64,
    },
    /// The file is not a PDF, or it is damaged beyond reading.
    NotAPdf,
    /// The PDF is encrypted and cannot be opened without a password.
    Encrypted,
    /// The PDF has more pages than are read.
    TooManyPages {
        /// Number of pages of the PDF.
        #[ts(type = "number")]
        pages: usize,
        /// The largest number of pages that is read.
        #[ts(type = "number")]
        limit: usize,
    },
    /// The pages show more characters than are read.
    TooMuchText {
        /// The largest number of characters that is read.
        #[ts(type = "number")]
        limit: usize,
    },
    /// No page shows a character that can be read: the PDF holds pictures of
    /// its pages, as a scan does, or nothing.
    NoText,
    /// The PDF interpreter failed on this file in a way it could not report.
    ReaderFailed,
    /// Reading failed for a reason that lies in the program, not in the
    /// file: the work ended without an answer.
    Internal,
}

/// Why a file was not read, as a request for a draft names it.
impl From<FileRefusal> for DraftRefusal {
    fn from(refusal: FileRefusal) -> Self {
        match refusal {
            FileRefusal::NotAFile => Self::NotAFile,
            FileRefusal::Unreadable => Self::Unreadable,
            FileRefusal::TooLarge { limit_bytes } => Self::TooLarge { limit_bytes },
        }
    }
}

/// Why a PDF was not read, as a request for a draft names it. Every error
/// of the reader is named here: one it gains is settled here before the
/// program builds again.
impl From<PdfError> for DraftRefusal {
    fn from(error: PdfError) -> Self {
        match error {
            PdfError::Invalid => Self::NotAPdf,
            PdfError::Encrypted => Self::Encrypted,
            PdfError::TooLarge { limit } => Self::TooLarge {
                limit_bytes: bytes(limit),
            },
            PdfError::TooManyPages { pages, limit } => Self::TooManyPages { pages, limit },
            PdfError::TooMuchText { limit } => Self::TooMuchText { limit },
            PdfError::ReaderFailure => Self::ReaderFailed,
        }
    }
}

/// A size in memory as a size of a file. Where a file can be larger than
/// memory can address, the largest size of a file stands for it.
#[must_use]
pub fn bytes(size: usize) -> u64 {
    u64::try_from(size).unwrap_or(u64::MAX)
}

/// What was found on the pages of a PDF.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InvoiceDraft {
    /// The identifier of the draft. Every change names it.
    #[ts(type = "number")]
    pub id: u64,
    /// The revision of the draft. A draft is described this way only when it
    /// is read from its file, so this is the first revision; a command that
    /// describes a draft held again has to give its current one.
    #[ts(type = "number")]
    pub revision: u64,
    /// The name of the file, without its directory.
    pub file_name: String,
    /// The values, in the order they are shown in.
    pub entries: Vec<DraftEntry>,
    /// What the reader left out, page by page.
    pub pages: Vec<PageNotes>,
}

impl InvoiceDraft {
    /// The view of a draft just made from the pages of the file named.
    #[must_use]
    pub fn of(id: DraftId, file_name: &str, draft: &Draft, pages: Vec<PageNotes>) -> Self {
        let mut entries: Vec<&Entry> = draft.entries.iter().collect();
        // The sort keeps the order of the draft where two entries stand at
        // the same place.
        entries.sort_by_cached_key(|entry| place_of(entry));
        Self {
            id: id.number(),
            revision: FIRST_REVISION,
            file_name: file_name.to_owned(),
            entries: entries.into_iter().map(DraftEntry::of).collect(),
            pages,
        }
    }
}

/// How a change of a draft ended.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum EditOutcome {
    /// The change was made, or there was nothing to change. The place is
    /// shown as it is now.
    Changed {
        /// The place after the change.
        slot: SlotView,
    },
    /// The change was not made.
    Refused {
        /// Why not.
        refusal: EditRefusal,
    },
    /// The draft named is not held any more: a later file was chosen, or the
    /// latest file was refused and no draft is held. Nothing was changed.
    Superseded,
}

impl EditOutcome {
    /// How a change ended, as the core answers it.
    #[must_use]
    pub fn of(changed: Result<SlotState, EditError>) -> Self {
        match changed {
            Ok(state) => Self::Changed {
                slot: SlotView::of(&state),
            },
            Err(error) => Self::Refused {
                refusal: error.into(),
            },
        }
    }
}

/// Why a change of a draft was not made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "reason", rename_all = "camelCase")]
#[ts(export)]
pub enum EditRefusal {
    /// The number is no business term of the standard.
    UnknownTerm,
    /// The term does not stand at the occurrences named.
    Misplaced,
    /// The value or its scheme has more characters than are taken.
    TooLong {
        /// The most characters taken.
        #[ts(type = "number")]
        limit: usize,
    },
    /// Nothing stands at the place, and nothing was read there.
    NothingThere,
    /// The place was not changed, so there is nothing to bring back.
    NothingToRestore,
    /// The change failed for a reason that lies in the program: the work
    /// ended without an answer.
    Internal,
}

impl From<EditError> for EditRefusal {
    fn from(error: EditError) -> Self {
        match error {
            EditError::UnknownTerm => Self::UnknownTerm,
            EditError::Misplaced => Self::Misplaced,
            EditError::TooLong { limit } => Self::TooLong { limit },
            EditError::NothingThere => Self::NothingThere,
            EditError::NothingToRestore => Self::NothingToRestore,
        }
    }
}

/// One place of a draft after a change.
///
/// An answer may reach the interface after the answer to a later change.
/// The revision counts the changes of the whole draft, and an answer tells
/// only of its own place: the interface drops an answer whose revision is
/// lower than that of the answer it last showed for the same place, and
/// never one for another place.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SlotView {
    /// The revision of the draft after the change.
    #[ts(type = "number")]
    pub revision: u64,
    /// What stands at the place now, as it is made into an invoice.
    pub entries: Vec<DraftEntry>,
    /// What stood there before the user first changed it: nothing if the
    /// user did not, an empty list if the place held nothing. A value of the
    /// user was found on no page: where its place is marked on a page is
    /// told by these.
    pub read: Option<Vec<DraftEntry>>,
}

impl SlotView {
    fn of(state: &SlotState) -> Self {
        Self {
            revision: state.revision,
            entries: state.entries.iter().map(DraftEntry::of).collect(),
            read: state
                .read
                .as_ref()
                .map(|read| read.iter().map(DraftEntry::of).collect()),
        }
    }
}

/// Where an entry stands among the entries of a draft: whether its term is
/// unknown, the groups it stands in from the outermost on, each with the
/// occurrence the entry names, and the number of its term.
type Place = (bool, Vec<(u16, usize)>, u16);

/// Where an entry stands among the entries shown.
///
/// | Entry                                              | Stands                                   |
/// |----------------------------------------------------|------------------------------------------|
/// | a term of the invoice itself                       | first, by its number                     |
/// | a term of a group                                  | after the terms of the group around it; the groups by their number |
/// | a term of a repeated group                         | with its occurrence; the occurrences in their count |
/// | a term of a group within a repeated group          | with the occurrence of that group, after its own terms |
/// | names no occurrence of a repeated group it stands in | as its first occurrence: where it belongs is settled when an invoice is made |
/// | a number that is no business term                  | last, by its number                      |
/// | the same term at the same place as another         | in the order of the draft                |
fn place_of(entry: &Entry) -> Place {
    let Some(term) = term_by_number(entry.term) else {
        return (true, Vec::new(), entry.term);
    };
    let mut groups = Vec::new();
    let mut current = term.group.and_then(group_by_number);
    while let Some(group) = current {
        let occurrence = entry
            .within
            .iter()
            .find(|occurrence| occurrence.group == group.number)
            .map_or(0, |occurrence| occurrence.index);
        groups.push((group.number, occurrence));
        current = group.parent.and_then(group_by_number);
    }
    groups.reverse();
    (false, groups, entry.term)
}

/// One value of a draft.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DraftEntry {
    /// The number of the business term, 27 for BT-27.
    pub number: u16,
    /// What the standard says about the term; none for a number that is no
    /// business term.
    pub term: Option<KnownTerm>,
    /// The occurrences of repeated groups the value stands in, outermost
    /// first.
    pub within: Vec<EntryPlace>,
    /// The value as text, in the form a draft writes its data type in.
    pub text: String,
    /// The scheme the value is formed after, if it states one.
    pub scheme: Option<EntryScheme>,
    /// Where the value came from.
    pub origin: OriginKind,
    /// Where it was found on a page, if it was.
    pub location: Option<PageLocation>,
    /// Whether a value can be set at the place of the entry: false for a
    /// number that is no business term and for a term at occurrences of
    /// groups it does not stand in. Such an entry can only be removed.
    pub settable: bool,
}

impl DraftEntry {
    fn of(entry: &Entry) -> Self {
        Self {
            number: entry.term,
            term: term_by_number(entry.term).map(|term| KnownTerm {
                identifier: term.id(),
                data_type: term.data_type.into(),
            }),
            within: entry.within.iter().map(EntryPlace::of).collect(),
            text: entry.text.clone(),
            scheme: entry.scheme.as_ref().map(EntryScheme::of),
            origin: entry.origin.into(),
            location: entry.location.as_ref().map(PageLocation::of),
            settable: stands_at(entry.term, &entry.within).is_ok(),
        }
    }
}

/// A business term as the standard describes it. Its name is not part of it:
/// the interface takes it from its language files, by the identifier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct KnownTerm {
    /// The identifier as the standard writes it, such as `BT-27`.
    pub identifier: String,
    /// Its semantic data type.
    pub data_type: DataTypeKind,
}

/// One occurrence of a repeated business group, such as the second invoice
/// line, as the interface is given it and names it back in a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GroupOccurrence {
    /// The number of the business group, 25 for BG-25.
    pub group: u16,
    /// The place of the occurrence among those of the group, counted from
    /// zero.
    #[ts(type = "number")]
    pub index: usize,
}

impl From<Occurrence> for GroupOccurrence {
    fn from(occurrence: Occurrence) -> Self {
        Self {
            group: occurrence.group,
            index: occurrence.index,
        }
    }
}

impl From<GroupOccurrence> for Occurrence {
    fn from(occurrence: GroupOccurrence) -> Self {
        Self {
            group: occurrence.group,
            index: occurrence.index,
        }
    }
}

/// One occurrence of a repeated business group a value stands in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EntryPlace {
    /// The occurrence, exactly as the draft holds it. A change names the
    /// place of a value by these, also for a value that stands where its
    /// term cannot stand.
    pub occurrence: GroupOccurrence,
    /// The identifier of the group as the standard writes it, such as
    /// `BG-25`, to be shown.
    pub group_identifier: String,
}

impl EntryPlace {
    fn of(occurrence: &Occurrence) -> Self {
        Self {
            occurrence: (*occurrence).into(),
            group_identifier: group_id(occurrence.group),
        }
    }
}

/// The scheme an identifier is formed after, as the interface is given it
/// and names it back in a change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EntryScheme {
    /// The identifier of the scheme.
    pub identifier: String,
    /// The version of the scheme, if one is stated.
    pub version: Option<String>,
}

impl EntryScheme {
    fn of(scheme: &Scheme) -> Self {
        Self {
            identifier: scheme.identifier.clone(),
            version: scheme.version.clone(),
        }
    }
}

impl From<EntryScheme> for Scheme {
    fn from(scheme: EntryScheme) -> Self {
        Self {
            identifier: scheme.identifier,
            version: scheme.version,
        }
    }
}

/// Where on a page a value was found, in points from the top left corner of
/// the page as it is shown.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PageLocation {
    /// The page, counted from zero.
    #[ts(type = "number")]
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

impl PageLocation {
    fn of(location: &Location) -> Self {
        Self {
            page: location.page,
            left: location.left,
            top: location.top,
            right: location.right,
            bottom: location.bottom,
        }
    }
}

/// Where a value came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OriginKind {
    /// Found on the page.
    Rule,
    /// Worked out from values found on the page; the page does not print it.
    Derived,
    /// Proposed by a language model.
    Model,
    /// Typed or confirmed by the user.
    User,
}

impl From<Origin> for OriginKind {
    fn from(origin: Origin) -> Self {
        match origin {
            Origin::Rule => Self::Rule,
            Origin::Derived => Self::Derived,
            Origin::Model => Self::Model,
            Origin::User => Self::User,
        }
    }
}

/// The semantic data type of a business term.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DataTypeKind {
    /// An amount of money.
    Amount,
    /// A file carried in the invoice.
    BinaryObject,
    /// A code of a list.
    Code,
    /// A day.
    Date,
    /// A reference to a document.
    DocumentReference,
    /// An identifier.
    Identifier,
    /// A percentage.
    Percentage,
    /// A quantity.
    Quantity,
    /// A text.
    Text,
    /// The price of one unit.
    UnitPriceAmount,
}

impl From<DataType> for DataTypeKind {
    fn from(data_type: DataType) -> Self {
        match data_type {
            DataType::Amount => Self::Amount,
            DataType::BinaryObject => Self::BinaryObject,
            DataType::Code => Self::Code,
            DataType::Date => Self::Date,
            DataType::DocumentReference => Self::DocumentReference,
            DataType::Identifier => Self::Identifier,
            DataType::Percentage => Self::Percentage,
            DataType::Quantity => Self::Quantity,
            DataType::Text => Self::Text,
            DataType::UnitPriceAmount => Self::UnitPriceAmount,
        }
    }
}

/// What the reader left out of one page. The interface explains each count
/// that is not zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PageNotes {
    /// Characters that are drawn but could not be read.
    #[ts(type = "number")]
    pub unreadable: usize,
    /// Characters left out because their baseline is not horizontal, such as
    /// a watermark written across the page.
    #[ts(type = "number")]
    pub off_axis: usize,
    /// Characters left out because they repeat a character at the same
    /// place, as bold print made by drawing text twice does.
    #[ts(type = "number")]
    pub copied: usize,
}

impl PageNotes {
    /// The notes of a page and of the order its text was put in.
    #[must_use]
    pub const fn of(page: &Page, layout: &PageLayout) -> Self {
        Self {
            unreadable: page.unreadable_glyphs,
            off_axis: layout.off_axis_glyphs,
            copied: layout.copied_glyphs,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io;
    use std::path::Path;

    use doc2einvoice_model::{
        Draft, Entry, GROUPS, Location, Occurrence, Origin, Scheme, TERMS, bg, bt,
    };
    use doc2einvoice_pdf::PdfError;

    use super::{
        DataTypeKind, DraftEntry, DraftRefusal, EditOutcome, EditRefusal, EntryPlace, EntryScheme,
        GroupOccurrence, InvoiceDraft, KnownTerm, OriginKind, PageLocation, SlotView, bytes,
    };
    use crate::drafting::edit::{EditError, SlotState};
    use crate::drafting::session::{DraftId, FIRST_REVISION};
    use crate::file::FileRefusal;

    /// The identifier of the drafts of these tests.
    const ID: DraftId = DraftId::from_number(7);

    fn at(group: u16, index: usize) -> Occurrence {
        Occurrence { group, index }
    }

    fn entry(term: u16, within: &[Occurrence], text: &str) -> Entry {
        Entry::new(term, text, Origin::Rule).in_occurrences(within.to_vec())
    }

    /// The terms and texts of a view, in its order.
    fn shown(entries: Vec<Entry>) -> Vec<(u16, String)> {
        InvoiceDraft::of(ID, "invoice.pdf", &Draft { entries }, Vec::new())
            .entries
            .into_iter()
            .map(|entry| (entry.number, entry.text))
            .collect()
    }

    #[test]
    fn the_entries_are_shown_in_the_order_of_their_table() {
        /// A number the standard assigns no term.
        const UNKNOWN: u16 = 999;
        let second_line = [at(bg::LINE, 1)];
        let first_line = [at(bg::LINE, 0)];
        let entries = vec![
            entry(UNKNOWN, &[], "unknown"),
            entry(bt::ITEM_NAME, &second_line, "second item"),
            entry(bt::ITEM_NET_PRICE, &first_line, "first price"),
            entry(bt::INVOICE_LINE_NET_AMOUNT, &second_line, "second amount"),
            entry(bt::ITEM_NAME, &first_line, "first item"),
            entry(bt::INVOICE_LINE_NET_AMOUNT, &first_line, "first amount"),
            entry(bt::BUYER_NAME, &[], "buyer"),
            entry(bt::SELLER_CITY, &[], "seller city"),
            entry(bt::SELLER_NAME, &[], "seller"),
            entry(bt::INVOICE_ISSUE_DATE, &[], "date"),
            entry(bt::INVOICE_NUMBER, &[], "number"),
            // Without the line it belongs to: shown with the first.
            entry(bt::INVOICED_QUANTITY, &[], "loose quantity"),
            // The same term at the same place: the order of the draft.
            entry(bt::SELLER_IDENTIFIER, &[], "first identifier"),
            entry(bt::SELLER_IDENTIFIER, &[], "second identifier"),
        ];

        let texts: Vec<String> = shown(entries).into_iter().map(|(_, text)| text).collect();

        assert_eq!(
            texts,
            [
                "number",
                "date",
                "seller",
                "first identifier",
                "second identifier",
                "seller city",
                "buyer",
                "loose quantity",
                "first amount",
                "first price",
                "first item",
                "second amount",
                "second item",
                "unknown",
            ]
        );
    }

    #[test]
    fn an_entry_is_shown_with_what_the_standard_says_about_its_term() {
        let place = Location {
            page: 1,
            left: 10.0,
            top: 20.0,
            right: 30.0,
            bottom: 40.0,
        };
        let scheme = Scheme {
            identifier: "0160".to_owned(),
            version: None,
        };
        let draft = Draft {
            entries: vec![
                Entry::new(
                    bt::ITEM_STANDARD_IDENTIFIER,
                    "4012345000009",
                    Origin::Derived,
                )
                .in_occurrences(vec![at(bg::LINE, 2)])
                .formed_after(scheme)
                .found_at(Some(place)),
            ],
        };

        let view = InvoiceDraft::of(ID, "invoice.pdf", &draft, Vec::new());

        assert_eq!(view.file_name, "invoice.pdf");
        let [shown] = view.entries.as_slice() else {
            unreachable!("one entry: {:?}", view.entries)
        };
        assert_eq!(shown.number, bt::ITEM_STANDARD_IDENTIFIER);
        assert_eq!(
            shown.term,
            Some(KnownTerm {
                identifier: "BT-157".to_owned(),
                data_type: DataTypeKind::Identifier,
            })
        );
        assert_eq!(
            shown.within,
            [EntryPlace {
                occurrence: GroupOccurrence {
                    group: bg::LINE,
                    index: 2
                },
                group_identifier: "BG-25".to_owned(),
            }]
        );
        assert_eq!(shown.text, "4012345000009");
        assert_eq!(
            shown.scheme,
            Some(EntryScheme {
                identifier: "0160".to_owned(),
                version: None
            })
        );
        assert_eq!(shown.origin, OriginKind::Derived);
        assert_eq!(
            shown.location,
            Some(PageLocation {
                page: 1,
                left: 10.0,
                top: 20.0,
                right: 30.0,
                bottom: 40.0
            })
        );
    }

    #[test]
    fn a_number_that_is_no_term_is_shown_without_one() {
        let view = InvoiceDraft::of(
            ID,
            "invoice.pdf",
            &Draft {
                entries: vec![Entry::new(4, "x", Origin::User)],
            },
            Vec::new(),
        );

        assert_eq!(
            view.entries
                .iter()
                .map(|entry| (entry.number, entry.term.clone()))
                .collect::<Vec<_>>(),
            [(4, None)]
        );
    }

    #[test]
    fn an_entry_says_whether_a_value_can_be_set_at_its_place() {
        /// A number the standard assigns no term.
        const UNKNOWN: u16 = 4;
        let line = [at(bg::LINE, 0)];
        let entries = vec![
            entry(bt::INVOICE_NUMBER, &[], "settable"),
            entry(bt::ITEM_NAME, &line, "settable"),
            entry(bt::INVOICE_NUMBER, &line, "misplaced"),
            entry(bt::ITEM_NAME, &[], "misplaced"),
            entry(UNKNOWN, &[], "unknown"),
        ];

        let view = InvoiceDraft::of(ID, "invoice.pdf", &Draft { entries }, Vec::new());

        for shown in view.entries {
            assert_eq!(shown.settable, shown.text == "settable", "{shown:?}");
        }
    }

    #[test]
    fn a_draft_is_shown_with_its_identifier_and_its_first_revision() {
        let view = InvoiceDraft::of(ID, "invoice.pdf", &Draft::default(), Vec::new());

        assert_eq!((view.id, view.revision), (ID.number(), FIRST_REVISION));
    }

    #[test]
    fn a_place_and_a_scheme_come_back_as_the_draft_holds_them() -> serde_json::Result<()> {
        let occurrence = at(bg::ITEM_ATTRIBUTE, 3);
        let scheme = Scheme {
            identifier: "0160".to_owned(),
            version: Some("1.0".to_owned()),
        };
        let entry = Entry::new(bt::ITEM_ATTRIBUTE_NAME, "Colour", Origin::Rule)
            .in_occurrences(vec![occurrence])
            .formed_after(scheme.clone());
        let view = InvoiceDraft::of(
            ID,
            "invoice.pdf",
            &Draft {
                entries: vec![entry],
            },
            Vec::new(),
        );
        let [shown] = view.entries.as_slice() else {
            unreachable!("one entry: {:?}", view.entries)
        };

        // What the interface is given, it sends back as it is.
        let sent_place: GroupOccurrence =
            serde_json::from_str(&serde_json::to_string(&shown.within[0].occurrence)?)?;
        let sent_scheme: EntryScheme =
            serde_json::from_str(&serde_json::to_string(&shown.scheme)?)?;

        assert_eq!(Occurrence::from(sent_place), occurrence);
        assert_eq!(Scheme::from(sent_scheme), scheme);
        Ok(())
    }

    #[test]
    fn every_way_a_change_ends_has_its_answer() {
        let found = Entry::new(bt::INVOICE_NUMBER, "RE-1", Origin::Rule);
        let typed = Entry::new(bt::INVOICE_NUMBER, "RE-2", Origin::User);
        let changed = EditOutcome::of(Ok(SlotState {
            revision: 3,
            entries: vec![typed.clone()],
            read: Some(vec![found.clone()]),
        }));
        assert_eq!(
            changed,
            EditOutcome::Changed {
                slot: SlotView {
                    revision: 3,
                    entries: vec![DraftEntry::of(&typed)],
                    read: Some(vec![DraftEntry::of(&found)]),
                }
            }
        );

        let refusals = [
            (EditError::UnknownTerm, EditRefusal::UnknownTerm),
            (EditError::Misplaced, EditRefusal::Misplaced),
            (
                EditError::TooLong { limit: 5 },
                EditRefusal::TooLong { limit: 5 },
            ),
            (EditError::NothingThere, EditRefusal::NothingThere),
            (EditError::NothingToRestore, EditRefusal::NothingToRestore),
        ];
        for (error, refusal) in refusals {
            assert_eq!(
                EditOutcome::of(Err(error)),
                EditOutcome::Refused { refusal }
            );
        }
    }

    #[test]
    fn every_way_a_file_or_a_pdf_is_not_read_has_its_refusal() {
        const LIMIT: usize = 7;
        let files = [
            (FileRefusal::NotAFile, DraftRefusal::NotAFile),
            (FileRefusal::Unreadable, DraftRefusal::Unreadable),
            (
                FileRefusal::TooLarge {
                    limit_bytes: bytes(LIMIT),
                },
                DraftRefusal::TooLarge {
                    limit_bytes: bytes(LIMIT),
                },
            ),
        ];
        for (refusal, expected) in files {
            assert_eq!(DraftRefusal::from(refusal), expected);
        }
        let pdfs = [
            (PdfError::Invalid, DraftRefusal::NotAPdf),
            (PdfError::Encrypted, DraftRefusal::Encrypted),
            (
                PdfError::TooLarge { limit: LIMIT },
                DraftRefusal::TooLarge {
                    limit_bytes: bytes(LIMIT),
                },
            ),
            (
                PdfError::TooManyPages {
                    pages: 9,
                    limit: LIMIT,
                },
                DraftRefusal::TooManyPages {
                    pages: 9,
                    limit: LIMIT,
                },
            ),
            (
                PdfError::TooMuchText { limit: LIMIT },
                DraftRefusal::TooMuchText { limit: LIMIT },
            ),
            (PdfError::ReaderFailure, DraftRefusal::ReaderFailed),
        ];
        for (error, expected) in pdfs {
            assert_eq!(DraftRefusal::from(error), expected);
        }
    }

    /// The files the English names of the business terms and groups are
    /// written to, next to the bindings: the names are defined once, in the
    /// model, and the interface reads them from there by the identifier.
    const TERM_NAMES_FILE: &str = "terms.en.json";
    const GROUP_NAMES_FILE: &str = "groups.en.json";

    /// Writes names by their identifiers like the bindings are written, so
    /// that the check of the bindings reports a file that differs from the
    /// model.
    fn write_names(
        file: &str,
        names: impl Iterator<Item = (String, &'static str)>,
    ) -> io::Result<()> {
        let lines = names
            .map(|(identifier, name)| {
                Ok(format!(
                    "  {}: {}",
                    serde_json::to_string(&identifier)?,
                    serde_json::to_string(name)?
                ))
            })
            .collect::<Result<Vec<_>, serde_json::Error>>()?;
        fs::write(
            Path::new(env!("TS_RS_EXPORT_DIR")).join(file),
            format!("{{\n{}\n}}\n", lines.join(",\n")),
        )
    }

    #[test]
    fn the_names_of_the_terms_are_written_for_the_interface() -> io::Result<()> {
        write_names(
            TERM_NAMES_FILE,
            TERMS.iter().map(|term| (term.id(), term.name)),
        )
    }

    #[test]
    fn the_names_of_the_groups_are_written_for_the_interface() -> io::Result<()> {
        write_names(
            GROUP_NAMES_FILE,
            GROUPS.iter().map(|group| (group.id(), group.name)),
        )
    }
}
