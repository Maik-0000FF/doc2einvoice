// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Small pictures of the first page of the PDFs opened last, for the list of
//! the start page. A picture is drawn as the pages of a draft are, kept in
//! the cache folder of the application, and drawn anew when the file
//! changed. Pictures of files no longer in the list are taken away.

use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use crate::drafting::document;
use crate::drafting::pages::{self, Original};
use crate::file;

/// The address scheme the window loads the pictures from: `preview`, reached
/// as `preview://localhost/<entry>/<width>` or, on Windows, as
/// `http://preview.localhost/...`. The content security policy names both.
pub const PREVIEW_SCHEME: &str = "preview";

/// The widest picture drawn, in pixels. The start page shows it 48 pixels
/// wide; this is enough for screens of four times that density.
pub const PREVIEW_MAX_WIDTH: u32 = 192;

/// The folder in the cache folder the pictures are kept in.
pub const PREVIEW_FOLDER: &str = "previews";

/// The ending of a kept picture.
const PREVIEW_EXTENSION: &str = "png";

/// What parts the name of a kept picture: the key of the file and the width.
const NAME_SEPARATOR: char = '-';

/// The pictures kept for the files opened last.
#[derive(Debug)]
pub struct Previews {
    /// Where they are kept; nothing is kept if the cache folder is unknown.
    folder: Option<PathBuf>,
}

impl Previews {
    /// The pictures kept in `folder`.
    #[must_use]
    pub fn new(folder: Option<PathBuf>) -> Self {
        Self { folder }
    }

    /// A picture of the first page of a PDF, `width` pixels wide, as PNG:
    /// the kept one if the file did not change since, else drawn and kept.
    ///
    /// | The file                                   | Picture                     |
    /// |--------------------------------------------|-----------------------------|
    /// | a PDF, a picture kept for it at that width | the kept one, not drawn     |
    /// | a PDF, none kept, or the file changed      | drawn, kept                 |
    /// | a width of 0                               | none                        |
    /// | a width beyond the widest                  | drawn at the widest         |
    /// | gone, not a PDF, or beyond what is read    | none                        |
    /// | a picture that cannot be kept              | drawn all the same          |
    #[must_use]
    pub fn picture(&self, file: &Path, width: u32) -> Option<Vec<u8>> {
        if width == 0 {
            return None;
        }
        let width = width.min(PREVIEW_MAX_WIDTH);
        let kept = self
            .folder
            .as_deref()
            .zip(key_of(file))
            .map(|(folder, key)| folder.join(name_of(&key, width)));
        if let Some(picture) = kept.as_deref().and_then(|kept| fs::read(kept).ok()) {
            return Some(picture);
        }
        let read = file::read(file, document::largest_bytes()).ok()?;
        let original = Original::of(file.to_path_buf(), Arc::new(read.bytes))?;
        let picture = pages::draw(&original, 0, width).ok()?;
        if let Some(kept) = kept {
            // A picture that cannot be kept is drawn again next time.
            let _kept = keep(&kept, &picture);
        }
        Some(picture)
    }

    /// Takes away the pictures of files that are not among `files`, and those
    /// of files that changed since.
    pub fn keep_only(&self, files: &[PathBuf]) {
        let Some(folder) = self.folder.as_deref() else {
            return;
        };
        let Ok(kept) = fs::read_dir(folder) else {
            return;
        };
        let keys: Vec<String> = files.iter().filter_map(|file| key_of(file)).collect();
        for picture in kept.flatten() {
            let name = picture.file_name();
            let key = name.to_string_lossy();
            let key = key.split(NAME_SEPARATOR).next().unwrap_or_default();
            if !keys.iter().any(|kept| kept == key) {
                // A picture that cannot be taken away is taken next time.
                let _gone = fs::remove_file(picture.path());
            }
        }
    }
}

/// What names a file as it is now: its path, size and time of change. A file
/// that changed gets another key, so its old picture is not shown.
fn key_of(file: &Path) -> Option<String> {
    let metadata = fs::metadata(file).ok()?;
    let changed = metadata
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_nanos();
    let mut hasher = DefaultHasher::new();
    (file, metadata.len(), changed).hash(&mut hasher);
    Some(format!("{:016x}", hasher.finish()))
}

