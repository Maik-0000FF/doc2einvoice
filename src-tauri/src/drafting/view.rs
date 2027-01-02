// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! A draft read from a PDF, as the user interface receives it.
//!
//! Everything here is data and identifiers. The only wording is the name the
//! standard gives a business term, in English. What the interface says about
//! a draft, it says in its own language files.
//!
//! The places come in the order they are shown in: which group stands in
//! which is known here, and the interface only draws.

use std::collections::{BTreeMap, BTreeSet};

use doc2einvoice_model::{
    Adjustment, AdjustmentReason, Calculation, DataType, Difference, Entry, FormPart, GROUPS,
    Group, Location, Occurrence, Origin, ProblemKind, Scheme, Subject, TERMS, Term, bg, bt,
    form_rank, group_by_number, group_chain, group_id, stands_at, term_by_number,
};
use doc2einvoice_pdf::{Page, PageLayout, PdfError};
use doc2einvoice_syntax::Untaken;
use doc2einvoice_validation::{Duty, LegalDuty, Need, Subject as RuleSubject, category_of};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::conversion::{Converted, Judged};
use super::demands::{
    asked_by_the_conversion_once_cleared, demanded_once_cleared, demanded_while_its_group_stands,
    given_places,
};
use super::edit::{EditError, GroupAt, NamedGroup, NamedPlace, Slot, Standing};
use super::files::{Becomes, FileOf, MissingFile, files_of};
use super::history::{Did, History, Step};
use super::legal::{
    Detected, FoundIn, LawCheck, TaxLawChoice, country_code, demanded_by_law_once_cleared,
    law_check, listed_countries, offered_places, seller_country,
};
use super::numbering::{IdPath, Named, Numbering, OccurrenceId, Uncounted, counted};
use super::saved_history::HistoryDropped;
use super::session::{BackupLacks, Held};
use super::source::InvoiceSource;
use crate::checking::embedded::EmbeddedNote;
use crate::checking::outcome::ProfileKind;
use crate::documents::DocumentId;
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
        draft: Box<InvoiceDraft>,
    },
    /// The file could not be read.
    Refused {
        /// Why not.
        refusal: DraftRefusal,
    },
    /// An e-invoice is embedded in the PDF. Nothing is drafted yet: the user is
    /// asked whether to check it, or to make a draft of it or of the printed
    /// text.
    #[serde(rename_all = "camelCase")]
    HoldsInvoice {
        /// What names the request in the answer; the path stays in the core.
        #[ts(type = "number")]
        asked: u64,
        /// The name of the PDF, without its directory.
        name: String,
        /// Why no draft can be made of the e-invoice; none where one can.
        invoice_refused: Option<DraftRefusal>,
        /// Why none can be made of the printed text, as of a scan; none where
        /// one can.
        pages_refused: Option<DraftRefusal>,
    },
    /// A draft held was opened from the file, or saved to it. It is not read
    /// again: the window shows that draft.
    Open {
        /// The identifier of that draft.
        #[ts(type = "number")]
        id: u64,
        /// How it stands to what was asked for.
        version: OpenVersion,
    },
    /// The file of an entry of the files opened last is no longer there, or
    /// the entry is not in the list. Nothing was read, and the drafts held
    /// stay as they were.
    Gone,
    /// The draft file is open in another window, here or on another
    /// computer. Nothing was read: the user is asked whether to open it
    /// read-only, all the same, or not at all.
    OpenElsewhere {
        /// What names the request in the answer; the path stays in the core.
        #[ts(type = "number")]
        asked: u64,
        /// The name of the draft file, without its directory.
        name: String,
        /// Who holds it, as its lock says; none where the lock cannot be
        /// read.
        holder: Option<LockHolder>,
    },
}

/// Who holds a draft file open, as its lock says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LockHolder {
    /// The computer it is open on; empty where that computer has no name.
    pub host: String,
    /// The user it is open for; empty where the lock does not say.
    pub user: String,
    /// The version of the program it is open in.
    pub app: String,
    /// When it was opened there, in seconds since 1970.
    #[ts(type = "number")]
    pub opened: u64,
}

/// How a draft that is open stands to the version of its e-invoice a draft was
/// asked of, and to the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OpenVersion {
    /// It was made of the version asked for, or stands for its file alone.
    Same,
    /// The file has changed since the draft was made, and holds what was asked
    /// for.
    DraftEarlier,
    /// The file has changed since it was checked, and holds what the draft was
    /// made of.
    CheckEarlier,
    /// The two differ, and the file holds neither or cannot be read.
    Differs,
}

/// What the user answered to a PDF an e-invoice is embedded in, beside having
/// it checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum HoldsInvoiceDraft {
    /// Make a draft of the e-invoice.
    Invoice,
    /// Make a draft of the printed text.
    Pages,
    /// Do not open it.
    Cancel,
}

/// What the user answered to a draft file open in another window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OpenElsewhereAnswer {
    /// Open it to look at: saving asks for a new file.
    ReadOnly,
    /// Open it as any other draft file.
    Anyway,
    /// Do not open it.
    Cancel,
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
    /// The file is a draft file of a later version of the program, in a
    /// format this one does not know.
    NewerDraftFile {
        /// The version of the format the file states.
        format: u32,
    },
    /// The file is a draft file, but it is damaged: an entry is missing or
    /// cannot be read, or the PDF in it is not the one the draft was read
    /// from.
    DamagedDraftFile,
    /// The file is a draft file, but a part of it is larger than that is read.
    #[serde(rename_all = "camelCase")]
    PartTooLarge {
        /// The largest size that part is read, in bytes.
        #[ts(type = "number")]
        limit_bytes: u64,
    },
    /// The e-invoice states more values, or longer ones, than a draft is made
    /// of.
    InvoiceTooLarge,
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

/// A draft as the table shows it: every place that holds a value, was added
/// by the user, or lacks a value the conversion asks for, with what stands
/// in the way of an invoice.
///
/// The core describes the whole draft after it was read and after every
/// change: a change at one place can settle or raise a problem at another,
/// and a place can come to lack a value or stop lacking one.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InvoiceDraft {
    /// The identifier of the draft. Every change names it.
    #[ts(type = "number")]
    pub id: u64,
    /// How often the draft was changed since it was read. Answers may reach
    /// the interface in another order than they were given; the interface
    /// shows the one with the highest revision of a draft.
    #[ts(type = "number")]
    pub revision: u64,
    /// The name of the file, without its directory.
    pub file_name: String,
    /// The profile the invoice is written for.
    pub profile: ProfileKind,
    /// Whether the draft becomes an invoice.
    pub conversion: ConversionKind,
    /// The places, in the order they are shown in.
    pub slots: Vec<DraftSlot>,
    /// The groups that can be discarded whole: those the invoice does not
    /// need, and of one that repeats each occurrence, but for the only one of
    /// a group every invoice needs.
    pub discardable: Vec<GroupPlace>,
    /// The places that are not shown and still hold what was read there: the
    /// user removed them. Added again, such a place brings back what was
    /// read, so the interface names it where it offers the place. A place
    /// its term cannot stand at is not among them: it is never added again.
    pub kept: Vec<PlaceAt>,
    /// What stands in the way and concerns a group, not one place: a group
    /// the invoice lacks, or a gap in the count of its occurrences.
    pub group_problems: Vec<GroupProblem>,
    /// The pages of the file: their size, and what the reader left out.
    pub pages: Vec<DraftPage>,
    /// Whether there is a PDF beside the draft, and whether its pages are shown.
    pub pdf: PdfKind,
    /// Whether the draft has changes that are not saved.
    pub unsaved: bool,
    /// The history of the draft: its steps in their order and the marker.
    pub history: HistoryView,
    /// The name of the draft file it was saved to or opened from last,
    /// without its directory; none while it was never saved.
    pub saved_name: Option<String>,
    /// Whether the draft was opened read-only: saving asks for a new file.
    pub read_only: bool,
    /// What became of its history in its draft file, where that is not kept
    /// there or was not taken up.
    pub history_note: Option<HistoryNote>,
    /// What the PDF embeds in the way of an invoice that is not checked: the
    /// draft was made of the printed text.
    pub embedded_note: Option<EmbeddedNote>,
    /// The e-invoice the draft was made from, with what the draft does not hold
    /// of it; none for one read from printed pages.
    pub made_from_invoice: Option<InvoiceSourceView>,
    /// The tax law of the draft: the one chosen, the country found, which law
    /// is checked, and if none is, why: the interface says so, as a draft
    /// checked against no tax law may lack what one demands.
    pub tax_law: TaxLawView,
}

/// The PDF beside a draft.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PdfKind {
    /// There is none: the draft was made from an e-invoice in a file of its own.
    None,
    /// There is one whose pages cannot be drawn.
    Undrawable,
    /// Its pages are shown.
    Drawable,
}

impl PdfKind {
    fn of(held: &Held) -> Self {
        match (held.source.pdf(), &held.original) {
            (None, _) => Self::None,
            (Some(_), None) => Self::Undrawable,
            (Some(_), Some(_)) => Self::Drawable,
        }
    }
}

/// What a draft does not hold of the e-invoice it was made from, for the user to
/// know of. The list of the values left out is asked for by itself
/// ([`UntakenList`]), as the draft is described after every change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InvoiceSourceView {
    /// The files attached to it that the export lacks, each by its name.
    pub attachments: Vec<String>,
    /// The files that belong to a supporting document of the draft, whether they
    /// go into the export or not.
    pub document_files: Vec<DocumentFileView>,
    /// How many other values are not in the draft.
    pub others: usize,
    /// The specification it says it follows (BT-24), where the invoice written
    /// names another.
    pub specification: Option<String>,
    /// Whether it says it is a test.
    pub test: bool,
    /// The lines of the draft other lines of it are parts of, by the identifiers
    /// the e-invoice gives them: they hold the amounts of these already.
    pub grouping_lines: Vec<String>,
}

impl InvoiceSourceView {
    fn of(invoice: &InvoiceSource, held: &Held) -> Self {
        let files = files_of(invoice, held);
        let missing = |each: &&FileOf<'_>| matches!(each.becomes, Becomes::Missing(_));
        Self {
            attachments: files
                .iter()
                .filter(missing)
                .map(|each| listed_text(each.file.called()))
                .collect(),
            document_files: files.iter().filter_map(DocumentFileView::of).collect(),
            others: left_out(invoice, &files)
                .filter(|(each, of)| {
                    !each.is_test_mark()
                        && !each.names_whole_line()
                        && !of.is_some_and(|of| matches!(of.becomes, Becomes::Missing(_)))
                })
                .count(),
            specification: invoice
                .specification_replaced(held.profile)
                .map(str::to_owned),
            test: invoice.is_test(),
            grouping_lines: grouping_lines(invoice, held),
        }
    }
}

/// A file that belongs to a supporting document of a draft.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DocumentFileView {
    /// Which supporting document, counted from zero as the draft has them now.
    pub document: usize,
    /// What the file is called.
    pub name: String,
    /// Why it does not go into the export; none where it does.
    pub missing: Option<MissingFile>,
}

impl DocumentFileView {
    fn of(each: &FileOf<'_>) -> Option<Self> {
        Some(Self {
            document: each.document?,
            name: listed_text(each.file.called()),
            missing: match &each.becomes {
                Becomes::Missing(reason) => Some(reason.clone()),
                Becomes::Exported | Becomes::Deleted => None,
            },
        })
    }
}

/// The values of an e-invoice that are neither in its draft nor in the export,
/// each with the file it is or says something of.
///
/// | The value                                  | Left out                     |
/// |--------------------------------------------|------------------------------|
/// | of no file                                 | yes                          |
/// | a file that is missing, or said of it      | yes                          |
/// | a file that goes into the export, its kind | no                           |
/// | anything else said of that one             | yes: the export says no more |
/// | a file deleted with its document, or said  | no: the user took it out     |
/// | of it                                      |                              |
fn left_out<'a>(
    invoice: &'a InvoiceSource,
    files: &'a [FileOf<'a>],
) -> impl Iterator<Item = (&'a Untaken, Option<&'a FileOf<'a>>)> {
    invoice.untaken.iter().filter_map(|each| {
        let of = files.iter().find(|of| {
            let said = each.place.strip_prefix(of.file.place.as_str());
            said.is_some_and(|said| said.is_empty() || said.starts_with("/@"))
        });
        let Some(of) = of else {
            return Some((each, None));
        };
        let FileOf { file, becomes, .. } = of;
        let exported = each.place == file.place || file.states_kind_at(&each.place);
        let gone = match becomes {
            Becomes::Deleted => true,
            Becomes::Exported => exported,
            Becomes::Missing(_) => false,
        };
        (!gone).then_some((each, Some(of)))
    })
}

/// The lines that hold the amounts of others, each once, by the identifiers the
/// e-invoice gives them, as long as both stand in the draft. A line is known by
/// the identifier read there (BT-126), which its draft file keeps as well,
/// whatever became of the history.
///
/// | The draft                                      | Named |
/// |------------------------------------------------|-------|
/// | has the line and one of its parts              | yes   |
/// | the same, the identifier of either edited      | yes, by the one of the e-invoice |
/// | the line deleted, or all its parts             | no    |
/// | the same, saved and opened again               | the same |
fn grouping_lines(invoice: &InvoiceSource, held: &Held) -> Vec<String> {
    if invoice.parts().is_empty() {
        return Vec::new();
    }
    let lines: BTreeSet<Occurrence> = held
        .draft
        .entries
        .iter()
        .map(|entry| &entry.within)
        .chain(held.added.iter().map(|slot| &slot.within))
        .filter_map(|within| within.first().copied())
        .filter(|first| first.group == bg::LINE)
        .collect();
    let as_read = |line: Occurrence| {
        let place = Slot {
            term: bt::INVOICE_LINE_IDENTIFIER,
            within: vec![line],
        };
        let read = held.read.get(&place).into_iter().flatten().next();
        let now = || {
            let mut entries = held.draft.entries.iter();
            entries.find(|entry| entry.term == place.term && entry.within == place.within)
        };
        read.or_else(now).map(|entry| entry.text.as_str())
    };
    let standing: BTreeSet<&str> = lines.into_iter().filter_map(as_read).collect();
    let mut named = BTreeSet::new();
    invoice
        .parts()
        .iter()
        .filter(|part| standing.contains(&*part.line) && standing.contains(&*part.whole))
        .filter(|part| named.insert(&part.whole))
        .map(|part| part.whole.clone())
        .collect()
}

/// The most characters a value left out is listed with: what is longer is no
/// value to look through, such as a file packed into a text.
const LONGEST_LISTED: usize = 300;

/// What stands for the rest of a text cut short.
const CUT: char = '…';

/// A text as it is listed, cut short where it is longer than
/// [`LONGEST_LISTED`].
pub(super) fn listed_text(text: &str) -> String {
    match text.char_indices().nth(LONGEST_LISTED) {
        Some((end, _)) => format!("{}{CUT}", &text[..end]),
        None => text.to_owned(),
    }
}

/// The most values left out that are listed: more could not be looked through,
/// and a table of them would hold up the window.
pub const MOST_UNTAKEN_LISTED: usize = 500;

/// The values of an e-invoice that are not in its draft.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UntakenList {
    /// The first [`MOST_UNTAKEN_LISTED`], in the order of the document.
    pub listed: Vec<UntakenView>,
    /// How many more there are.
    pub more: usize,
}

/// One value of an e-invoice that is not in its draft.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UntakenView {
    /// Where it stands, as the findings of a check name a place.
    pub place: String,
    /// The value, cut short where it is long; of an attached file its name.
    pub text: String,
    /// Of an attached file, why the export lacks it.
    pub missing: Option<MissingFile>,
}

impl UntakenList {
    /// The list of the e-invoice a draft was made from, as the draft stands.
    #[must_use]
    pub fn of(invoice: &InvoiceSource, held: &Held) -> Self {
        let files = files_of(invoice, held);
        let mut left = left_out(invoice, &files);
        let listed = left
            .by_ref()
            .take(MOST_UNTAKEN_LISTED)
            .map(|(each, of)| {
                // The file itself, not what is said of it.
                let itself = of.filter(|of| of.file.place == each.place);
                UntakenView {
                    place: each.place.clone(),
                    text: listed_text(itself.map_or(&each.text, |of| of.file.called())),
                    missing: match itself.map(|of| &of.becomes) {
                        Some(Becomes::Missing(reason)) => Some(reason.clone()),
                        _ => None,
                    },
                }
            })
            .collect();
        Self {
            listed,
            more: left.count(),
        }
    }
}

/// What the view shows of a draft beside what its judgement demands: the
/// places offered though they may hold nothing, and the tax law. Its
/// default, offering nothing, serves the tests alone.
#[derive(Debug)]
#[cfg_attr(test, derive(Default))]
struct Asked {
    /// The fields of an address, offered whatever demands them.
    offered: Vec<Slot>,
    /// What the rules ask of the places that hold a value.
    valued: ValuedDemands,
    /// The tax law of the draft: chosen, found, and checked.
    law: TaxLawView,
}

/// What the rules ask of the places of a draft that hold a value: which
/// would still be shown once their values are removed, and which are
/// required, two questions with two answers.
///
/// A place stays where it is a field of an address, or where the profile
/// ([`demanded_once_cleared`]) or the tax law
/// ([`demanded_by_law_once_cleared`]) would then demand it, or the conversion
/// alone ask for it ([`asked_by_the_conversion_once_cleared`]); the last
/// value of a group goes with its group. A place is required where the
/// profile demands it while its group stands
/// ([`demanded_while_its_group_stands`]), the tax law demands it, or the
/// conversion alone would ask for it.
///
/// | Place holding a value                           | Stays empty | Required        |
/// |-------------------------------------------------|-------------|-----------------|
/// | the seller's city, a field of an address        | yes         | no              |
/// | the same, seller in Germany                     | yes         | yes, by the law |
/// | the invoice number, demanded in every invoice   | yes         | yes             |
/// | the item name, alone in a new line              | no: the     | yes             |
/// |                                                 | line goes   |                 |
/// | the seller's VAT identifier, seller in Germany  | yes         | yes             |
/// | the same, the tax number and the seller's       | no          | no              |
/// | identifier given                                |             |                 |
/// | the buyer reference under EN 16931              | no          | no              |
/// | the text of a note that has a subject           | yes         | yes             |
/// | the text of a note that has none                | no: the     | no              |
/// |                                                 | note goes   |                 |
#[derive(Debug, Default)]
struct ValuedDemands {
    /// The places that would stay, empty, once their values are removed.
    staying: BTreeSet<Slot>,
    /// The places the profile or the tax law demands, or the conversion alone
    /// would ask for.
    required: BTreeSet<Slot>,
    /// The places the tax law demands, each with its provisions.
    by_law: BTreeMap<Slot, Vec<&'static LegalDuty>>,
}

