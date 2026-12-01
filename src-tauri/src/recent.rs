// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The files opened last: a short list kept in the data folder of the
//! application, so that the user can open one of them again without the file
//! dialog. It stays on this computer. The interface is told the name of a
//! file and the folder it is in, the folder of the user written as `~`.
//!
//! Each entry keeps a number of its own for as long as it stands in the list,
//! so that a click on an entry the interface still shows opens that file,
//! even if the list changed meanwhile.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::file;

/// How many files the list keeps; the oldest goes when another comes.
pub const RECENT_LIMIT: usize = 10;

/// The name of the file the list is kept in, in the data folder.
pub const RECENT_FILE: &str = "recent.json";

/// The largest file of the list that is read. Ten entries take a few
/// kilobytes; anything much larger was not written by this program.
const RECENT_FILE_LIMIT_BYTES: u64 = 64 * 1024;

/// The ending of the file the list is written to before it takes the place
/// of the list, so that a list is never half written.
const PENDING_EXTENSION: &str = "pending";

/// What was done with a file: read as a PDF into a draft, or checked as XML.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RecentKind {
    /// A PDF a draft was read from.
    Pdf,
    /// An e-invoice in XML that was checked.
    Xml,
}

/// An entry as the interface sees it: names, and the path written short.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RecentEntry {
    /// The number of the entry, to open or forget it by.
    #[ts(type = "number")]
    pub id: u64,
    /// What was done with the file.
    pub kind: RecentKind,
    /// The name of the file, without its folder.
    pub file_name: String,
    /// The folder the file is in, written as the user knows it: inside the
    /// folder of the user as `~/...`, elsewhere in full.
    pub folder: String,
    /// The whole path of the file, written as the folder is.
    pub path: String,
    /// When the file was opened last, in seconds since 1970 (UTC).
    #[ts(type = "number")]
    pub opened_at: u64,
    /// The file is no longer there: it cannot be opened, only forgotten.
    pub missing: bool,
}

/// An entry as it is kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Kept {
    id: u64,
    kind: RecentKind,
    path: PathBuf,
    opened_at: u64,
}

/// The list as it is kept: newest first, and the number the next entry gets.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct List {
    next_id: u64,
    entries: Vec<Kept>,
}

impl List {
    /// The list as this program would have written it, whatever the file
    /// held.
    ///
    /// | Held                                         | Kept                           |
    /// |----------------------------------------------|--------------------------------|
    /// | entries newest first                         | as they are                    |
    /// | an entry with an empty path                  | left out                       |
    /// | the same file of the same kind twice         | the first, the newer one       |
    /// | the same file of another kind                | both                           |
    /// | two entries with the same number             | the first                      |
    /// | more entries than the limit                  | the first ten                  |
    /// | a next number not above every number held    | one above the highest          |
    fn sanitized(self) -> Self {
        let mut entries: Vec<Kept> = Vec::new();
        for entry in self.entries {
            let doubled = entries.iter().any(|kept| {
                kept.id == entry.id || (kept.kind == entry.kind && kept.path == entry.path)
            });
            if !entry.path.as_os_str().is_empty() && !doubled {
                entries.push(entry);
            }
        }
        entries.truncate(RECENT_LIMIT);
        let above = entries
            .iter()
            .map(|entry| entry.id.saturating_add(1))
            .max()
            .unwrap_or(0);
        Self {
            next_id: self.next_id.max(above),
            entries,
        }
    }

