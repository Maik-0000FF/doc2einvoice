// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Embedding an e-invoice in a PDF, as ZUGFeRD and Factur-X describe it: one
//! file that a person reads and a program books.
//!
//! The standard asks for a PDF/A-3. An ordinary PDF becomes one without a
//! change of its pages: what is added says what the file is, how its colours
//! are meant, and what it embeds. Where a page itself would have to be changed,
//! as for a font the file does not carry, the PDF is refused with the reason
//! ([`Obstacle`]): only the program that made it can mend that.
//!
//! The layers:
//!
//! - `load`: the objects of the file, within limits.
//! - `obstacles`, `content`: what stands in the way of a PDF/A-3.
//! - `unpack`: unpacking, within limits.
//! - `attach`: the files embedded, those that stay and the e-invoice.
//! - `metadata`, `xmp`, `profile`: what the file says of itself and its colours.
//! - `verify`: the new file read again and held against the old one.
//!
//! The new file is written anew, not as an addition to the old one: an addition
//! would leave an e-invoice that is replaced within the file. Only what is
//! verified is given back.
//!
//! What is checked are the obstacles known. That a file is a PDF/A-3 in every
//! respect is not proven by it: only a validator made for that tells.

mod attach;
mod content;
mod load;
mod metadata;
mod obstacles;
mod profile;
mod text;
mod unpack;
mod verify;
mod walk;
mod xmp;

// The files of the tests are written by the module that writes those the reader
// is tested with: what a small PDF looks like is said once.
#[cfg(test)]
#[path = "../../doc2einvoice-pdf/tests/support/mod.rs"]
mod support;

use std::panic::{AssertUnwindSafe, catch_unwind};

use chrono::NaiveDateTime;
use doc2einvoice_pdf::{Limits, PdfError};
use lopdf::{Document, Object, StringFormat, dictionary};
use sha2::{Digest, Sha256};

use metadata::Said;

pub use obstacles::{Feature, Obstacle};
pub use verify::Mismatch;

/// How many bytes a file identifier has.
const IDENTIFIER_BYTES: usize = 16;

/// The version every PDF/A-3 is based on.
const PDF_VERSION: &str = "1.7";

/// An e-invoice to embed.
#[derive(Debug, Clone, Copy)]
pub struct EInvoice<'a> {
    /// The XML, in the syntax CII: the only one the standard embeds.
    pub xml: &'a [u8],
    /// What it is written for, which decides how it is called.
    pub level: Level,
}

/// What an embedded e-invoice is written for.
///
/// | Written for  | File            | Level       | Version                      |
/// |--------------|-----------------|-------------|------------------------------|
/// | EN 16931     | `factur-x.xml`  | `EN 16931`  | `1.0`, of Factur-X itself    |
/// | XRechnung    | `xrechnung.xml` | `XRECHNUNG` | that of XRechnung, as `3.0`  |
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// EN 16931 alone.
    En16931,
    /// XRechnung, in the version given.
    XRechnung {
        /// The version in force, as `3.0`.
        version: &'static str,
    },
}

impl Level {
    /// The name the XML is embedded under.
    #[must_use]
    pub const fn file_name(self) -> &'static str {
        match self {
            Self::En16931 => "factur-x.xml",
            Self::XRechnung { .. } => "xrechnung.xml",
        }
    }

    const fn name(self) -> &'static str {
        match self {
            Self::En16931 => "EN 16931",
            Self::XRechnung { .. } => "XRECHNUNG",
        }
    }

    const fn version(self) -> &'static str {
        match self {
            Self::En16931 => "1.0",
            Self::XRechnung { version } => version,
        }
    }
}

/// A PDF with its e-invoice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hybrid {
    /// The file.
    pub bytes: Vec<u8>,
    /// In what it is not the old file with an e-invoice more.
    pub changes: Vec<Change>,
}

/// In what the new file is not the old one with an e-invoice more. None of it
/// is to be seen, on the screen or in print.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Change {
    /// The list of the characters a font holds (`CIDSet`) is left out. It is
    /// optional, and a file that has an incomplete one is no PDF/A.
    CidSetLeftOut,
    /// Links that draw nothing are said to belong to the print, as PDF/A asks of
    /// every link.
    LinksCompleted,
    /// A mark the file had is left out: what it promises is not checked here.
    MarkLeftOut(Mark),
    /// An e-invoice that was embedded is left out, by its name.
    EInvoiceReplaced(String),
}

/// A mark of a file that anyone can have read out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mark {
    /// PDF/UA.
    PdfUa,
    /// PDF/A of the level A.
    PdfALevelA,
}

/// Why no file was made.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EmbedError {
    /// The PDF cannot become a PDF/A-3 as it is, for each of these reasons.
    #[error("the PDF cannot become a PDF/A-3")]
    Unfit(Vec<Obstacle>),
    /// The PDF cannot be read, or is too large.
    #[error(transparent)]
    Pdf(#[from] PdfError),
    /// The file that was made is not as it has to be; it is not given back.
    #[error("the file made differs from the PDF: {0:?}")]
    Mismatch(Mismatch),
    /// The library that writes the file failed.
    #[error("the PDF could not be written")]
    Failed,
}

