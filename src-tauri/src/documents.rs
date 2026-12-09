// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! What names an open document, a draft or a check, and how its file is
//! told apart from the files of the others.
//!
//! Drafts and checks are named from one count: every document the window
//! holds has a name no other has, whatever kind it is, so that the window
//! keeps one list of what is open and closes each the same way.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// The number the first document is named by.
const FIRST_NUMBER: u64 = 1;

/// The count of the documents named since the program started.
static NAMED: AtomicU64 = AtomicU64::new(FIRST_NUMBER);

/// The identifier of an open document, a draft or a check, from the moment a
/// file was chosen for it until its tab is closed.
///
/// It counts the files chosen since the program started. The interface holds
/// it as a number of JavaScript, which is exact up to 2^53: far more files
/// than are ever chosen in one run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DocumentId(u64);

impl DocumentId {
    /// A name no document was given before in this run.
    #[must_use]
    pub fn next() -> Self {
        Self(NAMED.fetch_add(1, Ordering::Relaxed))
    }

    /// The identifier the interface was given as a number.
    #[must_use]
    pub const fn from_number(number: u64) -> Self {
        Self(number)
    }

    /// The identifier as the interface is given it.
    #[must_use]
    pub const fn number(self) -> u64 {
        self.0
    }
}

/// The path a file is told apart by: with links followed and `.` and `..`
/// gone, so that two ways to the same file name it alike, before it is
/// written and after.
///
/// | The path                                  | Told apart by               |
/// | ----------------------------------------- | --------------------------- |
/// | of a file that is there                   | the file, links followed    |
/// | of a file not written yet, in a folder    | the folder, links followed, |
/// | that is there, also a bare name in the    | with the name of the file:  |
/// | folder worked in                          | the same once it is written |
/// | of a link that leads nowhere              | the same: the link, not     |
/// |                                           | followed                    |
/// | of a file in a folder that is not there,  | as it is, made absolute     |
/// | or ending in `..`                         | where it can be             |
#[must_use]
pub fn normalized(path: &Path) -> PathBuf {
    if let Ok(followed) = path.canonicalize() {
        return followed;
    }
    let folder = match path.parent() {
        Some(folder) if folder.as_os_str().is_empty() => Some(Path::new(".")),
        folder => folder,
    };
    if let (Some(folder), Some(name)) = (folder, path.file_name())
        && let Ok(folder) = folder.canonicalize()
    {
        return folder.join(name);
    }
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Whether two paths lead to the same file, as [`normalized`] tells them.
#[must_use]
pub fn same_file(one: &Path, other: &Path) -> bool {
    normalized(one) == normalized(other)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io;
    use std::path::Path;

    use tempfile::TempDir;

    use super::{DocumentId, normalized, same_file};

    // The table of normalized, row by row.
    #[test]
    fn a_file_is_told_apart_alike_before_it_is_written_and_after() -> io::Result<()> {
        let folder = TempDir::new()?;
        let inner = folder.path().join("inner");
        fs::create_dir(&inner)?;
        let roundabout = inner.join("..").join("inner").join("new.d2e");
        let before = normalized(&roundabout);
        fs::write(inner.join("new.d2e"), b"")?;
        assert_eq!(before, normalized(&roundabout));
        assert_eq!(before, inner.canonicalize()?.join("new.d2e"));
        let nowhere = folder.path().join("gone").join("new.d2e");
        assert_eq!(normalized(&nowhere), nowhere);
        // A bare name lies in the folder worked in.
        let bare = Path::new("not-written-yet.d2e");
        assert_eq!(
            normalized(bare),
            std::env::current_dir()?.canonicalize()?.join(bare)
        );
        Ok(())
    }

    #[test]
    fn every_document_is_named_once() {
        let first = DocumentId::next();
        let second = DocumentId::next();
        assert_ne!(first, second);
        assert_eq!(DocumentId::from_number(first.number()), first);
    }

    #[test]
    fn two_ways_to_one_file_are_the_same_file() -> io::Result<()> {
        let directory = TempDir::new()?;
        let file = directory.path().join("invoice.pdf");
        fs::write(&file, b"%PDF")?;
        let detour = directory.path().join(".").join("invoice.pdf");
        assert!(same_file(&file, &detour));
        assert!(!same_file(&file, &directory.path().join("other.pdf")));
        // A file not written yet is told by its path alone.
        let unwritten = directory.path().join("new.d2e");
        assert!(same_file(&unwritten, &unwritten));
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn a_link_leads_to_the_file_it_names() -> io::Result<()> {
        let directory = TempDir::new()?;
        let file = directory.path().join("invoice.pdf");
        fs::write(&file, b"%PDF")?;
        let link = directory.path().join("link.pdf");
        std::os::unix::fs::symlink(&file, &link)?;
        assert!(same_file(&file, &link));
        Ok(())
    }
}
