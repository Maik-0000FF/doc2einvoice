// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The backups of the draft held, written by themselves while it has changes
//! that are not saved, so that a program that ends without asking (a crash,
//! power lost) loses at most the last minutes of work.
//!
//! A backup is a draft file (`saved`) with a note beside it: the name it is
//! offered under and the draft file the draft was saved to, if it was. Both
//! lie in a folder of their own in the data folder of the program, which
//! only the user may read: they hold the values of invoices.
//!
//! Each running program writes its own backup and holds a lock beside it.
//! A backup is offered for recovery only where no program holds its lock:
//! two programs running at once never take each other's backup.
//!
//! When a backup is written:
//!
//! | The draft                                   | Backup                      |
//! | ------------------------------------------- | --------------------------- |
//! | unchanged for a minute, changes not saved   | written                     |
//! | changed all the time, changes not saved for | written, then again five    |
//! | five minutes since the last backup          | minutes later at the latest |
//! | as it was backed up last                    | not written again           |
//! | saved, closed, or none held                 | removed                     |
//! | backups switched off in the settings        | removed, none written       |
//! | recovered from a backup left behind         | written at once, then the   |
//! |                                             | one left behind removed;    |
//! |                                             | with backups off, that one  |
//! |                                             | kept until saved or closed  |

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::saved;
use super::session::{DraftId, DraftSession};
use super::view::DraftOutcome;
use super::{recover_file, saved_of};
use crate::file;

/// The folder the backups lie in, in the data folder of the program.
pub const BACKUP_FOLDER: &str = "backups";

/// The extension of the note beside a backup.
const NOTE_EXTENSION: &str = "json";

/// The extension of the lock a running program holds beside its backup.
const LOCK_EXTENSION: &str = "lock";

/// The largest note that is read; it holds a name and a path.
const NOTE_LIMIT_BYTES: u64 = 64 * 1024;

/// How often the draft held is looked at.
pub const TICK: Duration = Duration::from_secs(10);

/// How long the draft has to rest after a change before it is backed up.
const QUIET: Duration = Duration::from_mins(1);

/// How long changes stay without a backup at the most, however often the
/// draft changes meanwhile.
const LONGEST_UNBACKED: Duration = Duration::from_mins(5);

/// Only the user may read and write the backups, and enter their folder.
#[cfg(unix)]
const FOLDER_MODE: u32 = 0o700;
#[cfg(unix)]
const FILE_MODE: u32 = 0o600;

/// What the note beside a backup says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Note {
    /// The name the backup is offered under: of the draft file the draft was
    /// saved to, else of its PDF.
    name: String,
    /// The draft file the draft was saved to or opened from last, if any.
    saved_as: Option<PathBuf>,
}

/// A backup left by a program that ended without removing it, as the
/// interface is offered it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BackupEntry {
    /// What names the backup in the requests about it.
    pub id: String,
    /// The name of the draft: of its draft file, else of its PDF.
    pub name: String,
    /// When it was written, in seconds since 1970.
    #[ts(type = "number")]
    pub written_at: u64,
    /// The draft file the draft was saved to is newer than the backup: what
    /// the backup holds was saved since, or changed elsewhere.
    pub saved_newer: bool,
}

/// What the program saw of the draft held, to tell when it is to be backed up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Clock {
    /// The draft and its revision when it was looked at last.
    seen: Option<(DraftId, u64)>,
    /// When it was seen changed last.
    changed_at: Option<Instant>,
    /// Since when its changes have been without a backup.
    unbacked_since: Option<Instant>,
    /// The draft and its revision the backup holds.
    backed_up: Option<(DraftId, u64)>,
    /// The draft whose backup was removed for good: its tab or the window
    /// was closed. It is not backed up again.
    stopped: Option<DraftId>,
}

/// What is to become of the backup after the draft was looked at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Due {
    /// It is written: the draft rested long enough, or its changes waited
    /// too long.
    Write,
    /// It stays as it is.
    Keep,
    /// It is removed: nothing is left to back up.
    Remove,
}

