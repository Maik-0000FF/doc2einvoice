// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Loading the file a user chose into memory, as the text of an invoice.

use std::borrow::Cow;
use std::fmt;
use std::path::Path;
use std::sync::Arc;

use doc2einvoice_pdf::PdfError;

use super::embedded::{self, Embedded};
use super::outcome::Refusal;
use crate::drafting::document::{PDF_EXTENSION, largest_bytes};
use crate::file::{self, FileRefusal};

/// The largest file that is read. An invoice with its attachments embedded is
/// a few megabytes; what is far larger is not an invoice, and reading it would
/// only exhaust the memory.
pub const MAX_DOCUMENT_BYTES: u64 = 32 * 1024 * 1024;

/// The extension of the files that hold an invoice. The file dialog offers
/// files of this kind, and inside a directory only these are checked.
pub const INVOICE_EXTENSION: &str = "xml";

/// The mark some editors put in front of a text in UTF-8. It is not part of
/// the document.
const BYTE_ORDER_MARK: char = '\u{FEFF}';

/// A file read into memory.
#[derive(Clone, PartialEq, Eq)]
pub struct Document {
    /// The name of the file, without its directory.
    pub file_name: String,
    /// The invoice: the content of the file, or of the one embedded in it.
    pub text: Arc<str>,
    /// Whether the file had the mark of UTF-8 in front, which the text leaves
    /// out. Of an e-invoice embedded in a PDF that is not told: the PDF, kept
    /// beside it, holds it as it was.
    pub marked: bool,
    /// The PDF it was embedded in, as it was read: its pages may show
    /// something else, and are shown beside it to compare the two.
    pub pdf: Option<Arc<Vec<u8>>>,
}

/// The bytes of a file that holds a text, with the mark of UTF-8 in front where
/// it had one: only then is the text copied, which may take megabytes.
#[must_use]
pub fn bytes_of(text: &str, marked: bool) -> Cow<'_, [u8]> {
    if !marked {
        return Cow::Borrowed(text.as_bytes());
    }
    let mut bytes = Vec::with_capacity(length_of(text, marked));
    bytes.extend(BYTE_ORDER_MARK.to_string().as_bytes());
    bytes.extend(text.as_bytes());
    Cow::Owned(bytes)
}

/// How many bytes such a file has.
#[must_use]
pub const fn length_of(text: &str, marked: bool) -> usize {
    text.len()
        + if marked {
            BYTE_ORDER_MARK.len_utf8()
        } else {
            0
        }
}

/// Whether the bytes of a file begin with the mark of UTF-8.
#[must_use]
pub fn is_marked(bytes: &[u8]) -> bool {
    bytes.starts_with(BYTE_ORDER_MARK.to_string().as_bytes())
}

/// Without the content: it takes megabytes.
impl fmt::Debug for Document {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Document")
            .field("file_name", &self.file_name)
            .field("text", &self.text.len())
            .field("marked", &self.marked)
            .field("pdf", &self.pdf.as_ref().map(|pdf| pdf.len()))
            .finish()
    }
}

