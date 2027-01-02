// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading the XML files embedded in a PDF.
//!
//! What is embedded comes from outside and is packed: a few kilobytes can
//! unpack to gigabytes, once more in every stage they are packed in, and a
//! file can embed any number of them. The PDF library unpacks without a limit,
//! so this module unpacks itself, and [`AttachmentLimits`] bound every stage,
//! every file and all of them together.

use std::borrow::Cow;
use std::collections::HashSet;
use std::io::Read;
use std::panic::{AssertUnwindSafe, catch_unwind};

use flate2::read::ZlibDecoder;
use hayro_interpret::hayro_syntax::object::{Array, Dict, Object, Stream, String as PdfString};
use hayro_interpret::hayro_syntax::{Filter, Pdf};

use crate::error::PdfError;
use crate::reader::{BYTES_PER_MEBIBYTE, Limits, open};

/// How deep the tree that names the embedded files is followed, and how many
/// of its nodes are looked at: a tree of a real file has one or two levels.
const MAX_TREE_DEPTH: usize = 16;
const MAX_TREE_NODES: usize = 4096;

/// How much of a file tells what kind it is: whether an embedded one not named
/// as XML is, and how far into a file the mark of a PDF may stand, as readers of
/// PDFs tolerate it.
pub const HEAD_BYTES: usize = 1024;

/// How much of a stage on the way is unpacked for that: a stage can be made
/// to unpack to any size without giving the next one anything to go on.
const HEAD_STAGE_BYTES: usize = 64 * HEAD_BYTES;

/// How many times a file may be packed: once is the rule, and every stage
/// more only hides how large it is.
const MAX_STAGES: usize = 4;

/// The end of the names of XML files, in lower case.
const XML_SUFFIX: &str = ".xml";

/// What a text in UTF-16 and one in UTF-8 begin with in a PDF.
const UTF16_MARK: [u8; 2] = [0xFE, 0xFF];
const UTF8_MARK: [u8; 3] = [0xEF, 0xBB, 0xBF];

/// A predictor from this one on changes the bytes that were packed.
const FIRST_PREDICTOR: i32 = 2;

/// How much is read of what a PDF embeds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttachmentLimits {
    /// The largest size of the PDF, in bytes.
    pub pdf_bytes: usize,
    /// The largest size of one file, unpacked, and of every stage on the way.
    pub each: usize,
    /// The largest size of all that is unpacked together, every stage of
    /// every file counted.
    pub together: usize,
    /// How many embedded files are looked at.
    pub files: usize,
}

impl AttachmentLimits {
    /// The limits the program applies. An invoice in XML is some kilobytes,
    /// with documents attached in it a few mebibytes.
    pub const DEFAULT: Self = Self {
        pdf_bytes: Limits::DEFAULT.bytes,
        each: 32 * BYTES_PER_MEBIBYTE,
        together: 64 * BYTES_PER_MEBIBYTE,
        files: 1000,
    };
}

/// An XML file embedded in a PDF.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attachment {
    /// The name it is embedded under.
    pub name: String,
    /// Whether that name says it is XML. One that does not only looks so.
    pub named_xml: bool,
    /// What it holds, unpacked.
    pub content: Result<Vec<u8>, AttachmentFault>,
}

/// Why an embedded file was not unpacked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachmentFault {
    /// It is larger than what is unpacked, or the files before it used up
    /// what is unpacked of all together.
    TooLarge {
        /// The limit it is beyond, in bytes.
        limit: usize,
    },
    /// It is damaged, or packed in a way XML is not.
    Unreadable,
}

/// The XML files embedded in a PDF, each once: those named as XML first, then
/// those that look like it.
///
/// | Data                                              | Result                  |
/// |---------------------------------------------------|-------------------------|
/// | a PDF that embeds nothing                         | none                    |
/// | a file named `….xml`, in any case                 | its content             |
/// | a file of another name that begins as XML does    | its content             |
/// | any other file, as a picture                      | left out                |
/// | the same file named in both places a PDF names    | once                    |
/// | embedded files                                    |                         |
/// | not packed, or packed once or more by Flate       | unpacked                |
/// | packed more than `MAX_STAGES` times or           | unreadable              |
/// | otherwise, damaged, or named without              |                         |
/// | content, and named as XML                         |                         |
/// | exactly as large as the limit                     | its content             |
/// | larger, also only in a stage on the way           | too large               |
/// | larger only together with the files before it     | too large               |
/// | beside one that is too large, within what that    | its content             |
/// | left of all together                              |                         |
/// | more files than the limit                         | those beyond left out   |
/// | a tree of names that leads back into itself       | each node once          |
/// | larger than the limit for a PDF, no PDF, or       | a [`PdfError`], as      |
/// | encrypted                                         | [`crate::read`] states  |
///
/// # Errors
///
/// Returns a [`PdfError`] as the table states.
pub fn xml_attachments(data: &[u8], limits: AttachmentLimits) -> Result<Vec<Attachment>, PdfError> {
    if data.len() > limits.pdf_bytes {
        return Err(PdfError::TooLarge {
            limit: limits.pdf_bytes,
        });
    }
    // A fault of the library on some file must end this reading, not the
    // application.
    catch_unwind(AssertUnwindSafe(|| {
        open(data).map(|pdf| unpacked(&pdf, limits))
    }))
    .map_err(|_| PdfError::ReaderFailure)?
}

