// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The files embedded in a PDF: those that stay, and the e-invoice.

use std::collections::BTreeSet;
use std::io::{self, Write};

use chrono::NaiveDateTime;
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, dictionary};

use crate::obstacles::Obstacle;
use crate::text::{
    at, decoded, dictionary_at, dictionary_of, encoded, entries, pdf_date, resolved,
};
use crate::{Change, EInvoice};

/// How deep the tree that names the files is followed, and how many of its
/// nodes are looked at.
const DEEPEST: usize = 16;
const MOST_NODES: usize = 4096;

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
/// How much of a file is looked at for that.
const HEAD_BYTES: usize = 4096;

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
    kept: Vec<(String, &'static str, Object)>,
    replaced: Vec<String>,
    refused: Vec<String>,
}

impl EmbeddedFiles {
    pub fn obstacles(&self) -> impl Iterator<Item = Obstacle> {
        self.refused.iter().cloned().map(Obstacle::Attachment)
    }

    /// The e-invoices that do not stay.
    pub fn replaced(&self) -> Vec<Change> {
        self.replaced
            .iter()
            .cloned()
            .map(Change::EInvoiceReplaced)
            .collect()
    }
}

/// The files a PDF names as embedded in it, each once.
///
/// | File                                             | Becomes     |
/// |--------------------------------------------------|-------------|
/// | named as an e-invoice, or that begins as one     | replaced    |
/// | of a kind of `ALLOWED`                           | kept        |
/// | of any other, or without content                 | an obstacle |
pub fn embedded_files(document: &Document) -> EmbeddedFiles {
    let mut files = EmbeddedFiles {
        kept: Vec::new(),
        replaced: Vec::new(),
        refused: Vec::new(),
    };
    let mut seen = BTreeSet::new();
    for object in specifications(document) {
        let (id, specification) = resolved(document, object);
        if id.is_some_and(|id| !seen.insert(id)) {
            continue;
        }
        let Some(specification) = specification.and_then(dictionary_of) else {
            continue;
        };
        let name = name_of(document, specification);
        let content = content_of(document, specification);
        if is_invoice(&name, content) {
            files.replaced.push(name);
            continue;
        }
        let end = name.rsplit_once('.').map(|(_, end)| end.to_lowercase());
        let kind = ALLOWED
            .iter()
            .find(|(allowed, _)| end.as_deref() == Some(*allowed));
        match kind {
            Some((_, kind)) if content.is_some() => {
                files.kept.push((name, kind, object.clone()));
            }
            _ => files.refused.push(name),
        }
    }
    files
}

/// What specifies the files: the tree of their names, and the list of those
/// that belong to the document.
fn specifications(document: &Document) -> Vec<&Object> {
    let Ok(catalog) = document.catalog() else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let mut nodes = 0;
    if let Some(tree) = dictionary_at(document, catalog, b"Names")
        .and_then(|names| dictionary_at(document, names, b"EmbeddedFiles"))
    {
        named(document, tree, 0, &mut nodes, &mut found);
    }
    if let Ok(associated) = catalog.get(b"AF") {
        found.extend(entries(document, associated));
    }
    found
}

fn named<'a>(
    document: &'a Document,
    node: &'a Dictionary,
    depth: usize,
    nodes: &mut usize,
    found: &mut Vec<&'a Object>,
) {
    *nodes += 1;
    if depth > DEEPEST || *nodes > MOST_NODES {
        return;
    }
    if let Some(Object::Array(names)) = at(document, node, b"Names") {
        found.extend(names.iter().skip(1).step_by(2));
    }
    if let Ok(below) = node.get(b"Kids") {
        for below in entries(document, below) {
            if let Some(below) = resolved(document, below).1.and_then(dictionary_of) {
                named(document, below, depth + 1, nodes, found);
            }
        }
    }
}

fn name_of(document: &Document, specification: &Dictionary) -> String {
    [&b"UF"[..], b"F"]
        .iter()
        .find_map(|key| at(document, specification, key)?.as_str().ok())
        .map(decoded)
        .unwrap_or_default()
}

fn content_of<'a>(document: &'a Document, specification: &'a Dictionary) -> Option<&'a Stream> {
    let files = dictionary_at(document, specification, b"EF")?;
    [&b"F"[..], b"UF"]
        .iter()
        .find_map(|key| at(document, files, key)?.as_stream().ok())
}

fn is_invoice(name: &str, content: Option<&Stream>) -> bool {
    if INVOICE_NAMES.contains(&name.to_lowercase().as_str()) {
        return true;
    }
    let mut head = Head(Vec::new());
    if let Some(content) = content {
        if content.dict.has(b"Filter") {
            // It ends where the head is full.
            let _ended = content.decompress_to_writer(&mut head, usize::MAX);
        } else {
            let _ended = head.write_all(&content.content);
        }
    }
    let head = String::from_utf8_lossy(&head.0);
    head.trim_start_matches(['\u{feff}', ' ', '\r', '\n', '\t'])
        .starts_with('<')
        && INVOICE_MARKS.iter().any(|mark| head.contains(mark))
}

/// Keeps the beginning of what is written to it, and refuses the rest.
struct Head(Vec<u8>);

impl Write for Head {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let room = HEAD_BYTES - self.0.len();
        if room == 0 && !data.is_empty() {
            return Err(io::Error::other("the head is full"));
        }
        let taken = room.min(data.len());
        self.0.extend_from_slice(&data[..taken]);
        Ok(taken)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Embeds the e-invoice beside the files that stay, which are given what
/// PDF/A-3 asks for where they lack it. None where the PDF has no catalog.
pub fn attach(
    document: &mut Document,
    files: EmbeddedFiles,
    invoice: EInvoice<'_>,
    now: NaiveDateTime,
) -> Option<()> {
    let mut names: Vec<(Vec<u8>, ObjectId)> = Vec::new();
    for (name, kind, object) in files.kept {
        let id = match object {
            Object::Reference(id) => id,
            direct => document.add_object(direct),
        };
        complete(document, id, &name, kind, now);
        names.push((key_of(&name)?, id));
    }
    let id = e_invoice(document, invoice, now);
    names.push((key_of(invoice.level.file_name())?, id));
    // A tree of names is in order, and a name stands in it once.
    names.sort();
    names.dedup_by(|one, other| one.0 == other.0);

    let listed: Vec<Object> = names.iter().map(|(_, id)| Object::Reference(*id)).collect();
    let tree: Vec<Object> = names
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