/// Reads the invoice at the given path as text: an XML file, or a PDF an
/// invoice is embedded in ([`embedded::find`]), told by what it begins with.
/// What a path may lead to is told beside [`file::read`]; an XML file is read
/// up to [`MAX_DOCUMENT_BYTES`], a PDF as large as for a draft.
///
/// | File                                           | Result                       |
/// |------------------------------------------------|------------------------------|
/// | in UTF-8                                       | the document                 |
/// | the same with a byte order mark in front       | the document without it      |
/// | empty                                          | the document, with no text   |
/// | in another encoding (Latin-1, UTF-16)          | refused: not UTF-8           |
/// | a PDF an invoice is embedded in                | that invoice                 |
/// | a PDF without one, or with one that is not     | refused, saying so           |
/// | checked                                        |                              |
/// | a PDF that needs a password, or is damaged     | refused, saying so           |
/// | not read                                       | refused, as the reading says |
///
/// Whether the content is an invoice is not decided here.
///
/// # Errors
///
/// Returns the [`Refusal`] that says why the file was not read.
pub fn load(path: &Path) -> Result<Document, Refusal> {
    let named_pdf = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case(PDF_EXTENSION));
    let read = file::read(path, largest_bytes()).map_err(|refusal| match refusal {
        // Not opened, so told apart by its name alone.
        FileRefusal::TooLarge { .. } if !named_pdf => TOO_LARGE,
        refusal => refusal.into(),
    })?;
    if embedded::is_pdf(&read.bytes) {
        return Ok(Document {
            text: of_pdf(&read.bytes)?.into(),
            file_name: read.file_name,
            marked: false,
            pdf: Some(Arc::new(read.bytes)),
        });
    }
    if read.bytes.len() as u64 > MAX_DOCUMENT_BYTES {
        return Err(TOO_LARGE);
    }
    let marked = is_marked(&read.bytes);
    Ok(Document {
        text: text_of(read.bytes)?.into(),
        file_name: read.file_name,
        marked,
        pdf: None,
    })
}

const TOO_LARGE: Refusal = Refusal::TooLarge {
    limit_bytes: MAX_DOCUMENT_BYTES,
};

/// The text of an invoice in UTF-8, without the mark in front.
///
/// # Errors
///
/// Refused where it is not in UTF-8.
pub fn text_of(bytes: Vec<u8>) -> Result<String, Refusal> {
    let mut text = String::from_utf8(bytes).map_err(|_| Refusal::NotUtf8)?;
    if text.starts_with(BYTE_ORDER_MARK) {
        text.drain(..BYTE_ORDER_MARK.len_utf8());
    }
    Ok(text)
}

/// The invoice embedded in a PDF.
fn of_pdf(bytes: &[u8]) -> Result<String, Refusal> {
    match embedded::find(bytes) {
        Ok(Embedded::Invoice(text)) => Ok(text),
        Ok(Embedded::Unfit(note)) => Err(note.into()),
        Ok(Embedded::Nothing) => Err(Refusal::NoEmbeddedInvoice),
        Err(PdfError::Encrypted) => Err(Refusal::EncryptedPdf),
        Err(_) => Err(Refusal::DamagedPdf),
    }
}