/// Embeds an e-invoice in a PDF. `now` is the time the file says it was changed
/// at, in UTC.
///
/// | The PDF                                     | Result                       |
/// |---------------------------------------------|------------------------------|
/// | fit, without an e-invoice                   | the new file                 |
/// | with an e-invoice, under any name           | the same, with the new one   |
/// |                                             | in its place                 |
/// | with other files of a kind allowed          | the same, with them          |
/// | with anything PDF/A-3 does not allow that   | unfit, every reason named    |
/// | is known here                               |                              |
/// | no PDF, damaged, too large, or with a       | cannot be read               |
/// | password                                    |                              |
/// | whose new file shows or says anything else  | a mismatch                   |
///
/// # Errors
///
/// Returns the [`EmbedError`] that says why no file was made.
pub fn embed(pdf: &[u8], invoice: EInvoice<'_>, now: NaiveDateTime) -> Result<Hybrid, EmbedError> {
    // A fault of a library on some file must end this work, not the program.
    catch_unwind(AssertUnwindSafe(|| embedded(pdf, invoice, now)))
        .map_err(|_| EmbedError::Failed)?
}

fn embedded(pdf: &[u8], invoice: EInvoice<'_>, now: NaiveDateTime) -> Result<Hybrid, EmbedError> {
    // Read as every PDF of the program is: what that refuses is refused here.
    let pages = doc2einvoice_pdf::read_within(pdf, Limits::DEFAULT)?;
    let mut document = load::load(pdf)?;
    // What nothing refers to is not written, and is no obstacle.
    document.prune_objects();
    attach::number_specifications(&mut document);
    let mut found = obstacles::obstacles(&document);
    let files = attach::embedded_files(&document);
    found.extend(files.obstacles());
    if !found.is_empty() {
        return Err(EmbedError::Unfit(found.into_iter().collect()));
    }

    let mut changes = files.replaced();
    if obstacles::leave_out_cid_sets(&mut document) {
        changes.push(Change::CidSetLeftOut);
    }
    if obstacles::complete_links(&mut document) {
        changes.push(Change::LinksCompleted);
    }
    let said = Said::of(&document);
    changes.extend(said.marks());
    attach::attach(&mut document, files, invoice, now).ok_or(EmbedError::Failed)?;
    metadata::describe(&mut document, &said, invoice.level, now).ok_or(EmbedError::Failed)?;
    identify(&mut document, pdf, invoice.xml);
    PDF_VERSION.clone_into(&mut document.version);
    // What nothing refers to any more goes, such as an e-invoice replaced.
    document.prune_objects();
    document.renumber_objects();
    let mut bytes = Vec::new();
    document
        .save_to(&mut bytes)
        .map_err(|_| EmbedError::Failed)?;

    verify::verify(pdf, &pages, &bytes, invoice).map_err(EmbedError::Mismatch)?;
    changes.sort();
    Ok(Hybrid { bytes, changes })
}

/// Gives the file its identifier: the first part stays where there is one, as
/// it names the file through its changes; the second names this state of it.
fn identify(document: &mut Document, pdf: &[u8], xml: &[u8]) {
    let mut hash = Sha256::new();
    hash.update(pdf);
    hash.update(xml);
    let state: Vec<u8> = hash
        .finalize()
        .iter()
        .copied()
        .take(IDENTIFIER_BYTES)
        .collect();
    let first = document
        .trailer
        .get(b"ID")
        .and_then(Object::as_array)
        .ok()
        .and_then(|parts| parts.first()?.as_str().ok())
        .filter(|first| !first.is_empty())
        .map_or_else(|| state.clone(), <[u8]>::to_vec);
    let part = |bytes| Object::String(bytes, StringFormat::Hexadecimal);
    document.trailer.set("ID", vec![part(first), part(state)]);
}

/// The description of the colours of a screen, sRGB, as the output intent of a
/// file that has none.
const SRGB_PROFILE: &[u8] = include_bytes!("../data/srgb-v4.icc");
/// The number of its colours.
const SRGB_COLOURS: i64 = 3;

/// The output intent of PDF/A, by which device colours are meant.
fn srgb_intent(document: &mut Document) -> Object {
    let mut profile =
        lopdf::Stream::new(dictionary! { "N" => SRGB_COLOURS }, SRGB_PROFILE.to_vec());
    // Small already, and readable without unpacking where packing fails.
    let _unpacked = profile.compress();
    let profile = document.add_object(profile);
    Object::Dictionary(dictionary! {
        "Type" => "OutputIntent",
        "S" => "GTS_PDFA1",
        "OutputConditionIdentifier" => Object::string_literal("sRGB"),
        "Info" => Object::string_literal("sRGB"),
        "DestOutputProfile" => profile,
    })
}