fn name_of(key: &str, width: u32) -> String {
    format!("{key}{NAME_SEPARATOR}{width}.{PREVIEW_EXTENSION}")
}

/// Writes a picture beside its place first, then puts it there, so that a
/// picture is never half written. The folder is made if missing.
fn keep(path: &Path, picture: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let pending = path.with_extension("pending");
    fs::write(&pending, picture)?;
    fs::rename(&pending, path)
}

/// The entry and width a picture is asked for with, from the path of its
/// address: two whole numbers, separated by `/`, which may come encoded as
/// `%2F`.
///
/// | Path             | Request             |
/// |------------------|---------------------|
/// | `/7/96`          | entry 7, 96 wide    |
/// | `/7%2F96`        | the same            |
/// | `/7`, `/7/96/1`  | none                |
/// | `/x/96`, `/7/-1` | none                |
#[must_use]
pub fn request_of(path: &str) -> Option<(u64, u32)> {
    let decoded = percent_encoding::percent_decode_str(path)
        .decode_utf8()
        .ok()?;
    let parts: Vec<&str> = decoded.trim_start_matches('/').split('/').collect();
    let [entry, width] = parts.as_slice() else {
        return None;
    };
    let whole = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    if !whole(entry) || !whole(width) {
        return None;
    }
    Some((entry.parse().ok()?, width.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;

    /// A PDF of one page of an invoice, as the tests of the drafts read them.
    fn a_pdf() -> Vec<u8> {
        use crate::drafting::test_files::{invoice_page, pdf_of};
        pdf_of(&[&invoice_page("1")])
    }

    #[test]
    fn a_picture_is_drawn_once_and_then_kept() -> io::Result<()> {
        let folder = tempfile::tempdir()?;
        let file = folder.path().join("invoice.pdf");
        fs::write(&file, a_pdf())?;
        let previews = Previews::new(Some(folder.path().join(PREVIEW_FOLDER)));

        let drawn = previews.picture(&file, 96);
        assert!(drawn.is_some());
        let kept: Vec<_> = fs::read_dir(folder.path().join(PREVIEW_FOLDER))?.collect();
        assert_eq!(kept.len(), 1);
        assert_eq!(previews.picture(&file, 96), drawn);
        Ok(())
    }

    #[test]
    fn no_picture_without_a_pdf_or_a_width() -> io::Result<()> {
        let folder = tempfile::tempdir()?;
        let text = folder.path().join("invoice.xml");
        fs::write(&text, b"<Invoice/>")?;
        let previews = Previews::new(None);
        assert!(previews.picture(&text, 96).is_none());
        assert!(
            previews
                .picture(&folder.path().join("gone.pdf"), 96)
                .is_none()
        );
        let pdf = folder.path().join("invoice.pdf");
        fs::write(&pdf, a_pdf())?;
        assert!(previews.picture(&pdf, 0).is_none());
        assert!(previews.picture(&pdf, 96).is_some());
        Ok(())
    }

    #[test]
    fn the_pictures_of_files_left_out_are_taken_away() -> io::Result<()> {
        let folder = tempfile::tempdir()?;
        let kept = folder.path().join("kept.pdf");
        let left = folder.path().join("left.pdf");
        fs::write(&kept, a_pdf())?;
        fs::write(&left, a_pdf())?;
        let previews = Previews::new(Some(folder.path().join(PREVIEW_FOLDER)));
        let _ = previews.picture(&kept, 48);
        let _ = previews.picture(&left, 48);

        previews.keep_only(std::slice::from_ref(&kept));
        let names: Vec<_> = fs::read_dir(folder.path().join(PREVIEW_FOLDER))?
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, [name_of(&key_of(&kept).unwrap_or_default(), 48)]);
        Ok(())
    }

    #[test]
    fn the_address_names_an_entry_and_a_width() {
        assert_eq!(request_of("/7/96"), Some((7, 96)));
        assert_eq!(request_of("/7%2F96"), Some((7, 96)));
        assert_eq!(request_of("/7"), None);
        assert_eq!(request_of("/7/96/1"), None);
        assert_eq!(request_of("/x/96"), None);
        assert_eq!(request_of("/7/-1"), None);
    }
}