impl ValuedDemands {
    fn of(held: &Held, offered: &[Slot]) -> Self {
        let entries = &held.draft.entries;
        let added: Vec<&Slot> = held.added.iter().collect();
        let by_law =
            demanded_by_law_once_cleared(entries, &added, held.tax_law, held.law_kept.as_deref());
        let mut staying = demanded_once_cleared(entries, &added, held.profile);
        staying.extend(by_law.keys().cloned());
        let by_conversion = asked_by_the_conversion_once_cleared(entries, &added);
        staying.extend(by_conversion.iter().cloned());
        staying.extend(
            given_places(entries)
                .into_iter()
                .filter(|place| offered.contains(place)),
        );
        let mut required = demanded_while_its_group_stands(entries, &added, held.profile);
        required.extend(by_law.keys().cloned());
        required.extend(by_conversion);
        Self {
            staying,
            required,
            by_law,
        }
    }
}

impl Asked {
    /// What is shown of the draft held, the tax law as its judgement found
    /// and checked it.
    fn of(held: &Held, judged: &Judged) -> Self {
        let offered = offered_places();
        Self {
            valued: ValuedDemands::of(held, &offered),
            offered,
            law: TaxLawView::of(
                held.tax_law,
                judged.found(),
                judged.check(),
                seller_country(&held.draft.entries),
                held.tax_law_unread.as_deref().and_then(country_code),
                held.law_kept.as_deref(),
            ),
        }
    }

    /// Marks the places the judgement demands and those offered. What a rule
    /// of the profile demands is shown as missing, so that the user sees it
    /// before the invoice is checked. What the tax law checked demands is
    /// missing as well, as a problem of its own kind that names its
    /// provisions, so that the two are told apart. A value both demand lacks
    /// once, as missing by the law, whose provisions the place names; the
    /// profile still keeps the draft from becoming an invoice. A place that
    /// holds a value the law does not take, such as one of spaces alone, is
    /// left to the conversion where it names what is wrong with it, so that
    /// the place says one thing; where it names nothing, the law names it as
    /// missing, so that every lock has its reason. The fields of an address
    /// are offered whatever demands them, which is no problem.
    fn mark(&self, judged: &Judged, slots: &mut BTreeMap<Slot, DraftSlot>) {
        let lacking = |slot: &mut DraftSlot, kind: ProblemKindView| {
            if !slot.problems.contains(&kind) {
                slot.problems.push(kind);
            }
        };
        for place in judged.by_rules() {
            let slot = slot_at(slots, place.term, &place.within);
            lacking(slot, ProblemKindView::Missing);
            slot.requirement = RequirementKind::Required;
            slot.removal = RemovalKind::Stays;
        }
        for place in &self.offered {
            let slot = slot_at(slots, place.term, &place.within);
            slot.offered = true;
            slot.removal = RemovalKind::Stays;
        }
        for place in &self.valued.staying {
            slot_at(slots, place.term, &place.within).removal = RemovalKind::Stays;
        }
        for place in &self.valued.required {
            slot_at(slots, place.term, &place.within).requirement = RequirementKind::Required;
        }
        for (place, demands) in &self.valued.by_law {
            slot_at(slots, place.term, &place.within).required_by_law =
                demands.iter().copied().map(LegalDemandView::from).collect();
        }
        for place in judged.by_law() {
            let slot = slot_at(slots, place.slot.term, &place.slot.within);
            // The law demands the value whatever is said of it below.
            slot.requirement = RequirementKind::Required;
            slot.removal = RemovalKind::Stays;
            slot.required_by_law = place
                .demands
                .iter()
                .copied()
                .map(LegalDemandView::from)
                .collect();
            // A value stands and the conversion names what is wrong with it: the
            // law adds nothing. Where it names nothing, the law says why the
            // draft is locked, so that no lock stands without its reason.
            let wrong = slot
                .problems
                .iter()
                .any(|kind| *kind != ProblemKindView::Missing);
            if !slot.entries.is_empty() && wrong {
                continue;
            }
            slot.demanded_by = place
                .demands
                .iter()
                .copied()
                .map(LegalDemandView::from)
                .collect();
            // A value both demand lacks once, as missing by the law whose
            // provisions the place names, so that its text and its source agree.
            slot.problems
                .retain(|kind| *kind != ProblemKindView::Missing);
            lacking(slot, ProblemKindView::MissingByLaw);
        }
        // Added where another value would do, a place goes again as it came.
        for place in judged.replaceable() {
            slot_at(slots, place.term, &place.within).removal = RemovalKind::Deletes;
        }
    }
}

/// Notes at each place whose value the pages show otherwise than the e-invoice
/// that they do, as long as the value of the e-invoice stands.
fn add_page_differences(slots: &mut BTreeMap<Slot, DraftSlot>, held: &Held) {
    for difference in held.page_differences.iter() {
        // Found by its value, as the account it stood in may have moved.
        let standing = held.draft.entries.iter().find(|entry| {
            entry.term == difference.stated.term && difference.still_stated_by(&entry.text)
        });
        if let Some(entry) = standing {
            slot_at(slots, entry.term, &entry.within).page_difference =
                Some(PageDifferenceView::of(entry, &difference.printed));
        }
    }
}

impl InvoiceDraft {
    /// The view of a draft held, with what the conversion made of it.
    ///
    /// | Place                                                    | Shown                           |
    /// |----------------------------------------------------------|---------------------------------|
    /// | holds values                                             | yes, with them                  |
    /// | the user removed what stood there, nothing else holds it | no: it is offered to add again, and named among the places kept where something was read there |
    /// | lacks a value the conversion asks for                    | yes, empty, with the problem, and with what was read there if the user removed it |
    /// | lacks a value a rule of the profile demands, in every invoice, in every occurrence of its group, or under a condition the draft meets | yes, empty, missing, as above; the draft counts as no invoice yet |
    /// | was added by the user, holds a value or none             | yes, named as added             |
    /// | the user filled, though the profile no longer asks for it | yes: it holds a value          |
    /// | demanded in an occurrence of a group that is gone        | yes, empty, as in one never read: what was read there is named among the places kept |
    /// | lacked a value, the profile changed, never filled        | no                              |
    /// | a problem concerns a group                               | no place: among the group problems |
    #[must_use]
    pub fn of(id: DocumentId, held: &Held, judged: &Judged) -> Self {
        Self::with_asked(id, held, judged, &Asked::of(held, judged))
    }

    /// The view of a draft held, with its judgement and the places shown
    /// though they may hold nothing (`asked`), as [`Self::of`] finds them.
    fn with_asked(id: DocumentId, held: &Held, judged: &Judged, asked: &Asked) -> Self {
        let numbering = counted(held);
        let mut slots: BTreeMap<Slot, DraftSlot> = BTreeMap::new();
        for entry in &held.draft.entries {
            slot_at(&mut slots, entry.term, &entry.within)
                .entries
                .push(DraftEntry::of(entry));
        }
        // What was read in an occurrence that is gone belongs to that one, not
        // to a place demanded where it stood.
        let here = |slot: &Slot| numbering.stands(&slot.within);
        for (slot, read) in held.read.iter().filter(|(slot, _)| here(slot)) {
            slot_at(&mut slots, slot.term, &slot.within).read =
                Some(read.iter().map(DraftEntry::of).collect());
        }
        for slot in &held.added {
            slot_at(&mut slots, slot.term, &slot.within).added = true;
        }
        for difference in judged.differences() {
            slot_at(&mut slots, difference.term, &difference.within)
                .hints
                .push(HintView::of(difference));
        }
        add_page_differences(&mut slots, held);
        let mut group_problems = Vec::new();
        match judged.converted() {
            Converted::Invoice(conversion) => {
                for adjustment in &conversion.adjustments {
                    slot_at(&mut slots, adjustment.term, &adjustment.within).adjustment =
                        Some(AdjustmentView::of(adjustment));
                }
            }
            Converted::Problems(problems) => {
                for problem in problems {
                    let kind = problem.kind.into();
                    match problem.subject {
                        Subject::Term(term) => {
                            let slot = slot_at(&mut slots, term, &problem.within);
                            // It is shown for what it lacks: deleted, it
                            // would come back at once.
                            if problem.kind == ProblemKind::Missing {
                                slot.removal = RemovalKind::Stays;
                                slot.requirement = RequirementKind::Required;
                            }
                            if !slot.problems.contains(&kind) {
                                slot.problems.push(kind);
                            }
                        }
                        Subject::Group(group) => {
                            group_problems.push(GroupProblem::of(group, &problem.within, kind));
                        }
                    }
                }
            }
            Converted::Failed => {}
        }
        asked.mark(judged, &mut slots);
        group_problems.retain(|problem: &GroupProblem| !said_at_its_places(problem, &slots));
        let conversion = judged.kind();
        // What is set aside for a place alone does not show it.
        slots.retain(|_, slot| slot.is_shown());
        let kept = held
            .read
            .iter()
            // Where its term cannot stand, a place is never added again: what
            // was read there does not come back, and it is not named.
            .filter(|(slot, read)| {
                let shown = here(slot) && slots.contains_key(slot);
                !read.is_empty() && !shown && stands_at(slot.term, &slot.within).is_ok()
            })
            .map(|(slot, _)| PlaceAt::of(slot))
            .collect();
        let mut slots: Vec<(Slot, DraftSlot)> = slots.into_iter().collect();
        slots.sort_by_cached_key(|(slot, _)| place_of(slot.term, &slot.within));
        let draft = Self {
            id: id.number(),
            revision: held.revision,
            file_name: held.file_name.clone(),
            profile: held.profile.into(),
            conversion,
            slots: slots.into_iter().map(|(_, slot)| slot).collect(),
            discardable: discardable_in(held),
            kept,
            group_problems,
            pages: held.pages.clone(),
            pdf: PdfKind::of(held),
            unsaved: held.unsaved(),
            history: HistoryView::of(&held.history, &numbering),
            saved_name: held
                .saved_as
                .as_ref()
                .and_then(|path| path.file_name())
                .map(|name| name.to_string_lossy().into_owned()),
            read_only: held.read_only,
            history_note: HistoryNote::of(held),
            embedded_note: held.embedded.clone(),
            made_from_invoice: held
                .source
                .invoice()
                .map(|invoice| InvoiceSourceView::of(invoice, held)),
            tax_law: asked.law.clone(),
        };
        draft.identified(&numbering)
    }

    /// The draft with the identifier of each occurrence it names: by these a
    /// change names it back, so that it reaches the occurrence meant though
    /// another was deleted meanwhile.
    fn identified(mut self, numbering: &Numbering) -> Self {
        for slot in &mut self.slots {
            identify_places(&mut slot.within, numbering);
            for value in slot
                .entries
                .iter_mut()
                .chain(slot.read.iter_mut().flatten())
            {
                identify_places(&mut value.within, numbering);
            }
            identify_steps(&mut slot.path, |within| numbering.ids_of(within));
        }
        for problem in &mut self.group_problems {
            identify_places(&mut problem.within, numbering);
        }
        for group in &mut self.discardable {
            identify(group.within.iter_mut().collect(), |within| {
                numbering.ids_of(within)
            });
        }
        for place in &mut self.kept {
            place.identify(numbering);
        }
        self
    }
}

/// Gives occurrences, the outermost first, the identifiers they have.
fn identify(
    mut within: Vec<&mut GroupOccurrence>,
    ids: impl FnOnce(&[Occurrence]) -> Vec<OccurrenceId>,
) {
    let named: Vec<Occurrence> = within.iter().map(|each| each.occurrence()).collect();
    for (each, id) in within.iter_mut().zip(ids(&named)) {
        each.id = Some(id);
    }
}

/// Gives the occurrences a value stands in the identifiers they have.
fn identify_places(within: &mut [EntryPlace], numbering: &Numbering) {
    let occurrences = within.iter_mut().map(|place| &mut place.occurrence);
    identify(occurrences.collect(), |within| numbering.ids_of(within));
}

/// Gives the steps of a path that repeat the identifiers they have.
fn identify_steps(path: &mut [GroupStep], ids: impl FnOnce(&[Occurrence]) -> Vec<OccurrenceId>) {
    let named: Vec<Occurrence> = path.iter().filter_map(GroupStep::occurrence).collect();
    let repeating = path.iter_mut().filter(|step| step.index.is_some());
    for (step, id) in repeating.zip(ids(&named)) {
        step.id = Some(id);
    }
}

/// The history of a draft as the interface shows it in its bar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HistoryView {
    /// The steps in their order.
    pub steps: Vec<StepView>,
    /// Where the marker stands: the number of steps before it, which are
    /// made; those after it are not.
    #[ts(type = "number")]
    pub marker: usize,
    /// The folders the steps lie in, in the order they were made. The steps of
    /// each follow one another, those of the folders in it among them.
    pub folders: Vec<FolderView>,
    /// Whether an action on the history can be taken back.
    pub can_back: bool,
    /// Whether an action taken back can be done again.
    pub can_on: bool,
}

/// A folder of steps of the history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FolderView {
    /// What names the folder in its history.
    #[ts(type = "number")]
    pub id: u64,
    /// Its name.
    pub name: String,
    /// The folder it lies in; none for one that lies in no other.
    #[ts(type = "number | null")]
    pub parent: Option<u64>,
}

impl HistoryView {
    /// The history as the interface is told of it.
    #[must_use]
    pub fn of(history: &History, numbering: &Numbering) -> Self {
        let (can_back, can_on) = history.can_go();
        let uncounted = history.uncounted(numbering);
        Self {
            steps: history
                .steps()
                .iter()
                .map(|step| {
                    let failed = history.failure(step.id).map(EditRefusal::from);
                    StepView::of(step, failed).told(step, numbering, &uncounted)
                })
                .collect(),
            marker: history.marker(),
            folders: history
                .folders()
                .iter()
                .map(|folder| FolderView {
                    id: folder.id,
                    name: folder.name.clone(),
                    parent: folder.parent,
                })
                .collect(),
            can_back,
            can_on,
        }
    }
}

/// What became of the history of a draft in its draft file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum HistoryNote {
    /// The file keeps one that is damaged, or larger than one is read: it was
    /// not taken up.
    Damaged,
    /// The file keeps one a later version of the program wrote: it was not
    /// taken up.
    Newer,
    /// The file keeps one that does not lead to the values saved: it was not
    /// taken up.
    Differs,
    /// Its own was too large for the file and left out when it was saved last.
    LeftOut,
    /// Its own was too large for the automatic backup and left out of it.
    BackupLeftOut,
    /// The draft itself is too large for the automatic backup: none is written.
    NoBackup,
}

impl HistoryNote {
    /// What is to be said of the history of a draft held.
    ///
    /// | Not taken up on opening | Left out as too large | Said                |
    /// |-------------------------|-----------------------|---------------------|
    /// | no                      | no                    | nothing             |
    /// | no                      | of the file, or both  | left out            |
    /// | no                      | of the backup alone   | backup left out     |
    /// | no                      | the same, nothing     | nothing: no backup  |
    /// |                         | unsaved any more      | is kept             |
    /// | no                      | any, no step any more | nothing: there is   |
    /// |                         |                       | none to be left out |
    /// | damaged, too large      | any                   | damaged             |
    /// | newer                   | any                   | newer               |
    /// | differs                 | any                   | differs             |
    ///
    /// A draft too large for the backup itself is told before what was left out
    /// of it, also without a history, as long as anything is unsaved.
    #[must_use]
    pub fn of(held: &Held) -> Option<Self> {
        match held.history_unread {
            Some(HistoryDropped::Damaged | HistoryDropped::TooLarge) => Some(Self::Damaged),
            Some(HistoryDropped::Newer { .. }) => Some(Self::Newer),
            Some(HistoryDropped::Differs) => Some(Self::Differs),
            None if held.backup_lacks == BackupLacks::Draft && held.unsaved() => {
                Some(Self::NoBackup)
            }
            None if held.history.steps().is_empty() => None,
            None if held.history_left_out => Some(Self::LeftOut),
            None => (held.backup_lacks == BackupLacks::History && held.unsaved())
                .then_some(Self::BackupLeftOut),
        }
    }
}

/// A change of a draft, as the interface names it and leads to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StepView {
    /// What names the step in its history.
    #[ts(type = "number")]
    pub id: u64,
    /// The name the user gave it; none where it is named by what it did.
    pub name: Option<String>,
    /// The innermost folder it lies in; none for one outside every folder.
    #[ts(type = "number | null")]
    pub folder: Option<u64>,
    /// What was done.
    pub kind: StepKind,
    /// The place it was done at: the one changed, the first of those added
    /// together; none for an occurrence discarded, and for a change of the
    /// whole draft.
    pub place: Option<PlaceAt>,
    /// The place shown in the stead of that one, where that is in an
    /// occurrence that is not there now, as its step is not made: the field to
    /// lead to, if the invoice demands it. None where the place is there, or
    /// was deleted.
    pub in_stead: Option<PlaceAt>,
    /// The groups the change concerns, outermost first: those the place
    /// stands in, or the occurrence discarded; empty for a term of the
    /// invoice itself and for the whole draft. An occurrence is named by the
    /// index it has now, one that is gone by the one it would come back to.
    pub path: Vec<GroupStep>,
    /// The term at the place, where the change concerns that field alone;
    /// none where several were added together, as a group.
    pub term: Option<KnownTerm>,
    /// The value set, as a draft writes it: it tells two changes of one field
    /// apart. None for a change of another kind.
    pub value: Option<String>,
    /// The value that stood at the place before, as the steps before it
    /// left it the last time it was made; none where none stood.
    pub value_before: Option<String>,
    /// Whether it is left out of the draft though it stands before the
    /// marker.
    pub suppressed: bool,
    /// Why it could not be made where it stands, as where its place does not
    /// exist there; none where it could, or was not to be made.
    pub failed: Option<EditRefusal>,
}

/// What a change of a draft did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum StepKind {
    /// A value was set.
    Set,
    /// A field was emptied.
    Emptied,
    /// A field was deleted.
    Removed,
    /// The value read was brought back.
    Restored,
    /// A field, or a group with its first fields, was added.
    Added,
    /// An occurrence of a group was deleted.
    Discarded,
    /// Another invoice standard was chosen.
    Standard,
    /// Another tax law was chosen.
    TaxLaw,
}

