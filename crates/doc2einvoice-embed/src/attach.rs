// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The files embedded in a PDF: those that stay, and the e-invoice.

use std::collections::{BTreeMap, BTreeSet};

use chrono::NaiveDateTime;
use doc2einvoice_pdf::AttachmentLimits;
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, dictionary};

use crate::obstacles::Obstacle;
use crate::text::{at, decoded, dictionary_at, dictionary_of, encoded, pdf_date};
use crate::walk::{each_array_mut, each_dictionary};
use crate::{Change, EInvoice, unpack};

/// How the e-invoice relates to the pages: both say the same, each in its way.
/// It is the only relation allowed in Germany, and one allowed in France.
const ALTERNATIVE: &str = "Alternative";
/// The relation of a file that states none.
const UNSPECIFIED: &str = "Unspecified";

/// What kind of file the e-invoice is, and what it is called for a reader.
const XML_KIND: &str = "text/xml";
const DESCRIPTION: &str = "E-invoice (ZUGFeRD, Factur-X)";

/// The names an e-invoice was or is embedded under, in lower case.
const INVOICE_NAMES: [&str; 4] = [
    "factur-x.xml",
    "xrechnung.xml",
    "zugferd-invoice.xml",
    "factur-xubl.xml",
];
/// What the first element of one tells, whatever it is called: CII, ZUGFeRD 1.0
/// and UBL.
const INVOICE_MARKS: [&str; 4] = [
    "CrossIndustryInvoice",
    "CrossIndustryDocument",
    "urn:oasis:names:specification:ubl:schema:xsd:Invoice-2",
    "urn:oasis:names:specification:ubl:schema:xsd:CreditNote-2",
];

/// How many files a PDF may embed, the e-invoice included: as many as the
/// program looks at when it reads one.
const MOST_FILES: usize = AttachmentLimits::DEFAULT.files;
/// The longest name of a file, in bytes. File systems allow about a quarter.
const LONGEST_NAME: usize = 1024;

