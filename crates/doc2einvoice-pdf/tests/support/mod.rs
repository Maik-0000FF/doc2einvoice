// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Writes the small PDF files the tests read.
//!
//! Every page has A4 size and one font at [`FONT_SIZE`]: Helvetica, which
//! every PDF reader knows without the file carrying it, unless a test states
//! another. The tests state the drawing instructions of each page themselves.

// Each user of this module needs a different part of it.
#![allow(dead_code)]

use std::fmt::Write;

/// Width of a page in points.
pub const PAGE_WIDTH: f64 = 595.0;
/// Height of a page in points.
pub const PAGE_HEIGHT: f64 = 842.0;
/// Size of the only font, in points.
pub const FONT_SIZE: f64 = 12.0;

const HEADER: &str = "%PDF-1.4\n";
/// Object numbers of the parts every file has; the pages follow them.
const CATALOG: usize = 1;
const PAGE_TREE: usize = 2;
const FONT: usize = 3;
/// Each page takes two objects: the page and its drawing instructions.
const OBJECTS_PER_PAGE: usize = 2;
/// Number of the first object a test adds to a file of one page.
pub const FIRST_EXTRA_OBJECT: usize = FONT + 1 + OBJECTS_PER_PAGE;

const HELVETICA: &str =
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>";

/// A PDF with one page that is drawn by `content`.
pub fn pdf(content: &str) -> Vec<u8> {
    pdf_of_pages(&[content], "", HELVETICA, &[])
}

/// A PDF with one page whose only font is described by `font`. The objects
/// in `extra` follow the page, numbered from [`FIRST_EXTRA_OBJECT`], so that
/// the font can refer to them.
pub fn pdf_with_font(content: &str, font: &str, extra: &[String]) -> Vec<u8> {
    pdf_of_pages(&[content], "", font, extra)
}

/// An object that is a stream of `data`.
pub fn stream(data: &str) -> String {
    format!("<< /Length {} >>\nstream\n{data}\nendstream", data.len())
}

/// A PDF with one page that the file marks as shown turned by `degrees`
/// clockwise.
pub fn rotated_pdf(content: &str, degrees: u16) -> Vec<u8> {
    pdf_of_pages(&[content], &format!("/Rotate {degrees}"), HELVETICA, &[])
}

/// A PDF with one page per entry of `contents`, each drawn by its entry.
pub fn pdf_of(contents: &[&str]) -> Vec<u8> {
    pdf_of_pages(contents, "", HELVETICA, &[])
}

/// Instructions that draw `text` with its baseline starting at `x`, `y`,
/// measured from the bottom left corner as a PDF does.
pub fn text_at(x: f64, y: f64, text: &str) -> String {
    format!("BT /F1 {FONT_SIZE} Tf {x} {y} Td ({text}) Tj ET\n")
}

/// A file to embed: its name and the object that holds its content.
pub type Embedding = (String, Vec<u8>);

pub fn embedding(name: &str, stream: &[u8]) -> Embedding {
    (name.to_owned(), stream.to_vec())
}

/// An object that is a stream of `data`, said to be packed `stages` times.
pub fn packed_stream(data: &[u8], stages: usize) -> Vec<u8> {
    let filters = "/FlateDecode ".repeat(stages);
    let mut object = format!(
        "<< /Type /EmbeddedFile /Length {} /Filter [{filters}] >>\nstream\n",
        data.len()
    )
    .into_bytes();
    object.extend_from_slice(data);
    object.extend_from_slice(b"\nendstream");
    object
}

/// The objects of files to embed from the number `first` on, a specification
/// and a stream for each, and the numbers of the specifications.
fn embedded_objects(files: &[Embedding], first: usize) -> (Vec<Vec<u8>>, Vec<usize>) {
    let mut objects = Vec::new();
    let mut numbers = Vec::new();
    for (name, stream) in files {
        let number = first + objects.len();
        numbers.push(number);
        objects.push(
            format!(
                "<< /Type /Filespec /F ({name}) /UF ({name}) /EF << /F {} 0 R >> >>",
                number + 1
            )
            .into_bytes(),
        );
        objects.push(stream.clone());
    }
    (objects, numbers)
}

/// The entries of a tree of names: each file under a name of its own.
fn named_files(numbers: &[usize]) -> String {
    numbers.iter().fold(String::new(), |mut all, number| {
        let _ = write!(all, "(n{number}) {number} 0 R ");
        all
    })
}

/// A PDF with one page that embeds the files, as its tree of names says.
pub fn pdf_embedding(files: &[Embedding]) -> Vec<u8> {
    pdf_embedding_beside("", files)
}