impl StepView {
    /// The step with the occurrences it names by their own identifiers, and in
    /// its path by the number shown for each ([`Numbering::told`]). Its place
    /// is that of the first it stands at, and its path leads there, or part of
    /// the way for several places added together.
    fn told(mut self, step: &Step, numbering: &Numbering, uncounted: &Uncounted) -> Self {
        let Some(at) = step.at().first() else {
            return self;
        };
        if let Some(place) = &mut self.place {
            place.within = told_within(at, numbering, uncounted);
            let number = place.number;
            self.in_stead = numbering.in_stead_of(at).map(|within| PlaceAt {
                number,
                within: within
                    .into_iter()
                    .map(|(at, id)| GroupOccurrence {
                        id: Some(id),
                        ..GroupOccurrence::from(at)
                    })
                    .collect(),
            });
        }
        let repeating = self.path.iter_mut().filter(|step| step.index.is_some());
        let told = at.iter().zip(numbering.told(at, uncounted));
        for (step, ((_, id), (_, shown))) in repeating.zip(told) {
            step.id = Some(*id);
            step.index = Some(shown);
        }
        self
    }

    /// A step of the history as the interface is told of it.
    ///
    /// | Step                          | Place          | Path                 | Term     |
    /// |-------------------------------|----------------|----------------------|----------|
    /// | set, emptied, removed,        | its place      | its groups           | its term |
    /// | restored                      |                |                      |          |
    /// | one place added               | that one       | its groups           | its term |
    /// | several added together        | the first      | the groups all of    | none     |
    /// |                               |                | them stand in        |          |
    /// | a group discarded             | none           | it and those around  | none     |
    /// | the standard, the tax law     | none           | none                 | none     |
    fn of(step: &Step, failed: Option<EditRefusal>) -> Self {
        let at = |kind: StepKind, slot: &Slot, alone: bool| Self {
            id: step.id,
            name: step.name.clone(),
            folder: step.folder,
            kind,
            place: Some(PlaceAt::of(slot)),
            in_stead: None,
            path: path_of(slot.term, &slot.within),
            term: alone.then(|| KnownTerm::of(slot.term)).flatten(),
            value: step.value().map(str::to_owned),
            value_before: step.value_before().map(str::to_owned),
            suppressed: step.suppressed,
            failed,
        };
        let whole = |kind: StepKind, path: Vec<GroupStep>| Self {
            id: step.id,
            name: step.name.clone(),
            folder: step.folder,
            kind,
            place: None,
            in_stead: None,
            path,
            term: None,
            value: None,
            value_before: None,
            suppressed: step.suppressed,
            failed,
        };
        match &step.did {
            Did::Set(slot) => at(StepKind::Set, slot, true),
            Did::Emptied(slot) => at(StepKind::Emptied, slot, true),
            Did::Removed(slot) => at(StepKind::Removed, slot, true),
            Did::Restored(slot) => at(StepKind::Restored, slot, true),
            Did::Added(slots) => match slots.as_slice() {
                [] => whole(StepKind::Added, Vec::new()),
                [only] => at(StepKind::Added, only, true),
                [first, ..] => Self {
                    path: common_path(slots),
                    ..at(StepKind::Added, first, false)
                },
            },
            Did::Discarded(GroupAt { group, within }) => {
                whole(StepKind::Discarded, steps_to(Some(*group), within))
            }
            Did::Standard => whole(StepKind::Standard, Vec::new()),
            Did::TaxLaw => whole(StepKind::TaxLaw, Vec::new()),
        }
    }
}

/// Whether the lack of a group is said already at the places of one that is
/// there and still empty: the conversion sees only what holds a value, and
/// names a group as missing that the user has just added. It is left out
/// only where a place in it names a problem, so that no draft is locked
/// without a reason shown.
///
/// | Problem of the conversion                        | Places of the draft           | Said |
/// |--------------------------------------------------|-------------------------------|------|
/// | no invoice line                                  | a line added, its fields      | yes  |
/// |                                                  | missing                       |      |
/// | no invoice line                                  | none in a line, or none that  | no   |
/// |                                                  | names a problem               |      |
/// | the second line is missing before the third      | the second line added, its    | yes  |
/// |                                                  | fields missing                |      |
/// | the same                                         | a problem in the third alone  | no   |
fn said_at_its_places(problem: &GroupProblem, slots: &BTreeMap<Slot, DraftSlot>) -> bool {
    let within: Vec<Occurrence> = problem
        .within
        .iter()
        .map(|place| place.occurrence.occurrence())
        .collect();
    slots.iter().any(|(slot, shown)| {
        !shown.problems.is_empty()
            && slot.within.starts_with(&within)
            && shown
                .path
                .iter()
                .any(|step| step.group_identifier == problem.group_identifier)
    })
}

/// The groups of the draft that can be discarded, in their order. Whether one
/// can, the change itself decides ([`Standing::discardable`]): the interface
/// offers what the core would do.
fn discardable_in(held: &Held) -> Vec<GroupPlace> {
    let standing = Standing::of(held);
    let groups: BTreeSet<GroupAt> = standing
        .places()
        .flat_map(|(term, within)| groups_around(term, within))
        .collect();
    groups
        .into_iter()
        .filter(|group| standing.discardable(group).is_ok())
        .map(GroupPlace::from)
        .collect()
}

/// The groups a place stands in, each with the occurrences up to it; for a
/// term that cannot stand where it is named, the occurrences named.
fn groups_around(term: u16, within: &[Occurrence]) -> Vec<GroupAt> {
    let mut repeated = 0;
    path_of(term, within)
        .into_iter()
        .map(|step| {
            repeated += usize::from(step.index.is_some());
            GroupAt {
                group: step.group,
                within: within[..repeated.min(within.len())].to_vec(),
            }
        })
        .collect()
}

/// The place of a term at the occurrences named, made empty the first time
/// it is asked for.
fn slot_at<'a>(
    slots: &'a mut BTreeMap<Slot, DraftSlot>,
    term: u16,
    within: &[Occurrence],
) -> &'a mut DraftSlot {
    slots
        .entry(Slot {
            term,
            within: within.to_vec(),
        })
        .or_insert_with(|| DraftSlot::empty(term, within))
}

/// Whether a draft becomes an invoice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ConversionKind {
    /// It does.
    Complete,
    /// It does not: the problems of its places and groups say why.
    Incomplete,
    /// The conversion failed for a reason that lies in the program; the
    /// draft and its changes are kept.
    Failed,
}

/// One place of a draft: a business term at the occurrences of the groups it
/// stands in. The form shows one field for each.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DraftSlot {
    /// The number of the business term, 27 for BT-27.
    pub number: u16,
    /// What the standard says about the term; none for a number that is no
    /// business term.
    pub term: Option<KnownTerm>,
    /// The occurrences of repeated groups the place lies in, outermost first,
    /// exactly as the draft names them. A change names the place by these.
    pub within: Vec<EntryPlace>,
    /// The groups the place stands in, outermost first, each with its
    /// occurrence where it repeats: where the form shows the place.
    pub path: Vec<GroupStep>,
    /// Whether a value can be set at the place: false for a number that is
    /// no business term and for a term at occurrences of groups it does not
    /// stand in. What stands at such a place can only be removed.
    pub settable: bool,
    /// What stands at the place now, as it is made into an invoice.
    pub entries: Vec<DraftEntry>,
    /// What stood there before the user first changed it: nothing if the
    /// user did not, an empty list if the place held nothing. A value of the
    /// user was found on no page: where its place is marked on a page is
    /// told by these.
    pub read: Option<Vec<DraftEntry>>,
    /// Whether the user added the place to fill it. Such a place is shown
    /// though it holds nothing, and goes when it is removed, with the value
    /// set there.
    pub added: bool,
    /// What keeps the value of the place from going into an invoice, each
    /// kind once.
    pub problems: Vec<ProblemKindView>,
    /// How the invoice states the value otherwise than the draft holds it,
    /// if it does.
    pub adjustment: Option<AdjustmentView>,
    /// Where the value differs from what its parts make, as the
    /// recalculation found it: hints, which never keep the draft from
    /// becoming an invoice.
    pub hints: Vec<HintView>,
    /// What the pages show otherwise than the e-invoice the draft was made
    /// from, as long as its value stands here: a hint as well.
    pub page_difference: Option<PageDifferenceView>,
    /// Whether the form offers the place whatever stands there: a field of
    /// the address of the seller or of the buyer. Set by the core alone; an
    /// offered place that nothing demands is no problem while it is empty.
    pub offered: bool,
    /// What the tax law checked asks for here while the place holds no value,
    /// each provision with what may stand instead; empty where none does. The
    /// place then has the problem that the law lacks the value as well.
    pub demanded_by: Vec<LegalDemandView>,
    /// What removing the values of the place does: it deletes the place, or,
    /// where the place would still be shown without them, leaves it standing,
    /// empty. Set by the core alone.
    pub removal: RemovalKind,
    /// Whether the profile, the tax law or the conversion alone demands a
    /// value here, a value given or not. Set by the core alone.
    pub requirement: RequirementKind,
    /// The provisions of the tax law checked that demand a value here, a
    /// value given or not, each with what may stand instead: what the help
    /// of the field names.
    pub required_by_law: Vec<LegalDemandView>,
}

/// What removing the values of a place does, which decides whether the form
/// offers to delete it: a place that would stay is never deleted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RemovalKind {
    /// The place goes from the form.
    Deletes,
    /// The place stays, empty: what the profile or the tax law demands, what
    /// the conversion asks for, or a field of an address.
    Stays,
}

/// Whether the rules demand a value of a place, which the form marks at its
/// field: apart from whether it would stay without one ([`RemovalKind`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RequirementKind {
    /// The profile or the tax law demands a value, as long as the groups the
    /// place stands in are there, or the conversion asks for one beside the
    /// other values of its group.
    Required,
    /// Nothing demands one.
    Optional,
}

impl DraftSlot {
    /// Whether the form shows the place: it holds a value, the user added
    /// it, something stands in the way of its value, it is offered, or the
    /// law demands a value there.
    fn is_shown(&self) -> bool {
        !self.entries.is_empty()
            || self.added
            || !self.problems.is_empty()
            || self.offered
            || !self.demanded_by.is_empty()
    }

    fn empty(term: u16, within: &[Occurrence]) -> Self {
        Self {
            number: term,
            term: KnownTerm::of(term),
            within: within.iter().map(EntryPlace::of).collect(),
            path: path_of(term, within),
            settable: stands_at(term, within).is_ok(),
            entries: Vec::new(),
            read: None,
            added: false,
            problems: Vec::new(),
            adjustment: None,
            hints: Vec::new(),
            page_difference: None,
            offered: false,
            demanded_by: Vec::new(),
            removal: RemovalKind::Deletes,
            requirement: RequirementKind::Optional,
            required_by_law: Vec::new(),
        }
    }
}

/// One group a place stands in, as the form shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GroupStep {
    /// The number of the business group, 25 for BG-25, as an occurrence
    /// names it.
    pub group: u16,
    /// The identifier as the standard writes it, such as `BG-25`, by which
    /// the interface names the group.
    pub group_identifier: String,
    /// The place of its occurrence, counted from zero, where the group
    /// repeats; none where it stands once.
    #[ts(type = "number | null")]
    pub index: Option<usize>,
    /// What tells its occurrence from the others, whatever its place is now
    /// ([`GroupOccurrence::id`]); none where the group stands once.
    #[ts(type = "number | null")]
    pub id: Option<OccurrenceId>,
}

impl GroupStep {
    /// The occurrence it names, where the group repeats.
    fn occurrence(&self) -> Option<Occurrence> {
        self.index.map(|index| Occurrence {
            group: self.group,
            index,
        })
    }
}

/// Where the form shows a place: the groups its term stands in, after the
/// model, with the occurrences the place names. A place whose term cannot
/// stand where it is named shows where it is named.
///
/// | Place                                         | Path                  |
/// |-----------------------------------------------|-----------------------|
/// | BT-1, the invoice number                      | none                  |
/// | BT-27, the name of the seller (BG-4)          | BG-4                  |
/// | BT-153, the item name, in BG-25 #2            | BG-25 #2, BG-31       |
/// | BT-153 named in no invoice line               | the occurrences named |
/// | a number that is no business term, in BG-25 #0 | BG-25 #0             |
fn path_of(term: u16, within: &[Occurrence]) -> Vec<GroupStep> {
    let known = term_by_number(term).filter(|_| stands_at(term, within).is_ok());
    let Some(known) = known else {
        return within
            .iter()
            .map(|occurrence| GroupStep {
                group: occurrence.group,
                group_identifier: group_id(occurrence.group),
                index: Some(occurrence.index),
                id: None,
            })
            .collect();
    };
    steps_to(known.group, within)
}

/// The groups all places stand in: what is added where places are added
/// together.
///
/// | Places                                              | Path             |
/// |-----------------------------------------------------|------------------|
/// | BT-146, BT-149 in BG-25 #1                          | BG-25 #1, BG-29  |
/// | BT-153, BT-126 in BG-25 #1: a field of a group in a | BG-25 #1         |
/// | line that comes with it                             |                  |
/// | BT-27 and BT-44                                     | none             |
/// | none                                                | none             |
fn common_path(slots: &[Slot]) -> Vec<GroupStep> {
    slots
        .iter()
        .map(|slot| path_of(slot.term, &slot.within))
        .reduce(|common, path| {
            common
                .into_iter()
                .zip(path)
                .take_while(|(one, other)| one == other)
                .map(|(one, _)| one)
                .collect()
        })
        .unwrap_or_default()
}

/// The groups on the way to one, itself last, each with the occurrence
/// `within` names where it repeats.
fn steps_to(group: Option<u16>, within: &[Occurrence]) -> Vec<GroupStep> {
    group_chain(group)
        .into_iter()
        .map(|group| GroupStep {
            group: group.number,
            group_identifier: group.id(),
            index: within
                .iter()
                .find(|occurrence| group.repeatable && occurrence.group == group.number)
                .map(|occurrence| occurrence.index),
            id: None,
        })
        .collect()
}

/// What stands in the way of an invoice and concerns a group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GroupProblem {
    /// The identifier of the group, such as `BG-25`.
    pub group_identifier: String,
    /// The occurrences of repeated groups it concerns, outermost first. For
    /// a gap, the last one is the first occurrence that is missing.
    pub within: Vec<EntryPlace>,
    /// What is wrong.
    pub kind: ProblemKindView,
}

impl GroupProblem {
    fn of(group: u16, within: &[Occurrence], kind: ProblemKindView) -> Self {
        Self {
            group_identifier: group_id(group),
            within: within.iter().map(EntryPlace::of).collect(),
            kind,
        }
    }
}

/// Why a draft does not become an invoice, for one place or group. Every
/// kind the conversion knows is named here: one it gains is settled here
/// before the program builds again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ProblemKindView {
    /// The standard asks for a value, and the draft holds none.
    Missing,
    /// The tax law checked asks for a value, and the draft holds none: the
    /// place names the provisions.
    MissingByLaw,
    /// The draft holds values that say different things about a term that
    /// occurs once.
    Conflict,
    /// The value is empty or only spaces.
    Blank,
    /// The value holds a character no e-invoice can hold.
    ForbiddenCharacter,
    /// The text is not a day in the form a draft writes.
    NotADate,
    /// The text is not a number in the form a draft writes.
    NotANumber,
    /// The amount has more decimal places than an amount may have.
    TooManyDecimals,
    /// A price of one unit is negative.
    NegativePrice,
    /// The quantity a price of one unit is for is zero or negative.
    BaseQuantityNotPositive,
    /// Quantity and price of a line make its net amount with the other sign.
    LineSignsDisagree,
    /// The totals do not add up, whichever sign the value taken off has.
    TotalsDoNotAddUp,
    /// The code is not one its list holds.
    UnknownCode,
    /// The standard asks for the scheme of the identifier, and none is given.
    SchemeMissing,
    /// A scheme is given for a value that has none.
    SchemeNotAllowed,
    /// The scheme or its version is empty.
    SchemeBlank,
    /// A version of the scheme is given where the standard knows none.
    SchemeVersionNotAllowed,
    /// The profile gives this value, not the page.
    GivenByProfile,
    /// The code of a day and the day itself are both given for the time VAT
    /// becomes accountable.
    BothVatPoints,
    /// The number is no business term of the standard.
    UnknownTerm,
    /// The value names occurrences of groups its term does not stand in.
    Misplaced,
    /// The occurrences of a group are not counted without a gap.
    Gap,
    /// The term is not converted yet.
    NotSupported,
    /// No part of the invoice took the value up.
    NotTakenUp,
    /// No invoice was made though nothing else stands in the way.
    Unfinished,
}

impl From<ProblemKind> for ProblemKindView {
    fn from(kind: ProblemKind) -> Self {
        match kind {
            ProblemKind::Missing => Self::Missing,
            ProblemKind::Conflict => Self::Conflict,
            ProblemKind::Blank => Self::Blank,
            ProblemKind::ForbiddenCharacter => Self::ForbiddenCharacter,
            ProblemKind::NotADate => Self::NotADate,
            ProblemKind::NotANumber => Self::NotANumber,
            ProblemKind::TooManyDecimals => Self::TooManyDecimals,
            ProblemKind::NegativePrice => Self::NegativePrice,
            ProblemKind::BaseQuantityNotPositive => Self::BaseQuantityNotPositive,
            ProblemKind::LineSignsDisagree => Self::LineSignsDisagree,
            ProblemKind::TotalsDoNotAddUp => Self::TotalsDoNotAddUp,
            ProblemKind::UnknownCode => Self::UnknownCode,
            ProblemKind::SchemeMissing => Self::SchemeMissing,
            ProblemKind::SchemeNotAllowed => Self::SchemeNotAllowed,
            ProblemKind::SchemeBlank => Self::SchemeBlank,
            ProblemKind::SchemeVersionNotAllowed => Self::SchemeVersionNotAllowed,
            ProblemKind::GivenByProfile => Self::GivenByProfile,
            ProblemKind::BothVatPoints => Self::BothVatPoints,
            ProblemKind::UnknownTerm => Self::UnknownTerm,
            ProblemKind::Misplaced => Self::Misplaced,
            ProblemKind::Gap => Self::Gap,
            ProblemKind::NotSupported => Self::NotSupported,
            ProblemKind::NotTakenUp => Self::NotTakenUp,
            ProblemKind::Unfinished => Self::Unfinished,
        }
    }
}

/// A value the invoice states otherwise than the draft holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AdjustmentView {
    /// Why it was changed.
    pub reason: AdjustmentReasonKind,
    /// The value as the draft holds it.
    pub written: String,
}

impl AdjustmentView {
    fn of(adjustment: &Adjustment) -> Self {
        Self {
            reason: adjustment.reason.into(),
            written: adjustment.written.clone(),
        }
    }
}

/// A written amount that differs from what its parts make. Every number is
/// written as a draft writes it; the interface shows it in the notation of
/// the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HintView {
    /// What the amount was recalculated as, with its parts.
    pub calculation: CalculationView,
    /// What its parts make.
    pub calculated: String,
    /// What the draft holds.
    pub written: String,
}