/// Why a file was not read, as a check names it.
impl From<FileRefusal> for Refusal {
    fn from(refusal: FileRefusal) -> Self {
        match refusal {
            FileRefusal::NotAFile => Self::NotAFile,
            FileRefusal::Unreadable => Self::Unreadable,
            FileRefusal::TooLarge { limit_bytes } => Self::TooLarge { limit_bytes },
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs::{self, File};
    use std::io;
    use std::path::Path;
    use std::sync::Arc;

    use tempfile::TempDir;

    use super::{Document, MAX_DOCUMENT_BYTES, bytes_of, load};
    use crate::checking::embedded::testing::{EN16931, ZUGFERD_1, cii, pdf_with};
    use crate::checking::outcome::Refusal;

    const NAME: &str = "invoice.xml";
    const TEXT: &str = "<Invoice>ä</Invoice>";

    fn written(directory: &TempDir, content: &[u8]) -> io::Result<std::path::PathBuf> {
        let path = directory.path().join(NAME);
        fs::write(&path, content)?;
        Ok(path)
    }

    /// A file of the given size that occupies no space on the disk.
    fn sparse(path: &Path, bytes: u64) -> io::Result<()> {
        File::create(path)?.set_len(bytes)
    }

    #[test]
    fn a_file_in_utf8_is_read_with_its_name() -> io::Result<()> {
        let directory = TempDir::new()?;
        let path = written(&directory, TEXT.as_bytes())?;

        assert_eq!(
            load(&path),
            Ok(Document {
                file_name: NAME.to_owned(),
                text: TEXT.into(),
                marked: false,
                pdf: None,
            })
        );
        Ok(())
    }

    /// Told by what it holds, not by its name.
    #[test]
    fn the_invoice_embedded_in_a_pdf_is_the_document() -> io::Result<()> {
        let directory = TempDir::new()?;
        let invoice = cii(EN16931);
        let pdf = pdf_with(&[("factur-x.xml", invoice.as_bytes())]);
        let path = written(&directory, &pdf)?;
        assert_eq!(
            load(&path),
            Ok(Document {
                file_name: NAME.to_owned(),
                text: invoice.into(),
                marked: false,
                pdf: Some(Arc::new(pdf)),
            })
        );
        let path = written(&directory, &pdf_with(&[]))?;
        assert_eq!(load(&path), Err(Refusal::NoEmbeddedInvoice));
        let path = written(&directory, &pdf_with(&[("a.xml", ZUGFERD_1.as_bytes())]))?;
        assert_eq!(load(&path), Err(Refusal::Zugferd1));
        let path = written(&directory, b"%PDF-1.7 and nothing more")?;
        assert_eq!(load(&path), Err(Refusal::DamagedPdf));
        Ok(())
    }

    /// The XML is given back as the file held it, the mark in front with it.
    #[test]
    fn the_xml_of_a_document_is_that_of_its_file() -> io::Result<()> {
        let directory = TempDir::new()?;
        for held in [TEXT.to_owned(), format!("\u{FEFF}{TEXT}")] {
            let path = written(&directory, held.as_bytes())?;
            assert_eq!(
                load(&path).map(|document| bytes_of(&document.text, document.marked).into_owned()),
                Ok(held.into_bytes())
            );
        }
        Ok(())
    }

    #[test]
    fn a_byte_order_mark_is_not_part_of_the_document() -> io::Result<()> {
        let directory = TempDir::new()?;
        let path = written(&directory, format!("\u{FEFF}{TEXT}").as_bytes())?;

        assert_eq!(load(&path).map(|document| document.text), Ok(TEXT.into()));
        Ok(())
    }

    #[test]
    fn an_empty_file_is_a_document_without_text() -> io::Result<()> {
        let directory = TempDir::new()?;
        let path = written(&directory, b"")?;

        assert_eq!(load(&path).map(|document| document.text), Ok("".into()));
        Ok(())
    }

    #[test]
    fn the_size_limit_itself_is_allowed_and_one_byte_more_is_not() -> io::Result<()> {
        let directory = TempDir::new()?;
        let path = directory.path().join(NAME);

        sparse(&path, MAX_DOCUMENT_BYTES)?;
        assert!(load(&path).is_ok());

        sparse(&path, MAX_DOCUMENT_BYTES + 1)?;
        assert_eq!(
            load(&path),
            Err(Refusal::TooLarge {
                limit_bytes: MAX_DOCUMENT_BYTES
            })
        );
        Ok(())
    }

    #[test]
    fn a_directory_is_not_a_file() -> io::Result<()> {
        let directory = TempDir::new()?;

        assert_eq!(load(directory.path()), Err(Refusal::NotAFile));
        Ok(())
    }

    #[test]
    fn what_does_not_exist_is_not_readable() -> io::Result<()> {
        let directory = TempDir::new()?;

        assert_eq!(
            load(&directory.path().join("missing.xml")),
            Err(Refusal::Unreadable)
        );
        Ok(())
    }

    #[test]
    fn another_encoding_is_refused() -> io::Result<()> {
        let directory = TempDir::new()?;
        // "ä" in Latin-1, and a text in UTF-16 with its byte order mark.
        let latin1 = written(&directory, b"<Invoice>\xE4</Invoice>")?;
        assert_eq!(load(&latin1), Err(Refusal::NotUtf8));

        let utf16 = written(&directory, b"\xFF\xFE<\x00I\x00")?;
        assert_eq!(load(&utf16), Err(Refusal::NotUtf8));
        Ok(())
    }
}