impl Clock {
    /// Looks at the draft held and says what is to become of the backup.
    ///
    /// | Draft held                              | Due                          |
    /// | --------------------------------------- | ---------------------------- |
    /// | none, or backups switched off           | remove; the clock starts new |
    /// | the draft whose backup was stopped      | remove                       |
    /// | no changes that are not saved           | remove                       |
    /// | changes, as the backup holds them       | keep                         |
    /// | changes, last one a minute ago or more  | write                        |
    /// | changes, without a backup five minutes  | write                        |
    /// | or more                                 |                              |
    /// | changes, otherwise                      | keep                         |
    pub fn look(
        &mut self,
        held: Option<(DraftId, u64, bool)>,
        switched_on: bool,
        now: Instant,
    ) -> Due {
        let Some((draft, revision, unsaved)) = held.filter(|_| switched_on) else {
            *self = Self::default();
            return Due::Remove;
        };
        if self.stopped == Some(draft) {
            return Due::Remove;
        }
        if self.seen != Some((draft, revision)) {
            self.seen = Some((draft, revision));
            self.changed_at = Some(now);
        }
        if !unsaved {
            self.unbacked_since = None;
            self.backed_up = None;
            return Due::Remove;
        }
        if self.backed_up == Some((draft, revision)) {
            return Due::Keep;
        }
        let since = *self.unbacked_since.get_or_insert(now);
        let rested = self
            .changed_at
            .is_some_and(|changed| now.duration_since(changed) >= QUIET);
        if rested || now.duration_since(since) >= LONGEST_UNBACKED {
            Due::Write
        } else {
            Due::Keep
        }
    }

    /// Stops backing up the draft named: it was let go, or the window closes.
    /// A draft held later is backed up as any.
    pub fn stop(&mut self, draft: Option<DraftId>) {
        *self = Self {
            stopped: draft,
            ..Self::default()
        };
    }

    /// Notes that the backup now holds the draft as it was seen last.
    pub const fn written(&mut self, now: Instant) {
        self.backed_up = self.seen;
        self.unbacked_since = Some(now);
    }
}

/// The backups of this program: where they lie, the name of its own, and
/// the lock it holds.
#[derive(Debug)]
pub struct Backups {
    /// The folder of the backups; none where the program has no data folder.
    folder: Option<PathBuf>,
    /// The name of the backup of this program, without its extension.
    own: String,
    /// The lock this program holds beside its backup while it runs.
    _lock: Option<File>,
    /// When the draft held is to be backed up.
    clock: Mutex<Clock>,
    /// A backup left behind whose draft was recovered while backups were
    /// switched off: kept until that draft is saved or closed, as its only
    /// copy, and its lock held meanwhile, so that no other program offers it.
    kept_left: Mutex<Option<(String, Option<File>)>>,
}

impl Backups {
    /// The backups in `folder`, the folder made and this program's lock taken.
    /// Without a folder, or where it cannot be made, nothing is backed up.
    #[must_use]
    pub fn open(folder: Option<PathBuf>) -> Self {
        let started = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let own = format!("{}-{started}", std::process::id());
        let folder = folder.filter(|folder| make_private_folder(folder).is_ok());
        let lock = folder
            .as_ref()
            .and_then(|folder| take_lock(&folder.join(file_name(&own, LOCK_EXTENSION))).ok());
        let backups = Self {
            folder: folder.filter(|_| lock.is_some()),
            own,
            _lock: lock,
            clock: Mutex::new(Clock::default()),
            kept_left: Mutex::new(None),
        };
        backups.clear_stale_locks();
        backups
    }

    /// Writes the backup of this program: the draft file, and the note.
    ///
    /// # Errors
    ///
    /// Fails where there is no folder or a file cannot be written.
    pub fn write(&self, draft: &saved::Saved, saved_as: Option<&Path>) -> io::Result<()> {
        let folder = self.folder()?;
        let name = saved_as.and_then(Path::file_name).map_or_else(
            || draft.file_name.clone(),
            |name| name.to_string_lossy().into_owned(),
        );
        let note = Note {
            name,
            saved_as: saved_as.map(Path::to_path_buf),
        };
        let note = serde_json::to_vec(&note).map_err(io::Error::other)?;
        let backup = folder.join(file_name(&self.own, saved::EXTENSION));
        write_private(&backup, &saved::write(draft)?)?;
        write_private(&folder.join(file_name(&self.own, NOTE_EXTENSION)), &note)
    }

    /// Removes the backup of this program for good, for the draft named: under
    /// the lock of the clock, so that a backup due at the same moment is not
    /// written after it, and none of that draft is written later.
    pub fn stop(&self, draft: Option<DraftId>) {
        let mut clock = self.clock.lock().unwrap_or_else(PoisonError::into_inner);
        clock.stop(draft);
        self.remove_own();
        self.discard_kept_left();
    }