impl HintView {
    fn of(difference: &Difference) -> Self {
        Self {
            calculation: CalculationView::of(difference.calculation),
            calculated: difference.calculated.to_string(),
            written: difference.written.to_string(),
        }
    }
}

/// A value of an e-invoice that the pages it is embedded in show otherwise.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PageDifferenceView {
    /// The value of the e-invoice, as the draft holds it.
    pub stated: String,
    /// What was read on the page.
    pub printed: String,
    /// Where it stands there, if that is known.
    pub location: Option<PageLocation>,
}

impl PageDifferenceView {
    fn of(stated: &Entry, printed: &Entry) -> Self {
        Self {
            stated: stated.text.clone(),
            printed: printed.text.clone(),
            location: printed.location.as_ref().map(PageLocation::of),
        }
    }
}

/// What an amount was recalculated as, with the parts a hint names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum CalculationView {
    /// Quantity times the price of one base quantity, plus the charges, less
    /// the allowances of a line.
    LineNetAmount {
        /// The invoiced quantity.
        quantity: String,
        /// The net price of one base quantity.
        price: String,
        /// The quantity the price is for, one where none is given.
        #[serde(rename = "baseQuantity")]
        base_quantity: String,
        /// The sum of the charges of the line, zero without any.
        charges: String,
        /// The sum of the allowances of the line, zero without any.
        allowances: String,
    },
    /// The amount an allowance or a charge is taken of, times its percentage.
    AdjustmentAmount {
        /// The amount it is taken of.
        base: String,
        /// Its percentage.
        percentage: String,
    },
    /// The sum of the net amounts of the lines.
    LineNetSum,
    /// The sum of the allowances on document level.
    AllowanceSum,
    /// The sum of the charges on document level.
    ChargeSum,
    /// The lines, allowances and charges of a VAT category, and of its rate
    /// where it is gathered by rate.
    TaxableAmount {
        /// The code of the VAT category.
        category: String,
        /// Its rate, where it is gathered by rate.
        rate: Option<String>,
    },
    /// The taxable amount of a VAT category times its rate.
    TaxAmount {
        /// The taxable amount.
        taxable: String,
        /// The rate.
        rate: String,
    },
    /// The sum of the tax of every category.
    VatTotal,
    /// The sum of the lines plus the charges, where nothing is taken off.
    TotalWithoutVat {
        /// The sum of the net amounts of the lines.
        lines: String,
        /// The sum of the charges, zero without any.
        charges: String,
    },
    /// The total with VAT plus the rounding, where nothing is paid yet.
    AmountDue {
        /// The total with VAT.
        #[serde(rename = "withVat")]
        with_vat: String,
        /// The rounding amount, zero without any.
        rounding: String,
    },
    /// The total without VAT plus the total VAT.
    TotalWithVat {
        /// The total without VAT.
        #[serde(rename = "withoutVat")]
        without_vat: String,
        /// The total VAT.
        vat: String,
    },
}

impl CalculationView {
    fn of(calculation: Calculation) -> Self {
        match calculation {
            Calculation::LineNetAmount {
                quantity,
                price,
                base_quantity,
                charges,
                allowances,
            } => Self::LineNetAmount {
                quantity: quantity.to_string(),
                price: price.to_string(),
                base_quantity: base_quantity.to_string(),
                charges: charges.to_string(),
                allowances: allowances.to_string(),
            },
            Calculation::AdjustmentAmount { base, percentage } => Self::AdjustmentAmount {
                base: base.to_string(),
                percentage: percentage.to_string(),
            },
            Calculation::LineNetSum => Self::LineNetSum,
            Calculation::AllowanceSum => Self::AllowanceSum,
            Calculation::ChargeSum => Self::ChargeSum,
            Calculation::TaxableAmount { category, rate } => Self::TaxableAmount {
                category: category.code().to_owned(),
                rate: rate.map(|rate| rate.to_string()),
            },
            Calculation::TaxAmount { taxable, rate } => Self::TaxAmount {
                taxable: taxable.to_string(),
                rate: rate.to_string(),
            },
            Calculation::VatTotal => Self::VatTotal,
            Calculation::TotalWithoutVat { lines, charges } => Self::TotalWithoutVat {
                lines: lines.to_string(),
                charges: charges.to_string(),
            },
            Calculation::AmountDue { with_vat, rounding } => Self::AmountDue {
                with_vat: with_vat.to_string(),
                rounding: rounding.to_string(),
            },
            Calculation::TotalWithVat { without_vat, vat } => Self::TotalWithVat {
                without_vat: without_vat.to_string(),
                vat: vat.to_string(),
            },
        }
    }
}

/// Why the invoice states a value otherwise than the draft holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AdjustmentReasonKind {
    /// A credit note printed with negative amounts is stated with the signs
    /// reversed.
    CreditNoteSign,
    /// The totals add up only with the other sign.
    SignByTotals,
}

impl From<AdjustmentReason> for AdjustmentReasonKind {
    fn from(reason: AdjustmentReason) -> Self {
        match reason {
            AdjustmentReason::CreditNoteSign => Self::CreditNoteSign,
            AdjustmentReason::SignByTotals => Self::SignByTotals,
        }
    }
}

/// How saving a draft ended.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum SaveOutcome {
    /// The draft is saved; it is shown as it is now, nothing unsaved.
    Saved {
        /// The draft after it was saved.
        draft: Box<InvoiceDraft>,
    },
    /// The draft file was changed by another program, window or computer
    /// since the draft was opened from it or saved to it last; nothing was
    /// written. Saving over it is asked for anew.
    ChangedElsewhere,
    /// The draft file keeps a history that was not taken up when the draft was
    /// opened: saving over the file loses it. Nothing was written; saving over
    /// it is asked for anew.
    LosesHistory,
    /// Whether the history goes into the file is to be asked first; nothing
    /// was written, and no file was asked for.
    AsksHistory,
    /// The user closed the file dialog without choosing a file.
    Cancelled,
    /// The draft named is not held any more: its tab was closed. Closed
    /// before the file was written, nothing was written; closed meanwhile,
    /// the file is written whole, as the draft was when saving was asked for.
    Closed,
    /// The draft could not be saved; what is on the disk is as it was.
    Failed {
        /// Why not.
        reason: SaveFailure,
    },
}

/// Why a draft was not saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SaveFailure {
    /// The file could not be written, as where the folder may not be
    /// written to or the disk is full.
    Unwritable,
    /// The draft holds more than a draft file is opened with again.
    TooLarge,
    /// Another draft held was opened from the file or saved to it last: two
    /// tabs would hold one file.
    OpenElsewhere,
    /// Another window, here or on another computer, holds the file chosen
    /// open: its work is not saved over.
    HeldElsewhere,
    /// Saving failed for a reason that lies in the program.
    Internal,
}

/// A change that was taken back or done again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MovedView {
    /// The change, by name.
    pub step: StepView,
    /// Every place it changed, each once: what is typed there and not taken
    /// stands for a value that is another one now.
    pub places: Vec<PlaceAt>,
}

/// The occurrences of a path as the interface is given those of a step.
fn told_within(
    path: &IdPath,
    numbering: &Numbering,
    uncounted: &Uncounted,
) -> Vec<GroupOccurrence> {
    path.iter()
        .zip(numbering.told(path, uncounted))
        .map(|((_, id), (at, _))| GroupOccurrence {
            id: Some(*id),
            ..GroupOccurrence::from(at)
        })
        .collect()
}

impl MovedView {
    /// The step of a change that was taken back or done again, as the
    /// interface is told of it: by the numbers the bar of the history gives,
    /// beside all its steps.
    #[must_use]
    pub fn of(step: &Step, history: &History, numbering: &Numbering) -> Self {
        let places: BTreeSet<(u16, &IdPath)> = step.places().collect();
        let own = step.at().iter().chain(places.iter().map(|(_, path)| *path));
        let uncounted = history.uncounted_with(numbering, own);
        Self {
            step: StepView::of(step, None).told(step, numbering, &uncounted),
            places: places
                .into_iter()
                .map(|(term, path)| PlaceAt {
                    number: term,
                    within: told_within(path, numbering, &uncounted),
                })
                .collect(),
        }
    }
}

/// How a change of a draft ended.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum EditOutcome {
    /// The change was made, or there was nothing to change. The whole draft
    /// is shown as it is now.
    Changed {
        /// The draft after the change.
        draft: Box<InvoiceDraft>,
        /// The change undone or done again, where that was asked and there
        /// was one. The interface asks while earlier changes may still be on
        /// their way, so that only the core knows which it was.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        moved: Option<Box<MovedView>>,
        /// Whether the history was cleared by it, or that taken back or done
        /// again: steps went or came, and every value is as it was.
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        #[ts(optional, as = "Option<bool>")]
        cleared: bool,
    },
    /// The change was not made.
    Refused {
        /// Why not.
        refusal: EditRefusal,
    },
    /// The draft named is not held any more: its tab was closed. Nothing was
    /// changed.
    Closed,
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
    /// The occurrence the change names was deleted before the change came.
    Gone,
    /// The invoice would still demand a value in the group: it is not
    /// discarded whole.
    StillDemanded,
    /// The value is not one the conversion takes; the draft keeps what stood
    /// there. The field says why, as it says it for a value read.
    Invalid {
        /// Why not.
        problem: ProblemKindView,
    },
    /// The tax law chosen is that of a country whose law the program does
    /// not hold.
    LawNotHeld,
    /// The tax law chosen names no code of a country.
    NotACountry,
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
            EditError::Gone => Self::Gone,
            EditError::StillDemanded => Self::StillDemanded,
            EditError::Invalid(problem) => Self::Invalid {
                problem: problem.into(),
            },
        }
    }
}

/// Where a place stands among the places of a draft: whether its term is
/// unknown, then from the outermost group on where each group it stands in
/// comes in the form (`form_rank`) with the occurrence the place names, and
/// last where its term comes.
type Place = (bool, Vec<(usize, usize)>);

/// Where a place stands among the places shown: in the order of the form
/// (`FORM_ORDER`), not by the numbers of the standard.
///
/// | Place                                              | Stands                                   |
/// |----------------------------------------------------|------------------------------------------|
/// | a term of the invoice itself                       | where the form puts it among the parts of the invoice |
/// | a term of a group                                  | where the form puts it among the terms and groups of that group |
/// | a term of a repeated group                         | with its occurrence; the occurrences in their count |
/// | names no occurrence of a repeated group it stands in | as its first occurrence: where it belongs is settled when an invoice is made |
/// | a number that is no business term                  | last, by its number                      |
fn place_of(term: u16, within: &[Occurrence]) -> Place {
    let rank = |part| form_rank(part).unwrap_or(usize::MAX);
    let Some(known) = term_by_number(term) else {
        return (true, vec![(usize::from(term), 0)]);
    };
    let mut place: Vec<(usize, usize)> = group_chain(known.group)
        .into_iter()
        .map(|group| {
            let occurrence = within
                .iter()
                .find(|occurrence| occurrence.group == group.number)
                .map_or(0, |occurrence| occurrence.index);
            (rank(FormPart::Group(group.number)), occurrence)
        })
        .collect();
    place.push((rank(FormPart::Term(term)), 0));
    (false, place)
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
    /// Whether the e-invoice the draft was made from states it at a place that
    /// can be shown. The place itself is asked for when it is
    /// ([`super::stated_place`]): a large draft is described after every change.
    pub stated: bool,
}

impl DraftEntry {
    fn of(entry: &Entry) -> Self {
        Self {
            number: entry.term,
            term: KnownTerm::of(entry.term),
            within: entry.within.iter().map(EntryPlace::of).collect(),
            text: entry.text.clone(),
            scheme: entry.scheme.as_ref().map(EntryScheme::of),
            origin: entry.origin.into(),
            location: entry.location.as_ref().map(PageLocation::of),
            stated: entry.stated_at.is_some(),
        }
    }
}

/// When a rule demands what it names, as the interface says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum NeedKind {
    /// In every invoice.
    Always,
    /// In every occurrence of a group, wherever the invoice has one.
    InGroup,
    /// Under a condition the interface states in its own words, by the rule.
    When,
}

/// One demand of a rule of a profile, from the table of the rule sets
/// (`doc2einvoice_validation::DUTIES`), by identifiers only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DutyView {
    /// The identifier of the rule, such as `BR-02`.
    pub rule: String,
    /// The profile whose rule sets hold the rule; one of EN 16931 holds
    /// under XRechnung as well.
    pub profile: ProfileKind,
    /// What the rule demands, such as `BT-1` or `BG-25`.
    pub subject: String,
    /// When it is demanded.
    pub need: NeedKind,
    /// The group in each occurrence of which it is demanded, for `inGroup`.
    pub group: Option<String>,
    /// Whether that group may occur more than once, as the lines of an
    /// invoice do; false where there is no group.
    pub repeats: bool,
    /// What may stand instead: the rule is met by the subject or any of these.
    pub or: Vec<String>,
    /// The VAT category the rule is about, for a rule of a VAT category.
    pub category: Option<String>,
}

/// The identifier of a business term or group a rule names.
fn subject_id(subject: RuleSubject) -> String {
    match subject {
        RuleSubject::Term(number) => {
            term_by_number(number).map_or_else(|| unreachable!("BT-{number} is no term"), Term::id)
        }
        RuleSubject::Group(number) => group_id(number),
    }
}

impl From<&Duty> for DutyView {
    fn from(duty: &Duty) -> Self {
        let (need, group, repeats) = match duty.need {
            Need::Always => (NeedKind::Always, None, false),
            Need::InGroup(number) => (
                NeedKind::InGroup,
                Some(group_id(number)),
                group_by_number(number).is_some_and(|group| group.repeatable),
            ),
            Need::When => (NeedKind::When, None, false),
        };
        Self {
            rule: duty.rule.to_owned(),
            profile: duty.profile.into(),
            subject: subject_id(duty.subject),
            need,
            group,
            repeats,
            or: duty.or.iter().copied().map(subject_id).collect(),
            category: category_of(duty.rule).map(str::to_owned),
        }
    }
}

/// The tax law of a draft as the interface shows it and offers to choose it:
/// what the user chose, what was found in the draft, which law that checks,
/// and the countries the choice lists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TaxLawView {
    /// The choice of the user.
    pub choice: TaxLawChoiceView,
    /// The country the draft most likely owes its tax law to.
    pub detected: DetectedView,
    /// The code of the seller's country (BT-40), where one stands: said
    /// beside a law found elsewhere, such as by the tax representative.
    pub seller: Option<String>,
    /// The code of a tax law the draft file chose that this version does not
    /// know, in capitals: kept as the file wrote it and written back while the
    /// draft is checked automatically, and said, as the user has not seen it
    /// chosen.
    pub kept: Option<String>,
    /// Which law is checked, or why none is.
    pub check: LawCheckView,
    /// Which law choosing automatic checks, or why none: what the interface
    /// shows of that choice before the core answers it.
    pub automatic: LawCheckView,
    /// The countries the choice lists, in their order, each with whether
    /// its law can be chosen.
    pub countries: Vec<TaxCountryView>,
}

/// A draft that names no country and is checked automatically: no law. For
/// the tests alone, as a draft always has its own.
#[cfg(test)]
impl Default for TaxLawView {
    fn default() -> Self {
        Self::of(
            TaxLawChoice::Automatic,
            &Detected::Nothing,
            LawCheck::NoCountry,
            None,
            None,
            None,
        )
    }
}

impl TaxLawView {
    fn of(
        choice: TaxLawChoice,
        detected: &Detected,
        check: LawCheck,
        seller: Option<&str>,
        kept: Option<&str>,
        law_kept: Option<&str>,
    ) -> Self {
        Self {
            choice: choice.into(),
            detected: detected.into(),
            seller: seller.map(str::to_owned),
            kept: kept.map(str::to_owned),
            check: check.into(),
            automatic: law_check(TaxLawChoice::Automatic, detected, law_kept).into(),
            countries: listed_countries()
                .into_iter()
                .map(|(country, held)| TaxCountryView {
                    country: country.to_owned(),
                    held,
                })
                .collect(),
        }
    }
}

/// A tax law the user can choose, as the interface names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum TaxLawChoiceView {
    /// The law of the country found in the draft.
    Automatic,
    /// The law of this country.
    Country {
        /// The code of the country.
        country: String,
    },
    /// No tax law.
    Unchecked,
}

impl TaxLawChoiceView {
    /// The choice this names, or why it cannot be chosen.
    ///
    /// | Named                        | Chosen                          |
    /// |------------------------------|---------------------------------|
    /// | automatic, unchecked         | that                            |
    /// | `DE`, ` de `                 | the law of Germany              |
    /// | `AT`                         | refused: its law is not held    |
    /// | `XX`, empty, `Deutschland`   | refused: no code of a country   |
    ///
    /// # Errors
    ///
    /// The refusal that says why the country named cannot be chosen.
    pub fn chosen(&self) -> Result<TaxLawChoice, EditRefusal> {
        match self {
            Self::Automatic => Ok(TaxLawChoice::Automatic),
            Self::Country { country } => TaxLawChoice::country(country).ok_or_else(|| {
                if country_code(country).is_some() {
                    EditRefusal::LawNotHeld
                } else {
                    EditRefusal::NotACountry
                }
            }),
            Self::Unchecked => Ok(TaxLawChoice::Unchecked),
        }
    }
}

impl From<TaxLawChoice> for TaxLawChoiceView {
    fn from(choice: TaxLawChoice) -> Self {
        match choice {
            TaxLawChoice::Automatic => Self::Automatic,
            TaxLawChoice::Country(country) => Self::Country {
                country: country.to_owned(),
            },
            TaxLawChoice::Unchecked => Self::Unchecked,
        }
    }
}

/// The country a draft most likely owes its tax law to, as the interface
/// says it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum DetectedView {
    /// This country, found there.
    Country {
        /// The code of the country.
        country: String,
        /// Where it was found.
        found: FoundInView,
    },
    /// Nothing names a country, and the country of the seller holds what is
    /// no code of one.
    NotACountry {
        /// What stands there.
        code: String,
    },
    /// Nothing before it names a country, and the term found there holds
    /// values that differ.
    Differs {
        /// Where the values differ.
        found: FoundInView,
    },
    /// Nothing names a country.
    Nothing,
}

impl From<&Detected> for DetectedView {
    fn from(detected: &Detected) -> Self {
        match detected {
            Detected::Country(country, found) => Self::Country {
                country: country.clone(),
                found: (*found).into(),
            },
            Detected::NotACountry(code) => Self::NotACountry { code: code.clone() },
            Detected::Differs(found) => Self::Differs {
                found: (*found).into(),
            },
            Detected::Nothing => Self::Nothing,
        }
    }
}