fn unpacked(pdf: &Pdf, limits: AttachmentLimits) -> Vec<Attachment> {
    let mut found = embedded_files(pdf, limits.files);
    // What is named as XML comes first, so that nothing else uses up what is
    // unpacked of all together. The order within each kind stays.
    found.sort_by_key(|file| !file.named_xml());
    let mut left = limits.together;
    found
        .into_iter()
        .filter_map(|file| {
            let named_xml = file.named_xml();
            if !named_xml && !file.looks_like_xml(&mut left) {
                return None;
            }
            Some(Attachment {
                content: file.content(limits.each, &mut left),
                name: file.name,
                named_xml,
            })
        })
        .collect()
}

/// A file a PDF embeds: its name, and what it holds as it is packed.
struct Embedded<'a> {
    name: String,
    packed: Option<Stream<'a>>,
}

impl Embedded<'_> {
    fn named_xml(&self) -> bool {
        self.name.to_lowercase().ends_with(XML_SUFFIX)
    }

    /// Whether it begins as an XML document does, after a mark of its
    /// encoding and white space.
    fn looks_like_xml(&self, left: &mut usize) -> bool {
        let Some(packed) = &self.packed else {
            return false;
        };
        let Some(head) = head(packed, left) else {
            return false;
        };
        let text = head.strip_prefix(&UTF8_MARK).unwrap_or(&head);
        text.iter().find(|byte| !byte.is_ascii_whitespace()) == Some(&b'<')
    }

    fn content(&self, each: usize, left: &mut usize) -> Result<Vec<u8>, AttachmentFault> {
        let packed = self.packed.as_ref().ok_or(AttachmentFault::Unreadable)?;
        let mut data = packed.raw_data();
        let stages = stages(packed).ok_or(AttachmentFault::Unreadable)?;
        if stages == 0 {
            within(data.len(), each, left)?;
        }
        for _ in 0..stages {
            data = Cow::Owned(inflated(&data, each, left)?);
        }
        Ok(data.into_owned())
    }
}

/// How many times a file is packed by Flate; none where it is packed
/// otherwise, or more often than is unpacked.
fn stages(packed: &Stream<'_>) -> Option<usize> {
    let filters = packed.filters();
    let plain = filters
        .iter()
        .all(|filter| matches!(filter, Filter::FlateDecode));
    (plain && filters.len() <= MAX_STAGES && !predicted(packed.dict())).then_some(filters.len())
}

/// Whether a stage changes the bytes before they are packed, as pictures are
/// prepared: XML is not.
fn predicted(dict: &Dict<'_>) -> bool {
    let changes = |params: &Dict<'_>| {
        params
            .get::<i32>("Predictor")
            .is_some_and(|predictor| predictor >= FIRST_PREDICTOR)
    };
    dict.get::<Dict<'_>>("DecodeParms")
        .is_some_and(|params| changes(&params))
        || dict.get::<Array<'_>>("DecodeParms").is_some_and(|all| {
            all.iter::<Object<'_>>()
                .filter_map(Object::into_dict)
                .any(|params| changes(&params))
        })
}

/// Takes `size` off what is left of all together.
fn within(size: usize, each: usize, left: &mut usize) -> Result<(), AttachmentFault> {
    let limit = each.min(*left);
    if size > limit {
        return Err(AttachmentFault::TooLarge { limit: each });
    }
    *left -= size;
    Ok(())
}