    /// The draft held was saved: a backup left behind kept for it goes.
    pub fn draft_saved(&self) {
        self.discard_kept_left();
    }

    /// Looks at the draft held and backs it up, or removes the backup, as it
    /// is due ([`Clock::look`]). The draft is read under the lock of the
    /// clock: a backup stopped meanwhile ([`Self::stop`]) is never written
    /// after it.
    pub fn tick(&self, session: &DraftSession, switched_on: bool) {
        let mut clock = self.clock.lock().unwrap_or_else(PoisonError::into_inner);
        let latest = session.latest_held();
        let now = Instant::now();
        let seen = latest
            .as_ref()
            .map(|(id, held)| (*id, held.revision, held.unsaved()));
        match clock.look(seen, switched_on, now) {
            Due::Write => {
                if let Some((_, held)) = &latest
                    && self
                        .write(&saved_of(held), held.saved_as.as_deref())
                        .is_ok()
                {
                    clock.written(now);
                }
            }
            Due::Remove => self.remove_own(),
            Due::Keep => {}
        }
    }

    /// Takes up the draft the backup named holds.
    ///
    /// | Backups   | Recovered, then                                         |
    /// | --------- | ------------------------------------------------------- |
    /// | on        | backed up at once as this program's own; the backup     |
    /// |           | left behind goes once that is written, else it stays    |
    /// | off       | nothing written; the backup left behind stays until the |
    /// |           | draft is saved or closed, as its only copy              |
    ///
    /// A backup that is gone, or held by a running program, is answered as
    /// gone; one that cannot be read stays where it is.
    #[must_use]
    pub fn recover(&self, session: &DraftSession, id: &str, switched_on: bool) -> DraftOutcome {
        let Some((path, saved_as)) = self.found(id) else {
            return DraftOutcome::Gone;
        };
        let outcome = recover_file(session, &path, saved_as);
        if !matches!(outcome, DraftOutcome::Drafted { .. }) {
            return outcome;
        }
        if !switched_on {
            let lock = self
                .folder()
                .ok()
                .and_then(|folder| take_lock(&folder.join(file_name(id, LOCK_EXTENSION))).ok());
            *self
                .kept_left
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some((id.to_owned(), lock));
        } else if self.write_now(session) {
            self.discard(id);
        }
        outcome
    }

    /// Backs up the draft held at once, whatever the clock says. Returns
    /// whether it was written.
    fn write_now(&self, session: &DraftSession) -> bool {
        let mut clock = self.clock.lock().unwrap_or_else(PoisonError::into_inner);
        let Some((id, held)) = session.latest_held() else {
            return false;
        };
        let now = Instant::now();
        let _due = clock.look(Some((id, held.revision, true)), true, now);
        let written = self
            .write(&saved_of(&held), held.saved_as.as_deref())
            .is_ok();
        if written {
            clock.written(now);
        }
        written
    }

    fn discard_kept_left(&self) {
        let kept = self
            .kept_left
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        // Its lock is let go first: a file held open cannot be removed on
        // every system. It is this program's to remove, so it is not looked
        // for among those left by programs that ended.
        if let (Some((id, lock)), Ok(folder)) = (kept, self.folder()) {
            drop(lock);
            remove_backup(folder, &id);
            let _removed = fs::remove_file(folder.join(file_name(&id, LOCK_EXTENSION)));
        }
    }

    /// Removes the backup of this program, if it wrote one.
    pub fn remove_own(&self) {
        if let Ok(folder) = self.folder() {
            remove_backup(folder, &self.own);
        }
    }

