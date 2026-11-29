// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Loading the file a user chose into memory, as the text of an invoice.

use std::path::Path;

use super::outcome::Refusal;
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    /// The name of the file, without its directory.
    pub file_name: String,
    /// The content of the file.
    pub text: String,
}

/// Reads the file at the given path as text. What a path may lead to is
/// told beside [`file::read`]; a file is read up to [`MAX_DOCUMENT_BYTES`].
///
/// | File                                           | Result                       |
/// |------------------------------------------------|------------------------------|
/// | in UTF-8                                       | the document                 |
/// | the same with a byte order mark in front       | the document without it      |
/// | empty                                          | the document, with no text   |
/// | in another encoding (Latin-1, UTF-16)          | refused: not UTF-8           |
/// | not read                                       | refused, as the reading says |
///
/// Whether the content is an invoice is not decided here.
///
/// # Errors
///
/// Returns the [`Refusal`] that says why the file was not read.
pub fn load(path: &Path) -> Result<Document, Refusal> {
    let read = file::read(path, MAX_DOCUMENT_BYTES)?;
    let mut text = String::from_utf8(read.bytes).map_err(|_| Refusal::NotUtf8)?;
    if text.starts_with(BYTE_ORDER_MARK) {
        text.drain(..BYTE_ORDER_MARK.len_utf8());
    }
    Ok(Document {
        file_name: read.file_name,
        text,
    })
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

    use tempfile::TempDir;

    use super::{Document, MAX_DOCUMENT_BYTES, load};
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
                text: TEXT.to_owned(),
            })
        );
        Ok(())
    }

    #[test]
    fn a_byte_order_mark_is_not_part_of_the_document() -> io::Result<()> {
        let directory = TempDir::new()?;
        let path = written(&directory, format!("\u{FEFF}{TEXT}").as_bytes())?;

        assert_eq!(
            load(&path).map(|document| document.text),
            Ok(TEXT.to_owned())
        );
        Ok(())
    }

    #[test]
    fn an_empty_file_is_a_document_without_text() -> io::Result<()> {
        let directory = TempDir::new()?;
        let path = written(&directory, b"")?;

        assert_eq!(load(&path).map(|document| document.text), Ok(String::new()));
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
