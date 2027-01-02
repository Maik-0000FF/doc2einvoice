// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The draft file (`.d2e`): the work on a draft, kept whole, so that it can
//! be taken up again as it was left.
//!
//! The file is a ZIP archive whose entries are stored as they are:
//!
//! | Entry           | Holds                                                   |
//! |-----------------|---------------------------------------------------------|
//! | `mimetype`      | the media type of the file, first, so that its start    |
//! |                 | tells what it is without the archive being read         |
//! | `manifest.json` | the version of the format and of the program            |
//! | `draft.json`    | the whole draft: every value with where it came from,   |
//! |                 | one of an e-invoice also with where that states it      |
//! |                 | (`statedAt`), what stood before a change, the places    |
//! |                 | added, the profile, the tax law chosen (`taxLaw`:       |
//! |                 | `automatic`, `unchecked` or the code of a country; a    |
//! |                 | file without it is checked automatically), and the      |
//! |                 | checksum of the PDF                                     |
//! | `source.pdf`    | the PDF the draft was read from, as it was read; of one |
//! |                 | made from an e-invoice the PDF that was embedded in, if |
//! |                 | it was                                                  |
//! | `source.xml`    | the e-invoice the draft was made from, as the file held |
//! |                 | it; none for a draft read from pages                    |
//! | `untaken.json`  | what of the e-invoice is not in the draft; as above     |
//! | `history.json`  | the history of the draft, where it has one, with a      |
//! |                 | version of its own (`saved_history`): what cannot be    |
//! |                 | taken of it is left out, and the draft opens all the    |
//! |                 | same                                                    |
//!
//! A draft read from pages is written in version 1 of the format, one made from
//! an e-invoice in version 2: an older program would take that for damaged, and
//! says instead that a later one wrote it.
//!
//! The draft is kept whole, not as the changes of the user alone: opening the
//! file reads nothing of the PDF anew but its pages, so that a reader that
//! has changed since never puts the values of the user on another ground,
//! and what was read stays as it was read.
//!
//! A field added to `draft.json` that an older program can do without keeps
//! the version of the format: the older program opens the file, ignores the
//! field, and saves without it. So `taxLaw` came with version 1, and a draft
//! saved by a program before it is checked automatically again. The version
//! goes up only for what an older program would read wrongly.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use doc2einvoice_model::{
    Draft, DraftSource, Entry, Location, Occurrence, Origin, Scheme, stands_at,
};
use doc2einvoice_syntax::Untaken;
use doc2einvoice_validation::{Profile, sha256_hex};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use zip::result::ZipError;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use super::edit::Slot;
use super::history::History;
use super::legal::{TaxLawChoice, country_code};
use super::numbering::can_be_counted;
use super::saved_history::{self, HistoryDropped};
use super::source::{InvoiceSource, Source};
use crate::checking::document::{MAX_DOCUMENT_BYTES, is_marked, text_of};
use crate::checking::outcome::ProfileKind;

/// The extension of a draft file.
pub const EXTENSION: &str = "d2e";

/// The media type of a draft file, its first entry.
pub const MEDIA_TYPE: &str = "application/vnd.doc2einvoice.draft";

/// The version of the format a draft read from pages is written in.
const PAGES_FORMAT: u32 = 1;

/// The version a draft made from an e-invoice is written in.
const INVOICE_FORMAT: u32 = 2;

/// The latest version read. A file of a later one is refused.
const LATEST_FORMAT: u32 = INVOICE_FORMAT;

const MEDIA_TYPE_ENTRY: &str = "mimetype";
const MANIFEST_ENTRY: &str = "manifest.json";
const DRAFT_ENTRY: &str = "draft.json";
const SOURCE_ENTRY: &str = "source.pdf";
const INVOICE_ENTRY: &str = "source.xml";
const UNTAKEN_ENTRY: &str = "untaken.json";
const HISTORY_ENTRY: &str = "history.json";

/// The most entries a draft file is read with; it writes four to seven.
const MOST_ENTRIES: usize = 16;

/// The largest the entries other than what the draft was made from are written
/// and read: the draft of an invoice of many lines is some hundred kilobytes.
pub(super) const LARGEST_DRAFT_BYTES: u64 = 16 * 1024 * 1024;

/// The room a draft just made from an e-invoice leaves of that for what the
/// user changes and adds.
const ROOM_FOR_CHANGES: u64 = 2 * 1024 * 1024;

/// The most such a draft may take, and what of the e-invoice is not in it.
const LARGEST_NEW_DRAFT_BYTES: u64 = LARGEST_DRAFT_BYTES - ROOM_FOR_CHANGES;

/// The most the draft and its history take together in a file written: what
/// a program before the history read beside the PDF, less the room for the
/// small entries ([`SMALL_ENTRIES_ROOM`]), so that it still opens the file.
const LARGEST_ALONGSIDE_PDF: u64 = LARGEST_DRAFT_BYTES * 2 - SMALL_ENTRIES_ROOM;

/// The room left in a draft file for the media type, the manifest and the
/// headers of the archive, which take a few kilobytes.
const SMALL_ENTRIES_ROOM: u64 = 1024 * 1024;

/// The largest a draft file is read, the PDF in it at most `largest_pdf` bytes:
/// that and the rest of what it holds, the draft, its history and what of an
/// e-invoice is not in it each at most [`LARGEST_DRAFT_BYTES`], with room for
/// the small entries, and the XML of an e-invoice. A file written keeps less
/// ([`LARGEST_ALONGSIDE_PDF`]); one written otherwise is read all the same.
#[must_use]
pub const fn largest_file(largest_pdf: u64) -> u64 {
    largest_pdf
        .saturating_add(LARGEST_DRAFT_BYTES * 4)
        .saturating_add(MAX_DOCUMENT_BYTES)
}

/// What a draft file holds: the draft, and what it was made from.
#[derive(Debug, Clone, PartialEq)]
pub struct Saved {
    /// The name of the file it was made from, without its directory.
    pub file_name: String,
    /// What it was made from.
    pub source: Source,
    /// The values as they stand.
    pub draft: Draft,
    /// What stood at a place before the user first changed it.
    pub read: BTreeMap<Slot, Vec<Entry>>,
    /// The places the user added.
    pub added: BTreeSet<Slot>,
    /// The profile the invoice is written for.
    pub profile: Profile,
    /// The tax law the invoice is checked against.
    pub tax_law: TaxLawChoice,
    /// The name of a tax law the file chose that this version does not
    /// know, as a later one may write: the draft is checked automatically,
    /// and the name is written back while that stays so ([`saved_tax_law`]).
    pub tax_law_unread: Option<String>,
    /// The country whose law was found last, checked on while the draft
    /// names none ([`super::legal::law_check`]).
    pub law_kept: Option<String>,
    /// The history of the draft; one without a step is not written.
    pub history: History,
    /// Why the history the file kept was left out, where it was; of a draft to
    /// be written, that of the draft file it stands for, which only the note of
    /// a backup keeps.
    pub history_dropped: Option<HistoryDropped>,
}