/// Where the country of a tax law was found, as the interface says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum FoundInView {
    /// The country of the seller (BT-40).
    SellerCountry,
    /// The prefix of the seller's VAT identifier (BT-31).
    SellerVatIdentifier,
    /// The prefix of the tax representative's VAT identifier (BT-63).
    TaxRepresentativeVatIdentifier,
}

impl From<FoundIn> for FoundInView {
    fn from(found: FoundIn) -> Self {
        match found {
            FoundIn::SellerCountry => Self::SellerCountry,
            FoundIn::SellerVatIdentifier => Self::SellerVatIdentifier,
            FoundIn::TaxRepresentativeVatIdentifier => Self::TaxRepresentativeVatIdentifier,
        }
    }
}

/// Which tax law is checked for a draft, or why none is, as the interface
/// says it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum LawCheckView {
    /// The law of this country is checked.
    Checked {
        /// The code of the country.
        country: String,
    },
    /// The user chose to check none.
    Unchecked,
    /// Chosen automatically, and nothing names a country.
    NoCountry,
    /// Chosen automatically, and the country of the seller is no code of a
    /// country.
    NotACountry,
    /// Chosen automatically, and a term that names the country holds values
    /// that differ.
    Differs {
        /// Where the values differ.
        found: FoundInView,
    },
    /// The program does not hold the law of the country chosen or found.
    NotHeld {
        /// The code of the country.
        country: String,
    },
    /// Chosen automatically, nothing names a country now, and the law of
    /// the country found last is checked on.
    Kept {
        /// The code of the country.
        country: String,
    },
}

impl From<LawCheck> for LawCheckView {
    fn from(check: LawCheck) -> Self {
        match check {
            LawCheck::Checked(law) => Self::Checked {
                country: law.country.to_owned(),
            },
            LawCheck::Unchecked => Self::Unchecked,
            LawCheck::NoCountry => Self::NoCountry,
            LawCheck::NotACountry => Self::NotACountry,
            LawCheck::Differs(found) => Self::Differs {
                found: found.into(),
            },
            LawCheck::NotHeld(country) => Self::NotHeld {
                country: country.to_owned(),
            },
            LawCheck::Kept(law) => Self::Kept {
                country: law.country.to_owned(),
            },
        }
    }
}

/// A country the choice of a tax law lists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TaxCountryView {
    /// The code of the country.
    pub country: String,
    /// Whether the program holds its law, so that it can be chosen.
    pub held: bool,
}

/// What a provision of tax law asks for at a place, as the interface says
/// it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LegalDemandView {
    /// The provision that demands the value, as it is cited.
    pub source: String,
    /// What may stand instead, such as `BT-32` or `BG-14`: the provision is
    /// met by the value or by any of these.
    pub or: Vec<String>,
}

impl From<&LegalDuty> for LegalDemandView {
    fn from(duty: &LegalDuty) -> Self {
        Self {
            source: duty.source.to_owned(),
            or: duty.or.iter().copied().map(subject_id).collect(),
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

impl KnownTerm {
    /// What the standard says about the term with the number, if it assigns
    /// one.
    fn of(number: u16) -> Option<Self> {
        term_by_number(number).map(|term| Self {
            identifier: term.id(),
            data_type: term.data_type.into(),
        })
    }
}

/// Where the business terms and groups of the standard stand, for the
/// interface to tell what can be added to a draft: the terms of a group that
/// are not shown, and the groups within it that are not.
///
/// It is the same for every draft and written once, next to the bindings,
/// not sent with a draft.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StructureView {
    /// Every business group, in the order of the form (`FORM_ORDER`).
    pub groups: Vec<PlacedGroup>,
    /// Every business term, in the order of the form: the order the form
    /// shows the terms of a group in.
    pub terms: Vec<PlacedTerm>,
}

impl StructureView {
    /// The structure after the tables of the model.
    #[must_use]
    pub fn of_the_standard() -> Self {
        let mut groups: Vec<&Group> = GROUPS.iter().collect();
        groups.sort_by_key(|group| form_rank(FormPart::Group(group.number)));
        let mut terms: Vec<&Term> = TERMS.iter().collect();
        terms.sort_by_key(|term| form_rank(FormPart::Term(term.number)));
        Self {
            groups: groups
                .into_iter()
                .map(|group| PlacedGroup {
                    number: group.number,
                    identifier: group.id(),
                    parent: group.parent,
                    repeatable: group.repeatable,
                })
                .collect(),
            terms: terms
                .into_iter()
                .map(|term| PlacedTerm {
                    number: term.number,
                    identifier: term.id(),
                    group: term.group,
                })
                .collect(),
        }
    }
}

/// A business group with its place among the groups.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlacedGroup {
    /// The number, 25 for BG-25, as an occurrence names it.
    pub number: u16,
    /// The identifier as the standard writes it, such as `BG-25`.
    pub identifier: String,
    /// The number of the group it stands in, none for a group of the invoice
    /// itself.
    pub parent: Option<u16>,
    /// Whether it may occur more than once where it stands.
    pub repeatable: bool,
}

/// A business term with the group it stands in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlacedTerm {
    /// The number, 27 for BT-27, as a place names it.
    pub number: u16,
    /// The identifier as the standard writes it, such as `BT-27`.
    pub identifier: String,
    /// The number of the group it belongs to directly, none for a term of
    /// the invoice itself.
    pub group: Option<u16>,
}

/// A place of a draft, by the number of its term and the occurrences of its
/// groups, as a change names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlaceAt {
    /// The number of the business term, 27 for BT-27.
    pub number: u16,
    /// The occurrences of the repeatable groups the place lies in, outermost
    /// first.
    pub within: Vec<GroupOccurrence>,
}

impl PlaceAt {
    /// The place as the interface is given it.
    fn of(slot: &Slot) -> Self {
        Self {
            number: slot.term,
            within: slot
                .within
                .iter()
                .copied()
                .map(GroupOccurrence::from)
                .collect(),
        }
    }

    /// Gives its occurrences the identifiers they have, also one that is gone.
    fn identify(&mut self, numbering: &Numbering) {
        identify(self.within.iter_mut().collect(), |within| {
            numbering.ids_also_gone(within)
        });
    }
}

impl From<PlaceAt> for NamedPlace {
    fn from(place: PlaceAt) -> Self {
        Self {
            term: place.number,
            within: place.within.into_iter().map(Into::into).collect(),
        }
    }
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
    /// What tells the occurrence from the others of its group as long as the
    /// draft is open: its place changes as one before it is deleted, this
    /// never does. None for one the draft does not have yet.
    #[ts(type = "number | null")]
    pub id: Option<OccurrenceId>,
}

impl GroupOccurrence {
    /// The occurrence as the draft names it.
    const fn occurrence(&self) -> Occurrence {
        Occurrence {
            group: self.group,
            index: self.index,
        }
    }
}

impl From<Occurrence> for GroupOccurrence {
    fn from(occurrence: Occurrence) -> Self {
        Self {
            group: occurrence.group,
            index: occurrence.index,
            id: None,
        }
    }
}

impl From<GroupOccurrence> for Named {
    fn from(GroupOccurrence { group, index, id }: GroupOccurrence) -> Self {
        Self { group, index, id }
    }
}

/// A group of a draft, as the interface is given it and names it back to
/// discard it whole.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GroupPlace {
    /// The number of the business group, 25 for BG-25.
    pub group: u16,
    /// The occurrences of the repeatable groups it stands in, outermost
    /// first, itself last where it repeats.
    pub within: Vec<GroupOccurrence>,
}

impl From<GroupAt> for GroupPlace {
    fn from(GroupAt { group, within }: GroupAt) -> Self {
        Self {
            group,
            within: within.into_iter().map(GroupOccurrence::from).collect(),
        }
    }
}