/// Unpacks one stage, never more than one byte beyond what is allowed.
fn inflated(packed: &[u8], each: usize, left: &mut usize) -> Result<Vec<u8>, AttachmentFault> {
    let allowed = each.min(*left);
    let mut data = Vec::new();
    let read = ZlibDecoder::new(packed)
        .take(allowed as u64 + 1)
        .read_to_end(&mut data);
    // What was unpacked was work, whether it is of use or not; what was not
    // is left for the files after it.
    let kept = within(data.len(), each, left);
    if kept.is_err() {
        *left = left.saturating_sub(data.len());
    }
    kept?;
    read.map_err(|_| AttachmentFault::Unreadable)?;
    Ok(data)
}

/// The first bytes of a file, unpacked as far as they are asked for: each
/// stage reads only what the next one needs.
fn head(packed: &Stream<'_>, left: &mut usize) -> Option<Vec<u8>> {
    let stages = stages(packed)?;
    let raw = packed.raw_data();
    let mut reader: Box<dyn Read + '_> = Box::new(&*raw);
    for _ in 0..stages {
        reader = Box::new(ZlibDecoder::new(reader).take(HEAD_STAGE_BYTES as u64));
    }
    let mut data = Vec::new();
    // A file that ends or breaks off sooner is judged by what there is.
    let _short = reader
        .take(HEAD_BYTES.min(*left) as u64)
        .read_to_end(&mut data);
    *left -= data.len();
    Some(data)
}

/// The files a PDF embeds, at most `most`: those in its tree of names, then
/// those associated with the document as a whole.
fn embedded_files(pdf: &Pdf, most: usize) -> Vec<Embedded<'_>> {
    let Some(catalog) = pdf.xref().get::<Dict<'_>>(pdf.xref().root_id()) else {
        return Vec::new();
    };
    let mut specifications = Vec::new();
    if let Some(root) = catalog
        .get::<Dict<'_>>("Names")
        .and_then(|names| names.get::<Dict<'_>>("EmbeddedFiles"))
    {
        let mut nodes_left = MAX_TREE_NODES;
        collect(
            &root,
            0,
            &mut nodes_left,
            &mut HashSet::new(),
            &mut specifications,
        );
    }
    if let Some(associated) = catalog.get::<Array<'_>>("AF") {
        specifications.extend(
            associated
                .iter::<Object<'_>>()
                .filter_map(Object::into_dict),
        );
    }
    let mut seen = HashSet::new();
    specifications
        .iter()
        .map(embedded)
        .filter(|file| {
            file.packed
                .as_ref()
                .is_none_or(|packed| seen.insert(packed.obj_id()))
        })
        .take(most)
        .collect()
}

/// Adds the files a node of the tree of names holds, and those below it.
fn collect<'a>(
    node: &Dict<'a>,
    depth: usize,
    nodes_left: &mut usize,
    seen: &mut HashSet<hayro_interpret::hayro_syntax::object::ObjectIdentifier>,
    found: &mut Vec<Dict<'a>>,
) {
    let again = node.obj_id().is_some_and(|id| !seen.insert(id));
    if again || depth > MAX_TREE_DEPTH || *nodes_left == 0 {
        return;
    }
    *nodes_left -= 1;
    // Names and files in turn: the files alone are dictionaries.
    if let Some(names) = node.get::<Array<'a>>("Names") {
        found.extend(names.iter::<Object<'a>>().filter_map(Object::into_dict));
    }
    if let Some(kids) = node.get::<Array<'a>>("Kids") {
        for kid in kids.iter::<Object<'a>>().filter_map(Object::into_dict) {
            collect(&kid, depth + 1, nodes_left, seen, found);
        }
    }
}

/// The file a specification names. Both entries for the name and for the
/// content may be there; the one in Unicode goes first.
fn embedded<'a>(specification: &Dict<'a>) -> Embedded<'a> {
    let name = specification
        .get::<PdfString<'a>>("UF")
        .or_else(|| specification.get::<PdfString<'a>>("F"))
        .map(|name| text_of(name.as_bytes()))
        .unwrap_or_default();
    let packed = specification.get::<Dict<'a>>("EF").and_then(|files| {
        files
            .get::<Stream<'a>>("UF")
            .or_else(|| files.get::<Stream<'a>>("F"))
    });
    Embedded { name, packed }
}

/// A text of a PDF. Its own encoding is Latin-1 for every letter a file name
/// is recognised by.
fn text_of(bytes: &[u8]) -> String {
    if let Some(units) = bytes.strip_prefix(&UTF16_MARK) {
        let units: Vec<u16> = units
            .chunks_exact(2)
            .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    if let Some(text) = bytes.strip_prefix(&UTF8_MARK) {
        return String::from_utf8_lossy(text).into_owned();
    }
    bytes.iter().copied().map(char::from).collect()
}