/// Why a draft file was not opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenRefusal {
    /// The file is no draft file: no archive, or not of its media type.
    NotADraft,
    /// The file was written by a later version of the program, in a format
    /// this one does not know.
    Newer {
        /// The version of the format the file states.
        format: u32,
    },
    /// The file is a draft file, but an entry is missing, cannot be read, or
    /// the PDF is not the one the draft was read from.
    Damaged,
    /// An entry is larger than it is read.
    TooLarge {
        /// The largest size that entry is read, in bytes.
        limit_bytes: u64,
    },
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    format: u32,
    program: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedDraft {
    file_name: String,
    /// The SHA-256 of the PDF, in lower-case hexadecimal; none for a draft made
    /// from an XML file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pdf_sha256: Option<String>,
    profile: ProfileKind,
    /// The tax law chosen ([`saved_tax_law`]); a file written before the
    /// choice existed holds none, and is checked automatically.
    #[serde(default = "automatic")]
    tax_law: String,
    /// The country whose law was found last; a file written before this
    /// was kept holds none, and an older version leaves it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    law_kept: Option<String>,
    entries: Vec<SavedEntry>,
    read: Vec<SavedRead>,
    added: Vec<SavedSlot>,
    /// The e-invoice the draft was made from, where it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    invoice: Option<SavedInvoice>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedInvoice {
    /// The SHA-256 of the XML, in lower-case hexadecimal.
    xml_sha256: String,
    /// The specification it says it follows (BT-24).
    specification: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedUntaken {
    term: Option<u16>,
    place: String,
    text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum SavedOrigin {
    Rule,
    Derived,
    Model,
    User,
    Invoice,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SavedOccurrence {
    group: u16,
    index: usize,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SavedScheme {
    identifier: String,
    version: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SavedLocation {
    page: usize,
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SavedEntry {
    term: u16,
    within: Vec<SavedOccurrence>,
    text: String,
    scheme: Option<SavedScheme>,
    origin: SavedOrigin,
    location: Option<SavedLocation>,
    /// Where the e-invoice states it ([`stated_place`]); none for any other
    /// value, and in a file written before it was kept.
    #[serde(
        default,
        deserialize_with = "known",
        skip_serializing_if = "Option::is_none"
    )]
    stated_at: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SavedSlot {
    term: u16,
    within: Vec<SavedOccurrence>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SavedRead {
    place: SavedSlot,
    entries: Vec<SavedEntry>,
}

/// How a draft file names the tax law checked automatically.
const AUTOMATIC: &str = "automatic";
/// How a draft file names that no tax law is checked.
const UNCHECKED: &str = "unchecked";

/// The tax law a file written before the choice existed is checked against.
fn automatic() -> String {
    AUTOMATIC.to_owned()
}

/// How a draft file names a tax law chosen: by a word, or by the code of
/// its country. A name this version did not know when it read the file is
/// written back as long as the draft is checked automatically, so that a
/// choice of a later version is not lost by saving with this one.
///
/// | Chosen      | Name not known when read | Written       |
/// |-------------|--------------------------|---------------|
/// | automatic   | none                     | `automatic`   |
/// | automatic   | `AT`                     | `AT`          |
/// | `DE`        | anything                 | `DE`          |
/// | unchecked   | anything                 | `unchecked`   |
pub(super) fn saved_tax_law(choice: TaxLawChoice, unread: Option<&str>) -> String {
    match choice {
        TaxLawChoice::Automatic => unread.map_or_else(automatic, str::to_owned),
        TaxLawChoice::Unchecked => UNCHECKED.to_owned(),
        TaxLawChoice::Country(country) => country.to_owned(),
    }
}

/// The tax law a draft file names, and the name where this version does not
/// know it.
///
/// | Named                    | Chosen                                   | Not known |
/// |--------------------------|------------------------------------------|-----------|
/// | `automatic`, none        | automatic                                | none      |
/// | `unchecked`              | none checked                             | none      |
/// | `DE`                     | the law of Germany                       | none      |
/// | `AT`                     | automatic: a law this version does not hold, as a later one may write, is found anew | `AT`, kept |
/// | `at`                     | the same                                 | `at`, kept as written |
/// | `XX`, `Automatic`, empty | automatic: no version writes such a name  | none: a damaged value is not kept |
pub(super) fn chosen_tax_law(named: &str) -> (TaxLawChoice, Option<String>) {
    match named {
        AUTOMATIC => (TaxLawChoice::Automatic, None),
        UNCHECKED => (TaxLawChoice::Unchecked, None),
        country => TaxLawChoice::country(country).map_or_else(
            || {
                // Kept as the file wrote it; only its meaning is checked.
                let kept = country_code(country).map(|_| named.to_owned());
                (TaxLawChoice::Automatic, kept)
            },
            |known| (known, None),
        ),
    }
}

/// A draft file put together: its bytes, and whether its history was left
/// out as too large to be read again.
#[derive(Debug)]
pub struct Written {
    /// The bytes to write whole.
    pub bytes: Vec<u8>,
    /// Whether the history of the draft was left out.
    pub history_left_out: bool,
}

/// The draft file of `saved`, as bytes to write whole.
///
/// # Errors
///
/// Fails where the archive cannot be put together in memory, and where the
/// draft is larger than it is read again.
pub fn write(saved: &Saved) -> std::io::Result<Vec<u8>> {
    write_told(saved).map(|written| written.bytes)
}

/// The draft file of `saved`, telling whether its history was left out.
///
/// # Errors
///
/// Fails where the archive cannot be put together in memory, and where the
/// draft is larger than it is read again.
pub fn write_told(saved: &Saved) -> std::io::Result<Written> {
    let named = places_named(&saved.draft, &saved.read, &saved.added);
    if !can_be_counted(named) {
        return Err(std::io::ErrorKind::FileTooLarge.into());
    }
    write_as(saved, format_of(&saved.source))
}

/// The version of the format a draft is written in.
const fn format_of(source: &Source) -> u32 {
    match source {
        Source::Pages(_) => PAGES_FORMAT,
        Source::Invoice(_) => INVOICE_FORMAT,
    }
}

/// Counts what is written, and keeps nothing.
struct Counted(u64);

impl Write for Counted {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0 = self.0.saturating_add(bytes.len() as u64);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Whether a draft just made from an e-invoice can be saved and opened again,
/// with room for what the user changes: found out before any work goes into it.
/// How many values it holds is limited before it is made
/// ([`super::MOST_VALUES`]); a few long texts may be too large all the same, and
/// where the e-invoice states each value counts as well. One read from pages
/// always can: a page holds far less than that.
#[must_use]
pub fn can_be_saved(saved: &Saved) -> bool {
    let Source::Invoice(invoice) = &saved.source else {
        return true;
    };
    invoice.xml_len() as u64 <= MAX_DOCUMENT_BYTES
        && can_be_counted(places_named(&saved.draft, &saved.read, &saved.added))
        && leaves_room(&saved_draft(saved))
        && leaves_room(&untaken_of(invoice))
}

/// Whether what is written of an e-invoice leaves room for changes.
fn leaves_room<Part: Serialize>(part: &Part) -> bool {
    let mut counted = Counted(0);
    serde_json::to_writer(&mut counted, part).is_ok() && counted.0 <= LARGEST_NEW_DRAFT_BYTES
}

/// The draft as the file holds it.
fn saved_draft(saved: &Saved) -> SavedDraft {
    SavedDraft {
        file_name: saved.file_name.clone(),
        pdf_sha256: saved.source.pdf().map(|pdf| sha256_hex(pdf)),
        profile: saved.profile.into(),
        tax_law: saved_tax_law(saved.tax_law, saved.tax_law_unread.as_deref()),
        law_kept: saved.law_kept.clone(),
        entries: saved.draft.entries.iter().map(SavedEntry::of).collect(),
        read: reads_of(&saved.read),
        added: saved.added.iter().map(SavedSlot::of).collect(),
        invoice: saved.source.invoice().map(|invoice| SavedInvoice {
            xml_sha256: sha256_hex(&invoice.xml()),
            specification: invoice.specification.clone(),
        }),
    }
}

/// What of an e-invoice is not in its draft, as the file holds it.
fn untaken_of(invoice: &InvoiceSource) -> Vec<SavedUntaken> {
    invoice
        .untaken
        .iter()
        .map(|untaken| SavedUntaken {
            term: untaken.term,
            place: untaken.place.clone(),
            text: untaken.text.clone(),
        })
        .collect()
}

/// A part of a draft made from `source`, as the file holds it. That of an
/// e-invoice may be large, and is written without the white space that makes the
/// other easy to look at.
pub(super) fn json_of<Part: Serialize>(
    part: &Part,
    source: DraftSource,
) -> std::io::Result<Vec<u8>> {
    match source {
        DraftSource::Pages => serde_json::to_vec_pretty(part),
        DraftSource::Invoice => serde_json::to_vec(part),
    }
    .map_err(std::io::Error::other)
}

/// The draft file of `saved`, stating the version of the format given: the
/// one written now, or another in the tests.
fn write_as(saved: &Saved, format: u32) -> std::io::Result<Written> {
    let manifest = Manifest {
        format,
        program: env!("CARGO_PKG_VERSION").to_owned(),
    };
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    let mut put = |name: &str, bytes: &[u8]| -> std::io::Result<()> {
        archive
            .start_file(name, stored)
            .map_err(std::io::Error::other)?;
        archive.write_all(bytes)
    };
    put(MEDIA_TYPE_ENTRY, MEDIA_TYPE.as_bytes())?;
    put(
        MANIFEST_ENTRY,
        &serde_json::to_vec_pretty(&manifest).map_err(std::io::Error::other)?,
    )?;
    let draft = json_of(&saved_draft(saved), saved.source.kind())?;
    // Written larger, the file could not be opened again.
    if draft.len() as u64 > LARGEST_DRAFT_BYTES {
        return Err(std::io::ErrorKind::FileTooLarge.into());
    }
    put(DRAFT_ENTRY, &draft)?;
    if let Some(pdf) = saved.source.pdf() {
        put(SOURCE_ENTRY, pdf)?;
    }
    if let Some(invoice) = saved.source.invoice() {
        put(INVOICE_ENTRY, &invoice.xml())?;
        put(
            UNTAKEN_ENTRY,
            &serde_json::to_vec(&untaken_of(invoice)).map_err(std::io::Error::other)?,
        )?;
    }
    // A history larger than an entry is read is left out: written, it would
    // be dropped when the file is opened again. So is one that would make the
    // file larger than an older program reads, which opens it without the
    // history but opens it; the draft of an e-invoice it does not open at all.
    let mut history_left_out = false;
    if let Some(kept) = saved.history.kept() {
        let history = saved_history::write(&kept, saved.source.kind())?;
        let beside_draft = (draft.len() as u64).saturating_add(history.len() as u64);
        let opened_by_older =
            saved.source.invoice().is_some() || beside_draft <= LARGEST_ALONGSIDE_PDF;
        if history.len() as u64 <= LARGEST_DRAFT_BYTES && opened_by_older {
            put(HISTORY_ENTRY, &history)?;
        } else {
            history_left_out = true;
        }
    }
    let written = archive.finish().map_err(std::io::Error::other)?;
    Ok(Written {
        bytes: written.into_inner(),
        history_left_out,
    })
}

/// Whether bytes begin as a draft file does: a ZIP archive whose first entry
/// is its media type, stored. Tells a draft file from a PDF without reading
/// the archive.
#[must_use]
pub fn looks_like(bytes: &[u8]) -> bool {
    /// The fixed part of a local header of a ZIP archive, before its name.
    const HEADER: usize = 30;
    const SIGNATURE: &[u8] = b"PK\x03\x04";
    let name = MEDIA_TYPE_ENTRY.as_bytes();
    let start = HEADER + name.len();
    bytes.starts_with(SIGNATURE)
        && bytes.get(HEADER..start) == Some(name)
        && bytes.get(start..start + MEDIA_TYPE.len()) == Some(MEDIA_TYPE.as_bytes())
}

/// What the draft file in `bytes` holds; the PDF may be at most
/// `largest_pdf` bytes.
///
/// | File                                              | Result               |
/// |---------------------------------------------------|----------------------|
/// | written by this program, of this format           | what it holds        |
/// | no ZIP archive, or not of the media type          | refused: no draft    |
/// | of a later version of the format                  | refused: newer       |
/// | an entry missing, unreadable, or not as written   | refused: damaged     |
/// | the e-invoice not in UTF-8, though it is the one  | refused: damaged     |
/// | the draft names                                   |                      |
/// | the PDF or the e-invoice not the one the draft    | refused: damaged     |
/// | names by its sum, or not there                    |                      |
/// | of version 1, but made from an e-invoice, or a    | refused: damaged     |
/// | value of it from one                              |                      |
/// | of version 2, but made from none                  | refused: damaged     |
/// | of version 1, an e-invoice in it the draft does   | what it holds, that  |
/// | not name                                          | left out             |
/// | a value or a place of a term the standard does    | refused: damaged     |
/// | not know, or in groups it cannot stand in         |                      |
/// | a value kept as read at another place than its    | refused: damaged     |
/// | own                                               |                      |
/// | more entries than a draft file has                | refused: damaged     |
/// | an entry larger than it is read                   | refused: too large   |
///
/// No entry is written anywhere: the archive is read into memory alone, so
/// that no path in it reaches the disk.
///
/// # Errors
///
/// The [`OpenRefusal`] that says why the file was not opened.
pub fn read(bytes: &[u8], largest_pdf: u64) -> Result<Saved, OpenRefusal> {
    if !looks_like(bytes) {
        return Err(OpenRefusal::NotADraft);
    }
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|_| OpenRefusal::NotADraft)?;
    if archive.len() > MOST_ENTRIES {
        return Err(OpenRefusal::Damaged);
    }
    let manifest: Manifest =
        serde_json::from_slice(&entry(&mut archive, MANIFEST_ENTRY, LARGEST_DRAFT_BYTES)?)
            .map_err(|_| OpenRefusal::Damaged)?;
    if manifest.format > LATEST_FORMAT {
        return Err(OpenRefusal::Newer {
            format: manifest.format,
        });
    }
    let of_invoice = manifest.format >= INVOICE_FORMAT;
    let draft: SavedDraft =
        serde_json::from_slice(&entry(&mut archive, DRAFT_ENTRY, LARGEST_DRAFT_BYTES)?)
            .map_err(|_| OpenRefusal::Damaged)?;
    let source = source_entries(&mut archive, &draft, of_invoice, largest_pdf)?;
    let (tax_law, tax_law_unread) = chosen_tax_law(&draft.tax_law);
    let saved = Saved {
        file_name: draft.file_name,
        source,
        draft: Draft {
            entries: draft
                .entries
                .into_iter()
                .map(SavedEntry::into_entry)
                .collect(),
        },
        read: into_reads(draft.read),
        added: draft.added.into_iter().map(SavedSlot::into_slot).collect(),
        profile: draft.profile.into(),
        tax_law,
        tax_law_unread,
        law_kept: kept_law(draft.law_kept),
        history: History::default(),
        history_dropped: None,
    };
    if !is_sound(&saved.draft, &saved.read, &saved.added, saved.source.kind()) {
        return Err(OpenRefusal::Damaged);
    }
    let mut saved = saved;
    match history_entry(&mut archive, saved.source.kind()) {
        Ok(None) => {}
        Ok(Some(history)) => saved.history = history,
        Err(dropped) => saved.history_dropped = Some(dropped),
    }
    Ok(saved)
}

/// An archive read from memory.
type Archive<'a> = ZipArchive<Cursor<&'a [u8]>>;

/// An entry of the archive, at most `largest` bytes.
fn entry(archive: &mut Archive<'_>, name: &str, largest: u64) -> Result<Vec<u8>, OpenRefusal> {
    let file = archive.by_name(name).map_err(|_| OpenRefusal::Damaged)?;
    let too_large = OpenRefusal::TooLarge {
        limit_bytes: largest,
    };
    if file.size() > largest {
        return Err(too_large);
    }
    let mut read = Vec::new();
    file.take(largest + 1)
        .read_to_end(&mut read)
        .map_err(|_| OpenRefusal::Damaged)?;
    if read.len() as u64 > largest {
        return Err(too_large);
    }
    Ok(read)
}

/// The same, refused where it is not the one the draft names by its sum.
fn summed(
    archive: &mut Archive<'_>,
    name: &str,
    largest: u64,
    sum: &str,
) -> Result<Vec<u8>, OpenRefusal> {
    entry(archive, name, largest).and_then(|bytes| {
        if sha256_hex(&bytes) == sum {
            Ok(bytes)
        } else {
            Err(OpenRefusal::Damaged)
        }
    })
}

/// What the draft was made from, as the draft names it and the version of the
/// format has it: the rows of the table of [`read`] about the two.
fn source_entries(
    archive: &mut Archive<'_>,
    draft: &SavedDraft,
    of_invoice: bool,
    largest_pdf: u64,
) -> Result<Source, OpenRefusal> {
    let pdf = draft
        .pdf_sha256
        .as_deref()
        .map(|sum| summed(archive, SOURCE_ENTRY, largest_pdf, sum))
        .transpose()?
        .map(Arc::new);
    match (of_invoice, &draft.invoice, pdf) {
        (false, None, Some(pdf)) => Ok(Source::Pages(pdf)),
        (true, Some(invoice), pdf) => {
            let xml = summed(
                archive,
                INVOICE_ENTRY,
                MAX_DOCUMENT_BYTES,
                &invoice.xml_sha256,
            )?;
            let marked = is_marked(&xml);
            let text = text_of(xml).map_err(|_| OpenRefusal::Damaged)?;
            let untaken = entry(archive, UNTAKEN_ENTRY, LARGEST_DRAFT_BYTES)?;
            let untaken: Vec<SavedUntaken> =
                serde_json::from_slice(&untaken).map_err(|_| OpenRefusal::Damaged)?;
            Ok(Source::Invoice(Arc::new(InvoiceSource::new(
                text.into(),
                marked,
                pdf,
                invoice.specification.clone(),
                untaken
                    .into_iter()
                    .map(|untaken| Untaken {
                        term: untaken.term,
                        place: untaken.place,
                        text: untaken.text,
                    })
                    .collect(),
            ))))
        }
        (false, Some(_), _) | (false, None, None) | (true, None, _) => Err(OpenRefusal::Damaged),
    }
}

/// The history the archive keeps, if it keeps one; why it is left out
/// where it cannot be taken: the draft opens all the same.
fn history_entry(
    archive: &mut Archive<'_>,
    source: DraftSource,
) -> Result<Option<History>, HistoryDropped> {
    // Only an archive without the entry has no history: one whose entry
    // cannot be read is damaged, and noted so.
    let file = match archive.by_name(HISTORY_ENTRY) {
        Ok(file) => file,
        Err(ZipError::FileNotFound) => return Ok(None),
        Err(_) => return Err(HistoryDropped::Damaged),
    };
    if file.size() > LARGEST_DRAFT_BYTES {
        return Err(HistoryDropped::TooLarge);
    }
    let mut read = Vec::new();
    file.take(LARGEST_DRAFT_BYTES + 1)
        .read_to_end(&mut read)
        .map_err(|_| HistoryDropped::Damaged)?;
    if read.len() as u64 > LARGEST_DRAFT_BYTES {
        return Err(HistoryDropped::TooLarge);
    }
    saved_history::read(&read, source).map(Some)
}

/// What is read where this program knows its form, else nothing: for what a
/// file can do without, so that it never costs the rest.
pub(super) fn known<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    from: D,
) -> Result<Option<T>, D::Error> {
    serde_json::Value::deserialize(from).map(|value| serde_json::from_value(value).ok())
}

/// Where an e-invoice states a value, as a file names it. It only leads there,
/// so that one of another form costs neither the draft nor its history. What no
/// JSON value can hold makes the whole entry unreadable, here as anywhere in it.
///
/// | Named                                   | Of a value of | Kept          |
/// |-----------------------------------------|---------------|---------------|
/// | a place, however long                   | the e-invoice | as written    |
/// | one the e-invoice does not have, or any | the e-invoice | as written:   |
/// | other text                              |               | looked up, it |
/// |                                         |               | leads to what |
/// |                                         |               | is around it, |
/// |                                         |               | or nowhere    |
/// | nothing, `null`, an empty text          | the e-invoice | none          |
/// | a number, a list, an object (`known`)   | the e-invoice | none          |
/// | anything                                | the user, or  | none          |
/// |                                         | a page        |               |
/// | a number too large for one (`1e999`),   | any           | the entry is  |
/// | half a character (`"\ud800"`)          |               | damaged       |
fn stated_place(named: Option<String>, origin: Origin) -> Option<Arc<str>> {
    named
        .filter(|place| origin == Origin::Invoice && !place.is_empty())
        .map(Arc::from)
}

/// The country whose law was found last, as a file names it: only the code
/// of a country is kept, anything else is dropped.
pub(super) fn kept_law(named: Option<String>) -> Option<String> {
    named.filter(|code| country_code(code).is_some())
}

/// What stood at each place before the user first changed it, as a draft
/// file writes it.
pub(super) fn reads_of(read: &BTreeMap<Slot, Vec<Entry>>) -> Vec<SavedRead> {
    read.iter()
        .map(|(place, entries)| SavedRead {
            place: SavedSlot::of(place),
            entries: entries.iter().map(SavedEntry::of).collect(),
        })
        .collect()
}

/// What stood at each place before the user first changed it, as a draft
/// file wrote it.
pub(super) fn into_reads(read: Vec<SavedRead>) -> BTreeMap<Slot, Vec<Entry>> {
    read.into_iter()
        .map(|saved| {
            (
                saved.place.into_slot(),
                saved
                    .entries
                    .into_iter()
                    .map(SavedEntry::into_entry)
                    .collect(),
            )
        })
        .collect()
}

/// Whether every value and every place of a draft read from a file stands
/// where the standard lets it, in occurrences that can be counted
/// ([`can_be_counted`]), and whether none of a draft read from pages is said to
/// come from an e-invoice: the file comes from outside, and nothing the reader
/// of the program would not have made is taken in.
pub(super) fn is_sound(
    draft: &Draft,
    read: &BTreeMap<Slot, Vec<Entry>>,
    added: &BTreeSet<Slot>,
    source: DraftSource,
) -> bool {
    let of_source =
        |entry: &Entry| source == DraftSource::Invoice || entry.origin != Origin::Invoice;
    let placed = |term: u16, within: &[Occurrence]| stands_at(term, within).is_ok();
    let entry_placed = |entry: &Entry| placed(entry.term, &entry.within);
    draft.entries.iter().all(entry_placed)
        && added.iter().all(|slot| placed(slot.term, &slot.within))
        && read.iter().all(|(slot, entries)| {
            placed(slot.term, &slot.within)
                && entries
                    .iter()
                    .all(|entry| entry.term == slot.term && entry.within == slot.within)
        })
        && draft
            .entries
            .iter()
            .chain(read.values().flatten())
            .all(of_source)
        && can_be_counted(places_named(draft, read, added))
}

/// The occurrences every value and every place of a draft names.
fn places_named<'a>(
    draft: &'a Draft,
    read: &'a BTreeMap<Slot, Vec<Entry>>,
    added: &'a BTreeSet<Slot>,
) -> impl Iterator<Item = &'a [Occurrence]> {
    (draft.entries.iter().map(|entry| &entry.within))
        .chain(added.iter().map(|slot| &slot.within))
        .chain(read.keys().map(|slot| &slot.within))
        .map(Vec::as_slice)
}

impl SavedOrigin {
    const fn of(origin: Origin) -> Self {
        match origin {
            Origin::Rule => Self::Rule,
            Origin::Derived => Self::Derived,
            Origin::Model => Self::Model,
            Origin::User => Self::User,
            Origin::Invoice => Self::Invoice,
        }
    }

    const fn into_origin(self) -> Origin {
        match self {
            Self::Rule => Origin::Rule,
            Self::Derived => Origin::Derived,
            Self::Model => Origin::Model,
            Self::User => Origin::User,
            Self::Invoice => Origin::Invoice,
        }
    }
}

pub(super) fn occurrences_of(within: &[Occurrence]) -> Vec<SavedOccurrence> {
    within
        .iter()
        .map(|occurrence| SavedOccurrence {
            group: occurrence.group,
            index: occurrence.index,
        })
        .collect()
}

pub(super) fn into_occurrences(within: Vec<SavedOccurrence>) -> Vec<Occurrence> {
    within
        .into_iter()
        .map(|occurrence| Occurrence {
            group: occurrence.group,
            index: occurrence.index,
        })
        .collect()
}

impl SavedEntry {
    pub(super) fn of(entry: &Entry) -> Self {
        Self {
            term: entry.term,
            within: occurrences_of(&entry.within),
            text: entry.text.clone(),
            scheme: entry.scheme.as_ref().map(SavedScheme::of),
            origin: SavedOrigin::of(entry.origin),
            location: entry.location.map(|location| SavedLocation {
                page: location.page,
                left: location.left,
                top: location.top,
                right: location.right,
                bottom: location.bottom,
            }),
            stated_at: entry.stated_at.as_deref().map(str::to_owned),
        }
    }

    pub(super) fn into_entry(self) -> Entry {
        let origin = self.origin.into_origin();
        Entry {
            term: self.term,
            within: into_occurrences(self.within),
            text: self.text,
            scheme: self.scheme.map(SavedScheme::into_scheme),
            origin,
            location: self.location.map(|location| Location {
                page: location.page,
                left: location.left,
                top: location.top,
                right: location.right,
                bottom: location.bottom,
            }),
            stated_at: stated_place(self.stated_at, origin),
        }
    }
}

impl SavedScheme {
    pub(super) fn of(scheme: &Scheme) -> Self {
        Self {
            identifier: scheme.identifier.clone(),
            version: scheme.version.clone(),
        }
    }

    pub(super) fn into_scheme(self) -> Scheme {
        Scheme {
            identifier: self.identifier,
            version: self.version,
        }
    }
}

impl SavedSlot {
    pub(super) fn of(slot: &Slot) -> Self {
        Self {
            term: slot.term,
            within: occurrences_of(&slot.within),
        }
    }

    pub(super) fn into_slot(self) -> Slot {
        Slot {
            term: self.term,
            within: into_occurrences(self.within),
        }
    }
}

/// A draft file with each entry as `changed` makes it, by its name and content.
#[cfg(test)]
pub(super) fn with_entries(
    file: &[u8],
    changed: impl Fn(&str, Vec<u8>) -> Vec<u8>,
) -> std::io::Result<Vec<u8>> {
    let mut archive = ZipArchive::new(Cursor::new(file))?;
    let mut written = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name()?.into_owned();
        written.start_file(
            name.as_str(),
            SimpleFileOptions::default().compression_method(entry.compression()),
        )?;
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes)?;
        written.write_all(&changed(&name, bytes))?;
    }
    Ok(written.finish()?.into_inner())
}

/// A draft file with its draft drawn out by spaces to more than `bytes`.
#[cfg(test)]
pub(super) fn with_draft_padded(file: &[u8], bytes: u64) -> std::io::Result<Vec<u8>> {
    let least = usize::try_from(bytes).map_err(std::io::Error::other)? + 1;
    with_entries(file, |name, mut content| {
        if name == DRAFT_ENTRY {
            content.resize(content.len().max(least), b' ');
        }
        content
    })
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    use doc2einvoice_model::{Draft, Entry, Location, Occurrence, Origin, Scheme, bg, bt};
    use doc2einvoice_syntax::Untaken;
    use doc2einvoice_validation::Profile;

    use super::{
        INVOICE_FORMAT, InvoiceSource, LARGEST_DRAFT_BYTES, LARGEST_NEW_DRAFT_BYTES, LATEST_FORMAT,
        OpenRefusal, PAGES_FORMAT, Saved, Slot, Source, TaxLawChoice, automatic, can_be_saved,
        chosen_tax_law, looks_like, read, saved_tax_law, write, write_as,
    };
    use crate::drafting::demands::demanded_places_beside;
    use crate::drafting::numbering::OCCURRENCES_LIMIT;

    /// The largest PDF these tests read.
    const LARGEST_PDF: u64 = 1024 * 1024;

    /// The names of the frozen draft files, each read by the version of the
    /// program that wrote it and every later one: a draft read from pages, and
    /// one made from an e-invoice before and after it was kept where that states
    /// a value.
    const FROZEN_PAGES: &str = "format-1";
    const FROZEN_INVOICE: &str = "format-2";
    const FROZEN_PLACES: &str = "format-2-places";

    /// The path of a frozen draft file, by its name.
    fn frozen(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("drafts")
            .join(format!("{name}.d2e"))
    }

    /// The draft every test keeps: a value read with its place on a page, a
    /// value the user typed over one read, an address with its scheme, a
    /// place added, under XRechnung.
    fn sample() -> Saved {
        let line = vec![Occurrence {
            group: bg::LINE,
            index: 0,
        }];
        let read_number = Entry {
            term: bt::INVOICE_NUMBER,
            within: Vec::new(),
            text: "RE-1".to_owned(),
            scheme: None,
            origin: Origin::Rule,
            location: Some(Location {
                page: 0,
                left: 10.5,
                top: 20.0,
                right: 80.25,
                bottom: 30.0,
            }),
            stated_at: None,
        };
        let typed = Entry {
            text: "RE-2".to_owned(),
            origin: Origin::User,
            location: None,
            ..read_number.clone()
        };
        let address = Entry {
            term: bt::BUYER_ELECTRONIC_ADDRESS,
            within: Vec::new(),
            text: "bills@example.org".to_owned(),
            scheme: Some(Scheme {
                identifier: "EM".to_owned(),
                version: None,
            }),
            origin: Origin::User,
            location: None,
            stated_at: None,
        };
        Saved {
            file_name: "invoice.pdf".to_owned(),
            source: Source::Pages(Arc::new(b"%PDF-1.7 a page".to_vec())),
            draft: Draft {
                entries: vec![typed, address],
            },
            read: [(
                Slot {
                    term: bt::INVOICE_NUMBER,
                    within: Vec::new(),
                },
                vec![read_number],
            )]
            .into(),
            added: [Slot {
                term: bt::ITEM_NAME,
                within: line,
            }]
            .into(),
            profile: Profile::XRechnung,
            tax_law: TaxLawChoice::Automatic,
            tax_law_unread: None,
            law_kept: None,
            history: super::History::default(),
            history_dropped: None,
        }
    }

    /// The sample made from an e-invoice, embedded in a PDF or not: one value
    /// stands as it was stated, one was changed by the user.
    fn sample_of_invoice(embedded: bool) -> Saved {
        let mut saved = sample();
        saved.source = Source::Invoice(Arc::new(InvoiceSource::new(
            "<Invoice>an e-invoice</Invoice>".into(),
            true,
            embedded.then(|| Arc::new(b"%PDF-1.7 a page".to_vec())),
            Some("urn:cen.eu:en16931:2017".to_owned()),
            vec![
                Untaken {
                    term: Some(bt::ATTACHED_DOCUMENT),
                    place: "/Invoice[1]/Attachment[1]".to_owned(),
                    text: "plan.pdf".to_owned(),
                },
                Untaken {
                    term: None,
                    place: "/Invoice[1]/@x".to_owned(),
                    text: "ä".to_owned(),
                },
            ],
        )));
        for entry in saved.read.values_mut().flatten() {
            entry.origin = Origin::Invoice;
            entry.location = None;
        }
        saved.draft.entries.push(Entry::new(
            bt::BUSINESS_PROCESS_TYPE,
            "process",
            Origin::Invoice,
        ));
        saved
    }

    /// The same with where the e-invoice states each of its values.
    fn sample_with_places(embedded: bool) -> Saved {
        let mut saved = sample_of_invoice(embedded);
        let values = saved.draft.entries.iter_mut();
        for entry in values.chain(saved.read.values_mut().flatten()) {
            if entry.origin == Origin::Invoice {
                entry.stated_at = Some(format!("/Invoice[1]/Value[{}]", entry.term).into());
            }
        }
        saved
    }

    /// The country found last is written and read back; a value that is no
    /// code of a country is dropped.
    #[test]
    fn the_country_found_last_is_saved_with_the_draft() -> std::io::Result<()> {
        let kept = |country: &str| -> std::io::Result<Option<String>> {
            let saved = Saved {
                law_kept: Some(country.to_owned()),
                ..sample()
            };
            let read = read(&write(&saved)?, LARGEST_PDF)
                .map_err(|refused| std::io::Error::other(format!("{refused:?}")))?;
            Ok(read.law_kept)
        };
        assert_eq!(kept("DE")?.as_deref(), Some("DE"));
        assert_eq!(kept("Deutschland")?, None);
        Ok(())
    }

    #[test]
    fn a_draft_written_is_read_as_it_was() -> std::io::Result<()> {
        let saved = sample();
        let bytes = write(&saved)?;
        assert!(looks_like(&bytes));
        assert_eq!(read(&bytes, LARGEST_PDF), Ok(saved));
        Ok(())
    }

    /// The line breaks of a text are part of it, also one at its end, as the
    /// line of a discount in the payment terms has it, and as another system
    /// writes them.
    #[test]
    fn the_line_breaks_of_a_text_are_read_as_they_were_written() -> std::io::Result<()> {
        let mut saved = sample();
        for (term, text) in [
            (
                bt::PAYMENT_TERMS,
                "30 days\n#SKONTO#TAGE=14#PROZENT=2.00#\n",
            ),
            (bt::BUYER_NAME, "Mr\r\nMax"),
        ] {
            saved
                .draft
                .entries
                .push(Entry::new(term, text, Origin::User));
        }
        assert_eq!(read(&write(&saved)?, LARGEST_PDF), Ok(saved));
        Ok(())
    }

    #[test]
    fn the_tax_law_chosen_is_read_as_it_was_written() -> std::io::Result<()> {
        for tax_law in [TaxLawChoice::Country("DE"), TaxLawChoice::Unchecked] {
            let saved = Saved {
                tax_law,
                ..sample()
            };
            assert_eq!(read(&write(&saved)?, LARGEST_PDF), Ok(saved));
        }
        // A choice a later version wrote is kept while the draft is checked
        // automatically.
        let later = Saved {
            tax_law: TaxLawChoice::Automatic,
            tax_law_unread: Some("at".to_owned()),
            law_kept: None,
            ..sample()
        };
        assert_eq!(read(&write(&later)?, LARGEST_PDF), Ok(later));
        Ok(())
    }

    #[test]
    fn a_tax_law_named_is_chosen_as_its_table_says() {
        assert_eq!(chosen_tax_law("automatic"), (TaxLawChoice::Automatic, None));
        assert_eq!(chosen_tax_law("unchecked"), (TaxLawChoice::Unchecked, None));
        assert_eq!(chosen_tax_law("DE"), (TaxLawChoice::Country("DE"), None));
        assert_eq!(
            chosen_tax_law("AT"),
            (TaxLawChoice::Automatic, Some("AT".to_owned()))
        );
        assert_eq!(
            chosen_tax_law("at"),
            (TaxLawChoice::Automatic, Some("at".to_owned()))
        );
        for named in ["XX", "Automatic", ""] {
            assert_eq!(
                chosen_tax_law(named),
                (TaxLawChoice::Automatic, None),
                "{named}"
            );
        }
        assert_eq!(saved_tax_law(TaxLawChoice::Automatic, None), "automatic");
        assert_eq!(saved_tax_law(TaxLawChoice::Automatic, Some("AT")), "AT");
        assert_eq!(saved_tax_law(TaxLawChoice::Country("DE"), Some("AT")), "DE");
        assert_eq!(
            saved_tax_law(TaxLawChoice::Unchecked, Some("AT")),
            "unchecked"
        );
        assert_eq!(automatic(), "automatic");
    }

    #[test]
    fn the_same_draft_is_written_the_same_each_time() -> std::io::Result<()> {
        assert_eq!(write(&sample())?, write(&sample())?);
        Ok(())
    }

    /// What each frozen file holds.
    fn frozen_samples() -> [(&'static str, Saved); 3] {
        [
            (FROZEN_PAGES, sample()),
            (FROZEN_INVOICE, sample_of_invoice(true)),
            (FROZEN_PLACES, sample_with_places(true)),
        ]
    }

    /// Writes a frozen file that is not there yet, where asked to: once, when a
    /// version is made or added to, never in a run of the tests.
    #[test]
    fn a_new_frozen_file_is_written_where_asked() -> std::io::Result<()> {
        if std::env::var_os("D2E_WRITE_FROZEN").is_some() {
            for (name, saved) in frozen_samples() {
                let path = frozen(name);
                if !path.exists() {
                    std::fs::create_dir_all(path.parent().unwrap_or(Path::new(".")))?;
                    std::fs::write(path, write(&saved)?)?;
                }
            }
        }
        Ok(())
    }

    #[test]
    fn every_frozen_file_is_read_as_it_was_written() -> std::io::Result<()> {
        for (name, saved) in frozen_samples() {
            let bytes = std::fs::read(frozen(name))?;
            assert_eq!(read(&bytes, LARGEST_PDF), Ok(saved), "{name}");
        }
        Ok(())
    }

    /// A draft read from pages is written as it always was but for the version
    /// of the program, so that every version of it opens the file.
    #[test]
    fn a_draft_read_from_pages_is_written_in_the_first_version() -> std::io::Result<()> {
        let mut now = zip::ZipArchive::new(std::io::Cursor::new(write(&sample())?))
            .map_err(std::io::Error::other)?;
        let mut then =
            zip::ZipArchive::new(std::io::Cursor::new(std::fs::read(frozen(FROZEN_PAGES))?))
                .map_err(std::io::Error::other)?;
        let entry = |archive: &mut zip::ZipArchive<std::io::Cursor<Vec<u8>>>, name: &str| {
            let mut read = Vec::new();
            let mut file = archive.by_name(name).map_err(std::io::Error::other)?;
            std::io::Read::read_to_end(&mut file, &mut read).map(|_| read)
        };
        assert_eq!(now.len(), then.len());
        let draft = |bytes| String::from_utf8(bytes).map_err(std::io::Error::other);
        // The choice of a tax law came with the same version, after the frozen
        // file was written.
        assert_eq!(
            draft(entry(&mut now, "draft.json")?)?.replace("  \"taxLaw\": \"automatic\",\n", ""),
            draft(entry(&mut then, "draft.json")?)?
        );
        for name in ["mimetype", "source.pdf"] {
            assert!(entry(&mut now, name)? == entry(&mut then, name)?, "{name}");
        }
        let manifest =
            String::from_utf8(entry(&mut now, "manifest.json")?).map_err(std::io::Error::other)?;
        assert!(manifest.contains("\"format\": 1"), "{manifest}");
        Ok(())
    }

    #[test]
    fn a_draft_made_from_an_e_invoice_is_read_as_it_was_written() -> std::io::Result<()> {
        for embedded in [true, false] {
            for saved in [sample_of_invoice(embedded), sample_with_places(embedded)] {
                assert_eq!(read(&write(&saved)?, LARGEST_PDF), Ok(saved));
            }
        }
        Ok(())
    }

    // The table of stated_place.
    #[test]
    fn a_place_that_cannot_be_costs_nothing_but_itself() -> std::io::Result<()> {
        let saved = sample_with_places(false);
        let stated = format!("/Invoice[1]/Value[{}]", bt::BUSINESS_PROCESS_TYPE);
        let long = format!("/{}", "a[1]/".repeat(10_000));
        let text = |place: &str| format!("\"{place}\"");
        for (named, kept) in [
            (text(&long), Some(long.as_str())),
            (text("/Invoice[1]/None[7]"), Some("/Invoice[1]/None[7]")),
            (text("/Other[1]/ID[1]"), Some("/Other[1]/ID[1]")),
            (text("ID"), Some("ID")),
            (text(""), None),
            ("null".to_owned(), None),
            ("7".to_owned(), None),
            ("[\"/Invoice[1]\"]".to_owned(), None),
            ("{\"place\":1}".to_owned(), None),
        ] {
            let changed =
                super::with_entries(&write(&saved)?, |_, bytes| match str::from_utf8(&bytes) {
                    Ok(content) => content.replace(&text(&stated), &named).into_bytes(),
                    Err(_) => bytes,
                })?;
            let mut expected = saved.clone();
            for entry in &mut expected.draft.entries {
                if entry.term == bt::BUSINESS_PROCESS_TYPE {
                    entry.stated_at = kept.map(Arc::from);
                }
            }
            assert!(read(&changed, LARGEST_PDF) == Ok(expected), "{named:.40}");
        }

        // What no JSON value can hold.
        for broken in ["1e999", "\"\\ud800\""] {
            let changed =
                super::with_entries(&write(&saved)?, |_, bytes| match str::from_utf8(&bytes) {
                    Ok(content) => content.replace(&text(&stated), broken).into_bytes(),
                    Err(_) => bytes,
                })?;
            assert_eq!(
                read(&changed, LARGEST_PDF),
                Err(OpenRefusal::Damaged),
                "{broken}"
            );
        }

        // Of a page, and of the user.
        let mut other = sample();
        let values = other.draft.entries.iter_mut();
        for entry in values.chain(other.read.values_mut().flatten()) {
            entry.stated_at = Some("/Invoice[1]".into());
        }
        assert_eq!(read(&write(&other)?, LARGEST_PDF), Ok(sample()));
        Ok(())
    }

    // The rows of the table of read that tell the versions apart.
    #[test]
    fn a_file_that_is_not_as_its_version_says_is_refused_as_damaged() -> std::io::Result<()> {
        let of_pages = write_as(&sample(), INVOICE_FORMAT)?.bytes;
        let of_invoice = write_as(&sample_of_invoice(true), PAGES_FORMAT)?.bytes;
        let mut stated = sample();
        stated.draft.entries[0].origin = Origin::Invoice;
        let mut set_aside = sample();
        for entry in set_aside.read.values_mut().flatten() {
            entry.origin = Origin::Invoice;
        }
        for (bytes, what) in [
            (of_pages, "version 2 of pages"),
            (of_invoice, "version 1 of an e-invoice"),
            (write(&stated)?, "a value of an e-invoice in version 1"),
            (write(&set_aside)?, "the same, set aside"),
        ] {
            assert_eq!(
                read(&bytes, LARGEST_PDF),
                Err(OpenRefusal::Damaged),
                "{what}"
            );
        }
        Ok(())
    }

    #[test]
    fn an_e_invoice_that_is_not_the_one_named_is_refused_as_damaged() -> std::io::Result<()> {
        let mut changed = write(&sample_of_invoice(false))?;
        let at = changed
            .windows(b"an e-invoice".len())
            .position(|window| window == b"an e-invoice")
            .unwrap_or_default();
        changed[at] = b'A';
        assert_eq!(read(&changed, LARGEST_PDF), Err(OpenRefusal::Damaged));
        Ok(())
    }

    /// Only what is in UTF-8 is read of an e-invoice, so none is written in
    /// another encoding. The other row shows that the sum is changed right.
    #[test]
    fn an_e_invoice_in_another_encoding_is_refused_as_damaged() -> std::io::Result<()> {
        let sum = doc2einvoice_validation::sha256_hex;
        let saved = sample_of_invoice(false);
        let named = saved.source.invoice().map(|source| sum(&source.xml()));
        let named = named.unwrap_or_default();
        let written = write(&saved)?;
        for (xml, opened) in [
            (&b"<Invoice>other</Invoice>"[..], true),
            (&b"<Invoice>\xE4</Invoice>"[..], false),
        ] {
            let changed = super::with_entries(&written, |name, bytes| {
                if name == super::INVOICE_ENTRY {
                    return xml.to_vec();
                }
                match str::from_utf8(&bytes) {
                    Ok(text) => text.replace(&named, &sum(xml)).into_bytes(),
                    Err(_) => bytes,
                }
            })?;
            let again = read(&changed, LARGEST_PDF);
            assert_eq!(again.is_ok(), opened);
            assert_eq!(again.err(), (!opened).then_some(OpenRefusal::Damaged));
        }
        Ok(())
    }

    /// A draft just made from an e-invoice leaves room for changes, or is told to
    /// be too large before any work goes into it; none is written that could not
    /// be opened again.
    #[test]
    fn a_draft_is_written_only_as_large_as_it_is_read() -> std::io::Result<()> {
        let of_size = |bytes: u64| -> std::io::Result<Saved> {
            let mut saved = sample_of_invoice(false);
            let text = "a".repeat(usize::try_from(bytes).map_err(std::io::Error::other)?);
            saved.draft.entries.push(
                Entry::new(bt::INVOICE_NOTE, text, Origin::Invoice).in_occurrences(vec![
                    Occurrence {
                        group: bg::NOTE,
                        index: 0,
                    },
                ]),
            );
            Ok(saved)
        };
        let large = of_size(LARGEST_NEW_DRAFT_BYTES - 10_000)?;
        assert!(can_be_saved(&large));
        assert!(
            read(&write(&large)?, LARGEST_PDF) == Ok(large),
            "read otherwise"
        );
        assert!(!can_be_saved(&of_size(LARGEST_NEW_DRAFT_BYTES)?));
        // Groups counted beyond what a file is read with.
        let mut far_behind = sample_of_invoice(false);
        far_behind.draft.entries.push(
            Entry::new(bt::INVOICE_NOTE, "x", Origin::Invoice).in_occurrences(vec![Occurrence {
                group: bg::NOTE,
                index: OCCURRENCES_LIMIT,
            }]),
        );
        assert!(!can_be_saved(&far_behind));
        // What the user adds to it may take the rest.
        assert!(write(&of_size(LARGEST_NEW_DRAFT_BYTES)?).is_ok());
        let refused = write(&of_size(LARGEST_DRAFT_BYTES)?).err();
        assert_eq!(
            refused.map(|error| error.kind()),
            Some(std::io::ErrorKind::FileTooLarge)
        );
        Ok(())
    }

    #[test]
    fn a_file_that_is_no_draft_is_refused_as_such() {
        assert_eq!(read(b"%PDF-1.7", LARGEST_PDF), Err(OpenRefusal::NotADraft));
        assert_eq!(read(b"", LARGEST_PDF), Err(OpenRefusal::NotADraft));
        assert!(!looks_like(b"PK\x03\x04 another archive"));
    }

    #[test]
    fn a_file_of_a_later_format_is_refused_as_newer() -> std::io::Result<()> {
        let later = write_as(&sample(), LATEST_FORMAT + 1)?.bytes;
        assert_eq!(
            read(&later, LARGEST_PDF),
            Err(OpenRefusal::Newer {
                format: LATEST_FORMAT + 1
            })
        );
        Ok(())
    }

    #[test]
    fn a_pdf_that_is_not_the_one_named_is_refused_as_damaged() -> std::io::Result<()> {
        let bytes = write(&sample())?;
        let at = bytes
            .windows(b"a page".len())
            .rposition(|window| window == b"a page")
            .unwrap_or_default();
        let mut changed = bytes;
        changed[at] = b'A';
        assert_eq!(read(&changed, LARGEST_PDF), Err(OpenRefusal::Damaged));
        Ok(())
    }

    #[test]
    fn a_draft_with_a_value_that_cannot_stand_where_it_says_is_refused_as_damaged()
    -> std::io::Result<()> {
        let unknown = Entry {
            term: 4,
            ..sample().draft.entries[0].clone()
        };
        let misplaced = Entry {
            within: vec![Occurrence {
                group: bg::LINE,
                index: 0,
            }],
            ..sample().draft.entries[0].clone()
        };
        for wrong in [unknown, misplaced] {
            let mut saved = sample();
            saved.draft.entries.push(wrong);
            assert_eq!(
                read(&write(&saved)?, LARGEST_PDF),
                Err(OpenRefusal::Damaged)
            );
        }
        let mut elsewhere = sample();
        elsewhere.read.insert(
            Slot {
                term: bt::BUYER_ELECTRONIC_ADDRESS,
                within: Vec::new(),
            },
            sample().draft.entries.clone(),
        );
        assert_eq!(
            read(&write(&elsewhere)?, LARGEST_PDF),
            Err(OpenRefusal::Damaged)
        );
        let mut added = sample();
        added.added.insert(Slot {
            term: bt::ITEM_NAME,
            within: Vec::new(),
        });
        assert_eq!(
            read(&write(&added)?, LARGEST_PDF),
            Err(OpenRefusal::Damaged)
        );
        Ok(())
    }

    /// An occurrence named so far behind that no memory would hold the count.
    #[test]
    fn a_draft_with_occurrences_that_cannot_be_counted_is_refused_as_damaged() -> std::io::Result<()>
    {
        for index in [20_000_000, usize::MAX] {
            let far = Slot {
                term: bt::ITEM_NAME,
                within: vec![Occurrence {
                    group: bg::LINE,
                    index,
                }],
            };
            let mut added = sample();
            added.added.insert(far.clone());
            let mut aside = sample();
            aside.read.insert(far, Vec::new());
            for saved in [added, aside] {
                assert!(write(&saved).is_err());
                assert_eq!(
                    read(&write_as(&saved, PAGES_FORMAT)?.bytes, LARGEST_PDF),
                    Err(OpenRefusal::Damaged)
                );
            }
        }
        Ok(())
    }

    /// A draft saved with a group added and still empty: opened again, the
    /// group stands as it did, and the draft becomes no invoice before it is
    /// filled or deleted.
    #[test]
    fn a_group_added_stands_in_a_draft_opened_again() -> std::io::Result<()> {
        let quantity = Slot {
            term: bt::INVOICED_QUANTITY,
            within: vec![Occurrence {
                group: bg::LINE,
                index: 1,
            }],
        };
        let mut saved = sample();
        saved.added.insert(quantity.clone());
        let Ok(opened) = read(&write(&saved)?, LARGEST_PDF) else {
            unreachable!("the draft is whole")
        };
        assert!(opened.added.contains(&quantity));
        let lacking = demanded_places_beside(
            &opened.draft.entries,
            &opened.added.iter().collect::<Vec<_>>(),
            opened.profile,
        );
        let name = Slot {
            term: bt::ITEM_NAME,
            ..quantity.clone()
        };
        assert!(lacking.contains(&quantity) && lacking.contains(&name));
        Ok(())
    }

    /// A draft of more groups than are counted is never written.
    #[test]
    fn a_draft_is_written_only_with_as_many_groups_as_are_counted() -> std::io::Result<()> {
        let of_lines = |lines: usize| {
            let mut saved = sample_of_invoice(false);
            saved.draft.entries.push(
                Entry::new(bt::ITEM_NAME, "x", Origin::Invoice).in_occurrences(vec![Occurrence {
                    group: bg::LINE,
                    index: lines - 1,
                }]),
            );
            saved
        };
        let many = of_lines(OCCURRENCES_LIMIT - 1);
        assert_eq!(read(&write(&many)?, LARGEST_PDF), Ok(many));
        let refused = write(&of_lines(OCCURRENCES_LIMIT + 1)).err();
        assert_eq!(
            refused.map(|error| error.kind()),
            Some(std::io::ErrorKind::FileTooLarge)
        );
        Ok(())
    }

    #[test]
    fn a_pdf_larger_than_is_read_is_refused() -> std::io::Result<()> {
        let bytes = write(&sample())?;
        assert_eq!(
            read(&bytes, 4),
            Err(OpenRefusal::TooLarge { limit_bytes: 4 })
        );
        Ok(())
    }

    /// The sample draft with a step made of it: a value set.
    fn with_a_step() -> Saved {
        let mut saved = sample();
        let mut held = crate::drafting::session::Held::read_from(
            saved.file_name.clone(),
            Arc::new(b"%PDF-1.7 a page".to_vec()),
            Vec::new(),
            saved.draft.clone(),
        );
        let input = crate::drafting::history::Input::Change {
            place: crate::drafting::edit::NamedPlace::from(Slot {
                term: bt::BUYER_REFERENCE,
                within: Vec::new(),
            }),
            change: crate::drafting::edit::Change::Set {
                text: "Reference".to_owned(),
                scheme: None,
            },
        };
        assert_eq!(crate::drafting::history::record(&mut held, input), Ok(()));
        saved.draft = held.draft.clone();
        saved.history = held.history;
        saved
    }

    // The table of the module: the history, where the draft has one.
    #[test]
    fn a_history_is_written_with_the_draft_and_read_back() -> std::io::Result<()> {
        let saved = with_a_step();
        let Ok(again) = read(&write(&saved)?, LARGEST_PDF) else {
            unreachable!("the draft file is read");
        };
        assert_eq!(again.history_dropped, None);
        assert_eq!(again.history.steps().len(), 1);
        assert_eq!(again.history.steps(), saved.history.steps());
        // A draft without a step writes no history, and reads none.
        let Ok(plain) = read(&write(&sample())?, LARGEST_PDF) else {
            unreachable!("the draft file is read");
        };
        assert!(plain.history.kept().is_none());
        assert_eq!(plain.history_dropped, None);
        Ok(())
    }

    // The table of the module: a history larger than an entry is read is
    // left out, the draft opens all the same.
    #[test]
    fn a_history_too_large_is_left_out_and_the_draft_opens() -> std::io::Result<()> {
        use std::io::{Cursor, Read, Write};

        let written = write(&sample())?;
        let mut archive =
            zip::ZipArchive::new(Cursor::new(written.as_slice())).map_err(std::io::Error::other)?;
        let stored = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        let mut larger = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for index in 0..archive.len() {
            let mut file = archive.by_index(index).map_err(std::io::Error::other)?;
            let name = file.name().map_err(std::io::Error::other)?.into_owned();
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes)?;
            larger
                .start_file(name, stored)
                .map_err(std::io::Error::other)?;
            larger.write_all(&bytes)?;
        }
        larger
            .start_file(super::HISTORY_ENTRY, stored)
            .map_err(std::io::Error::other)?;
        let too_large =
            usize::try_from(super::LARGEST_DRAFT_BYTES).map_err(std::io::Error::other)? + 1;
        larger.write_all(&vec![b' '; too_large])?;
        let bytes = larger.finish().map_err(std::io::Error::other)?.into_inner();
        let Ok(again) = read(&bytes, LARGEST_PDF) else {
            unreachable!("the draft opens without its history");
        };
        assert_eq!(again.history_dropped, Some(super::HistoryDropped::TooLarge));
        assert!(again.history.kept().is_none());
        assert_eq!(again.draft, sample().draft);
        Ok(())
    }
}
