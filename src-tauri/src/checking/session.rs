// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The checks the window shows, one for each of its tabs: the document of
//! each, to check it again as another profile, and the file it was read
//! from, to tell when a file is opened a second time.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use doc2einvoice_validation::{LinesError, XmlLines};

use super::document::Document;
use super::pages::PdfPages;
use crate::documents::{DocumentId, normalized};

/// A check held: the file it was read from, as [`normalized`] names it, and
/// the document read, cut into lines once its XML is looked at, and the pages
/// of the PDF it was embedded in once they are.
#[derive(Debug)]
struct Kept {
    path: PathBuf,
    document: Arc<Document>,
    lines: Arc<Lines>,
    pages: Arc<OnceLock<Option<PdfPages>>>,
}

/// The lines of a document, cut at the first look.
type Lines = OnceLock<Result<XmlLines, LinesError>>;

/// The checks that are held, each by the identifier of its document.
///
/// | Request                                       | Held afterwards                  |
/// |-----------------------------------------------|----------------------------------|
/// | a file is checked                             | its document, beside the others  |
/// | a file is refused                             | the checks held before, untouched |
/// | the file of a check held, by any path to it   | nothing new: the answer names    |
/// |                                               | that check; it is not read again |
/// | a check is let go: its tab was closed         | the others                       |
/// | a check again of one let go, or never held    | refused: nothing to check        |
///
/// Nothing is done under the lock but looking up, putting in and taking out:
/// a lock a failing thread left behind holds a table that is whole all the
/// same, and is taken up.
#[derive(Debug, Default)]
pub struct CheckSession(Mutex<BTreeMap<DocumentId, Kept>>);

impl CheckSession {
    /// The check held for the file at `path`, if there is one.
    #[must_use]
    pub fn open_at(&self, path: &Path) -> Option<DocumentId> {
        open_at(&self.checks(), &normalized(path))
    }

    /// Holds the document of a check read from the file at `path`, unless a
    /// check of the same file was held meanwhile: that one is named then,
    /// and the new one let go.
    ///
    /// # Errors
    ///
    /// The identifier of the check held for the same file.
    pub fn hold(
        &self,
        id: DocumentId,
        path: &Path,
        document: Arc<Document>,
    ) -> Result<(), DocumentId> {
        let path = normalized(path);
        let mut checks = self.checks();
        if let Some(open) = open_at(&checks, &path) {
            return Err(open);
        }
        checks.insert(
            id,
            Kept {
                path,
                document,
                lines: Arc::default(),
                pages: Arc::default(),
            },
        );
        Ok(())
    }

    /// The document of the check named, if it is held.
    #[must_use]
    pub fn document(&self, id: DocumentId) -> Option<Arc<Document>> {
        self.checks()
            .get(&id)
            .map(|kept| Arc::clone(&kept.document))
    }

    /// The file the check named was read from, and its document, if it is held.
    #[must_use]
    pub fn read_from(&self, id: DocumentId) -> Option<(PathBuf, Arc<Document>)> {
        self.checks()
            .get(&id)
            .map(|kept| (kept.path.clone(), Arc::clone(&kept.document)))
    }

    /// What `look` makes of the lines of the check named; none for one not
    /// held. They are cut outside the lock: a large document holds up nothing
    /// but its own view.
    pub fn with_lines<Seen>(
        &self,
        id: DocumentId,
        look: impl FnOnce(Result<&XmlLines, &LinesError>) -> Seen,
    ) -> Option<Seen> {
        let (document, lines) = self
            .checks()
            .get(&id)
            .map(|kept| (Arc::clone(&kept.document), Arc::clone(&kept.lines)))?;
        Some(look(
            lines
                .get_or_init(|| XmlLines::of(Arc::clone(&document.text)))
                .as_ref(),
        ))
    }

    /// What `look` makes of the pages of the PDF the invoice of the check
    /// named was embedded in; none for one not held, one of an XML file, and a
    /// PDF whose pages cannot be shown. They are read at the first look,
    /// outside the lock as the lines are.
    pub fn with_pages<Seen>(
        &self,
        id: DocumentId,
        look: impl FnOnce(&PdfPages) -> Seen,
    ) -> Option<Seen> {
        let (path, document, pages) = self.checks().get(&id).map(|kept| {
            (
                kept.path.clone(),
                Arc::clone(&kept.document),
                Arc::clone(&kept.pages),
            )
        })?;
        let pdf = document.pdf.as_ref()?;
        pages
            .get_or_init(|| PdfPages::of(path, pdf))
            .as_ref()
            .map(look)
    }

    /// Lets go of every check held: the window holds none of them any more.
    pub fn let_go_all(&self) {
        self.checks().clear();
    }

