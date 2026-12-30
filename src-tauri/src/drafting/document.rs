// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Loading the PDF a user chose: its pages with the characters they show.

use std::path::Path;
use std::sync::Arc;

use doc2einvoice_pdf::{Limits, Page, PdfError, read_within};

use super::view::{DraftRefusal, bytes};
use crate::file;

/// The extension of the files an invoice is read from. The file dialog
/// offers files of this kind.
pub const PDF_EXTENSION: &str = "pdf";

/// How large a PDF may be to be read: what the reader takes as its measure
/// for an invoice.
const LIMITS: Limits = Limits::DEFAULT;

/// The largest PDF that is read, in bytes: also for a picture of its first
/// page, which reads the same file.
#[must_use]
pub fn largest_bytes() -> u64 {
    bytes(LIMITS.bytes)
}

/// A PDF read into memory.
#[derive(Debug, Clone, PartialEq)]
pub struct PdfDocument {
    /// The name of the file, without its directory.
    pub file_name: String,
    /// The file as it was read, kept to draw its pages from.
    pub bytes: Arc<Vec<u8>>,
    /// Its pages, in their order.
    pub pages: Vec<Page>,
}

/// The pages of a PDF held in memory, with the text they show, if any: a scan
/// has pages all the same.
///
/// # Errors
///
/// Why the PDF was not read, as [`read_within`] says.
pub fn pages_of(bytes: &[u8]) -> Result<Vec<Page>, PdfError> {
    read_within(bytes, LIMITS)
}

/// Reads the PDF at the given path. What a path may lead to is told beside
/// [`file::read`].
///
/// | File                                                | Result                  |
/// |-----------------------------------------------------|-------------------------|
/// | a PDF whose pages show text                         | the document            |
/// | a PDF with pages of which only some show text       | the document            |
/// | a PDF no page of which shows a readable character   | refused: no text        |
/// | not a PDF, or damaged beyond reading                | refused: not a PDF      |
/// | a PDF that needs a password to be opened            | refused: encrypted      |
/// | a PDF beyond a limit of the reader                  | refused, by that limit  |
/// | a PDF the interpreter fails on                      | refused: reader failed  |
/// | not read                                            | refused, as the reading says |
///
/// Whether the PDF is an invoice is not decided here.
///
/// # Errors
///
/// Returns the [`DraftRefusal`] that says why the file was not read.
pub fn load(path: &Path) -> Result<PdfDocument, DraftRefusal> {
    let read = file::read(path, largest_bytes())?;
    of_bytes(read.file_name, read.bytes)
}

/// Reads a PDF held in memory, as [`load`] reads one from a file: from a
/// draft file, which holds the PDF it was read from.
///
/// # Errors
///
/// Returns the [`DraftRefusal`] that says why the PDF was not read.
pub fn of_bytes(file_name: String, bytes: Vec<u8>) -> Result<PdfDocument, DraftRefusal> {
    with_text(shown(file_name, Arc::new(bytes))?)
}

/// The document, where a page of it shows text to read values from.
///
/// # Errors
///
/// Refused where none does.
pub fn with_text(document: PdfDocument) -> Result<PdfDocument, DraftRefusal> {
    if document.pages.iter().all(|page| page.glyphs.is_empty()) {
        return Err(DraftRefusal::NoText);
    }
    Ok(document)
}

/// Reads a PDF held in memory whose pages are only shown, as those beside a
/// draft made from the e-invoice embedded in it: a scan is one as well.
///
/// # Errors
///
/// Returns the [`DraftRefusal`] that says why the PDF was not read.
pub fn shown(file_name: String, bytes: Arc<Vec<u8>>) -> Result<PdfDocument, DraftRefusal> {
    let pages = pages_of(&bytes)?;
    Ok(PdfDocument {
        file_name,
        bytes,
        pages,
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io;

    use tempfile::TempDir;

    use super::load;
    use crate::drafting::test_files::{PAGE_WITHOUT_TEXT, invoice_page, pdf_of};
    use crate::drafting::view::DraftRefusal;

    const NAME: &str = "invoice.pdf";

    fn loaded(content: &[u8]) -> io::Result<Result<(String, usize), DraftRefusal>> {
        let directory = TempDir::new()?;
        let path = directory.path().join(NAME);
        fs::write(&path, content)?;
        Ok(load(&path).map(|document| (document.file_name, document.pages.len())))
    }

    #[test]
    fn a_pdf_with_text_is_read_with_its_name_and_its_pages() -> io::Result<()> {
        let page = invoice_page("RE-1");

        assert_eq!(
            loaded(&pdf_of(&[&page, PAGE_WITHOUT_TEXT]))?,
            Ok((NAME.to_owned(), 2))
        );
        Ok(())
    }

    #[test]
    fn a_pdf_without_a_readable_character_is_refused() -> io::Result<()> {
        assert_eq!(
            loaded(&pdf_of(&[PAGE_WITHOUT_TEXT]))?,
            Err(DraftRefusal::NoText)
        );
        Ok(())
    }

    #[test]
    fn what_is_no_pdf_is_refused() -> io::Result<()> {
        assert_eq!(loaded(b"<Invoice/>")?, Err(DraftRefusal::NotAPdf));
        assert_eq!(loaded(b"")?, Err(DraftRefusal::NotAPdf));
        Ok(())
    }

    #[test]
    fn a_file_that_is_not_read_is_refused_as_the_reading_says() -> io::Result<()> {
        let directory = TempDir::new()?;

        assert_eq!(
            load(&directory.path().join("missing.pdf")),
            Err(DraftRefusal::Unreadable)
        );
        assert_eq!(load(directory.path()), Err(DraftRefusal::NotAFile));
        Ok(())
    }
}