/// The kinds of files that may stand beside an e-invoice, by the end of their
/// names, each with the kind a PDF states. The specification names them in a list
/// and, in its text, PNG as well, which its own samples embed.
const ALLOWED: [(&str, &str); 14] = [
    ("pdf", "application/pdf"),
    ("txt", "text/plain"),
    ("gif", "image/gif"),
    ("png", "image/png"),
    ("tif", "image/tiff"),
    ("tiff", "image/tiff"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("csv", "text/csv"),
    ("xml", XML_KIND),
    ("json", "application/json"),
    ("xls", "application/vnd.ms-excel"),
    (
        "xlsx",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    ),
    ("ods", "application/vnd.oasis.opendocument.spreadsheet"),
];

/// The files a PDF embeds, by what becomes of them.
pub struct EmbeddedFiles {
    /// Those that stay: their names, the kind each is, and what specifies them.
    kept: Vec<(String, &'static str, ObjectId)>,
    /// The e-invoices, which do not stay.
    replaced: Vec<(String, ObjectId)>,
    refused: Vec<String>,
    /// Whether there are more than `MOST_FILES`. None is looked at then.
    too_many: bool,
}

impl EmbeddedFiles {
    pub fn obstacles(&self) -> impl Iterator<Item = Obstacle> {
        let too_many = self.too_many.then_some(Obstacle::TooManyAttachments);
        let refused = self.refused.iter().cloned().map(Obstacle::Attachment);
        too_many.into_iter().chain(refused)
    }

    /// The e-invoices that do not stay, as changes of the file.
    pub fn replaced(&self) -> Vec<Change> {
        self.replaced
            .iter()
            .map(|(name, _)| Change::EInvoiceReplaced(name.clone()))
            .collect()
    }
}

/// Gives each specification of a file that stands within another object a
/// number of its own, so that all of them are found and named alike.
pub fn number_specifications(document: &mut Document) {
    let mut numbered = Vec::new();
    let mut last = document.max_id;
    for object in document.objects.values_mut() {
        match object {
            Object::Dictionary(dictionary) => lift_from(dictionary, &mut last, &mut numbered),
            Object::Stream(stream) => lift_from(&mut stream.dict, &mut last, &mut numbered),
            other => lift(other, &mut last, &mut numbered),
        }
    }
    document.max_id = last;
    document.objects.extend(numbered);
}

fn lift_from(dictionary: &mut Dictionary, last: &mut u32, numbered: &mut Vec<(ObjectId, Object)>) {
    for (_, value) in dictionary.iter_mut() {
        lift(value, last, numbered);
    }
}

fn lift(object: &mut Object, last: &mut u32, numbered: &mut Vec<(ObjectId, Object)>) {
    match object {
        Object::Array(parts) => parts.iter_mut().for_each(|part| lift(part, last, numbered)),
        Object::Dictionary(dictionary) => {
            lift_from(dictionary, last, numbered);
            if specifies(dictionary) {
                *last += 1;
                let id = (*last, 0);
                numbered.push((id, std::mem::replace(object, Object::Reference(id))));
            }
        }
        _ => {}
    }
}

/// Whether a dictionary specifies a file that is embedded.
fn specifies(dictionary: &Dictionary) -> bool {
    dictionary.has(b"EF")
}

/// Every file embedded in a PDF, wherever it is named: in the list of the
/// document, at a page, at a part of one, or at a note. Each specification has a
/// number of its own ([`number_specifications`]).
///
/// | File                                             | Becomes     |
/// |--------------------------------------------------|-------------|
/// | named as an e-invoice, or that begins as one     | replaced    |
/// | the same at a note, which shows that it is there | an obstacle |
/// | of a kind of `ALLOWED`                           | kept        |
/// | of any other, without content that can be looked | an obstacle |
/// | at, or with a name longer than `LONGEST_NAME`    |             |
/// | more than `MOST_FILES`, with the new e-invoice   | an obstacle |
pub fn embedded_files(document: &Document) -> EmbeddedFiles {
    let mut files = EmbeddedFiles {
        kept: Vec::new(),
        replaced: Vec::new(),
        refused: Vec::new(),
        too_many: false,
    };
    let specifications: BTreeMap<ObjectId, &Dictionary> = document
        .objects
        .iter()
        .filter_map(|(id, object)| Some((*id, object.as_dict().ok()?)))
        .filter(|(_, dictionary)| specifies(dictionary))
        .collect();
    if specifications.len() > MOST_FILES {
        files.too_many = true;
        return files;
    }
    let shown = shown(document, &specifications);
    for (id, specification) in &specifications {
        let (name, whole) = name_of(document, specification);
        if !whole {
            files.refused.push(name);
            continue;
        }
        let content = content_of(document, specification);
        let Some(invoice) = is_invoice(document, &name, content) else {
            files.refused.push(name);
            continue;
        };
        if invoice {
            if shown.contains(id) {
                files.refused.push(name);
            } else {
                files.replaced.push((name, *id));
            }
            continue;
        }
        let end = name.rsplit_once('.').map(|(_, end)| end.to_lowercase());
        let kind = ALLOWED
            .iter()
            .find(|(allowed, _)| end.as_deref() == Some(*allowed));
        match kind {
            Some((_, kind)) => files.kept.push((name, kind, *id)),
            None => files.refused.push(name),
        }
    }
    // The new e-invoice is one more.
    files.too_many = files.kept.len() >= MOST_FILES;
    files
}

/// The files a note or anything else but a list refers to: taking one away would
/// leave that without what it stands for.
fn shown(
    document: &Document,
    specifications: &BTreeMap<ObjectId, &Dictionary>,
) -> BTreeSet<ObjectId> {
    let mut shown = BTreeSet::new();
    for object in document.objects.values() {
        each_dictionary(object, &mut |dictionary| {
            let referred = dictionary
                .iter()
                .filter_map(|(_, value)| value.as_reference().ok());
            shown.extend(referred.filter(|id| specifications.contains_key(id)));
        });
    }
    shown
}

/// How many e-invoices a PDF embeds, wherever they are named.
pub fn count_invoices(document: &mut Document) -> usize {
    number_specifications(document);
    let files = embedded_files(document);
    let refused = files
        .refused
        .iter()
        .filter(|name| INVOICE_NAMES.contains(&name.to_lowercase().as_str()));
    files.replaced.len() + refused.count()
}

/// The name of a file, and whether it is the whole of it: of one too long only
/// the beginning is read.
fn name_of(document: &Document, specification: &Dictionary) -> (String, bool) {
    [&b"UF"[..], b"F"]
        .iter()
        .find_map(|key| at(document, specification, key)?.as_str().ok())
        .map_or_else(
            || (String::new(), true),
            |name| {
                let read = &name[..name.len().min(LONGEST_NAME)];
                (decoded(read), read.len() == name.len())
            },
        )
}

fn content_of<'a>(document: &'a Document, specification: &'a Dictionary) -> Option<&'a Stream> {
    let files = dictionary_at(document, specification, b"EF")?;
    [&b"F"[..], b"UF"]
        .iter()
        .find_map(|key| at(document, files, key)?.as_stream().ok())
}

/// Whether a file is an e-invoice, by its name or by how it begins. None where
/// neither tells.
fn is_invoice(document: &Document, name: &str, content: Option<&Stream>) -> Option<bool> {
    if INVOICE_NAMES.contains(&name.to_lowercase().as_str()) {
        return Some(true);
    }
    let head = xml_text(&unpack::head(document, content?)?);
    let begins_as_xml = head
        .trim_start_matches(['\u{feff}', ' ', '\r', '\n', '\t'])
        .starts_with('<');
    Some(begins_as_xml && INVOICE_MARKS.iter().any(|mark| head.contains(mark)))
}

/// The beginning of a file as text, in the encodings every reader of XML knows.
/// What is none of them comes out as it may: no mark is found in it.
///
/// | The file begins with                        | Read as                   |
/// |---------------------------------------------|---------------------------|
/// | the mark of UTF-16, in either order         | UTF-16 in that order      |
/// | `<` as two bytes, in either order           | the same                  |
/// | anything else, or nothing                   | UTF-8                     |
/// | and breaks off within a character           | the same, but for its end |
fn xml_text(head: &[u8]) -> String {
    let unit: fn([u8; 2]) -> u16 = match head {
        [0xFE, 0xFF, ..] | [0, b'<', ..] => u16::from_be_bytes,
        [0xFF, 0xFE, ..] | [b'<', 0, ..] => u16::from_le_bytes,
        _ => return String::from_utf8_lossy(head).into_owned(),
    };
    let units: Vec<u16> = head
        .chunks_exact(2)
        .map(|pair| unit([pair[0], pair[1]]))
        .collect();
    String::from_utf16_lossy(&units)
}

/// Embeds the e-invoice beside the files that stay, which are given what
/// PDF/A-3 asks for where they lack it, and takes the old ones out of every
/// list. None where the PDF has no catalog.
pub fn attach(
    document: &mut Document,
    files: EmbeddedFiles,
    invoice: EInvoice<'_>,
    now: NaiveDateTime,
) -> Option<()> {
    let gone: BTreeSet<ObjectId> = files.replaced.iter().map(|(_, id)| *id).collect();
    for object in document.objects.values_mut() {
        each_array_mut(object, &mut |parts| {
            parts.retain(|part| part.as_reference().map_or(true, |id| !gone.contains(&id)));
        });
    }
    let mut named: BTreeMap<Vec<u8>, ObjectId> = BTreeMap::new();
    let id = e_invoice(document, invoice, now);
    named.insert(key_of(invoice.level.file_name())?, id);
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for (name, kind, id) in files.kept {
        complete(document, id, &name, kind, now);
        // A key stands once in the list; two files may have one name.
        let mut key = key_of(&name)?;
        let count = counts.entry(name.clone()).or_insert(1);
        while named.contains_key(&key) {
            *count += 1;
            key = key_of(&format!("{name} ({count})"))?;
        }
        named.insert(key, id);
    }

    let listed: Vec<Object> = named.values().map(|id| Object::Reference(*id)).collect();
    // A tree of names is in order.
    let tree: Vec<Object> = named
        .into_iter()
        .flat_map(|(name, id)| {
            [
                Object::String(name, lopdf::StringFormat::Hexadecimal),
                Object::Reference(id),
            ]
        })
        .collect();
    let mut all_names = document
        .catalog()
        .ok()
        .and_then(|catalog| dictionary_at(document, catalog, b"Names"))
        .cloned()
        .unwrap_or_default();
    all_names.set("EmbeddedFiles", dictionary! { "Names" => tree });
    let catalog = document.catalog_mut().ok()?;
    catalog.set("Names", all_names);
    catalog.set("AF", listed);
    Some(())
}

fn key_of(name: &str) -> Option<Vec<u8>> {
    match encoded(name) {
        Object::String(key, _) => Some(key),
        _ => None,
    }
}

fn e_invoice(document: &mut Document, invoice: EInvoice<'_>, now: NaiveDateTime) -> ObjectId {
    let size = i64::try_from(invoice.xml.len()).unwrap_or(i64::MAX);
    let mut content = Stream::new(
        dictionary! {
            "Type" => "EmbeddedFile",
            "Subtype" => XML_KIND,
            "Params" => dictionary! { "ModDate" => pdf_date(now), "Size" => size },
        },
        invoice.xml.to_vec(),
    );
    // Without it, the file is only larger.
    let _unpacked = content.compress();
    let content = document.add_object(content);
    let name = encoded(invoice.level.file_name());
    document.add_object(dictionary! {
        "Type" => "Filespec",
        "F" => name.clone(),
        "UF" => name,
        "Desc" => Object::string_literal(DESCRIPTION),
        "AFRelationship" => ALTERNATIVE,
        "EF" => dictionary! { "F" => content, "UF" => content },
    })
}

/// Gives a file that stays what PDF/A-3 asks for: its name in both forms, its
/// relation to the document, its kind, and when it was changed.
fn complete(document: &mut Document, id: ObjectId, name: &str, kind: &str, now: NaiveDateTime) {
    let content = document
        .get_dictionary(id)
        .ok()
        .and_then(|specification| dictionary_at(document, specification, b"EF"))
        .and_then(|files| {
            [&b"F"[..], b"UF"]
                .iter()
                .find_map(|key| files.get(key).ok()?.as_reference().ok())
        });
    if let Ok(specification) = document.get_object_mut(id).and_then(Object::as_dict_mut) {
        specification.set("Type", "Filespec");
        for key in ["F", "UF"] {
            if !specification.has(key.as_bytes()) {
                specification.set(key, encoded(name));
            }
        }
        if !specification.has(b"AFRelationship") {
            specification.set("AFRelationship", UNSPECIFIED);
        }
    }
    let Some(content) = content else {
        return;
    };
    let params = document
        .get_object(content)
        .ok()
        .and_then(dictionary_of)
        .and_then(|content| dictionary_at(document, content, b"Params"))
        .cloned();
    if let Ok(Object::Stream(content)) = document.get_object_mut(content) {
        if !content.dict.has(b"Subtype") {
            content.dict.set("Subtype", kind);
        }
        let mut params = params.unwrap_or_default();
        if !params.has(b"ModDate") {
            params.set("ModDate", pdf_date(now));
            content.dict.set("Params", params);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::xml_text;

    // The table of xml_text, row by row.
    #[test]
    fn a_file_is_read_in_the_encodings_of_xml() {
        let bytes = |text: &str, unit: fn(u16) -> [u8; 2]| -> Vec<u8> {
            text.encode_utf16().flat_map(unit).collect()
        };
        for unit in [u16::to_be_bytes, u16::to_le_bytes] {
            assert_eq!(xml_text(&bytes("\u{feff}<ä>", unit)), "\u{feff}<ä>");
            assert_eq!(xml_text(&bytes("<ä>", unit)), "<ä>");
        }
        assert_eq!(xml_text("<ä>".as_bytes()), "<ä>");
        assert_eq!(xml_text(b""), "");
        assert_eq!(xml_text(b"\xFF\xFE<\0a"), "\u{feff}<");
    }
}