    /// The list after a file was opened.
    ///
    /// | Opened                                   | List                              |
    /// |------------------------------------------|-----------------------------------|
    /// | a file not in the list                   | it on top, with a new number      |
    /// | a file in the list as the same kind      | moved on top, its number kept,    |
    /// |                                          | the time new                      |
    /// | a file in the list as another kind       | a second entry on top             |
    /// | a new file into a full list              | it on top, the oldest gone        |
    fn noted(mut self, kind: RecentKind, path: PathBuf, opened_at: u64) -> Self {
        let place = self
            .entries
            .iter()
            .position(|entry| entry.kind == kind && entry.path == path);
        let id = if let Some(place) = place {
            self.entries.remove(place).id
        } else {
            let id = self.next_id;
            self.next_id = self.next_id.saturating_add(1);
            id
        };
        self.entries.insert(
            0,
            Kept {
                id,
                kind,
                path,
                opened_at,
            },
        );
        self.entries.truncate(RECENT_LIMIT);
        self
    }
}

/// The list of the files opened last, held while the program runs.
#[derive(Debug)]
pub struct RecentFiles {
    /// Where the list is kept; nothing is kept if the data folder is unknown.
    file: Option<PathBuf>,
    /// The folder of the user, written as `~` in the folders shown.
    home: Option<PathBuf>,
    list: Mutex<List>,
}

impl RecentFiles {
    /// The list kept in `file`, or an empty one if there is none, or none
    /// that can be read: a broken list is no reason to fail.
    ///
    /// The folder of the user is made canonical as the paths of the list
    /// are, so that it is found in them also where it is reached through a
    /// link (`/home` leading to `/var/home`) or written in other letter
    /// case; one that cannot be made canonical is taken as it is.
    #[must_use]
    pub fn load(file: Option<PathBuf>, home: Option<PathBuf>) -> Self {
        let list = file.as_deref().map(read_list).unwrap_or_default();
        let home = home.map(|home| fs::canonicalize(&home).unwrap_or(home));
        Self {
            file,
            home,
            list: Mutex::new(list),
        }
    }

    /// Notes that a file was opened, and keeps the list.
    ///
    /// The path is made canonical first, so that one file reached through a
    /// link or through `..` stands once. A path that cannot be made canonical
    /// is kept as it is.
    ///
    /// # Errors
    ///
    /// The error of writing the list. The list held is changed all the same.
    pub fn note(&self, kind: RecentKind, path: &Path) -> io::Result<()> {
        let path = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        self.change(|list| list.noted(kind, path, now()))
    }

    /// The entries, newest first, as the interface sees them.
    #[must_use]
    pub fn entries(&self) -> Vec<RecentEntry> {
        self.with_list(|list| {
            list.entries
                .iter()
                .map(|kept| entry_of(kept, self.home.as_deref()))
                .collect()
        })
        .unwrap_or_default()
    }

    /// The paths of the files in the list.
    #[must_use]
    pub fn paths(&self) -> Vec<PathBuf> {
        self.with_list(|list| {
            list.entries
                .iter()
                .map(|entry| entry.path.clone())
                .collect()
        })
        .unwrap_or_default()
    }

    /// The kind and path of the entry with this number, if it is in the list.
    #[must_use]
    pub fn path_of(&self, id: u64) -> Option<(RecentKind, PathBuf)> {
        self.with_list(|list| {
            list.entries
                .iter()
                .find(|entry| entry.id == id)
                .map(|entry| (entry.kind, entry.path.clone()))
        })
        .flatten()
    }

    /// Takes the entry with this number out of the list.
    ///
    /// # Errors
    ///
    /// The error of writing the list. The list held is changed all the same.
    pub fn forget(&self, id: u64) -> io::Result<()> {
        self.change(|mut list| {
            list.entries.retain(|entry| entry.id != id);
            list
        })
    }

    /// Empties the list.
    ///
    /// # Errors
    ///
    /// The error of writing the list. The list held is emptied all the same.
    pub fn forget_all(&self) -> io::Result<()> {
        self.change(|mut list| {
            list.entries.clear();
            list
        })
    }

    fn with_list<T>(&self, read: impl FnOnce(&List) -> T) -> Option<T> {
        self.list.lock().ok().map(|list| read(&list))
    }