    /// The backups left by programs that are not running any more, the
    /// newest first.
    #[must_use]
    pub fn left(&self) -> Vec<BackupEntry> {
        let Ok(folder) = self.folder() else {
            return Vec::new();
        };
        let Ok(entries) = fs::read_dir(folder) else {
            return Vec::new();
        };
        let mut left: Vec<BackupEntry> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| {
                path.extension()
                    .is_some_and(|ending| ending == saved::EXTENSION)
            })
            .filter_map(|path| {
                let id = path.file_stem()?.to_str()?.to_owned();
                (id != self.own && !held_by_a_program(folder, &id)).then_some(id)
            })
            .filter_map(|id| entry_of(folder, id))
            .collect();
        left.sort_by_key(|entry| std::cmp::Reverse(entry.written_at));
        left
    }

    /// Where the backup named lies, and the draft file it is to be saved to,
    /// if it is one left by a program that is not running any more. A draft
    /// file saved since the backup was written is not written over unasked:
    /// the draft is then saved to a file the user chooses.
    #[must_use]
    pub fn found(&self, id: &str) -> Option<(PathBuf, Option<PathBuf>)> {
        let folder = self.folder().ok()?;
        let entry = self.left().into_iter().find(|entry| entry.id == id)?;
        let note = read_note(folder, &entry.id);
        Some((
            folder.join(file_name(&entry.id, saved::EXTENSION)),
            note.and_then(|note| note.saved_as)
                .filter(|_| !entry.saved_newer),
        ))
    }

    /// Removes a backup left by a program that is not running any more.
    pub fn discard(&self, id: &str) {
        if let (Ok(folder), Some(_)) = (self.folder(), self.found(id)) {
            remove_backup(folder, id);
            let _removed = fs::remove_file(folder.join(file_name(id, LOCK_EXTENSION)));
        }
    }

    /// Removes the locks of programs that ended and left no backup.
    fn clear_stale_locks(&self) {
        let Ok(folder) = self.folder() else {
            return;
        };
        let Ok(entries) = fs::read_dir(folder) else {
            return;
        };
        for path in entries.filter_map(Result::ok).map(|entry| entry.path()) {
            let Some(id) = path
                .extension()
                .filter(|ending| *ending == LOCK_EXTENSION)
                .and(path.file_stem())
                .and_then(|stem| stem.to_str())
            else {
                continue;
            };
            let left_one = folder.join(file_name(id, saved::EXTENSION)).exists();
            if id != self.own && !left_one && !held_by_a_program(folder, id) {
                let _removed = fs::remove_file(&path);
            }
        }
    }

    fn folder(&self) -> io::Result<&Path> {
        self.folder
            .as_deref()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no folder for backups"))
    }
}

/// What a backup left behind is offered as; none where it cannot be read.
fn entry_of(folder: &Path, id: String) -> Option<BackupEntry> {
    let backup = folder.join(file_name(&id, saved::EXTENSION));
    let written = fs::metadata(&backup)
        .and_then(|meta| meta.modified())
        .ok()?;
    let note = read_note(folder, &id);
    let saved_newer = note
        .as_ref()
        .and_then(|note| note.saved_as.as_ref())
        .and_then(|path| fs::metadata(path).and_then(|meta| meta.modified()).ok())
        .is_some_and(|saved| saved > written);
    Some(BackupEntry {
        name: note.map_or_else(|| id.clone(), |note| note.name),
        id,
        written_at: written
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs()),
        saved_newer,
    })
}

fn file_name(id: &str, extension: &str) -> String {
    format!("{id}.{extension}")
}

fn read_note(folder: &Path, id: &str) -> Option<Note> {
    let read = file::read(
        &folder.join(file_name(id, NOTE_EXTENSION)),
        NOTE_LIMIT_BYTES,
    )
    .ok()?;
    serde_json::from_slice(&read.bytes).ok()
}

fn remove_backup(folder: &Path, id: &str) {
    for extension in [saved::EXTENSION, NOTE_EXTENSION] {
        let _removed = fs::remove_file(folder.join(file_name(id, extension)));
    }
}

/// Whether a running program holds the lock of the backup named.
fn held_by_a_program(folder: &Path, id: &str) -> bool {
    let Ok(lock) = File::options()
        .write(true)
        .open(folder.join(file_name(id, LOCK_EXTENSION)))
    else {
        return false;
    };
    lock.try_lock().is_err()
}

/// Opens the lock of this program and holds it until the program ends.
fn take_lock(path: &Path) -> io::Result<File> {
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)?;
    lock.try_lock().map_err(io::Error::other)?;
    Ok(lock)
}

fn make_private_folder(folder: &Path) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(folder, fs::Permissions::from_mode(FOLDER_MODE))?;
    }
    Ok(())
}

fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    file::write_whole(path, bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(FILE_MODE))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use doc2einvoice_model::Draft;
    use doc2einvoice_validation::Profile;
    use tempfile::TempDir;

    use super::{Backups, Clock, Due, LONGEST_UNBACKED, QUIET};
    use crate::drafting::saved::Saved;
    use crate::drafting::session::{DraftId, DraftSession};
    use crate::drafting::test_files::{invoice_page, pdf_of};
    use crate::drafting::view::DraftOutcome;
    use crate::drafting::{draft_file, saved_of};

    const DRAFT: DraftId = DraftId::from_number(1);

    fn saved() -> Saved {
        Saved {
            file_name: "invoice.pdf".to_owned(),
            pdf: b"%PDF-1.7".to_vec(),
            draft: Draft {
                entries: Vec::new(),
            },
            read: std::collections::BTreeMap::new(),
            added: std::collections::BTreeSet::new(),
            profile: Profile::En16931,
        }
    }

    // The table of Clock::look, row by row.
    #[test]
    fn a_draft_is_backed_up_once_it_rests_or_its_changes_waited_too_long() {
        let start = Instant::now();
        let at = |seconds: u64| start + Duration::from_secs(seconds);
        let mut clock = Clock::default();

        assert_eq!(clock.look(None, true, start), Due::Remove);
        assert_eq!(
            clock.look(Some((DRAFT, 0, false)), true, start),
            Due::Remove
        );
        assert_eq!(clock.look(Some((DRAFT, 1, true)), true, at(1)), Due::Keep);
        let rested = 1 + QUIET.as_secs();
        assert_eq!(
            clock.look(Some((DRAFT, 1, true)), true, at(rested)),
            Due::Write
        );
        clock.written(at(rested));
        assert_eq!(
            clock.look(Some((DRAFT, 1, true)), true, at(rested + 1)),
            Due::Keep
        );

        // Changed every tick: written once the changes waited too long.
        let mut busy = Clock::default();
        let longest = LONGEST_UNBACKED.as_secs();
        for second in 0..longest {
            assert_eq!(
                busy.look(Some((DRAFT, second + 1, true)), true, at(second)),
                Due::Keep
            );
        }
        assert_eq!(
            busy.look(Some((DRAFT, longest + 1, true)), true, at(longest)),
            Due::Write
        );

        assert_eq!(
            clock.look(Some((DRAFT, 1, true)), false, at(rested)),
            Due::Remove
        );
        assert_eq!(clock, Clock::default());
    }

    #[test]
    fn a_draft_whose_backup_was_stopped_is_not_backed_up_again() {
        let start = Instant::now();
        let later = start + QUIET + Duration::from_secs(1);
        let other = DraftId::from_number(2);
        let mut clock = Clock::default();
        clock.stop(Some(DRAFT));
        assert_eq!(clock.look(Some((DRAFT, 1, true)), true, start), Due::Remove);
        assert_eq!(clock.look(Some((DRAFT, 1, true)), true, later), Due::Remove);
        assert_eq!(clock.look(Some((other, 1, true)), true, start), Due::Keep);
        assert_eq!(clock.look(Some((other, 1, true)), true, later), Due::Write);
    }

    #[test]
    fn a_backup_of_a_program_still_running_is_not_offered() -> std::io::Result<()> {
        let folder = TempDir::new()?;
        let running = Backups::open(Some(folder.path().to_path_buf()));
        running.write(&saved(), None)?;
        let other = Backups::open(Some(folder.path().to_path_buf()));
        assert_eq!(other.left(), Vec::new());
        Ok(())
    }

    #[test]
    fn a_backup_left_behind_is_offered_and_can_be_discarded() -> std::io::Result<()> {
        let folder = TempDir::new()?;
        let ended = Backups::open(Some(folder.path().to_path_buf()));
        let saved_as = folder.path().join("invoice.d2e");
        ended.write(&saved(), Some(&saved_as))?;
        drop(ended);

        let later = Backups::open(Some(folder.path().to_path_buf()));
        let left = later.left();
        assert_eq!(left.len(), 1);
        let [entry] = left.as_slice() else {
            unreachable!("one backup was left")
        };
        assert_eq!(entry.name, "invoice.d2e");
        assert!(!entry.saved_newer);
        assert_eq!(
            later.found(&entry.id).map(|(_, saved)| saved),
            Some(Some(saved_as))
        );

        later.discard(&entry.id);
        assert_eq!(later.left(), Vec::new());
        Ok(())
    }

    #[test]
    fn a_backup_older_than_its_saved_file_says_so() -> std::io::Result<()> {
        let folder = TempDir::new()?;
        let ended = Backups::open(Some(folder.path().join("backups")));
        let saved_as = folder.path().join("invoice.d2e");
        ended.write(&saved(), Some(&saved_as))?;
        drop(ended);
        std::thread::sleep(Duration::from_millis(20));
        std::fs::write(&saved_as, b"saved later")?;

        let later = Backups::open(Some(folder.path().join("backups")));
        let left = later.left();
        assert!(!left.is_empty() && left.iter().all(|entry| entry.saved_newer));
        // The newer file is not written over unasked: no file to save to.
        assert!(left.iter().all(|entry| {
            later
                .found(&entry.id)
                .is_some_and(|(_, saved)| saved.is_none())
        }));
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn only_the_user_may_read_the_backups() -> std::io::Result<()> {
        use std::os::unix::fs::PermissionsExt;

        let folder = TempDir::new()?;
        let inner = folder.path().join("backups");
        let backups = Backups::open(Some(inner.clone()));
        backups.write(&saved(), None)?;
        let mode = |path: &std::path::Path| {
            std::fs::metadata(path).map(|meta| meta.permissions().mode() & 0o777)
        };
        assert_eq!(mode(&inner)?, 0o700);
        for entry in std::fs::read_dir(&inner)? {
            let path = entry?.path();
            if path.extension().is_some_and(|ending| ending != "lock") {
                assert_eq!(mode(&path)?, 0o600);
            }
        }
        Ok(())
    }

    #[test]
    fn the_own_backup_is_removed_and_none_is_left() -> std::io::Result<()> {
        let folder = TempDir::new()?;
        let backups = Backups::open(Some(folder.path().to_path_buf()));
        backups.write(&saved(), None)?;
        backups.remove_own();
        drop(backups);
        let later = Backups::open(Some(folder.path().to_path_buf()));
        assert_eq!(later.left(), Vec::new());
        Ok(())
    }

    /// A backup left behind by a program that ended, of a draft read from a
    /// PDF with one page, and the session of a program started later.
    fn left_behind(folder: &std::path::Path) -> std::io::Result<(String, DraftSession)> {
        let pdf = folder.join("invoice.pdf");
        std::fs::write(&pdf, pdf_of(&[&invoice_page("RE-1")]))?;
        let ended_session = DraftSession::default();
        let _drafted = draft_file(&ended_session, Some(&pdf));
        let held = ended_session
            .held()
            .ok_or_else(|| std::io::Error::other("no draft"))?;
        let ended = Backups::open(Some(folder.join("backups")));
        ended.write(&saved_of(&held), None)?;
        drop(ended);
        let later = Backups::open(Some(folder.join("backups")));
        let id = later
            .left()
            .first()
            .map(|entry| entry.id.clone())
            .ok_or_else(|| std::io::Error::other("no backup left"))?;
        drop(later);
        Ok((id, DraftSession::default()))
    }

    // The table of Backups::recover, row by row.
    #[test]
    fn a_recovered_draft_is_backed_up_at_once_before_the_backup_left_goes() -> std::io::Result<()> {
        let folder = TempDir::new()?;
        let (id, session) = left_behind(folder.path())?;
        let backups = Backups::open(Some(folder.path().join("backups")));
        let outcome = backups.recover(&session, &id, true);
        assert!(matches!(outcome, DraftOutcome::Drafted { .. }));
        assert_eq!(backups.left(), Vec::new());
        // The own backup is written: a program after this one finds it.
        drop(backups);
        let after = Backups::open(Some(folder.path().join("backups")));
        assert_eq!(after.left().len(), 1);
        Ok(())
    }

    #[test]
    fn a_recovered_draft_keeps_the_backup_left_while_backups_are_off() -> std::io::Result<()> {
        let folder = TempDir::new()?;
        let (id, session) = left_behind(folder.path())?;
        let backups = Backups::open(Some(folder.path().join("backups")));
        let outcome = backups.recover(&session, &id, false);
        assert!(matches!(outcome, DraftOutcome::Drafted { .. }));
        let backup = folder.path().join("backups").join(format!("{id}.d2e"));
        assert!(backup.exists());
        // Another program started meanwhile does not offer it: it is held.
        let other = Backups::open(Some(folder.path().join("backups")));
        assert_eq!(other.left(), Vec::new());
        backups.draft_saved();
        assert!(!backup.exists());
        Ok(())
    }

    #[test]
    fn a_backup_that_is_gone_is_answered_as_gone() -> std::io::Result<()> {
        let folder = TempDir::new()?;
        let backups = Backups::open(Some(folder.path().to_path_buf()));
        assert_eq!(
            backups.recover(&DraftSession::default(), "none", true),
            DraftOutcome::Gone
        );
        Ok(())
    }
}