    /// Lets go of the check named: its tab was closed. One not held is left
    /// as it is.
    pub fn let_go(&self, id: DocumentId) {
        self.checks().remove(&id);
    }

    fn checks(&self) -> MutexGuard<'_, BTreeMap<DocumentId, Kept>> {
        self.0.lock().unwrap_or_else(|poisoned| {
            self.0.clear_poison();
            poisoned.into_inner()
        })
    }
}

fn open_at(checks: &BTreeMap<DocumentId, Kept>, path: &Path) -> Option<DocumentId> {
    checks
        .iter()
        .find(|(_, kept)| kept.path == path)
        .map(|(id, _)| *id)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io;
    use std::sync::Arc;

    use tempfile::TempDir;

    use super::CheckSession;
    use crate::checking::document::Document;
    use crate::documents::DocumentId;
    use crate::drafting::test_files::{PAGE_WITHOUT_TEXT, invoice_page, pdf_of};

    fn document(name: &str) -> Arc<Document> {
        Arc::new(Document {
            file_name: name.to_owned(),
            text: "".into(),
            marked: false,
            pdf: None,
        })
    }

    #[test]
    fn checks_are_held_beside_each_other_and_let_go_one_by_one() -> io::Result<()> {
        let directory = TempDir::new()?;
        let session = CheckSession::default();
        let first = DocumentId::next();
        let second = DocumentId::next();
        let first_path = directory.path().join("first.xml");
        let second_path = directory.path().join("second.xml");
        fs::write(&first_path, "")?;
        fs::write(&second_path, "")?;
        assert_eq!(
            session.hold(first, &first_path, document("first.xml")),
            Ok(())
        );
        assert_eq!(
            session.hold(second, &second_path, document("second.xml")),
            Ok(())
        );

        session.let_go(first);
        assert!(session.document(first).is_none());
        assert_eq!(
            session.document(second).map(|kept| kept.file_name.clone()),
            Some("second.xml".to_owned())
        );
        session.let_go(DocumentId::next());
        assert!(session.document(second).is_some());
        Ok(())
    }

    // Pages are had of a PDF alone, a scan included.
    #[test]
    fn the_pages_of_the_pdf_are_had_while_the_check_is_held() -> io::Result<()> {
        let directory = TempDir::new()?;
        let session = CheckSession::default();
        let of = |name: &str, pdf: Option<Vec<u8>>| -> io::Result<DocumentId> {
            let path = directory.path().join(name);
            fs::write(&path, "")?;
            let id = DocumentId::next();
            let document = Document {
                file_name: name.to_owned(),
                text: "".into(),
                marked: false,
                pdf: pdf.map(Arc::new),
            };
            assert_eq!(session.hold(id, &path, Arc::new(document)), Ok(()));
            Ok(id)
        };
        let count = |id| session.with_pages(id, |pages| (pages.sizes.len(), pages.text.len()));

        let page = invoice_page("RE-1");
        let both = of("a.pdf", Some(pdf_of(&[&page, PAGE_WITHOUT_TEXT])))?;
        assert_eq!(count(both), Some((2, 2)));
        assert_eq!(
            count(of("scan.pdf", Some(pdf_of(&[PAGE_WITHOUT_TEXT])))?),
            Some((1, 1))
        );
        assert_eq!(count(of("a.xml", None)?), None);
        assert_eq!(count(of("broken.pdf", Some(b"%PDF-1.7".to_vec()))?), None);
        session.let_go(both);
        assert_eq!(count(both), None);
        Ok(())
    }

    #[test]
    fn every_check_is_let_go_at_once() -> io::Result<()> {
        let directory = TempDir::new()?;
        let path = directory.path().join("invoice.xml");
        fs::write(&path, "")?;
        let session = CheckSession::default();
        let id = DocumentId::next();
        assert_eq!(session.hold(id, &path, document("invoice.xml")), Ok(()));
        session.let_go_all();
        assert!(session.document(id).is_none());
        assert_eq!(session.open_at(&path), None);
        Ok(())
    }

    #[test]
    fn a_file_checked_twice_is_held_once() -> io::Result<()> {
        let directory = TempDir::new()?;
        let path = directory.path().join("invoice.xml");
        fs::write(&path, "")?;
        let session = CheckSession::default();
        let first = DocumentId::next();
        assert_eq!(session.hold(first, &path, document("invoice.xml")), Ok(()));

        let detour = directory.path().join(".").join("invoice.xml");
        assert_eq!(session.open_at(&detour), Some(first));
        assert_eq!(
            session.hold(DocumentId::next(), &detour, document("invoice.xml")),
            Err(first)
        );
        Ok(())
    }
}