/// The same, its page drawn by `content`.
pub fn pdf_embedding_beside(content: &str, files: &[Embedding]) -> Vec<u8> {
    let (objects, numbers) = embedded_objects(files, FIRST_EXTRA_OBJECT);
    let tree = named_files(&numbers);
    pdf_with_catalog(
        content,
        &format!("/Names << /EmbeddedFiles << /Names [{tree}] >> >>"),
        objects,
    )
}

/// A PDF that associates the files with the document, and names them in its
/// tree as well where `in_tree` says so.
pub fn pdf_associating(files: &[Embedding], in_tree: bool) -> Vec<u8> {
    let (objects, numbers) = embedded_objects(files, FIRST_EXTRA_OBJECT);
    let references = numbers.iter().fold(String::new(), |mut all, number| {
        let _ = write!(all, "{number} 0 R ");
        all
    });
    let mut entries = format!("/AF [{references}]");
    if in_tree {
        let tree = named_files(&numbers);
        let _ = write!(
            entries,
            " /Names << /EmbeddedFiles << /Names [{tree}] >> >>"
        );
    }
    pdf_with_catalog("", &entries, objects)
}

/// A PDF whose tree of names has a node that names itself as its child.
pub fn pdf_with_looping_names(file: &Embedding) -> Vec<u8> {
    let node = FIRST_EXTRA_OBJECT;
    let (files, numbers) = embedded_objects(std::slice::from_ref(file), node + 1);
    let mut objects = vec![
        format!(
            "<< /Kids [{node} 0 R {node} 0 R] /Names [(a) {} 0 R] >>",
            numbers[0]
        )
        .into_bytes(),
    ];
    objects.extend(files);
    pdf_with_catalog(
        "",
        &format!("/Names << /EmbeddedFiles {node} 0 R >>"),
        objects,
    )
}

/// A PDF with one page drawn by `content`, `catalog` being further entries of its
/// catalog and `extra` further objects, numbered from [`FIRST_EXTRA_OBJECT`].
pub fn pdf_with_catalog(content: &str, catalog: &str, extra: Vec<Vec<u8>>) -> Vec<u8> {
    written(&[content], catalog, "", HELVETICA, extra)
}

/// The same with further entries of its page.
pub fn pdf_with_page(content: &str, page_entries: &str, extra: &[String]) -> Vec<u8> {
    pdf_of_pages(&[content], page_entries, HELVETICA, extra)
}

fn pdf_of_pages(contents: &[&str], page_entries: &str, font: &str, extra: &[String]) -> Vec<u8> {
    let extra = extra
        .iter()
        .map(|object| object.clone().into_bytes())
        .collect();
    written(contents, "", page_entries, font, extra)
}

fn written(
    contents: &[&str],
    catalog: &str,
    page_entries: &str,
    font: &str,
    extra: Vec<Vec<u8>>,
) -> Vec<u8> {
    let page_number = |index: usize| FONT + 1 + index * OBJECTS_PER_PAGE;
    // Writing to a string cannot fail, so the results are not looked at.
    let mut kids = String::new();
    for index in 0..contents.len() {
        let _ = write!(kids, "{} 0 R ", page_number(index));
    }

    let mut objects = vec![
        format!("<< /Type /Catalog /Pages {PAGE_TREE} 0 R {catalog} >>"),
        format!(
            "<< /Type /Pages /Kids [{kids}] /Count {} >>",
            contents.len()
        ),
        font.to_owned(),
    ];
    for (index, content) in contents.iter().enumerate() {
        objects.push(format!(
            "<< /Type /Page /Parent {PAGE_TREE} 0 R /MediaBox [0 0 {PAGE_WIDTH} {PAGE_HEIGHT}] \
             /Resources << /Font << /F1 {FONT} 0 R >> >> /Contents {} 0 R {page_entries} >>",
            page_number(index) + 1
        ));
        objects.push(stream(content));
    }
    let objects = objects
        .into_iter()
        .map(String::into_bytes)
        .chain(extra)
        .collect::<Vec<_>>();

    let mut file = HEADER.as_bytes().to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (index, object) in objects.iter().enumerate() {
        offsets.push(file.len());
        file.extend(format!("{} 0 obj\n", index + 1).bytes());
        file.extend_from_slice(object);
        file.extend_from_slice(b"\nendobj\n");
    }
    let table_offset = file.len();
    let entries = objects.len() + 1;
    let mut end = format!("xref\n0 {entries}\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(end, "{offset:010} 00000 n ");
    }
    let _ = write!(
        end,
        "trailer\n<< /Size {entries} /Root {CATALOG} 0 R >>\nstartxref\n{table_offset}\n%%EOF\n"
    );
    file.extend(end.bytes());
    file
}