impl From<GroupPlace> for NamedGroup {
    fn from(GroupPlace { group, within }: GroupPlace) -> Self {
        Self {
            group,
            within: within.into_iter().map(Named::from).collect(),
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
    /// Stated by the e-invoice the draft was made from.
    Invoice,
}

impl From<Origin> for OriginKind {
    fn from(origin: Origin) -> Self {
        match origin {
            Origin::Rule => Self::Rule,
            Origin::Derived => Self::Derived,
            Origin::Model => Self::Model,
            Origin::User => Self::User,
            Origin::Invoice => Self::Invoice,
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

/// One page of the file a draft was read from.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DraftPage {
    /// The width as the page is shown, in points: turned if the page is.
    pub width: f64,
    /// The height as the page is shown, in points.
    pub height: f64,
    /// What the reader left out of it.
    pub notes: PageNotes,
}

impl DraftPage {
    /// A page as it was read, with the order its text was put in.
    #[must_use]
    pub const fn of(page: &Page, layout: &PageLayout) -> Self {
        Self {
            width: page.width,
            height: page.height,
            notes: PageNotes::of(page, layout),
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
    use std::collections::BTreeSet;
    use std::io;

    use doc2einvoice_model::{
        ALLOWANCE_REASON_CODES, Adjustment, AdjustmentReason, CHARGE_REASON_CODES,
        COMMON_CHARGE_REASON_CODES, COMMON_CURRENCY_CODES, COMMON_NOTE_SUBJECT_CODES,
        COMMON_PAYMENT_MEANS_CODES, COMMON_UNIT_CODES, COMMON_VAT_EXEMPTION_REASON_CODES,
        COUNTRY_CODES, CURRENCY_CODES, CodeList, Draft, EAS_CODES, EU_COUNTRY_CODES, Entry,
        FormPart, GROUPS, ICD_CODES, INVOICE_TYPE_CODES, Location, NOTE_SUBJECT_CODES, Occurrence,
        Origin, PAYMENT_MEANS_CODES, Problem, ProblemKind, RUNNING_TEXTS, Scheme, SchemeList,
        Subject, TERMS, Term, UNIT_CODES, VAT_EXEMPTION_REASON_CODES, VAT_POINT_DATE_CODES,
        VatCategory, bg, bt, code_list, example_of, form_rank, repeatable_groups, scheme_countries,
        scheme_of, term_by_number, vat_exemption_country,
    };
    use doc2einvoice_pdf::PdfError;
    use doc2einvoice_validation::{DUTIES, Profile, XRECHNUNG_INVOICE_TYPE_CODES};

    use super::{
        AdjustmentReasonKind, AdjustmentView, Asked, CalculationView, ConversionKind, DataTypeKind,
        DetectedView, DraftRefusal, DraftSlot, DutyView, EditRefusal, EntryPlace, EntryScheme,
        FoundInView, GroupOccurrence, GroupPlace, GroupProblem, GroupStep, HintView, InvoiceDraft,
        KnownTerm, LawCheckView, LegalDemandView, OriginKind, PageLocation, PlaceAt,
        ProblemKindView, RemovalKind, RequirementKind, StructureView, TaxLawChoiceView, bytes,
        common_path, path_of,
    };
    use crate::checking::outcome::ProfileKind;
    use crate::documents::DocumentId;
    use crate::drafting::conversion::{self, Converted, Judged};
    use crate::drafting::edit::{Change, EditError, GroupAt, Slot, apply, discard};
    use crate::drafting::legal::{Detected, OFFERED, TaxLawChoice, law_check, legal_places};
    use crate::drafting::numbering::Named;
    use crate::drafting::session::{FIRST_REVISION, Held};
    use crate::file::FileRefusal;

    /// The identifier of the drafts of these tests.
    const ID: DocumentId = DocumentId::from_number(7);

    /// The view of a draft held, as if the conversion had made `converted`
    /// of it: judged against what its profile and its tax law demand.
    fn viewed(held: &Held, converted: Converted) -> InvoiceDraft {
        InvoiceDraft::of(ID, held, &Judged::as_if(held, converted))
    }

    /// A judgement of what the conversion made, with nothing demanded beside
    /// it: for the view of what the conversion alone says.
    fn demanding_nothing(converted: Converted) -> Judged {
        Judged::of_parts(converted, Vec::new(), Vec::new())
    }

    fn at(group: u16, index: usize) -> Occurrence {
        Occurrence { group, index }
    }

    fn entry(term: u16, within: &[Occurrence], text: &str) -> Entry {
        Entry::new(term, text, Origin::Rule).in_occurrences(within.to_vec())
    }

    fn step(group: u16, index: Option<usize>) -> GroupStep {
        GroupStep {
            group,
            group_identifier: format!("BG-{group}"),
            index,
            id: None,
        }
    }

    /// A group the view names, as the draft names it.
    fn group_at(place: &GroupPlace) -> GroupAt {
        GroupAt {
            group: place.group,
            within: place
                .within
                .iter()
                .map(GroupOccurrence::occurrence)
                .collect(),
        }
    }

    /// A group as the view of a draft names it whose occurrences were not
    /// renumbered: the identifier of each is its index.
    fn group_place(group: GroupAt) -> GroupPlace {
        let mut place = GroupPlace::from(group);
        for each in &mut place.within {
            each.id = Some(each.index);
        }
        place
    }

    #[test]
    fn a_place_shows_in_the_groups_of_its_term() {
        let table: [(u16, Vec<Occurrence>, Vec<GroupStep>); 5] = [
            (bt::INVOICE_NUMBER, vec![], vec![]),
            (bt::SELLER_NAME, vec![], vec![step(bg::SELLER, None)]),
            (
                bt::ITEM_NAME,
                vec![at(bg::LINE, 2)],
                vec![step(bg::LINE, Some(2)), step(bg::ITEM, None)],
            ),
            (bt::ITEM_NAME, vec![], vec![]),
            (999, vec![at(bg::LINE, 0)], vec![step(bg::LINE, Some(0))]),
        ];
        for (term, within, expected) in table {
            assert_eq!(path_of(term, &within), expected, "BT-{term} in {within:?}");
        }
    }

    #[test]
    fn what_the_profile_demands_is_shown_empty_and_comes_and_goes_with_it() {
        let mut held = held(vec![entry(bt::SELLER_NAME, &[], "Seller")]);
        let lacking = |held: &Held, term: u16| {
            viewed(held, Converted::Failed).slots.iter().any(|slot| {
                slot.number == term
                    && slot.entries.is_empty()
                    && slot.problems == [ProblemKindView::Missing]
            })
        };
        // The seller's city is demanded by XRechnung alone (BR-DE-3).
        assert!(lacking(&held, bt::INVOICE_NUMBER));
        assert!(!lacking(&held, bt::SELLER_NAME));
        assert!(!lacking(&held, bt::SELLER_CITY));
        held.write_for(Profile::XRechnung);
        assert!(lacking(&held, bt::SELLER_CITY));
        held.write_for(Profile::En16931);
        assert!(!lacking(&held, bt::SELLER_CITY));
    }

    fn held(entries: Vec<Entry>) -> Held {
        Held::read_from(
            "invoice.pdf".to_owned(),
            std::sync::Arc::default(),
            Vec::new(),
            Draft { entries },
        )
    }

    /// A line whose net amount is not its quantity times its price carries
    /// a hint at its net amount, beside no problem there: a hint is no
    /// problem, and does not count among them.
    #[test]
    fn an_amount_that_differs_from_its_parts_carries_a_hint() {
        let line = [Occurrence {
            group: bg::LINE,
            index: 0,
        }];
        let value = |term: u16, text: &str| {
            Entry::new(term, text, Origin::User).in_occurrences(line.to_vec())
        };
        let held = held(vec![
            value(bt::INVOICED_QUANTITY, "2"),
            value(bt::ITEM_NET_PRICE, "10.00"),
            value(bt::INVOICE_LINE_NET_AMOUNT, "20.01"),
        ]);

        let view = InvoiceDraft::of(ID, &held, &conversion::judge(&held));

        let net = view
            .slots
            .iter()
            .find(|slot| slot.number == bt::INVOICE_LINE_NET_AMOUNT);
        assert_eq!(
            net.map(|slot| (slot.hints.clone(), slot.problems.clone())),
            Some((
                vec![HintView {
                    calculation: CalculationView::LineNetAmount {
                        quantity: "2".to_owned(),
                        price: "10.00".to_owned(),
                        base_quantity: "1".to_owned(),
                        charges: "0".to_owned(),
                        allowances: "0".to_owned(),
                    },
                    calculated: "20.00".to_owned(),
                    written: "20.01".to_owned(),
                }],
                Vec::new()
            ))
        );
    }

    /// The places shown though they may hold nothing, beside those the rules
    /// of the profile demand:
    ///
    /// | Draft                         | Place                    | Offered | Demanded by            | Problem |
    /// |-------------------------------|--------------------------|---------|------------------------|---------|
    /// | seller in Germany             | the seller's city        | yes     | § 14 (4) no. 1         | missing by law |
    /// | the same                      | the delivery date        | no      | § 14 (4) no. 6, or BG-14 or BG-26 instead | missing by law |
    /// | the same                      | the buyer's country code | yes     | nothing                | missing: a rule of the profile demands it |
    /// | the same, under XRechnung     | the seller's city        | yes     | § 14 (4) no. 1         | missing by law, once: its text names the provision; the rule still locks |
    /// | the same, the city given      | the seller's city        | yes     | nothing                | none    |
    /// | no country of the seller      | the seller's city        | yes     | nothing                | none    |
    /// | the same                      | the delivery date        | not shown |                      |         |
    #[test]
    fn the_fields_of_an_address_are_offered_and_what_the_law_demands_is_named() {
        let view = |entries: Vec<Entry>| viewed(&held(entries), Converted::Failed);
        let place = |view: &InvoiceDraft, term: u16| {
            view.slots
                .iter()
                .find(|slot| slot.number == term)
                .map(|slot| {
                    (
                        slot.offered,
                        slot.demanded_by.clone(),
                        slot.problems.clone(),
                    )
                })
        };
        let address = LegalDemandView {
            source: "§ 14 Abs. 4 Satz 1 Nr. 1 UStG".to_owned(),
            or: Vec::new(),
        };
        // The period of the invoice or of a line stands for the date as well.
        let time = LegalDemandView {
            source: "§ 14 Abs. 4 Satz 1 Nr. 6 UStG".to_owned(),
            or: vec!["BG-14".to_owned(), "BG-26".to_owned()],
        };
        let by_law = ProblemKindView::MissingByLaw;

        let german = view(vec![entry(bt::SELLER_COUNTRY_CODE, &[], "DE")]);
        for term in OFFERED {
            assert!(
                place(&german, term).is_some_and(|(offered, _, _)| offered),
                "BT-{term}"
            );
        }
        assert_eq!(
            place(&german, bt::SELLER_CITY),
            Some((true, vec![address.clone()], vec![by_law]))
        );
        assert_eq!(
            place(&german, bt::ACTUAL_DELIVERY_DATE),
            Some((false, vec![time], vec![by_law]))
        );
        assert_eq!(
            place(&german, bt::BUYER_COUNTRY_CODE),
            Some((true, vec![], vec![ProblemKindView::Missing]))
        );
        assert_eq!(
            german.tax_law.check,
            LawCheckView::Checked {
                country: "DE".to_owned()
            }
        );
        assert_eq!(german.tax_law.choice, TaxLawChoiceView::Automatic);

        let mut for_xrechnung = held(vec![entry(bt::SELLER_COUNTRY_CODE, &[], "DE")]);
        for_xrechnung.write_for(Profile::XRechnung);
        let xrechnung = viewed(&for_xrechnung, Converted::Failed);
        assert_eq!(
            place(&xrechnung, bt::SELLER_CITY),
            Some((true, vec![address], vec![by_law]))
        );

        let with_city = view(vec![
            entry(bt::SELLER_COUNTRY_CODE, &[], "DE"),
            entry(bt::SELLER_CITY, &[], "Hof"),
        ]);
        assert_eq!(
            place(&with_city, bt::SELLER_CITY),
            Some((true, vec![], vec![]))
        );

        let without_country = view(vec![]);
        assert_eq!(
            place(&without_country, bt::SELLER_CITY),
            Some((true, vec![], vec![]))
        );
        assert_eq!(place(&without_country, bt::ACTUAL_DELIVERY_DATE), None);
    }

    // The table of common_path, row by row.
    #[test]
    fn places_added_together_are_named_by_the_groups_all_stand_in() {
        let line = vec![Occurrence {
            group: bg::LINE,
            index: 1,
        }];
        let named = |places: &[(u16, &[Occurrence])]| -> Vec<(u16, Option<usize>)> {
            let slots: Vec<Slot> = places
                .iter()
                .map(|(term, within)| Slot {
                    term: *term,
                    within: within.to_vec(),
                })
                .collect();
            common_path(&slots)
                .iter()
                .map(|step| (step.group, step.index))
                .collect()
        };
        assert_eq!(
            named(&[(146, &line), (149, &line)]),
            [(25, Some(1)), (29, None)]
        );
        assert_eq!(named(&[(153, &line), (126, &line)]), [(25, Some(1))]);
        assert_eq!(named(&[(27, &[]), (44, &[])]), []);
        assert_eq!(named(&[]), []);
    }

    // The table of `ValuedDemands`, row by row: what is required, and the
    // provisions of the law named at a field that holds a value.
    #[test]
    fn a_place_the_rules_demand_is_required_with_or_without_a_value() {
        let shown = |entries: Vec<Entry>, term: u16| {
            viewed(&held(entries), Converted::Failed)
                .slots
                .into_iter()
                .find(|slot| slot.number == term)
                .map(|slot| (slot.requirement, slot.required_by_law.len()))
        };
        let required = RequirementKind::Required;
        let optional = RequirementKind::Optional;
        let german = entry(bt::SELLER_COUNTRY_CODE, &[], "DE");
        let city = entry(bt::SELLER_CITY, &[], "Hof");

        assert_eq!(shown(vec![], bt::INVOICE_NUMBER), Some((required, 0)));
        assert_eq!(shown(vec![], bt::SELLER_CITY), Some((optional, 0)));
        assert_eq!(
            shown(vec![city.clone()], bt::SELLER_CITY),
            Some((optional, 0))
        );
        assert_eq!(
            shown(vec![german.clone()], bt::SELLER_CITY),
            Some((required, 1))
        );
        assert_eq!(
            shown(vec![german, city], bt::SELLER_CITY),
            Some((required, 1))
        );
        assert_eq!(
            shown(
                vec![entry(bt::BUYER_REFERENCE, &[], "R-1")],
                bt::BUYER_REFERENCE
            ),
            Some((optional, 0))
        );
        let line = [at(bg::LINE, 0)];
        assert_eq!(
            shown(vec![entry(bt::ITEM_NAME, &line, "Item")], bt::ITEM_NAME),
            Some((required, 0))
        );
        let note = [at(bg::NOTE, 0)];
        let text = entry(bt::INVOICE_NOTE, &note, "Text");
        let subject = entry(bt::INVOICE_NOTE_SUBJECT_CODE, &note, "AAI");
        assert_eq!(
            shown(vec![text.clone(), subject], bt::INVOICE_NOTE),
            Some((required, 0))
        );
        assert_eq!(shown(vec![text], bt::INVOICE_NOTE), Some((optional, 0)));
    }

    // The table of `ValuedDemands`, row by row: what stays.
    #[test]
    fn a_place_that_would_come_back_empty_stays() {
        let stays = |entries: Vec<Entry>, term: u16| {
            viewed(&held(entries), Converted::Failed)
                .slots
                .iter()
                .find(|slot| slot.number == term)
                .map(|slot| slot.removal == RemovalKind::Stays)
        };
        let german = entry(bt::SELLER_COUNTRY_CODE, &[], "DE");
        let vat = entry(bt::SELLER_VAT_IDENTIFIER, &[], "DE123456789");

        assert_eq!(
            stays(vec![entry(bt::SELLER_CITY, &[], "Hof")], bt::SELLER_CITY),
            Some(true)
        );
        assert_eq!(
            stays(
                vec![entry(bt::INVOICE_NUMBER, &[], "1")],
                bt::INVOICE_NUMBER
            ),
            Some(true)
        );
        assert_eq!(
            stays(vec![german.clone(), vat.clone()], bt::SELLER_VAT_IDENTIFIER),
            Some(true)
        );
        assert_eq!(
            stays(
                vec![
                    german.clone(),
                    vat.clone(),
                    entry(bt::SELLER_TAX_REGISTRATION_IDENTIFIER, &[], "201/113/40209"),
                    entry(bt::SELLER_IDENTIFIER, &[], "S-1"),
                ],
                bt::SELLER_VAT_IDENTIFIER
            ),
            Some(false)
        );
        assert_eq!(
            stays(
                vec![entry(bt::BUYER_REFERENCE, &[], "R-1")],
                bt::BUYER_REFERENCE
            ),
            Some(false)
        );
        // The country its prefix names was found as the draft was read: its
        // law is checked on once the identifier goes, and demands it.
        assert_eq!(
            stays(
                vec![vat, entry(bt::SELLER_IDENTIFIER, &[], "S-1")],
                bt::SELLER_VAT_IDENTIFIER
            ),
            Some(true)
        );
        // An empty place stays where the rules or the address keep it, so that
        // deleting it would bring it back at once; one added and asked for by
        // nothing goes.
        assert_eq!(stays(vec![german], bt::SELLER_CITY), Some(true));
        assert_eq!(stays(vec![], bt::INVOICE_NUMBER), Some(true));
        let mut added = held(vec![]);
        added.added.insert(Slot {
            term: bt::BUYER_REFERENCE,
            within: Vec::new(),
        });
        let reference = viewed(&added, Converted::Failed)
            .slots
            .into_iter()
            .find(|slot| slot.number == bt::BUYER_REFERENCE)
            .map(|slot| slot.removal);
        assert_eq!(reference, Some(RemovalKind::Deletes));
        // What the conversion alone asks for: the text of a note that has a
        // subject, with a value or added and empty; alone, the note goes.
        let note = [at(bg::NOTE, 0)];
        let text = entry(bt::INVOICE_NOTE, &note, "Text");
        let subject = entry(bt::INVOICE_NOTE_SUBJECT_CODE, &note, "AAI");
        assert_eq!(
            stays(vec![text.clone(), subject.clone()], bt::INVOICE_NOTE),
            Some(true)
        );
        assert_eq!(stays(vec![text], bt::INVOICE_NOTE), Some(false));
        let mut lacking = held(vec![subject]);
        lacking.added.insert(Slot {
            term: bt::INVOICE_NOTE,
            within: note.to_vec(),
        });
        let empty = InvoiceDraft::of(ID, &lacking, &conversion::judge(&lacking))
            .slots
            .into_iter()
            .find(|slot| slot.number == bt::INVOICE_NOTE)
            .map(|slot| (slot.entries.is_empty(), slot.removal, slot.requirement));
        assert_eq!(
            empty,
            Some((true, RemovalKind::Stays, RequirementKind::Required))
        );
    }

    /// A place the law asks for that holds spaces alone has a reason at it
    /// whichever way: the blank value where the conversion names it, else
    /// the law. So no draft is locked without a reason.
    ///
    /// | Conversion                    | The place of spaces alone          |
    /// |-------------------------------|------------------------------------|
    /// | names the blank value         | that problem alone, no provision   |
    /// | names nothing there           | missing by law, with its provision |
    #[test]
    fn a_blank_value_the_law_asks_for_is_named_once_and_never_without_a_reason() {
        let mut entries = vec![entry(bt::SELLER_COUNTRY_CODE, &[], "DE")];
        let lacking: Vec<u16> = legal_places(
            &entries,
            &[],
            law_check(TaxLawChoice::Country("DE"), &Detected::Nothing, None),
        )
        .iter()
        .map(|place| place.slot.term)
        .collect();
        assert!(!lacking.is_empty());
        entries.extend(lacking.iter().map(|term| entry(*term, &[], "  ")));
        let blank = held(entries);
        let converted = InvoiceDraft::of(ID, &blank, &conversion::judge(&blank));
        let failed = viewed(&blank, Converted::Failed);
        assert_ne!(converted.conversion, ConversionKind::Complete);
        for term in lacking {
            let at = |view: &InvoiceDraft| {
                view.slots
                    .iter()
                    .find(|slot| slot.number == term)
                    .map(|slot| (slot.demanded_by.is_empty(), slot.problems.clone()))
            };
            let (unnamed, problems) = at(&converted).unwrap_or_default();
            assert!(!problems.is_empty(), "BT-{term} locks without a reason");
            assert_eq!(
                unnamed,
                !problems.contains(&ProblemKindView::MissingByLaw),
                "BT-{term}"
            );
            assert_eq!(
                at(&failed).map(|(_, problems)| problems),
                Some(vec![ProblemKindView::MissingByLaw]),
                "BT-{term}"
            );
        }
    }

    // The table of TaxLawChoiceView::chosen, row by row.
    #[test]
    fn a_tax_law_named_is_chosen_or_refused_as_its_table_says() {
        let country = |code: &str| TaxLawChoiceView::Country {
            country: code.to_owned(),
        };
        assert_eq!(
            TaxLawChoiceView::Automatic.chosen(),
            Ok(TaxLawChoice::Automatic)
        );
        assert_eq!(
            TaxLawChoiceView::Unchecked.chosen(),
            Ok(TaxLawChoice::Unchecked)
        );
        assert_eq!(country("DE").chosen(), Ok(TaxLawChoice::Country("DE")));
        assert_eq!(country(" de ").chosen(), Ok(TaxLawChoice::Country("DE")));
        assert_eq!(country("AT").chosen(), Err(EditRefusal::LawNotHeld));
        for code in ["XX", "", "Deutschland"] {
            assert_eq!(
                country(code).chosen(),
                Err(EditRefusal::NotACountry),
                "{code}"
            );
        }
    }

    /// The tax law of a draft as the view names it: which is checked, what
    /// was found, and the countries the choice lists.
    ///
    /// | Seller's country | Checked                | Detected                 |
    /// |------------------|------------------------|--------------------------|
    /// | none             | none: no country       | nothing                  |
    /// | `IE`             | none: not held, `IE`   | `IE`, by the seller      |
    /// | `Deutschland`    | none: no code          | no code, as it was typed |
    #[test]
    fn the_tax_law_of_a_draft_is_named_as_found() {
        let view = |entries: Vec<Entry>| viewed(&held(entries), Converted::Failed);
        let without_country = view(vec![]);
        assert_eq!(without_country.tax_law.check, LawCheckView::NoCountry);
        assert_eq!(without_country.tax_law.detected, DetectedView::Nothing);
        let abroad = view(vec![entry(bt::SELLER_COUNTRY_CODE, &[], "IE")]);
        assert_eq!(
            abroad.tax_law.check,
            LawCheckView::NotHeld {
                country: "IE".to_owned()
            }
        );
        assert_eq!(
            abroad.tax_law.detected,
            DetectedView::Country {
                country: "IE".to_owned(),
                found: FoundInView::SellerCountry,
            }
        );
        let mistyped = view(vec![entry(bt::SELLER_COUNTRY_CODE, &[], "Deutschland")]);
        assert_eq!(mistyped.tax_law.check, LawCheckView::NotACountry);
        assert_eq!(
            mistyped.tax_law.detected,
            DetectedView::NotACountry {
                code: "Deutschland".to_owned()
            }
        );
        assert_eq!(
            mistyped
                .tax_law
                .countries
                .iter()
                .map(|each| (each.country.as_str(), each.held))
                .collect::<Vec<_>>(),
            vec![("AT", false), ("CH", false), ("DE", true), ("FR", false)]
        );
    }

    /// The tax law chosen decides what the law asks of a draft, whatever was
    /// found in it.
    ///
    /// | Draft                 | Chosen     | Checked | The delivery date     |
    /// |-----------------------|------------|---------|-----------------------|
    /// | seller in Austria     | automatic  | none    | not shown             |
    /// | the same              | Germany    | Germany | missing by law        |
    /// | seller in Germany     | unchecked  | none    | not shown             |
    #[test]
    fn the_tax_law_chosen_decides_what_the_law_asks() {
        let shown_with = |country: &str, choice: TaxLawChoice| {
            let mut draft = held(vec![entry(bt::SELLER_COUNTRY_CODE, &[], country)]);
            assert!(draft.check_by(choice) || choice == TaxLawChoice::Automatic);
            viewed(&draft, Converted::Failed)
        };
        let delivery = |draft: &InvoiceDraft| {
            draft
                .slots
                .iter()
                .find(|slot| slot.number == bt::ACTUAL_DELIVERY_DATE)
                .map(|slot| slot.problems.clone())
        };
        let austrian = shown_with("AT", TaxLawChoice::Automatic);
        assert_eq!(delivery(&austrian), None);
        let chosen = shown_with("AT", TaxLawChoice::Country("DE"));
        assert_eq!(delivery(&chosen), Some(vec![ProblemKindView::MissingByLaw]));
        assert_eq!(
            chosen.tax_law.choice,
            TaxLawChoiceView::Country {
                country: "DE".to_owned()
            }
        );
        let unchecked = shown_with("DE", TaxLawChoice::Unchecked);
        assert_eq!(delivery(&unchecked), None);
        assert_eq!(unchecked.tax_law.check, LawCheckView::Unchecked);
    }

    /// A draft as it is shown, when the conversion was of no help.
    fn shown(held: &Held) -> InvoiceDraft {
        InvoiceDraft::with_asked(
            ID,
            held,
            &demanding_nothing(Converted::Failed),
            &Asked::default(),
        )
    }

    fn problem(subject: Subject, within: &[Occurrence], kind: ProblemKind) -> Problem {
        Problem {
            subject,
            within: within.to_vec(),
            kind,
        }
    }

    /// The texts of the places of a view, in its order.
    fn texts(view: &InvoiceDraft) -> Vec<Vec<&str>> {
        view.slots
            .iter()
            .map(|slot| {
                slot.entries
                    .iter()
                    .map(|entry| entry.text.as_str())
                    .collect()
            })
            .collect()
    }

    #[test]
    fn the_places_are_shown_in_the_order_of_the_form() {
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
            // The same term at the same place: one place, in the order of
            // the draft.
            entry(bt::SELLER_IDENTIFIER, &[], "first identifier"),
            entry(bt::SELLER_IDENTIFIER, &[], "second identifier"),
        ];

        let view = shown(&held(entries));

        assert_eq!(
            texts(&view),
            [
                vec!["number"],
                vec!["date"],
                vec!["seller"],
                vec!["seller city"],
                vec!["first identifier", "second identifier"],
                vec!["buyer"],
                vec!["first item"],
                vec!["loose quantity"],
                vec!["first price"],
                vec!["first amount"],
                vec!["second item"],
                vec!["second amount"],
                vec!["unknown"],
            ]
        );
    }

    #[test]
    fn a_value_is_shown_with_what_the_standard_says_about_its_term() {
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
        let held = held(vec![
            Entry::new(
                bt::ITEM_STANDARD_IDENTIFIER,
                "4012345000009",
                Origin::Derived,
            )
            .in_occurrences(vec![at(bg::LINE, 2)])
            .formed_after(scheme)
            .found_at(Some(place)),
        ]);

        let view = shown(&held);

        assert_eq!(view.file_name, "invoice.pdf");
        let [slot] = view.slots.as_slice() else {
            unreachable!("one place: {:?}", view.slots)
        };
        let line = [EntryPlace {
            occurrence: GroupOccurrence {
                group: bg::LINE,
                index: 2,
                id: Some(2),
            },
            group_identifier: "BG-25".to_owned(),
        }];
        let term = Some(KnownTerm {
            identifier: "BT-157".to_owned(),
            data_type: DataTypeKind::Identifier,
        });
        assert_eq!(
            (slot.number, &slot.term),
            (bt::ITEM_STANDARD_IDENTIFIER, &term)
        );
        assert_eq!(slot.within, line);
        let [value] = slot.entries.as_slice() else {
            unreachable!("one value: {:?}", slot.entries)
        };
        assert_eq!(
            (&value.term, value.within.as_slice()),
            (&term, line.as_slice())
        );
        assert_eq!(value.text, "4012345000009");
        assert_eq!(
            value.scheme,
            Some(EntryScheme {
                identifier: "0160".to_owned(),
                version: None
            })
        );
        assert_eq!(value.origin, OriginKind::Derived);
        assert_eq!(
            value.location,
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
    fn a_place_says_whether_a_value_can_be_set_there() {
        /// A number the standard assigns no term.
        const UNKNOWN: u16 = 4;
        let line = [at(bg::LINE, 0)];
        let view = shown(&held(vec![
            entry(bt::INVOICE_NUMBER, &[], "settable"),
            entry(bt::ITEM_NAME, &line, "settable"),
            entry(bt::INVOICE_NUMBER, &line, "misplaced"),
            entry(bt::ITEM_NAME, &[], "misplaced"),
            entry(UNKNOWN, &[], "unknown"),
        ]));

        for slot in &view.slots {
            let settable = slot.entries.iter().all(|value| value.text == "settable");
            assert_eq!(slot.settable, settable, "{slot:?}");
        }
        let unknown = view.slots.iter().find(|slot| slot.number == UNKNOWN);
        assert_eq!(unknown.map(|slot| &slot.term), Some(&None));
    }

    #[test]
    fn a_draft_is_shown_with_its_identifier_revision_and_profile() {
        let mut changed = held(Vec::new());
        assert!(changed.write_for(Profile::XRechnung));

        let first = shown(&held(Vec::new()));
        let later = shown(&changed);

        assert_eq!(
            (first.id, first.revision, first.profile),
            (ID.number(), FIRST_REVISION, ProfileKind::En16931)
        );
        assert_eq!((later.revision, later.profile), (1, ProfileKind::XRechnung));
    }

    #[test]
    fn a_place_the_user_removed_is_shown_only_where_its_value_is_lacking() {
        let read = entry(bt::INVOICE_NUMBER, &[], "RE-1");
        let mut removed = held(Vec::new());
        removed.read.insert(
            Slot {
                term: bt::INVOICE_NUMBER,
                within: Vec::new(),
            },
            vec![read],
        );

        // What is set aside alone shows no place; the place is named as kept.
        let hidden = shown(&removed);
        assert_eq!(hidden.slots, []);
        assert_eq!(
            hidden.kept,
            [PlaceAt {
                number: bt::INVOICE_NUMBER,
                within: Vec::new(),
            }]
        );

        // Nor is a place named whose term cannot stand there: it is never
        // added again, so what was read there does not come back.
        let mut misplaced = held(Vec::new());
        misplaced.read.insert(
            Slot {
                term: bt::INVOICE_NUMBER,
                within: vec![at(bg::LINE, 0)],
            },
            vec![entry(bt::INVOICE_NUMBER, &[at(bg::LINE, 0)], "RE-1")],
        );
        assert_eq!(shown(&misplaced).kept, []);

        // Lacking, it is shown with what was read, to be brought back.
        let lacking = Converted::Problems(vec![problem(
            Subject::Term(bt::INVOICE_NUMBER),
            &[],
            ProblemKind::Missing,
        )]);
        let view =
            InvoiceDraft::with_asked(ID, &removed, &demanding_nothing(lacking), &Asked::default());
        // Shown, it is not named as kept: what was read is brought back there.
        assert_eq!(view.kept, []);
        let [slot] = view.slots.as_slice() else {
            unreachable!("one place: {:?}", view.slots)
        };
        assert!(slot.entries.is_empty());
        assert_eq!(
            slot.read.as_ref().map(|read| read
                .iter()
                .map(|value| value.text.as_str())
                .collect::<Vec<_>>()),
            Some(vec!["RE-1"])
        );

        // Added again, it is shown as well, and still holds what was read.
        removed.added.insert(Slot {
            term: bt::INVOICE_NUMBER,
            within: Vec::new(),
        });
        let again = shown(&removed);
        assert_eq!(again.kept, []);
        assert_eq!(
            again
                .slots
                .iter()
                .map(|slot| (slot.added, slot.read.as_ref().map(Vec::len)))
                .collect::<Vec<_>>(),
            [(true, Some(1))]
        );
    }

    #[test]
    fn the_problems_of_the_conversion_stand_at_their_places_and_groups() {
        let line = [at(bg::LINE, 0)];
        let gap = [at(bg::LINE, 1)];
        let held = held(vec![
            entry(bt::INVOICE_TOTAL_AMOUNT_WITH_VAT, &[], "119"),
            entry(bt::ITEM_NAME, &line, "Item"),
        ]);
        let converted = Converted::Problems(vec![
            problem(Subject::Term(bt::INVOICE_NUMBER), &[], ProblemKind::Missing),
            problem(
                Subject::Term(bt::INVOICE_TOTAL_AMOUNT_WITH_VAT),
                &[],
                ProblemKind::TotalsDoNotAddUp,
            ),
            problem(
                Subject::Term(bt::INVOICE_TOTAL_AMOUNT_WITH_VAT),
                &[],
                ProblemKind::TotalsDoNotAddUp,
            ),
            problem(
                Subject::Term(bt::INVOICED_QUANTITY),
                &line,
                ProblemKind::Missing,
            ),
            problem(Subject::Group(bg::LINE), &gap, ProblemKind::Gap),
        ]);

        let view =
            InvoiceDraft::with_asked(ID, &held, &demanding_nothing(converted), &Asked::default());

        assert_eq!(view.conversion, ConversionKind::Incomplete);
        let at_place = |term: u16| view.slots.iter().find(|slot| slot.number == term);
        let missing = at_place(bt::INVOICE_NUMBER);
        assert_eq!(
            missing.map(|slot| (slot.entries.len(), slot.settable, slot.problems.clone())),
            Some((0, true, vec![ProblemKindView::Missing]))
        );
        assert_eq!(
            at_place(bt::INVOICE_TOTAL_AMOUNT_WITH_VAT).map(|slot| slot.problems.clone()),
            Some(vec![ProblemKindView::TotalsDoNotAddUp])
        );
        let quantity = at_place(bt::INVOICED_QUANTITY);
        assert_eq!(
            quantity.map(|slot| (slot.within.len(), slot.problems.clone())),
            Some((1, vec![ProblemKindView::Missing]))
        );
        // The number of the invoice stands first, the missing quantity of
        // the line with the line, after its item; the totals after the lines.
        let numbers: Vec<u16> = view.slots.iter().map(|slot| slot.number).collect();
        assert_eq!(
            numbers,
            [
                bt::INVOICE_NUMBER,
                bt::ITEM_NAME,
                bt::INVOICED_QUANTITY,
                bt::INVOICE_TOTAL_AMOUNT_WITH_VAT,
            ]
        );
        assert_eq!(
            view.group_problems,
            [GroupProblem {
                group_identifier: "BG-25".to_owned(),
                within: vec![EntryPlace {
                    occurrence: GroupOccurrence {
                        group: bg::LINE,
                        index: 1,
                        id: Some(1),
                    },
                    group_identifier: "BG-25".to_owned(),
                }],
                kind: ProblemKindView::Gap,
            }]
        );
    }

    #[test]
    fn a_failed_conversion_shows_the_draft_without_problems() {
        let view = shown(&held(vec![entry(bt::INVOICE_NUMBER, &[], "RE-1")]));

        assert_eq!(view.conversion, ConversionKind::Failed);
        assert_eq!(texts(&view), [vec!["RE-1"]]);
        assert!(
            view.slots
                .iter()
                .all(|slot: &DraftSlot| slot.problems.is_empty())
        );
        assert!(view.group_problems.is_empty());
    }

    #[test]
    fn an_adjustment_is_named_with_its_reason_and_the_value_written() {
        let reasons = [
            (
                AdjustmentReason::CreditNoteSign,
                AdjustmentReasonKind::CreditNoteSign,
            ),
            (
                AdjustmentReason::SignByTotals,
                AdjustmentReasonKind::SignByTotals,
            ),
        ];
        for (reason, kind) in reasons {
            let adjustment = Adjustment {
                term: bt::PAID_AMOUNT,
                within: Vec::new(),
                reason,
                written: "-10.00".to_owned(),
            };

            assert_eq!(
                AdjustmentView::of(&adjustment),
                AdjustmentView {
                    reason: kind,
                    written: "-10.00".to_owned(),
                }
            );
        }
    }

    #[test]
    fn a_place_and_a_scheme_come_back_as_the_draft_holds_them() -> serde_json::Result<()> {
        let occurrence = at(bg::ITEM_ATTRIBUTE, 3);
        let scheme = Scheme {
            identifier: "0160".to_owned(),
            version: Some("1.0".to_owned()),
        };
        let held = held(vec![
            Entry::new(bt::ITEM_ATTRIBUTE_NAME, "Colour", Origin::Rule)
                .in_occurrences(vec![occurrence])
                .formed_after(scheme.clone()),
        ]);
        let view = shown(&held);
        let [slot] = view.slots.as_slice() else {
            unreachable!("one place: {:?}", view.slots)
        };
        let [value] = slot.entries.as_slice() else {
            unreachable!("one value: {:?}", slot.entries)
        };

        // What the interface is given, it sends back as it is.
        let sent_place: GroupOccurrence =
            serde_json::from_str(&serde_json::to_string(&slot.within[0].occurrence)?)?;
        let sent_scheme: EntryScheme =
            serde_json::from_str(&serde_json::to_string(&value.scheme)?)?;

        assert_eq!(sent_place.occurrence(), occurrence);
        assert_eq!(Named::from(sent_place).id, Some(occurrence.index));
        assert_eq!(Scheme::from(sent_scheme), scheme);
        Ok(())
    }

    #[test]
    fn every_way_a_change_is_refused_has_its_answer() {
        let refusals = [
            (EditError::UnknownTerm, EditRefusal::UnknownTerm),
            (EditError::Misplaced, EditRefusal::Misplaced),
            (
                EditError::TooLong { limit: 5 },
                EditRefusal::TooLong { limit: 5 },
            ),
            (EditError::NothingThere, EditRefusal::NothingThere),
            (EditError::NothingToRestore, EditRefusal::NothingToRestore),
            (EditError::Gone, EditRefusal::Gone),
            (EditError::StillDemanded, EditRefusal::StillDemanded),
        ];
        for (error, refusal) in refusals {
            assert_eq!(EditRefusal::from(error), refusal);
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
    /// The file the examples of values are written to, by the identifier of
    /// their term: made and tested in the model, shown in empty fields.
    const EXAMPLES_FILE: &str = "examples.json";
    /// The file that names the code list of each coded term, by its
    /// identifier, so that a hint can say which codes a field takes.
    const CODE_LISTS_FILE: &str = "code-lists.json";

    /// The name of a code list in the files of the interface.
    const fn list_name(list: CodeList) -> &'static str {
        match list {
            CodeList::InvoiceType => "invoiceType",
            CodeList::Currency => "currency",
            CodeList::Country => "country",
            CodeList::VatCategory => "vatCategory",
            CodeList::Unit => "unit",
            CodeList::VatPointDate => "vatPointDate",
            CodeList::NoteSubject => "noteSubject",
            CodeList::PaymentMeans => "paymentMeans",
            CodeList::AllowanceReason => "allowanceReason",
            CodeList::ChargeReason => "chargeReason",
            CodeList::VatExemptionReason => "vatExemptionReason",
        }
    }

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
        crate::file::write_beside_bindings(file, &format!("{{\n{}\n}}\n", lines.join(",\n")))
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

    #[test]
    fn the_examples_of_values_are_written_for_the_interface() -> io::Result<()> {
        write_names(
            EXAMPLES_FILE,
            TERMS
                .iter()
                .filter_map(|term| example_of(term.number).map(|example| (term.id(), example))),
        )
    }

    #[test]
    fn the_code_lists_of_the_terms_are_written_for_the_interface() -> io::Result<()> {
        write_names(
            CODE_LISTS_FILE,
            TERMS
                .iter()
                .filter_map(|term| code_list(term.number).map(|list| (term.id(), list_name(list)))),
        )
    }

    /// The file that names the scheme each term takes beside its value, by
    /// the identifier of the term: the list it comes from and whether it is
    /// required, so that a field offers the schemes and says that one lacks.
    const SCHEME_LISTS_FILE: &str = "scheme-lists.json";

    /// The file that lists every scheme the standard allows, by its list, as
    /// the choice of a scheme beside a field offers them.
    const SCHEME_CODES_FILE: &str = "scheme-codes.json";

    /// The name of a list of schemes in the files of the interface.
    const fn scheme_list_name(list: SchemeList) -> &'static str {
        match list {
            SchemeList::ElectronicAddress => "electronicAddress",
            SchemeList::Identifier => "identifier",
        }
    }

    fn write_json(file: &str, value: &serde_json::Value) -> io::Result<()> {
        let text = serde_json::to_string_pretty(value).map_err(io::Error::other)?;
        crate::file::write_beside_bindings(file, &format!("{text}\n"))
    }

    #[test]
    fn the_schemes_of_the_terms_are_written_for_the_interface() -> io::Result<()> {
        let lists: serde_json::Map<String, serde_json::Value> = TERMS
            .iter()
            .filter_map(|term| {
                scheme_of(term.number).map(|scheme| {
                    (
                        term.id(),
                        serde_json::json!({
                            "list": scheme_list_name(scheme.list),
                            "required": scheme.required,
                            "country": scheme.country.and_then(term_by_number).map(Term::id),
                        }),
                    )
                })
            })
            .collect();
        write_json(SCHEME_LISTS_FILE, &serde_json::Value::Object(lists))?;
        write_json(
            SCHEME_CODES_FILE,
            &serde_json::json!({
                scheme_list_name(SchemeList::ElectronicAddress): EAS_CODES.as_slice(),
                scheme_list_name(SchemeList::Identifier): ICD_CODES.as_slice(),
            }),
        )
    }

    /// The file that names the countries codes belong to, by list and code,
    /// for the interface to offer the codes of the country at hand first: the
    /// schemes of both lists of schemes, and the reasons for an exemption from
    /// VAT the law of one country names. A code of no country is not in it.
    const CODE_COUNTRIES_FILE: &str = "code-countries.json";

    #[test]
    fn the_countries_of_the_codes_are_written_for_the_interface() -> io::Result<()> {
        let schemes = |codes: &[&str]| -> serde_json::Map<String, serde_json::Value> {
            codes
                .iter()
                .filter(|code| !scheme_countries(code).is_empty())
                .map(|code| {
                    (
                        (*code).to_owned(),
                        serde_json::json!(scheme_countries(code)),
                    )
                })
                .collect()
        };
        let exemptions: serde_json::Map<String, serde_json::Value> = VAT_EXEMPTION_REASON_CODES
            .iter()
            .filter_map(|code| {
                vat_exemption_country(code)
                    .map(|country| ((*code).to_owned(), serde_json::json!([country])))
            })
            .collect();
        write_json(
            CODE_COUNTRIES_FILE,
            &serde_json::json!({
                scheme_list_name(SchemeList::ElectronicAddress): schemes(&EAS_CODES),
                scheme_list_name(SchemeList::Identifier): schemes(&ICD_CODES),
                list_name(CodeList::VatExemptionReason): exemptions,
            }),
        )
    }

    /// The file that lists the codes the help of a field lists and a field
    /// offers before all others, by the name of their list: the kinds of
    /// invoice the standard allows, the VAT categories, the days VAT becomes
    /// chargeable on, the reasons for an allowance, and the common units,
    /// subjects of notes, means of payment, reasons for a charge and reasons
    /// for an exemption.
    const LISTED_CODES_FILE: &str = "listed-codes.json";

    /// The file that lists the codes the help of a field shows with the
    /// names the system gives them in the language of the interface: the
    /// member states of the European Union and the common currencies; every
    /// other code is valid as well.
    const SYSTEM_NAMED_CODES_FILE: &str = "system-named-codes.json";

    /// The codes the help of a field lists, by the name of their list.
    fn listed_codes() -> [(CodeList, Vec<&'static str>); 9] {
        [
            (CodeList::InvoiceType, INVOICE_TYPE_CODES.to_vec()),
            (
                CodeList::VatCategory,
                VatCategory::ALL
                    .iter()
                    .map(|category| category.code())
                    .collect(),
            ),
            (CodeList::Unit, COMMON_UNIT_CODES.to_vec()),
            (CodeList::VatPointDate, VAT_POINT_DATE_CODES.to_vec()),
            (CodeList::NoteSubject, COMMON_NOTE_SUBJECT_CODES.to_vec()),
            (CodeList::PaymentMeans, COMMON_PAYMENT_MEANS_CODES.to_vec()),
            (CodeList::AllowanceReason, ALLOWANCE_REASON_CODES.to_vec()),
            (CodeList::ChargeReason, COMMON_CHARGE_REASON_CODES.to_vec()),
            (
                CodeList::VatExemptionReason,
                COMMON_VAT_EXEMPTION_REASON_CODES.to_vec(),
            ),
        ]
    }

    /// The codes the system names, by the name of their list.
    fn system_named_codes() -> [(CodeList, Vec<&'static str>); 2] {
        [
            (CodeList::Country, EU_COUNTRY_CODES.to_vec()),
            (CodeList::Currency, COMMON_CURRENCY_CODES.to_vec()),
        ]
    }

    /// Writes codes by the name of their list, a code to a line, as the
    /// formatter of the interface leaves them.
    fn write_lists<const LISTS: usize>(
        file: &str,
        lists: [(CodeList, Vec<&'static str>); LISTS],
    ) -> io::Result<()> {
        let lists = lists
            .into_iter()
            .map(|(list, codes)| {
                let codes = codes
                    .iter()
                    .map(|code| serde_json::to_string(code).map(|code| format!("    {code}")))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(format!(
                    "  {}: [\n{}\n  ]",
                    serde_json::to_string(list_name(list))?,
                    codes.join(",\n")
                ))
            })
            .collect::<Result<Vec<_>, serde_json::Error>>()?;
        crate::file::write_beside_bindings(file, &format!("{{\n{}\n}}\n", lists.join(",\n")))
    }

    #[test]
    fn the_codes_the_help_lists_are_written_for_the_interface() -> io::Result<()> {
        write_lists(LISTED_CODES_FILE, listed_codes())
    }

    #[test]
    fn the_codes_the_system_names_are_written_for_the_interface() -> io::Result<()> {
        write_lists(SYSTEM_NAMED_CODES_FILE, system_named_codes())
    }

    /// The file that lists every code the standard allows, by its list, as
    /// the suggestions of a coded field offer them.
    const ALL_CODES_FILE: &str = "all-codes.json";

    #[test]
    fn every_code_the_standard_allows_is_written_for_the_interface() -> io::Result<()> {
        write_lists(
            ALL_CODES_FILE,
            [
                (CodeList::InvoiceType, INVOICE_TYPE_CODES.to_vec()),
                (CodeList::Currency, CURRENCY_CODES.to_vec()),
                (CodeList::Country, COUNTRY_CODES.to_vec()),
                (
                    CodeList::VatCategory,
                    VatCategory::ALL
                        .iter()
                        .map(|category| category.code())
                        .collect(),
                ),
                (CodeList::Unit, UNIT_CODES.to_vec()),
                (CodeList::VatPointDate, VAT_POINT_DATE_CODES.to_vec()),
                (CodeList::NoteSubject, NOTE_SUBJECT_CODES.to_vec()),
                (CodeList::PaymentMeans, PAYMENT_MEANS_CODES.to_vec()),
                (CodeList::AllowanceReason, ALLOWANCE_REASON_CODES.to_vec()),
                (CodeList::ChargeReason, CHARGE_REASON_CODES.to_vec()),
                (
                    CodeList::VatExemptionReason,
                    VAT_EXEMPTION_REASON_CODES.to_vec(),
                ),
            ],
        )
    }

    /// The file that lists the codes XRechnung recommends, by their list,
    /// which the help of a field marks under that profile.
    const XRECHNUNG_RECOMMENDED_FILE: &str = "xrechnung-recommended-codes.json";

    #[test]
    fn the_codes_xrechnung_recommends_are_written_for_the_interface() -> io::Result<()> {
        write_lists(
            XRECHNUNG_RECOMMENDED_FILE,
            [(CodeList::InvoiceType, XRECHNUNG_INVOICE_TYPE_CODES.to_vec())],
        )
    }

    /// The file that lists the terms whose value is running text, which the
    /// form gives a field of several lines.
    const RUNNING_TEXTS_FILE: &str = "running-texts.json";

    #[test]
    fn the_running_texts_are_written_for_the_interface() -> io::Result<()> {
        let terms: Vec<KnownTerm> = RUNNING_TEXTS
            .into_iter()
            .filter_map(KnownTerm::of)
            .collect();

        // Each is a term, and a text.
        assert_eq!(terms.len(), RUNNING_TEXTS.len());
        assert!(
            terms
                .iter()
                .all(|term| term.data_type == DataTypeKind::Text)
        );
        let identifiers: Vec<&str> = terms.iter().map(|term| term.identifier.as_str()).collect();
        crate::file::write_beside_bindings(
            RUNNING_TEXTS_FILE,
            &format!("{}\n", serde_json::to_string_pretty(&identifiers)?),
        )
    }

    /// The file the demands of the rules are written to, for the help of a
    /// field to say whether and when its value is required.
    const DUTIES_FILE: &str = "duties.json";

    /// The file the places of the terms and groups are written to, for the
    /// form to tell what can be added to a draft.
    const STRUCTURE_FILE: &str = "structure.json";

    #[test]
    fn the_places_of_terms_and_groups_are_written_for_the_interface() -> io::Result<()> {
        let structure = StructureView::of_the_standard();

        // Every term and group is placed in a group the file names.
        let named = |group: &Option<u16>| {
            group.is_none_or(|number| structure.groups.iter().any(|group| group.number == number))
        };
        assert!(structure.terms.iter().all(|term| named(&term.group)));
        assert!(structure.groups.iter().all(|group| named(&group.parent)));
        // Both come in the order of the form, each once.
        let term_rank = |number| form_rank(FormPart::Term(number));
        let group_rank = |number| form_rank(FormPart::Group(number));
        assert!(
            structure
                .terms
                .windows(2)
                .all(|pair| term_rank(pair[0].number) < term_rank(pair[1].number))
        );
        assert!(
            structure
                .groups
                .windows(2)
                .all(|pair| group_rank(pair[0].number) < group_rank(pair[1].number))
        );

        crate::file::write_beside_bindings(
            STRUCTURE_FILE,
            &format!("{}\n", serde_json::to_string_pretty(&structure)?),
        )
    }

    #[test]
    fn a_place_the_user_added_is_shown_empty_and_named_as_added() {
        let name = Slot {
            term: bt::ITEM_NAME,
            within: vec![at(bg::LINE, 0)],
        };
        let mut added = held(vec![entry(bt::INVOICE_NUMBER, &[], "RE-1")]);
        added.added.insert(name);

        let view = shown(&added);

        let marks: Vec<(u16, bool, usize)> = view
            .slots
            .iter()
            .map(|slot| (slot.number, slot.added, slot.entries.len()))
            .collect();
        assert_eq!(
            marks,
            [(bt::INVOICE_NUMBER, false, 1), (bt::ITEM_NAME, true, 0)]
        );
    }

    #[test]
    fn a_place_added_where_a_value_is_lacking_stays_shown_without_the_mark() {
        let number = Slot {
            term: bt::INVOICE_NUMBER,
            within: Vec::new(),
        };
        let lacking = Converted::Problems(vec![problem(
            Subject::Term(bt::INVOICE_NUMBER),
            &[],
            ProblemKind::Missing,
        )]);
        let mut added = held(Vec::new());
        added.added.insert(number);

        let marks = |held: &Held| -> Vec<(u16, bool, usize)> {
            InvoiceDraft::with_asked(
                ID,
                held,
                &demanding_nothing(lacking.clone()),
                &Asked::default(),
            )
            .slots
            .iter()
            .map(|slot| (slot.number, slot.added, slot.problems.len()))
            .collect()
        };

        assert_eq!(marks(&added), [(bt::INVOICE_NUMBER, true, 1)]);
        // Removed empty, it is not added any more and still lacks its value.
        added.added.clear();
        assert_eq!(marks(&added), [(bt::INVOICE_NUMBER, false, 1)]);
    }

    // The table of said_at_its_places, row by row, and what the places say.
    #[test]
    fn the_lack_of_a_line_is_said_at_the_empty_line_where_there_is_one() {
        let line = |index: usize| at(bg::LINE, index);
        let lines = |view: &InvoiceDraft| {
            view.group_problems
                .iter()
                .filter(|problem| problem.group_identifier == "BG-25")
                .count()
        };
        let missing = |view: &InvoiceDraft, index: usize| -> Vec<u16> {
            view.slots
                .iter()
                .filter(|slot| {
                    slot.problems.contains(&ProblemKindView::Missing)
                        && slot
                            .within
                            .iter()
                            .any(|place| place.occurrence.index == index)
                })
                .map(|slot| slot.number)
                .collect()
        };
        let judged =
            |held: &Held| InvoiceDraft::of(ID, held, &crate::drafting::conversion::judge(held));

        // No line at all, then one added.
        let mut first = held(Vec::new());
        assert_eq!(lines(&judged(&first)), 1);
        first.added.insert(Slot {
            term: bt::ITEM_NAME,
            within: vec![line(0)],
        });
        let view = judged(&first);
        assert_eq!(lines(&view), 0);
        assert!(missing(&view, 0).contains(&bt::ITEM_NAME));
        // What the line demands stays with it: the line goes as a whole.
        assert!(
            view.slots
                .iter()
                .filter(|slot| missing(&view, 0).contains(&slot.number) && !slot.within.is_empty())
                .all(|slot| slot.removal == RemovalKind::Stays)
        );
        let group = group_place(GroupAt {
            group: bg::LINE,
            within: vec![line(0)],
        });
        // The only line stays; beside another it goes whole.
        assert!(!view.discardable.contains(&group));
        let mut second = held(vec![entry(bt::ITEM_NAME, &[line(0)], "First")]);
        second.added.insert(Slot {
            term: bt::ITEM_NAME,
            within: vec![line(1)],
        });
        let group = group_place(GroupAt {
            group: bg::LINE,
            within: vec![line(1)],
        });
        assert!(judged(&second).discardable.contains(&group));

        // A gap between two lines, then the second one added.
        let mut gap = held(vec![
            entry(bt::ITEM_NAME, &[line(0)], "First"),
            entry(bt::ITEM_NAME, &[line(2)], "Third"),
        ]);
        assert_eq!(lines(&judged(&gap)), 1);
        gap.added.insert(Slot {
            term: bt::ITEM_NAME,
            within: vec![line(1)],
        });
        let view = judged(&gap);
        assert_eq!(lines(&view), 0);
        assert!(missing(&view, 1).contains(&bt::ITEM_NAME));
    }

    /// Where a rule takes one of several values, the field the user added is
    /// the one that lacks, by the profile and the tax law alike; and it can be
    /// deleted again, the field shown before coming back.
    #[test]
    fn a_field_added_where_another_would_do_lacks_alone_and_goes_again() {
        let judged =
            |held: &Held| InvoiceDraft::of(ID, held, &crate::drafting::conversion::judge(held));
        let numbers = [
            bt::SELLER_IDENTIFIER,
            bt::SELLER_LEGAL_REGISTRATION_IDENTIFIER,
            bt::SELLER_VAT_IDENTIFIER,
            bt::SELLER_TAX_REGISTRATION_IDENTIFIER,
        ];
        let lacking = |view: &InvoiceDraft| -> Vec<(u16, RemovalKind)> {
            view.slots
                .iter()
                .filter(|slot| numbers.contains(&slot.number) && !slot.problems.is_empty())
                .map(|slot| (slot.number, slot.removal))
                .collect()
        };
        let add = |held: &mut Held, term: u16| {
            held.added.insert(Slot {
                term,
                within: Vec::new(),
            });
        };
        let vat = (bt::SELLER_VAT_IDENTIFIER, RemovalKind::Stays);

        // Nothing of the seller given: any of its numbers would do.
        for term in [
            bt::SELLER_IDENTIFIER,
            bt::SELLER_LEGAL_REGISTRATION_IDENTIFIER,
        ] {
            let mut none = held(vec![entry(bt::SELLER_NAME, &[], "Seller")]);
            assert_eq!(lacking(&judged(&none)), [vat]);
            add(&mut none, term);
            assert_eq!(lacking(&judged(&none)), [(term, RemovalKind::Deletes)]);
            none.added.clear();
            assert_eq!(lacking(&judged(&none)), [vat]);
        }

        // German law takes the VAT identifier or the tax number.
        let mut german = held(vec![
            entry(bt::SELLER_COUNTRY_CODE, &[], "DE"),
            entry(bt::SELLER_IDENTIFIER, &[], "4711"),
            entry(bt::INVOICED_ITEM_VAT_CATEGORY_CODE, &[at(bg::LINE, 0)], "S"),
        ]);
        assert_eq!(lacking(&judged(&german)), [vat]);
        let tax = bt::SELLER_TAX_REGISTRATION_IDENTIFIER;
        add(&mut german, tax);
        assert_eq!(lacking(&judged(&german)), [(tax, RemovalKind::Deletes)]);

        // So it is where another rule asks for the VAT identifier already:
        // the one added goes again, and that stays.
        let rated = entry(bt::INVOICED_ITEM_VAT_CATEGORY_CODE, &[at(bg::LINE, 0)], "S");
        for (country, rated) in [("DE", None), ("DE", Some(&rated)), ("FR", Some(&rated))] {
            for term in [
                bt::SELLER_IDENTIFIER,
                bt::SELLER_LEGAL_REGISTRATION_IDENTIFIER,
                tax,
            ] {
                let mut entries = vec![entry(bt::SELLER_COUNTRY_CODE, &[], country)];
                entries.extend(rated.cloned());
                let mut seller = held(entries);
                add(&mut seller, term);
                let found = lacking(&judged(&seller));
                assert!(
                    found.contains(&(term, RemovalKind::Deletes)),
                    "{term} in {country}: {found:?}"
                );
                seller.added.clear();
                assert_eq!(lacking(&judged(&seller)), [vat]);
            }
        }

        // The end of a period alone in it: without it the period goes, so it
        // is deleted as a group.
        let mut period = held(Vec::new());
        add(&mut period, bt::INVOICING_PERIOD_END_DATE);
        let end = judged(&period)
            .slots
            .into_iter()
            .find(|slot| slot.number == bt::INVOICING_PERIOD_END_DATE);
        assert_eq!(end.map(|slot| slot.removal), Some(RemovalKind::Stays));

        // A field of a line added stays: no other takes its place.
        let mut line = held(vec![entry(bt::ITEM_NAME, &[at(bg::LINE, 0)], "First")]);
        for term in [bt::ITEM_NAME, bt::INVOICED_QUANTITY] {
            line.added.insert(Slot {
                term,
                within: vec![at(bg::LINE, 1)],
            });
        }
        assert!(
            judged(&line)
                .slots
                .iter()
                .filter(|slot| slot.added)
                .all(|slot| slot.removal == RemovalKind::Stays)
        );
    }

    /// Every field of the standard added by mistake can go again, by itself or
    /// with a group it stands in, whatever the draft lacks; but for those of
    /// the only line and the only row of the VAT breakdown, which every
    /// invoice needs, and those the form shows anyway.
    #[test]
    fn whatever_is_added_can_be_deleted_again() {
        let country = |code: &str| entry(bt::SELLER_COUNTRY_CODE, &[], code);
        let rated = entry(bt::INVOICED_ITEM_VAT_CATEGORY_CODE, &[at(bg::LINE, 0)], "S");
        let drafts = [
            vec![],
            vec![country("DE")],
            vec![country("DE"), rated.clone()],
            vec![country("FR"), rated],
        ];
        for profile in [Profile::En16931, Profile::XRechnung] {
            for entries in &drafts {
                let mut draft = held(entries.clone());
                draft.profile = profile;
                let judged = |held: &Held| {
                    InvoiceDraft::of(ID, held, &crate::drafting::conversion::judge(held))
                };
                let before = judged(&draft);
                for term in TERMS {
                    let within: Vec<Occurrence> = repeatable_groups(term.group)
                        .into_iter()
                        .map(|group| at(group, 0))
                        .collect();
                    let needed = within.first().is_some_and(|first| {
                        first.group == bg::LINE || first.group == bg::VAT_BREAKDOWN
                    });
                    let shown = before.slots.iter().any(|slot| {
                        slot.number == term.number && slot.within.len() == within.len()
                    });
                    if needed || shown {
                        continue;
                    }
                    draft.added = BTreeSet::from([Slot {
                        term: term.number,
                        within: within.clone(),
                    }]);
                    let view = judged(&draft);
                    let alone = view.slots.iter().any(|slot| {
                        slot.number == term.number && slot.removal == RemovalKind::Deletes
                    });
                    let with_group = view
                        .discardable
                        .iter()
                        .any(|group| group_at(group).holds(term.number, &within));
                    assert!(
                        alone || with_group,
                        "{} under {profile:?} beside {entries:?}",
                        term.number
                    );
                }
            }
        }
    }

    /// A group read and emptied by the user still stands, and goes whole.
    #[test]
    fn a_group_read_and_emptied_lacks_what_it_demands_and_can_be_discarded() {
        let mut emptied = held(vec![entry(bt::PAYEE_NAME, &[], "Read")]);
        let name = Slot {
            term: bt::PAYEE_NAME,
            within: Vec::new(),
        };
        let cleared = Change::Set {
            text: String::new(),
            scheme: None,
        };
        assert_eq!(apply(&mut emptied, &name, cleared), Ok(()));
        let payee = GroupAt {
            group: bg::PAYEE,
            within: Vec::new(),
        };
        let judged =
            |held: &Held| InvoiceDraft::of(ID, held, &crate::drafting::conversion::judge(held));
        let lacks = |view: &InvoiceDraft| {
            view.slots
                .iter()
                .any(|slot| slot.number == bt::PAYEE_NAME && !slot.problems.is_empty())
        };
        let view = judged(&emptied);
        assert!(lacks(&view));
        assert!(view.discardable.contains(&group_place(payee.clone())));

        assert_eq!(discard(&mut emptied, &payee), Ok(()));
        let view = judged(&emptied);
        assert!(!lacks(&view));
        assert!(view.kept.iter().any(|place| place.number == bt::PAYEE_NAME));
    }

    /// A credit transfer demands its account, which was not read, or was
    /// deleted: the field shown takes the value typed and stays the same one.
    #[test]
    fn a_field_demanded_in_a_group_without_an_occurrence_takes_its_value() {
        use crate::drafting::edit::{NamedGroup, NamedPlace};
        use crate::drafting::history::{Input, record};

        let judged =
            |held: &Held| InvoiceDraft::of(ID, held, &crate::drafting::conversion::judge(held));
        let account = |view: &InvoiceDraft| {
            let is = |slot: &&DraftSlot| slot.number == bt::PAYMENT_ACCOUNT_IDENTIFIER;
            let slot = view.slots.iter().find(is).cloned();
            slot.unwrap_or_else(|| unreachable!("the account is demanded"))
        };
        let place = |slot: &DraftSlot| NamedPlace {
            term: slot.number,
            within: slot
                .within
                .iter()
                .map(|each| each.occurrence.into())
                .collect(),
        };
        let iban = Change::Set {
            text: "DE89370400440532013000".to_owned(),
            scheme: None,
        };
        let code = entry(bt::PAYMENT_MEANS_TYPE_CODE, &[], "30");
        let read = entry(
            bt::PAYMENT_ACCOUNT_IDENTIFIER,
            &[at(bg::CREDIT_TRANSFER, 0)],
            "DE02120300000000202051",
        );
        for entries in [vec![code.clone()], vec![read, code]] {
            let deleted = entries.len() > 1;
            let mut held = held(entries);
            held.write_for(Profile::XRechnung);
            if deleted {
                let group = NamedGroup {
                    group: bg::CREDIT_TRANSFER,
                    within: place(&account(&judged(&held))).within,
                };
                // Its fields go, whatever demands them: the group is taken
                // out as where the means of payment was another one then.
                let code = held.draft.entries.pop();
                let outcome = record(&mut held, Input::Discard(group));
                assert_eq!(outcome, Ok(()));
                held.draft.entries.extend(code);
            }
            let view = judged(&held);
            let shown = account(&view);
            assert!(shown.entries.is_empty());
            // What was read in the one deleted belongs to that one.
            assert_eq!(shown.read, None);
            assert_eq!(view.kept.len(), usize::from(deleted));

            let outcome = record(
                &mut held,
                Input::Change {
                    place: place(&shown),
                    change: iban.clone(),
                },
            );
            assert_eq!(outcome, Ok(()));
            let filled = account(&judged(&held));
            assert_eq!(filled.entries.len(), 1);
            assert_eq!(place(&filled), place(&shown));
        }
    }

    #[test]
    fn the_groups_that_can_be_discarded_are_named() {
        let typed = |term: u16, within: &[Occurrence]| {
            Entry::new(term, "x", Origin::User).in_occurrences(within.to_vec())
        };
        let allowance = [at(bg::LINE, 1), at(bg::LINE_ALLOWANCE, 0)];
        let view = shown(&held(vec![
            entry(bt::SELLER_NAME, &[], "read"),
            entry(bt::PAYEE_NAME, &[], "read"),
            entry(bt::ITEM_NAME, &[at(bg::LINE, 0)], "read"),
            typed(bt::ITEM_NAME, &[at(bg::LINE, 1)]),
            typed(bt::INVOICE_LINE_ALLOWANCE_AMOUNT, &allowance),
            entry(bt::INVOICE_NOTE, &[at(bg::NOTE, 0)], "read"),
        ]));

        // The seller is needed, and an item is demanded in the second line.
        // It is all the first one holds, which would go with it. Whatever
        // else stands can go, read or not.
        let named: Vec<GroupAt> = view.discardable.iter().map(group_at).collect();
        let group = |group: u16, within: &[Occurrence]| GroupAt {
            group,
            within: within.to_vec(),
        };
        assert_eq!(
            named,
            [
                group(bg::NOTE, &[at(bg::NOTE, 0)]),
                group(bg::PAYEE, &[]),
                group(bg::LINE, &[at(bg::LINE, 0)]),
                group(bg::LINE, &[at(bg::LINE, 1)]),
                group(bg::LINE_ALLOWANCE, &allowance),
                group(bg::ITEM, &[at(bg::LINE, 0)]),
            ]
        );
    }

    #[test]
    fn the_demands_of_the_rules_are_written_for_the_interface() -> io::Result<()> {
        let duties: Vec<DutyView> = DUTIES.iter().map(DutyView::from).collect();
        crate::file::write_beside_bindings(
            DUTIES_FILE,
            &format!("{}\n", serde_json::to_string_pretty(&duties)?),
        )
    }
}
