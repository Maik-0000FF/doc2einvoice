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
/// gone, so that two ways to the same file name it alike. A path that cannot
/// be followed, as of a file not written yet, is taken as it is, made
/// absolute where it can be.
#[must_use]
pub fn normalized(path: &Path) -> PathBuf {
    path.canonicalize()
        .or_else(|_| std::path::absolute(path))
        .unwrap_or_else(|_| path.to_path_buf())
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

    use tempfile::TempDir;

    use super::{DocumentId, same_file};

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