    fn change(&self, change: impl FnOnce(List) -> List) -> io::Result<()> {
        let mut list = self
            .list
            .lock()
            .map_err(|_| io::Error::other("the list of recent files is poisoned"))?;
        *list = change(std::mem::take(&mut *list));
        match &self.file {
            Some(file) => write_list(file, &list),
            None => Ok(()),
        }
    }
}

/// The list kept in a file, or an empty one.
///
/// | The file                               | List                       |
/// |----------------------------------------|----------------------------|
/// | missing, or the folder missing         | empty                      |
/// | empty                                  | empty                      |
/// | not JSON, or JSON of another shape     | empty                      |
/// | larger than this program writes        | empty                      |
/// | a list                                 | the list, `sanitized`      |
fn read_list(path: &Path) -> List {
    file::read(path, RECENT_FILE_LIMIT_BYTES)
        .ok()
        .and_then(|read| serde_json::from_slice::<List>(&read.bytes).ok())
        .map(List::sanitized)
        .unwrap_or_default()
}

/// Writes the list: to a file beside it first, which then takes its place,
/// replacing the old one on every system. The folder is made if missing.
fn write_list(path: &Path, list: &List) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let pending = path.with_extension(PENDING_EXTENSION);
    let json = serde_json::to_vec_pretty(list).map_err(io::Error::other)?;
    fs::write(&pending, json)?;
    fs::rename(&pending, path)
}

/// The prefixes Windows writes before a canonical path: `\\?\C:\...` for
/// a drive, `\\?\UNC\server\share` for a share of the network. They say
/// nothing to the user.
const VERBATIM_PREFIX: &str = r"\\?\";
const VERBATIM_UNC_PREFIX: &str = r"\\?\UNC\";
/// How a share of the network is written without the prefix.
const UNC_PREFIX: &str = r"\\";

/// A path as the user writes it: without the prefix of a canonical path.
///
/// | Path                          | Written                 |
/// |-------------------------------|-------------------------|
/// | `\\?\C:\Users\a`             | `C:\Users\a`            |
/// | `\\?\UNC\server\share\x`       | `\\server\share\x`        |
/// | `/home/a`                     | `/home/a` (unchanged)   |
pub(crate) fn plain(path: &Path) -> String {
    let whole = path.to_string_lossy();
    if let Some(rest) = whole.strip_prefix(VERBATIM_UNC_PREFIX) {
        return format!("{UNC_PREFIX}{rest}");
    }
    whole
        .strip_prefix(VERBATIM_PREFIX)
        .unwrap_or(&whole)
        .to_owned()
}

/// The name of the last part of a path: of a file, or of a folder.
///
/// | Path                         | Name             |
/// |------------------------------|------------------|
/// | `/home/a/invoices`           | `invoices`       |
/// | `/` (the root)               | `/`              |
/// | `\\?\C:\` (a drive, Windows) | `C:\`            |
/// | none                         | empty            |
fn name_of(path: Option<&Path>) -> String {
    let Some(path) = path else {
        return String::new();
    };
    path.file_name()
        .map_or_else(|| plain(path), |name| name.to_string_lossy().into_owned())
}

/// The folder a file is in, as the user knows it.
///
/// | File                                  | Home        | Folder shown          |
/// |---------------------------------------|-------------|-----------------------|
/// | `/home/a/invoices/x.pdf`              | `/home/a`   | `~/invoices`          |
/// | `/home/a/x.pdf`                       | `/home/a`   | `~`                   |
/// | `/srv/share/x.pdf`                    | `/home/a`   | `/srv/share`          |
/// | `/home/ab/x.pdf` (a neighbour)        | `/home/a`   | `/home/ab`            |
/// | `/x.pdf`                              | any         | `/`                   |
/// | `\\?\C:\Users\a\x.pdf` (Windows)     | `C:\Users\a` | `~` (prefix ignored) |
/// | any                                   | unknown     | the folder in full    |
fn shown_folder(file: &Path, home: Option<&Path>) -> String {
    let Some(folder) = file.parent() else {
        return String::new();
    };
    let written = plain(folder);
    let folder = Path::new(&written);
    let home = home.map(plain);
    let inside = home
        .as_deref()
        .filter(|home| !home.is_empty())
        .and_then(|home| folder.strip_prefix(home).ok());
    match inside {
        Some(rest) if rest.as_os_str().is_empty() => HOME_SIGN.to_owned(),
        Some(rest) => Path::new(HOME_SIGN)
            .join(rest)
            .to_string_lossy()
            .into_owned(),
        None if folder.as_os_str().is_empty() => name_of(file.parent()),
        None => folder.to_string_lossy().into_owned(),
    }
}

/// The whole path of a file as the user knows it: its folder written as
/// [`shown_folder`] writes it, with the name of the file after it, joined
/// by the separator of the system.
fn shown_path(file: &Path, home: Option<&Path>) -> String {
    let folder = shown_folder(file, home);
    match file.file_name() {
        Some(name) => Path::new(&folder).join(name).to_string_lossy().into_owned(),
        None => folder,
    }
}

/// How the folder of the user is written.
const HOME_SIGN: &str = "~";

fn entry_of(kept: &Kept, home: Option<&Path>) -> RecentEntry {
    RecentEntry {
        id: kept.id,
        kind: kept.kind,
        file_name: name_of(Some(&kept.path)),
        folder: shown_folder(&kept.path, home),
        path: shown_path(&kept.path, home),
        opened_at: kept.opened_at,
        missing: !kept.path.is_file(),
    }
}

/// Seconds since 1970; a clock set before that counts as 1970.
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder inside the home, written with the separator of the system.
    fn short(rest: &str) -> String {
        Path::new(HOME_SIGN)
            .join(rest)
            .to_string_lossy()
            .into_owned()
    }

    fn kept(id: u64, kind: RecentKind, path: &str) -> Kept {
        Kept {
            id,
            kind,
            path: PathBuf::from(path),
            opened_at: id,
        }
    }

    fn paths(list: &List) -> Vec<String> {
        list.entries
            .iter()
            .map(|entry| entry.path.display().to_string())
            .collect()
    }

    #[test]
    fn a_kept_list_is_made_what_this_program_writes() {
        let list = List {
            next_id: 2,
            entries: vec![
                kept(5, RecentKind::Pdf, "a.pdf"),
                kept(6, RecentKind::Pdf, ""),
                kept(7, RecentKind::Pdf, "a.pdf"),
                kept(8, RecentKind::Xml, "a.pdf"),
                kept(5, RecentKind::Xml, "b.xml"),
            ],
        }
        .sanitized();
        assert_eq!(paths(&list), ["a.pdf", "a.pdf"]);
        assert_eq!(
            list.entries
                .iter()
                .map(|entry| entry.id)
                .collect::<Vec<_>>(),
            [5, 8]
        );
        assert_eq!(list.next_id, 9);
    }

    #[test]
    fn a_kept_list_longer_than_the_limit_keeps_the_newest() {
        let entries = (0..20)
            .map(|id| kept(id, RecentKind::Pdf, &format!("{id}.pdf")))
            .collect();
        let list = List {
            next_id: 20,
            entries,
        }
        .sanitized();
        assert_eq!(list.entries.len(), RECENT_LIMIT);
        assert_eq!(list.entries[0].path, PathBuf::from("0.pdf"));
    }

    #[test]
    fn a_new_file_comes_on_top_with_a_new_number() {
        let list = List::default()
            .noted(RecentKind::Pdf, PathBuf::from("a.pdf"), 1)
            .noted(RecentKind::Xml, PathBuf::from("b.xml"), 2);
        assert_eq!(paths(&list), ["b.xml", "a.pdf"]);
        assert_eq!(
            list.entries
                .iter()
                .map(|entry| entry.id)
                .collect::<Vec<_>>(),
            [1, 0]
        );
        assert_eq!(list.next_id, 2);
    }

    #[test]
    fn a_file_opened_again_moves_on_top_and_keeps_its_number() {
        let list = List::default()
            .noted(RecentKind::Pdf, PathBuf::from("a.pdf"), 1)
            .noted(RecentKind::Pdf, PathBuf::from("b.pdf"), 2)
            .noted(RecentKind::Pdf, PathBuf::from("a.pdf"), 3);
        assert_eq!(paths(&list), ["a.pdf", "b.pdf"]);
        assert_eq!(list.entries[0].id, 0);
        assert_eq!(list.entries[0].opened_at, 3);
        assert_eq!(list.next_id, 2);
    }

    #[test]
    fn the_same_file_as_another_kind_stands_twice() {
        let list = List::default()
            .noted(RecentKind::Pdf, PathBuf::from("a"), 1)
            .noted(RecentKind::Xml, PathBuf::from("a"), 2);
        assert_eq!(list.entries.len(), 2);
    }

    #[test]
    fn a_full_list_lets_the_oldest_go() {
        let mut list = List::default();
        for id in 0..=RECENT_LIMIT {
            list = list.noted(RecentKind::Pdf, PathBuf::from(format!("{id}.pdf")), 0);
        }
        assert_eq!(list.entries.len(), RECENT_LIMIT);
        assert!(!paths(&list).contains(&"0.pdf".to_owned()));
    }

    #[test]
    fn a_list_is_kept_and_read_again_in_a_folder_made_for_it() -> io::Result<()> {
        let folder = tempfile::tempdir()?;
        let opened = folder.path().join("invoice.pdf");
        fs::write(&opened, b"%PDF")?;
        let file = folder.path().join("data").join(RECENT_FILE);

        let recent = RecentFiles::load(Some(file.clone()), None);
        recent.note(RecentKind::Pdf, &opened)?;
        let again = RecentFiles::load(Some(file.clone()), None);
        let entries = again.entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].file_name, "invoice.pdf");
        assert!(!entries[0].missing);
        assert!(!file.with_extension(PENDING_EXTENSION).exists());

        fs::remove_file(&opened)?;
        assert!(again.entries()[0].missing);
        assert!(again.path_of(entries[0].id).is_some());

        again.forget(entries[0].id)?;
        assert!(RecentFiles::load(Some(file), None).entries().is_empty());
        Ok(())
    }

    #[test]
    fn a_file_reached_by_another_way_stands_once() -> io::Result<()> {
        let folder = tempfile::tempdir()?;
        let real = folder.path().join("real.pdf");
        fs::write(&real, b"%PDF")?;
        let other = folder.path().join("sub").join("..").join("real.pdf");
        fs::create_dir(folder.path().join("sub"))?;

        let recent = RecentFiles::load(None, None);
        recent.note(RecentKind::Pdf, &real)?;
        recent.note(RecentKind::Pdf, &other)?;
        assert_eq!(recent.entries().len(), 1);
        Ok(())
    }

    #[test]
    fn a_file_at_the_root_names_the_root_as_its_folder() {
        assert_eq!(name_of(Some(Path::new("/"))), "/");
        assert_eq!(name_of(Some(Path::new("/home/invoices"))), "invoices");
        assert_eq!(name_of(None), "");
    }

    #[test]
    fn a_path_is_written_as_its_folder_with_the_name_after_it() {
        let home = Some(Path::new("/home/a"));
        assert_eq!(
            shown_path(Path::new("/home/a/invoices/x.pdf"), home),
            Path::new(&short("invoices"))
                .join("x.pdf")
                .to_string_lossy()
        );
        assert_eq!(
            shown_path(Path::new("/x.pdf"), home),
            Path::new("/").join("x.pdf").to_string_lossy()
        );
    }

    #[test]
    fn a_folder_inside_the_home_is_written_short() {
        let home = Some(Path::new("/home/a"));
        let shown = |file: &str| shown_folder(Path::new(file), home);
        assert_eq!(shown("/home/a/invoices/x.pdf"), short("invoices"));
        assert_eq!(shown("/home/a/x.pdf"), "~");
        assert_eq!(shown("/srv/share/x.pdf"), "/srv/share");
        assert_eq!(shown("/home/ab/x.pdf"), "/home/ab");
        assert_eq!(shown("/x.pdf"), "/");
        assert_eq!(shown_folder(Path::new("/srv/x.pdf"), None), "/srv");
    }

    #[test]
    fn a_canonical_path_is_written_without_its_prefix() {
        assert_eq!(plain(Path::new(r"\\?\C:\Users\a")), r"C:\Users\a");
        assert_eq!(
            plain(Path::new(r"\\?\UNC\server\share\x")),
            r"\\server\share\x"
        );
        assert_eq!(plain(Path::new("/home/a")), "/home/a");
    }

    #[test]
    fn a_home_reached_through_a_link_is_written_short() -> io::Result<()> {
        let folder = tempfile::tempdir()?;
        let real = folder.path().join("real");
        fs::create_dir_all(real.join("invoices"))?;
        let opened = real.join("invoices").join("x.pdf");
        fs::write(&opened, b"%PDF")?;
        // The home named by another way than its canonical one.
        let home = real.join("invoices").join("..");
        let recent = RecentFiles::load(None, Some(home));
        recent.note(RecentKind::Pdf, &opened)?;
        assert_eq!(recent.entries()[0].folder, short("invoices"));
        Ok(())
    }

    // Only Windows reads a drive as the root of a path.
    #[cfg(windows)]
    #[test]
    fn a_file_on_a_drive_names_the_drive_as_its_folder() {
        assert_eq!(name_of(Some(Path::new(r"\\?\C:\"))), r"C:\");
    }

    #[test]
    fn a_broken_list_is_read_as_an_empty_one() -> io::Result<()> {
        let folder = tempfile::tempdir()?;
        for content in [&b""[..], b"not json", b"{\"other\": 1}", b"[1, 2]"] {
            let file = folder.path().join(RECENT_FILE);
            fs::write(&file, content)?;
            assert!(RecentFiles::load(Some(file), None).entries().is_empty());
        }
        let missing = folder.path().join("missing").join(RECENT_FILE);
        assert!(RecentFiles::load(Some(missing), None).entries().is_empty());
        Ok(())
    }

    #[test]
    fn a_list_larger_than_this_program_writes_is_not_read() -> io::Result<()> {
        let folder = tempfile::tempdir()?;
        let file = folder.path().join(RECENT_FILE);
        let padding = " ".repeat(usize::try_from(RECENT_FILE_LIMIT_BYTES).unwrap_or(0));
        let json = format!(
            "{{\"nextId\":1,{padding}\"entries\":[{{\"id\":0,\"kind\":\"pdf\",\"path\":\"a.pdf\",\"openedAt\":0}}]}}"
        );
        fs::write(&file, json)?;
        assert!(RecentFiles::load(Some(file), None).entries().is_empty());
        Ok(())
    }

    #[test]
    fn a_list_without_a_place_to_keep_it_is_held_all_the_same() -> io::Result<()> {
        let recent = RecentFiles::load(None, None);
        recent.note(RecentKind::Xml, Path::new("missing.xml"))?;
        assert_eq!(recent.entries().len(), 1);
        recent.forget_all()?;
        assert!(recent.entries().is_empty());
        Ok(())
    }

    #[test]
    fn a_list_that_cannot_be_written_is_held_all_the_same() -> io::Result<()> {
        let folder = tempfile::tempdir()?;
        // A file where the folder of the list would have to be.
        let blocked = folder.path().join("blocked");
        fs::write(&blocked, b"")?;
        let recent = RecentFiles::load(Some(blocked.join(RECENT_FILE)), None);
        assert!(recent.note(RecentKind::Pdf, Path::new("a.pdf")).is_err());
        assert_eq!(recent.entries().len(), 1);
        Ok(())
    }
}
