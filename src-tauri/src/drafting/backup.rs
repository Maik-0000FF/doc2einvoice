// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The backups of the drafts held, written by themselves while one has changes
//! that are not saved, so that a program that ends without asking (a crash,
//! power lost) loses at most the last minutes of work.
//!
//! A backup is a draft file (`saved`) with a note beside it: the name it is
//! offered under and the draft file the draft was saved to, if it was. Both
//! lie in a folder of their own in the data folder of the program, which
//! only the user may read: they hold the values of invoices.
//!
//! Each running program writes a backup of its own for each draft and holds
//! a lock beside each. A backup is offered for recovery only where no
//! program holds its lock: two programs running at once never take each
//! other's backup.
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

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError, TryLockError, mpsc};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::saved::{self, known};
use super::saved_history::HistoryDropped;
use super::session::{BackupLacks, DraftSession};
use super::view::DraftOutcome;
use super::{recover_file, saved_of};
use crate::documents::DocumentId;
use crate::file;

/// The folder the backups lie in, in the data folder of the program.
pub const BACKUP_FOLDER: &str = "backups";

/// The extension of the note beside a backup.
const NOTE_EXTENSION: &str = "json";

/// The extension of the lock a running program holds beside its backup.
const LOCK_EXTENSION: &str = "lock";

/// How many times backups were opened in this process. It is part of their
/// name, so that two opened in the same millisecond never share one.
static OPENED: AtomicU64 = AtomicU64::new(0);

/// The largest note that is read; it holds a name and a path.
const NOTE_LIMIT_BYTES: u64 = 64 * 1024;

/// How often the drafts held are looked at.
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
    /// Whether the draft was opened read-only: taken up, it stays so, and
    /// is never saved over the draft file another window held. A note
    /// written before this was kept says nothing, and the draft was not.
    #[serde(default)]
    read_only: bool,
    /// Why the history of that draft file was not taken up, where it was not.
    /// One this program does not know says nothing: the backup is worth more.
    #[serde(default, deserialize_with = "known")]
    history_unread: Option<HistoryDropped>,
}

/// A backup left by a program that ended, as recovery takes it up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// Where the backup lies.
    pub path: PathBuf,
    /// The draft file the draft is to be saved to, if any.
    pub saved_as: Option<PathBuf>,
    /// Whether the draft was opened read-only.
    pub read_only: bool,
    /// Why the history of that draft file was not taken up, where it was not.
    pub history_unread: Option<HistoryDropped>,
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
    seen: Option<(DocumentId, u64)>,
    /// When it was seen changed last.
    changed_at: Option<Instant>,
    /// Since when its changes have been without a backup.
    unbacked_since: Option<Instant>,
    /// The draft and its revision the backup holds, and whether it was to hold
    /// the history.
    backed_up: Option<(DocumentId, u64, bool)>,
    /// Whether a backup was to hold the history when the draft was looked at
    /// last.
    with_history: bool,
    /// The draft whose backup was removed for good: its tab or the window
    /// was closed. It is not backed up again.
    stopped: Option<DocumentId>,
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
    /// | changes, a backup there written when    | write at once: it holds a    |
    /// | the history was chosen otherwise        | history never to be saved,   |
    /// |                                         | or lacks one that is         |
    /// | changes, last one a minute ago or more  | write                        |
    /// | changes, without a backup five minutes  | write                        |
    /// | or more                                 |                              |
    /// | changes, otherwise                      | keep                         |
    pub fn look(
        &mut self,
        held: Option<(DocumentId, u64, bool)>,
        chosen: Chosen,
        now: Instant,
    ) -> Due {
        let Some((draft, revision, unsaved)) = held.filter(|_| chosen.switched_on) else {
            *self = Self::default();
            return Due::Remove;
        };
        if self.stopped == Some(draft) {
            return Due::Remove;
        }
        self.with_history = chosen.with_history;
        if self.seen != Some((draft, revision)) {
            self.seen = Some((draft, revision));
            self.changed_at = Some(now);
        }
        if !unsaved {
            self.unbacked_since = None;
            self.backed_up = None;
            return Due::Remove;
        }
        if let Some((of, held, with_history)) = self.backed_up {
            if of == draft && with_history != chosen.with_history {
                return Due::Write;
            }
            if (of, held) == (draft, revision) {
                return Due::Keep;
            }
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

    /// Stops backing up the draft named: it was let go, or the program ends.
    /// A draft held later is backed up as any.
    pub fn stop(&mut self, draft: Option<DocumentId>) {
        *self = Self {
            stopped: draft,
            ..Self::default()
        };
    }

    /// Notes that the backup now holds the draft as it was seen last.
    pub fn written(&mut self, now: Instant) {
        self.backed_up = self
            .seen
            .map(|(draft, revision)| (draft, revision, self.with_history));
        self.unbacked_since = Some(now);
    }
}

/// What became of writing the backup of a draft.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Backed {
    /// It was written.
    Yes,
    /// It was not: the draft is too large to be opened again.
    TooLarge,
    /// It was not, for another reason: it is tried again.
    No,
}

/// The backups of this program: where they lie, the name its own begin
/// with, and the locks it holds.
///
/// Each draft held has a backup of its own, named by the program and the
/// identifier of the draft, with a lock of its own beside it, taken when it
/// is first written and let go when it is removed, and a clock of its own.
///
/// | Drafts held                                 | Backups of this program       |
/// | ------------------------------------------- | ----------------------------- |
/// | several, with changes not saved             | one for each, written as its  |
/// |                                             | own clock says                |
/// | one let go without being stopped: lost by a | its backup kept, with its     |
/// | failure of the program                      | lock, to be offered at the    |
/// |                                             | next start                    |
/// | backups switched off                        | those of the drafts held      |
/// |                                             | removed                       |
///
/// Stopping a backup ([`Self::stop_soon`]) never waits: its files are
/// removed by a thread of their own, one removal after the other.
///
/// | Done                                        | Comes of it                   |
/// | ------------------------------------------- | ----------------------------- |
/// | a tab closed                                | none of its backup written    |
/// |                                             | from then; its files removed  |
/// |                                             | apart; the window waits not   |
/// | a backup of it being written just then      | finished by the thread that   |
/// |                                             | writes it, then handed on to  |
/// |                                             | the thread that removes       |
/// | the program ends ([`Self::end`])            | none written from then, a     |
/// |                                             | draft recovered meanwhile     |
/// |                                             | neither; waits for a backup   |
/// |                                             | being written and for every   |
/// |                                             | removal asked for before, a   |
/// |                                             | while at most                 |
/// | the program ends and keeps them, as the     | none written from then; those |
/// | only copy                                   | of the drafts held stay;      |
/// |                                             | waits the same for those of   |
/// |                                             | tabs closed to go             |
/// | the end asked for a second time             | nothing: not waited for again |
/// | a tab closed, the window right after        | the same: the window waits    |
/// |                                             | for both                      |
/// | the data folder hangs                       | writing and removing wait;    |
/// |                                             | the window closes after the   |
/// |                                             | while; what is left is        |
/// |                                             | offered at the next start     |
/// | removing fails in the program               | that one is left, to be       |
/// |                                             | offered again; the next are   |
/// |                                             | removed                       |
///
/// The clocks are held while a backup is written, and while one is removed
/// as backups are switched off: all backups lie in one folder, and one that
/// hangs keeps all of them from being written or removed in any case. The
/// locks beside the draft files are kept on a thread of their own, so a data
/// folder that hangs never lets them go stale.
#[derive(Debug)]
pub struct Backups {
    /// The folder of the backups; none where the program has no data folder,
    /// or no thread to remove backups.
    folder: Option<PathBuf>,
    /// What the names of the backups of this program begin with.
    own: String,
    /// The lock this program holds while it runs.
    _lock: Option<File>,
    /// When each draft held is to be backed up.
    clocks: Mutex<BTreeMap<DocumentId, Clock>>,
    /// The drafts held whose backups were stopped: none of them is written
    /// again. Locked only to look and to note; a draft let go leaves it.
    stopped: Mutex<BTreeSet<DocumentId>>,
    /// The program ends: no backup is written any more, whether those of the
    /// drafts held go or stay.
    writing_ended: AtomicBool,
    /// The end of the program began ([`Self::end`]), noted as its wait
    /// begins.
    end_began: AtomicBool,
    /// Where the removals of backups stopped are handed to the thread that
    /// removes them; none without a folder, or where no thread could be
    /// started.
    remover: Option<mpsc::Sender<Removal>>,
    /// The lock beside each backup of this program that is written.
    locks: Mutex<BTreeMap<DocumentId, File>>,
    /// The backups left behind whose drafts were recovered while backups
    /// were switched off, by the draft each became: kept until that draft
    /// is saved or closed, as its only copy, and its lock held meanwhile, so
    /// that no other program offers it.
    kept_left: Mutex<BTreeMap<DocumentId, (String, Option<File>)>>,
}

/// What the thread that removes backups is handed.
#[derive(Debug)]
enum Removal {
    /// The files of a backup, with the locks to let go of first: a file held
    /// open cannot be removed on every system.
    Files {
        locks: Vec<File>,
        files: Vec<PathBuf>,
    },
    /// Says so once every removal handed before is done.
    Done(mpsc::Sender<()>),
}

/// Removes what it is handed, one after the other, until no one can hand it
/// anything any more. A removal that fails in the program is left; the next
/// are done all the same.
fn remove_apart(removals: &mpsc::Receiver<Removal>) {
    for removal in removals {
        let _done = catch_unwind(AssertUnwindSafe(|| match removal {
            Removal::Files { locks, files } => {
                drop(locks);
                for file in files {
                    let _removed = fs::remove_file(file);
                }
            }
            Removal::Done(told) => {
                let _told = told.send(());
            }
        }));
    }
}

/// Starts the thread that removes backups, and answers where to hand it
/// removals; none where no thread can be started.
fn start_remover() -> Option<mpsc::Sender<Removal>> {
    let (remover, removals) = mpsc::channel();
    std::thread::Builder::new()
        .spawn(move || remove_apart(&removals))
        .ok()
        .map(|_| remover)
}

/// What the settings choose for the backups.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chosen {
    /// Whether drafts are backed up at all.
    pub switched_on: bool,
    /// Whether a backup holds the history of its draft.
    pub with_history: bool,
}

impl Backups {
    /// The backups in `folder`, the folder made and this program's lock taken.
    /// Without a folder, where it cannot be made, or where no thread can be
    /// started to remove backups, nothing is backed up.
    #[must_use]
    pub fn open(folder: Option<PathBuf>) -> Self {
        let started = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let opened = OPENED.fetch_add(1, Ordering::Relaxed);
        let own = format!("{}-{started}-{opened}", std::process::id());
        let folder = folder.filter(|folder| make_private_folder(folder).is_ok());
        let lock = folder
            .as_ref()
            .and_then(|folder| take_lock(&folder.join(file_name(&own, LOCK_EXTENSION))).ok());
        // Without a thread to remove them, nothing is written that could not
        // be removed again: work thrown away is never offered.
        let remover = folder
            .as_ref()
            .filter(|_| lock.is_some())
            .and_then(|_| start_remover());
        let folder = folder.filter(|_| remover.is_some());
        let backups = Self {
            folder,
            own,
            _lock: lock,
            clocks: Mutex::new(BTreeMap::new()),
            stopped: Mutex::new(BTreeSet::new()),
            writing_ended: AtomicBool::new(false),
            end_began: AtomicBool::new(false),
            remover,
            locks: Mutex::new(BTreeMap::new()),
            kept_left: Mutex::new(BTreeMap::new()),
        };
        backups.clear_stale_locks();
        backups
    }

    /// The name of the backup of the draft named, without its extension.
    fn own_name(&self, draft: DocumentId) -> String {
        format!("{}-{}", self.own, draft.number())
    }

    /// Whether the backup named is one of this program.
    fn is_own(&self, id: &str) -> bool {
        id == self.own
            || id
                .strip_prefix(&self.own)
                .is_some_and(|rest| rest.starts_with('-'))
    }

    /// Writes the backup of the draft named: the draft file, and the note,
    /// its lock taken first.
    ///
    /// # Errors
    ///
    /// Fails where there is no folder, the lock cannot be taken or a file
    /// cannot be written.
    pub fn write(
        &self,
        id: DocumentId,
        draft: &saved::Saved,
        saved_as: Option<&Path>,
        read_only: bool,
    ) -> io::Result<bool> {
        let folder = self.folder()?;
        let own = self.own_name(id);
        // The table of the locks is not held while a lock is taken: stopping
        // a backup looks into it and never waits for the data folder.
        let held = self
            .locks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains_key(&id);
        if !held {
            let lock = take_lock(&folder.join(file_name(&own, LOCK_EXTENSION)))?;
            self.locks
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .entry(id)
                .or_insert(lock);
        }
        let name = saved_as.and_then(Path::file_name).map_or_else(
            || draft.file_name.clone(),
            |name| name.to_string_lossy().into_owned(),
        );
        let note = Note {
            name,
            saved_as: saved_as.map(Path::to_path_buf),
            read_only,
            history_unread: draft.history_dropped,
        };
        let note = serde_json::to_vec(&note).map_err(io::Error::other)?;
        let backup = folder.join(file_name(&own, saved::EXTENSION));
        let written = saved::write_told(draft)?;
        write_private(&backup, &written.bytes)?;
        write_private(&folder.join(file_name(&own, NOTE_EXTENSION)), &note)?;
        Ok(written.history_left_out)
    }

    /// Removes the backup of the draft named for good, and waits for it, as
    /// long as a test waits for anything.
    #[cfg(test)]
    pub fn stop(&self, draft: DocumentId) {
        self.stop_soon(draft);
        let _removed = self.removed(tests::PATIENCE);
    }

    /// Stops the backup of the draft named at once, without waiting for one
    /// being written meanwhile: none of it is written from now on, and its
    /// files are handed to the thread that removes them.
    pub fn stop_soon(&self, draft: DocumentId) {
        self.stopped().insert(draft);
        self.hand(self.removal_of(draft));
    }

    /// Ends the backups: the program ends. Asked once, as it may be asked by
    /// the window closed and by the end of the run both; a second time it
    /// does nothing, as the end began already ([`Self::end_began`]).
    ///
    /// Writing stops first either way: none is written from now on, not
    /// even of a draft recovered meanwhile, and a backup cut off by the end
    /// of the process is not left beside a note that does not match it.
    /// Where the drafts held are not kept (`keep` false), as they were saved
    /// or the user said not to, their backups are stopped
    /// ([`Self::stop_soon`]); kept, they stay as the only copy. Then it waits,
    /// until `until` at most, for a backup being written and for every
    /// removal handed on, also those of tabs closed before. Returns whether
    /// all were done in time; one done in the very last moment may be
    /// answered as not done.
    ///
    /// | Asked                                     | Done                    |
    /// | ----------------------------------------- | ----------------------- |
    /// | the first time, nothing written or to     | writing stopped; waits  |
    /// | remove                                    | not                     |
    /// | the first time, a backup being written    | writing stopped; waits  |
    /// |                                           | until it is written,    |
    /// |                                           | then until removed      |
    /// | the first time, the drafts held kept      | theirs stay; those of   |
    /// |                                           | tabs closed go, waited  |
    /// |                                           | for                     |
    /// | the first time, the data folder hangs     | waits until `until`, no |
    /// |                                           | longer                  |
    /// | again                                     | nothing, at once        |
    #[must_use]
    pub fn end(&self, session: &DraftSession, keep: bool, until: Instant) -> bool {
        if self.end_began.swap(true, Ordering::SeqCst) {
            return true;
        }
        self.writing_ended.store(true, Ordering::SeqCst);
        if !keep {
            for draft in session.ids() {
                self.stop_soon(draft);
            }
        }
        loop {
            match self.clocks.try_lock() {
                Ok(_) | Err(TryLockError::Poisoned(_)) => break,
                Err(TryLockError::WouldBlock) if Instant::now() < until => {
                    std::thread::sleep(super::lock::LET_GO_POLL);
                }
                Err(TryLockError::WouldBlock) => return false,
            }
        }
        self.removed(until.saturating_duration_since(Instant::now()))
    }

    /// Whether the end of the program began already ([`Self::end`]), noted
    /// as its wait begins: it is not waited for twice.
    #[must_use]
    pub fn end_began(&self) -> bool {
        self.end_began.load(Ordering::SeqCst)
    }

    /// Waits until every removal handed before is done, at most `within`.
    fn removed(&self, within: Duration) -> bool {
        let Some(remover) = &self.remover else {
            return true;
        };
        let (told, done) = mpsc::channel();
        if remover.send(Removal::Done(told)).is_err() {
            return false;
        }
        done.recv_timeout(within).is_ok()
    }

    /// The files of the backup of the draft named, and of the backup left
    /// behind kept for it, with their locks taken out of the tables.
    fn removal_of(&self, draft: DocumentId) -> Removal {
        let mut locks = Vec::new();
        let mut files = Vec::new();
        if let Ok(folder) = self.folder() {
            locks.extend(
                self.locks
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .remove(&draft),
            );
            files.extend(files_of(folder, &self.own_name(draft)));
            let kept = self
                .kept_left
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(&draft);
            if let Some((id, lock)) = kept {
                locks.extend(lock);
                files.extend(files_of(folder, &id));
            }
        }
        Removal::Files { locks, files }
    }

    /// Hands a removal to the thread that removes backups. Without one,
    /// nothing was ever written to remove; one that ended in a failure of
    /// the program takes none, and what is left is offered again.
    fn hand(&self, removal: Removal) {
        if let Some(remover) = &self.remover {
            let _handed = remover.send(removal);
        }
    }

    /// Whether the backup of the draft named was stopped.
    fn is_stopped(&self, draft: DocumentId) -> bool {
        self.stopped().contains(&draft)
    }

    fn stopped(&self) -> std::sync::MutexGuard<'_, BTreeSet<DocumentId>> {
        self.stopped.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The draft named was saved: a backup left behind kept for it goes.
    pub fn draft_saved(&self, draft: DocumentId) {
        self.discard_kept_left(draft);
    }

    /// Looks at each draft held and backs it up, or removes its backup, as
    /// its clock says ([`Clock::look`]). The backup of a draft no longer
    /// held but never stopped is kept. A backup stopped ([`Self::stop_soon`])
    /// is never written, as [`Self::write_held`] looks whether it is; a
    /// draft let go leaves the stopped ones, as it is never written again.
    pub fn tick(&self, session: &DraftSession, chosen: Chosen) {
        let mut clocks = self.clocks.lock().unwrap_or_else(PoisonError::into_inner);
        let held = session.ids();
        // A draft let go without its backup stopped was lost by a failure
        // of the program: its backup is the only copy of that work, and is
        // kept, its lock with it, to be offered at the next start.
        clocks.retain(|draft, _| held.contains(draft));
        self.stopped().retain(|draft| held.contains(draft));
        let now = Instant::now();
        for draft in held {
            let clock = clocks.entry(draft).or_default();
            let seen = session
                .standing(draft)
                .map(|(revision, unsaved)| (draft, revision, unsaved));
            match clock.look(seen, chosen, now) {
                Due::Write => {
                    // Too large, it stays so until it is changed, and is not
                    // tried again before.
                    if self.write_held(session, draft, chosen.with_history) != Backed::No {
                        clock.written(now);
                    }
                }
                Due::Remove => self.remove_own(draft),
                Due::Keep => {}
            }
        }
    }

    /// Writes the backup of the draft named as it is held now, unless it was
    /// stopped, and notes whether its history or the draft itself was too large
    /// for it.
    fn write_held(&self, session: &DraftSession, draft: DocumentId, with_history: bool) -> Backed {
        let mut too_large = false;
        let written = self.unless_stopped(draft, || {
            let Some(held) = session.held(draft) else {
                return false;
            };
            let written = self.write(
                draft,
                &saved_of(&held, with_history),
                held.saved_as.as_deref(),
                held.read_only,
            );
            too_large = written
                .as_ref()
                .is_err_and(|error| error.kind() == io::ErrorKind::FileTooLarge);
            if written.is_err() && !too_large {
                return false;
            }
            session.change(draft, |held| {
                held.backup_lacks = match written {
                    Ok(false) => BackupLacks::Nothing,
                    Ok(true) => BackupLacks::History,
                    Err(_) => BackupLacks::Draft,
                };
            });
            !too_large
        });
        match (written, too_large) {
            (true, _) => Backed::Yes,
            (false, true) => Backed::TooLarge,
            (false, false) => Backed::No,
        }
    }

    /// Does `write` for the draft named unless its backup was stopped, and
    /// answers whether it wrote.
    ///
    /// | The draft                                | Done                      |
    /// | ---------------------------------------- | ------------------------- |
    /// | stopped, or the program ends             | nothing written           |
    /// | stopped while its backup was written     | what was written handed   |
    /// |                                          | on to be removed: none    |
    /// |                                          | is left                   |
    /// | held, not stopped                        | written                   |
    fn unless_stopped(&self, draft: DocumentId, write: impl FnOnce() -> bool) -> bool {
        if self.writing_ended.load(Ordering::SeqCst) || self.is_stopped(draft) {
            return false;
        }
        let written = write();
        if self.is_stopped(draft) {
            self.hand(self.removal_of(draft));
            return false;
        }
        written
    }

    /// Takes up the draft the backup named holds, beside the drafts held.
    ///
    /// | Backups   | Recovered, then                                         |
    /// | --------- | ------------------------------------------------------- |
    /// | on        | backed up at once as this program's own; the backup     |
    /// |           | left behind goes once that is written, else it stays    |
    /// | off       | nothing written; the backup left behind stays until the |
    /// |           | draft is saved or closed, as its only copy              |
    ///
    /// A backup that is gone, or held by a running program, is answered as
    /// gone; one that cannot be read stays where it is. Where another window
    /// holds the draft file it was saved to (`held_elsewhere`), the draft is
    /// taken up without it: saving asks for a file, and never writes over
    /// that window's work.
    #[must_use]
    pub fn recover(
        &self,
        session: &DraftSession,
        id: &str,
        chosen: Chosen,
        held_elsewhere: impl Fn(&Path) -> bool,
    ) -> DraftOutcome {
        let Some(found) = self.found(id) else {
            return DraftOutcome::Gone;
        };
        let saved_as = found.saved_as.filter(|path| !held_elsewhere(path));
        let outcome = recover_file(
            session,
            &found.path,
            saved_as,
            found.read_only,
            found.history_unread,
        );
        let DraftOutcome::Drafted { draft } = &outcome else {
            return outcome;
        };
        let recovered = DocumentId::from_number(draft.id);
        if !chosen.switched_on {
            let lock = self
                .folder()
                .ok()
                .and_then(|folder| take_lock(&folder.join(file_name(id, LOCK_EXTENSION))).ok());
            self.kept_left
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(recovered, (id.to_owned(), lock));
        } else if self.write_now(session, recovered, chosen.with_history) {
            self.discard(id);
        }
        outcome
    }

    /// Backs up the draft named at once, whatever its clock says. Returns
    /// whether it was written.
    pub(super) fn write_now(
        &self,
        session: &DraftSession,
        draft: DocumentId,
        with_history: bool,
    ) -> bool {
        let mut clocks = self.clocks.lock().unwrap_or_else(PoisonError::into_inner);
        let Some((revision, _)) = session.standing(draft) else {
            return false;
        };
        let clock = clocks.entry(draft).or_default();
        let now = Instant::now();
        let chosen = Chosen {
            switched_on: true,
            with_history,
        };
        let _due = clock.look(Some((draft, revision, true)), chosen, now);
        let written = self.write_held(session, draft, with_history);
        if written != Backed::No {
            clock.written(now);
        }
        written == Backed::Yes
    }

    fn discard_kept_left(&self, draft: DocumentId) {
        let kept = self
            .kept_left
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&draft);
        // Its lock is let go first: a file held open cannot be removed on
        // every system. It is this program's to remove, so it is not looked
        // for among those left by programs that ended.
        if let (Some((id, lock)), Ok(folder)) = (kept, self.folder()) {
            drop(lock);
            remove_backup(folder, &id);
            let _removed = fs::remove_file(folder.join(file_name(&id, LOCK_EXTENSION)));
        }
    }

    /// Removes the backup of the draft named, if this program wrote one, and
    /// lets go of its lock.
    pub fn remove_own(&self, draft: DocumentId) {
        let lock = self
            .locks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&draft);
        let Ok(folder) = self.folder() else {
            return;
        };
        let own = self.own_name(draft);
        remove_backup(folder, &own);
        if let Some(lock) = lock {
            drop(lock);
            let _removed = fs::remove_file(folder.join(file_name(&own, LOCK_EXTENSION)));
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
                (!self.is_own(&id) && !held_by_a_program(folder, &id)).then_some(id)
            })
            .filter_map(|id| entry_of(folder, id))
            .collect();
        left.sort_by_key(|entry| std::cmp::Reverse(entry.written_at));
        left
    }

    /// Where the backup named lies, the draft file it is to be saved to and
    /// whether it was opened read-only, if it is one left by a program that
    /// is not running any more. A draft file saved since the backup was
    /// written is not written over unasked: the draft is then saved to a
    /// file the user chooses.
    #[must_use]
    pub fn found(&self, id: &str) -> Option<Found> {
        let folder = self.folder().ok()?;
        let entry = self.left().into_iter().find(|entry| entry.id == id)?;
        let note = read_note(folder, &entry.id);
        let read_only = note.as_ref().is_some_and(|note| note.read_only);
        let history_unread = note.as_ref().and_then(|note| note.history_unread);
        Some(Found {
            path: folder.join(file_name(&entry.id, saved::EXTENSION)),
            saved_as: note
                .and_then(|note| note.saved_as)
                .filter(|_| !entry.saved_newer),
            read_only,
            history_unread,
        })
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
            if !self.is_own(id) && !left_one && !held_by_a_program(folder, id) {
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

/// The files of the backup named: the draft file, the note and the lock.
fn files_of(folder: &Path, id: &str) -> [PathBuf; 3] {
    [saved::EXTENSION, NOTE_EXTENSION, LOCK_EXTENSION]
        .map(|extension| folder.join(file_name(id, extension)))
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

    use doc2einvoice_model::{Draft, bt};
    use doc2einvoice_validation::Profile;
    use tempfile::TempDir;

    use super::{Backups, Chosen, Clock, Due, LONGEST_UNBACKED, QUIET, files_of};
    use crate::documents::DocumentId;
    use crate::drafting::edit::{Change, NamedPlace};
    use crate::drafting::saved::Saved;
    use crate::drafting::saved_history::HistoryDropped;
    use crate::drafting::session::{BackupLacks, DraftSession, Held};
    use crate::drafting::test_files::{invoice_page, pdf_of};
    use crate::drafting::view::{DraftOutcome, HistoryNote};
    use crate::drafting::{change_value, draft_file, saved_of};

    /// Backups as they are by default.
    const ON: Chosen = Chosen {
        switched_on: true,
        with_history: true,
    };
    /// Backups switched off.
    const OFF: Chosen = Chosen {
        switched_on: false,
        with_history: true,
    };

    const DRAFT: DocumentId = DocumentId::from_number(1);

    /// How long a test waits for the thread that removes backups: far longer
    /// than it takes, so that a slow machine never fails a test.
    pub(super) const PATIENCE: Duration = Duration::from_mins(1);

    /// How long the end of the backups is let wait where a test makes it
    /// give up.
    const SHORT_WAIT: Duration = Duration::from_millis(50);

    fn saved() -> Saved {
        Saved {
            file_name: "invoice.pdf".to_owned(),
            source: crate::drafting::source::Source::Pages(std::sync::Arc::new(
                b"%PDF-1.7".to_vec(),
            )),
            draft: Draft {
                entries: Vec::new(),
            },
            read: std::collections::BTreeMap::new(),
            added: std::collections::BTreeSet::new(),
            profile: Profile::En16931,
            tax_law: crate::drafting::legal::TaxLawChoice::Automatic,
            tax_law_unread: None,
            law_kept: None,
            history: crate::drafting::history::History::default(),
            history_dropped: None,
        }
    }

    // The table of Clock::look, row by row.
    #[test]
    fn a_draft_is_backed_up_once_it_rests_or_its_changes_waited_too_long() {
        let start = Instant::now();
        let at = |seconds: u64| start + Duration::from_secs(seconds);
        let mut clock = Clock::default();

        assert_eq!(clock.look(None, ON, start), Due::Remove);
        assert_eq!(clock.look(Some((DRAFT, 0, false)), ON, start), Due::Remove);
        assert_eq!(clock.look(Some((DRAFT, 1, true)), ON, at(1)), Due::Keep);
        let rested = 1 + QUIET.as_secs();
        assert_eq!(
            clock.look(Some((DRAFT, 1, true)), ON, at(rested)),
            Due::Write
        );
        clock.written(at(rested));
        assert_eq!(
            clock.look(Some((DRAFT, 1, true)), ON, at(rested + 1)),
            Due::Keep
        );

        // Changed every tick: written once the changes waited too long.
        let mut busy = Clock::default();
        let longest = LONGEST_UNBACKED.as_secs();
        for second in 0..longest {
            assert_eq!(
                busy.look(Some((DRAFT, second + 1, true)), ON, at(second)),
                Due::Keep
            );
        }
        assert_eq!(
            busy.look(Some((DRAFT, longest + 1, true)), ON, at(longest)),
            Due::Write
        );

        assert_eq!(
            clock.look(Some((DRAFT, 1, true)), OFF, at(rested)),
            Due::Remove
        );
        assert_eq!(clock, Clock::default());
    }

    #[test]
    fn a_draft_whose_backup_was_stopped_is_not_backed_up_again() {
        let start = Instant::now();
        let later = start + QUIET + Duration::from_secs(1);
        let other = DocumentId::from_number(2);
        let mut clock = Clock::default();
        clock.stop(Some(DRAFT));
        assert_eq!(clock.look(Some((DRAFT, 1, true)), ON, start), Due::Remove);
        assert_eq!(clock.look(Some((DRAFT, 1, true)), ON, later), Due::Remove);
        assert_eq!(clock.look(Some((other, 1, true)), ON, start), Due::Keep);
        assert_eq!(clock.look(Some((other, 1, true)), ON, later), Due::Write);
    }

    #[test]
    fn a_backup_of_a_program_still_running_is_not_offered() -> std::io::Result<()> {
        let folder = TempDir::new()?;
        let running = Backups::open(Some(folder.path().to_path_buf()));
        running.write(DRAFT, &saved(), None, false)?;
        let other = Backups::open(Some(folder.path().to_path_buf()));
        assert_eq!(other.left(), Vec::new());
        Ok(())
    }

    #[test]
    fn a_backup_left_behind_is_offered_and_can_be_discarded() -> std::io::Result<()> {
        let folder = TempDir::new()?;
        let ended = Backups::open(Some(folder.path().to_path_buf()));
        let saved_as = folder.path().join("invoice.d2e");
        ended.write(DRAFT, &saved(), Some(&saved_as), false)?;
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
            later.found(&entry.id).map(|found| found.saved_as),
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
        ended.write(DRAFT, &saved(), Some(&saved_as), false)?;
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
                .is_some_and(|found| found.saved_as.is_none())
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
        backups.write(DRAFT, &saved(), None, false)?;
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

    /// A backup holds the history of its draft, or leaves it out where it is
    /// never to be saved. Neither is one too large for the file, so what was
    /// noted of that ends.
    #[test]
    fn a_backup_holds_the_history_unless_that_is_never_saved() -> std::io::Result<()> {
        let folder = TempDir::new()?;
        let pdf = folder.path().join("invoice.pdf");
        std::fs::write(&pdf, pdf_of(&[&invoice_page("RE-1")]))?;
        for with_history in [true, false] {
            let inner = folder.path().join(format!("backups-{with_history}"));
            let session = DraftSession::default();
            let DraftOutcome::Drafted { draft } = draft_file(&session, Some(&pdf)) else {
                unreachable!("the file is a PDF with text")
            };
            let id = DocumentId::from_number(draft.id);
            let place = NamedPlace {
                term: bt::INVOICE_NUMBER,
                within: Vec::new(),
            };
            let change = Change::Set {
                text: "RE-2".to_owned(),
                scheme: None,
            };
            let _changed = change_value(&session, id, &place, change);
            let _noted = session.change(id, |held| held.backup_lacks = BackupLacks::History);
            let ended = Backups::open(Some(inner.clone()));
            assert!(ended.write_now(&session, id, with_history));
            assert_eq!(
                session.held(id).map(|held| held.backup_lacks),
                Some(BackupLacks::Nothing)
            );
            drop(ended);
            let later = Backups::open(Some(inner));
            let left = later.left();
            let Some(entry) = left.first() else {
                unreachable!("the backup was just written")
            };
            let session = DraftSession::default();
            let recovered = later.recover(&session, &entry.id, OFF, |_| false);
            let DraftOutcome::Drafted { draft } = recovered else {
                unreachable!("the backup can be read")
            };
            assert_eq!(draft.history.steps.len(), usize::from(with_history));
        }
        Ok(())
    }

    // The table of Clock::look: a backup written when the history was chosen
    // otherwise is written again at once, though the draft just changed.
    #[test]
    fn a_backup_follows_the_choice_of_the_history_at_once() {
        const WITHOUT: Chosen = Chosen {
            switched_on: true,
            with_history: false,
        };
        let start = Instant::now();
        let mut clock = Clock::default();
        assert_eq!(
            clock.look(Some((DRAFT, 1, true)), WITHOUT, start),
            Due::Keep
        );
        assert_eq!(clock.look(Some((DRAFT, 1, true)), ON, start), Due::Keep);
        clock.written(start);
        assert_eq!(clock.look(Some((DRAFT, 1, true)), ON, start), Due::Keep);
        for revision in [1, 2] {
            let mut clock = clock;
            let seen = Some((DRAFT, revision, true));
            assert_eq!(clock.look(seen, WITHOUT, start), Due::Write);
            clock.written(start);
            assert_eq!(clock.look(seen, WITHOUT, start), Due::Keep);
        }
    }

    /// Why the history of its draft file was not taken up is told of a draft
    /// recovered as well, where it still stands for that file; a reason this
    /// program does not know costs no backup.
    #[test]
    fn a_draft_recovered_tells_that_the_history_of_its_file_was_not_taken_up() -> std::io::Result<()>
    {
        let folder = TempDir::new()?;
        let pdf = folder.path().join("invoice.pdf");
        std::fs::write(&pdf, pdf_of(&[&invoice_page("RE-1")]))?;
        let theirs = folder.path().join("invoice.d2e");
        std::fs::write(&theirs, b"draft file of a later version")?;
        let inner = folder.path().join("backups");
        let session = DraftSession::default();
        let DraftOutcome::Drafted { draft } = draft_file(&session, Some(&pdf)) else {
            unreachable!("the file is a PDF with text")
        };
        let id = DocumentId::from_number(draft.id);
        let unread = Some(HistoryDropped::Newer { version: 2 });
        let _changed = session.change(id, |held| {
            held.history_unread = unread;
            held.saved_as = Some(theirs.clone());
            held.count_change();
        });
        let ended = Backups::open(Some(inner.clone()));
        assert!(ended.write_now(&session, id, true));
        drop(ended);
        let later = Backups::open(Some(inner.clone()));
        let left = later.left();
        let Some(entry) = left.first() else {
            unreachable!("the backup was just written")
        };
        let recovered = |held_elsewhere: bool| {
            let session = DraftSession::default();
            let outcome = later.recover(&session, &entry.id, OFF, |_| held_elsewhere);
            let DraftOutcome::Drafted { draft } = outcome else {
                unreachable!("the backup can be read")
            };
            // Let go, its backup stays to be recovered once more.
            later
                .kept_left
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clear();
            draft.history_note
        };
        assert_eq!(recovered(false), Some(HistoryNote::Newer));
        assert_eq!(recovered(true), None);
        let note = inner.join(super::file_name(&entry.id, super::NOTE_EXTENSION));
        let text = std::fs::read_to_string(&note)?.replace("newer", "unheardOf");
        std::fs::write(&note, text)?;
        assert_eq!(recovered(false), None);
        Ok(())
    }

    #[test]
    fn the_own_backup_is_removed_and_none_is_left() -> std::io::Result<()> {
        let folder = TempDir::new()?;
        let backups = Backups::open(Some(folder.path().to_path_buf()));
        backups.write(DRAFT, &saved(), None, false)?;
        backups.remove_own(DRAFT);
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
        let DraftOutcome::Drafted { draft } = draft_file(&ended_session, Some(&pdf)) else {
            return Err(std::io::Error::other("no draft"));
        };
        let drafted = DocumentId::from_number(draft.id);
        let held = ended_session
            .held(drafted)
            .ok_or_else(|| std::io::Error::other("no draft"))?;
        let ended = Backups::open(Some(folder.join("backups")));
        ended.write(drafted, &saved_of(&held, true), None, false)?;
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

    #[test]
    fn a_draft_opened_read_only_is_taken_up_read_only() -> std::io::Result<()> {
        let folder = TempDir::new()?;
        let theirs = folder.path().join("theirs.d2e");
        std::fs::write(&theirs, b"draft of another window")?;
        let pdf = folder.path().join("invoice.pdf");
        std::fs::write(&pdf, pdf_of(&[&invoice_page("RE-1")]))?;
        let ended_session = DraftSession::default();
        let DraftOutcome::Drafted { draft } = draft_file(&ended_session, Some(&pdf)) else {
            return Err(std::io::Error::other("no draft"));
        };
        let drafted = DocumentId::from_number(draft.id);
        let held = ended_session
            .held(drafted)
            .ok_or_else(|| std::io::Error::other("no draft"))?;
        let ended = Backups::open(Some(folder.path().join("backups")));
        ended.write(drafted, &saved_of(&held, true), Some(&theirs), true)?;
        drop(ended);

        let later = Backups::open(Some(folder.path().join("backups")));
        let id = later
            .left()
            .first()
            .map(|entry| entry.id.clone())
            .ok_or_else(|| std::io::Error::other("no backup left"))?;
        let session = DraftSession::default();
        let DraftOutcome::Drafted { draft } = later.recover(&session, &id, ON, |_| false) else {
            return Err(std::io::Error::other("not recovered"));
        };
        assert!(draft.read_only);
        // Not locked, and backed up read-only again.
        assert!(session.lockable().is_empty());
        let recovered = DocumentId::from_number(draft.id);
        assert!(session.held(recovered).is_some_and(|held| held.read_only));
        drop(later);
        let after = Backups::open(Some(folder.path().join("backups")));
        let again = after
            .left()
            .first()
            .and_then(|entry| after.found(&entry.id))
            .ok_or_else(|| std::io::Error::other("no backup written"))?;
        assert!(again.read_only);
        assert_eq!(std::fs::read(&theirs)?, b"draft of another window");
        Ok(())
    }

    #[test]
    fn a_draft_whose_file_another_window_holds_is_taken_up_without_it() -> std::io::Result<()> {
        let folder = TempDir::new()?;
        let theirs = folder.path().join("theirs.d2e");
        std::fs::write(&theirs, b"draft of another window")?;
        let pdf = folder.path().join("invoice.pdf");
        std::fs::write(&pdf, pdf_of(&[&invoice_page("RE-1")]))?;
        let ended_session = DraftSession::default();
        let DraftOutcome::Drafted { draft } = draft_file(&ended_session, Some(&pdf)) else {
            return Err(std::io::Error::other("no draft"));
        };
        let drafted = DocumentId::from_number(draft.id);
        let held = ended_session
            .held(drafted)
            .ok_or_else(|| std::io::Error::other("no draft"))?;
        let ended = Backups::open(Some(folder.path().join("backups")));
        ended.write(drafted, &saved_of(&held, true), Some(&theirs), false)?;
        drop(ended);

        let later = Backups::open(Some(folder.path().join("backups")));
        let id = later
            .left()
            .first()
            .map(|entry| entry.id.clone())
            .ok_or_else(|| std::io::Error::other("no backup left"))?;
        let session = DraftSession::default();
        let outcome = later.recover(&session, &id, ON, |path| path == theirs);
        let DraftOutcome::Drafted { draft } = outcome else {
            return Err(std::io::Error::other("not recovered"));
        };
        assert_eq!(draft.saved_name, None, "saving asks for a file");
        assert!(session.lockable().is_empty());
        Ok(())
    }

    // The table of Backups::recover, row by row.
    #[test]
    fn a_recovered_draft_is_backed_up_at_once_before_the_backup_left_goes() -> std::io::Result<()> {
        let folder = TempDir::new()?;
        let (id, session) = left_behind(folder.path())?;
        let backups = Backups::open(Some(folder.path().join("backups")));
        let outcome = backups.recover(&session, &id, ON, |_| false);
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
        let DraftOutcome::Drafted { draft } = backups.recover(&session, &id, OFF, |_| false) else {
            unreachable!("the backup left behind holds a draft")
        };
        let recovered = DocumentId::from_number(draft.id);
        let backup = folder.path().join("backups").join(format!("{id}.d2e"));
        assert!(backup.exists());
        // Another program started meanwhile does not offer it: it is held.
        let other = Backups::open(Some(folder.path().join("backups")));
        assert_eq!(other.left(), Vec::new());
        // Saving another draft leaves it; saving its own draft lets it go.
        backups.draft_saved(DocumentId::next());
        assert!(backup.exists());
        backups.draft_saved(recovered);
        assert!(!backup.exists());
        Ok(())
    }

    /// The backups of this program that a program started later finds.
    fn found_later(folder: &std::path::Path) -> usize {
        Backups::open(Some(folder.to_path_buf())).left().len()
    }

    #[test]
    fn the_window_waits_for_a_backup_being_written_a_while_at_most() {
        let backups = Backups::open(None);
        let session = DraftSession::default();
        std::thread::scope(|scope| {
            // A backup being written holds the clocks: the window waits.
            let held_by_a_write = backups
                .clocks
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let closing = scope.spawn(|| backups.end(&session, false, Instant::now() + PATIENCE));
            // Once the end began, it cannot finish while the clocks are
            // held, short of its while: no time decides this.
            while !backups.end_began() {
                std::thread::yield_now();
            }
            assert!(
                !closing.is_finished(),
                "did not wait for the backup written"
            );
            drop(held_by_a_write);
            assert_eq!(closing.join().ok(), Some(true));
        });
        // Written on a folder that hangs, another run: the window gives up
        // after the while.
        let backups = Backups::open(None);
        let hanging = backups
            .clocks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let ended = std::thread::scope(|scope| {
            scope
                .spawn(|| backups.end(&session, false, Instant::now() + SHORT_WAIT))
                .join()
                .ok()
        });
        drop(hanging);
        assert_eq!(ended, Some(false));
    }

    #[test]
    fn the_end_keeps_the_backups_held_stops_writing_and_waits_once() -> std::io::Result<()> {
        let folder = TempDir::new()?;
        let inner = folder.path().join("backups");
        let pdf = folder.path().join("kept.pdf");
        std::fs::write(&pdf, pdf_of(&[&invoice_page("RE-1")]))?;
        let session = DraftSession::default();
        let DraftOutcome::Drafted { draft } = draft_file(&session, Some(&pdf)) else {
            unreachable!("the file is a PDF with text")
        };
        let kept = DocumentId::from_number(draft.id);
        let _changed = session.change(kept, Held::count_change);
        let backups = Backups::open(Some(inner.clone()));
        let closed = DocumentId::next();
        assert!(backups.write_now(&session, kept, true));
        backups.write(closed, &saved(), None, false)?;
        backups.stop_soon(closed);
        let exist = |draft| files_of(&inner, &backups.own_name(draft)).map(|path| path.exists());
        assert!(backups.end(&session, true, Instant::now() + PATIENCE));
        // The one held stays whole, the one of the tab closed goes.
        assert_eq!(exist(kept), [true; 3], "the backup held was not kept whole");
        assert_eq!(
            exist(closed),
            [false; 3],
            "the backup of a tab closed stayed"
        );
        // Nothing is written from then, though it was kept.
        assert!(!backups.is_stopped(kept), "a backup held was stopped");
        assert!(
            !backups.unless_stopped(kept, || true),
            "a backup was written after the end"
        );
        // Begun once: asked again to end, with the draft still held, it does
        // nothing, at once: the backup held is neither stopped nor removed.
        assert!(backups.end_began());
        let hanging = backups
            .clocks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        assert!(backups.end(&session, false, Instant::now() + PATIENCE));
        drop(hanging);
        assert!(!backups.is_stopped(kept), "asked again, the end stopped it");
        assert!(backups.removed(PATIENCE));
        assert_eq!(exist(kept), [true; 3], "asked again, the end removed it");
        Ok(())
    }

    #[test]
    fn the_end_gives_up_after_its_while_where_a_backup_is_written() {
        let backups = Backups::open(None);
        let hanging = backups
            .clocks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let ended = std::thread::scope(|scope| {
            scope
                .spawn(|| backups.end(&DraftSession::default(), true, Instant::now() + SHORT_WAIT))
                .join()
                .ok()
        });
        drop(hanging);
        assert_eq!(ended, Some(false));
    }

    #[test]
    fn a_draft_let_go_leaves_the_backups_stopped() {
        let backups = Backups::open(None);
        let id = DocumentId::next();
        backups.stop_soon(id);
        assert!(backups.is_stopped(id));
        backups.tick(&DraftSession::default(), ON);
        assert!(backups.stopped().is_empty(), "the set grows no further");
    }

    #[test]
    fn a_backup_stopped_while_it_is_written_is_removed_once_written() -> std::io::Result<()> {
        let folder = TempDir::new()?;
        let inner = folder.path().join("backups");
        let backups = Backups::open(Some(inner.clone()));
        let program_only = std::fs::read_dir(&inner)?.count();
        let id = DocumentId::next();
        // The tick writes on one thread; the window stops it on another, after
        // the tick looked whether it was stopped and before it writes: the
        // removal the window hands on is done before anything is written, and
        // only the one handed on once written takes what was written.
        let looked = std::sync::Barrier::new(2);
        let stopped = std::sync::Barrier::new(2);
        let outcome = std::thread::scope(|scope| {
            let writing = scope.spawn(|| {
                backups.unless_stopped(id, || {
                    looked.wait();
                    stopped.wait();
                    backups.write(id, &saved(), None, false).is_ok()
                })
            });
            looked.wait();
            backups.stop_soon(id);
            // Asserted once the writing thread was let go, so that a failure
            // never leaves it waiting.
            let first_done = backups.removed(PATIENCE);
            stopped.wait();
            (first_done, writing.join().ok())
        });
        let (first_done, wrote) = outcome;
        assert!(first_done, "the first removal is done");
        assert_eq!(wrote, Some(false));
        assert!(backups.removed(PATIENCE));
        assert_eq!(
            std::fs::read_dir(&inner)?.count(),
            program_only,
            "none is left"
        );
        Ok(())
    }

    #[test]
    fn no_backup_is_written_once_the_window_closes_a_draft_recovered_neither() {
        let backups = Backups::open(None);
        let id = DocumentId::next();
        assert!(backups.end(&DraftSession::default(), false, Instant::now() + PATIENCE));
        assert!(
            !backups.unless_stopped(id, || true),
            "written after the end"
        );
    }

    #[test]
    fn the_window_waits_for_a_tab_closed_right_before() -> std::io::Result<()> {
        let folder = TempDir::new()?;
        let inner = folder.path().join("backups");
        let session = DraftSession::default();
        let mut drafts = Vec::new();
        for (name, number) in [("first.pdf", "RE-1"), ("second.pdf", "RE-2")] {
            let pdf = folder.path().join(name);
            std::fs::write(&pdf, pdf_of(&[&invoice_page(number)]))?;
            let DraftOutcome::Drafted { draft } = draft_file(&session, Some(&pdf)) else {
                unreachable!("the file is a PDF with text")
            };
            let id = DocumentId::from_number(draft.id);
            let _changed = session.change(id, Held::count_change);
            drafts.push(id);
        }
        let [first, second] = drafts[..] else {
            unreachable!("two drafts are held")
        };
        let backups = Backups::open(Some(inner.clone()));
        let program_only = std::fs::read_dir(&inner)?.count();
        assert!(backups.write_now(&session, first, true));
        assert!(backups.write_now(&session, second, true));
        // The tab of the first closed, the window right after.
        backups.stop_soon(first);
        session.let_go(first);
        assert!(backups.end(&session, false, Instant::now() + PATIENCE));
        assert_eq!(std::fs::read_dir(&inner)?.count(), program_only);
        Ok(())
    }

    #[test]
    fn a_backup_stopped_at_once_is_never_written_and_its_files_go_apart() -> std::io::Result<()> {
        let folder = TempDir::new()?;
        let inner = folder.path().join("backups");
        let pdf = folder.path().join("invoice.pdf");
        std::fs::write(&pdf, pdf_of(&[&invoice_page("RE-1")]))?;
        let session = DraftSession::default();
        let DraftOutcome::Drafted { draft } = draft_file(&session, Some(&pdf)) else {
            unreachable!("the file is a PDF with text")
        };
        let id = DocumentId::from_number(draft.id);
        let _changed = session.change(id, Held::count_change);
        let backups = Backups::open(Some(inner.clone()));
        let program_only = std::fs::read_dir(&inner)?.count();
        assert!(backups.write_now(&session, id, true));
        assert!(std::fs::read_dir(&inner)?.count() > program_only);

        backups.stop_soon(id);
        // Still held, as while the window closes, and due at once: not
        // written again.
        let _changed = session.change(id, Held::count_change);
        assert!(
            !backups.write_now(&session, id, true),
            "a backup stopped was written"
        );
        backups.tick(&session, ON);
        // Removed apart; the window waits for it, a while at most.
        assert!(backups.removed(PATIENCE));
        assert_eq!(
            std::fs::read_dir(&inner)?.count(),
            program_only,
            "its files went"
        );
        session.let_go(id);
        drop(backups);
        assert_eq!(found_later(&inner), 0, "nothing left to be offered");
        Ok(())
    }

    #[test]
    fn each_draft_has_a_backup_of_its_own_and_closing_one_removes_only_its() -> std::io::Result<()>
    {
        let folder = TempDir::new()?;
        let inner = folder.path().join("backups");
        let session = DraftSession::default();
        let mut drafts = Vec::new();
        for (name, number) in [("first.pdf", "RE-1"), ("second.pdf", "RE-2")] {
            let pdf = folder.path().join(name);
            std::fs::write(&pdf, pdf_of(&[&invoice_page(number)]))?;
            let DraftOutcome::Drafted { draft } = draft_file(&session, Some(&pdf)) else {
                unreachable!("the file is a PDF with text")
            };
            let id = DocumentId::from_number(draft.id);
            let _changed = session.change(id, |held| held.write_for(Profile::XRechnung));
            drafts.push(id);
        }
        let [first, second] = drafts[..] else {
            unreachable!("two drafts are held")
        };
        let backups = Backups::open(Some(inner.clone()));
        assert!(backups.write_now(&session, first, true));
        assert!(backups.write_now(&session, second, true));
        // Both are held by this program while it runs.
        assert_eq!(found_later(&inner), 0);

        backups.stop(first);
        session.let_go(first);
        backups.tick(&session, ON);
        drop(backups);
        let left = Backups::open(Some(inner)).left();
        let [entry] = left.as_slice() else {
            unreachable!("one backup is left: {left:?}")
        };
        assert_eq!(entry.name, "second.pdf");
        Ok(())
    }

    #[test]
    fn a_draft_lost_by_a_failure_keeps_its_backup_for_the_next_start() -> std::io::Result<()> {
        let folder = TempDir::new()?;
        let inner = folder.path().join("backups");
        let pdf = folder.path().join("invoice.pdf");
        std::fs::write(&pdf, pdf_of(&[&invoice_page("RE-1")]))?;
        let session = DraftSession::default();
        let DraftOutcome::Drafted { draft } = draft_file(&session, Some(&pdf)) else {
            unreachable!("the file is a PDF with text")
        };
        let id = DocumentId::from_number(draft.id);
        let _changed = session.change(id, Held::count_change);
        let backups = Backups::open(Some(inner.clone()));
        assert!(backups.write_now(&session, id, true));
        // Let go without its backup stopped, as after a failing change.
        session.let_go(id);
        backups.tick(&session, ON);
        // Held while this program runs, offered once it ended.
        assert_eq!(found_later(&inner), 0);
        drop(backups);
        assert_eq!(found_later(&inner), 1);
        Ok(())
    }

    #[test]
    fn closing_the_window_removes_the_backups_of_all_drafts() -> std::io::Result<()> {
        let folder = TempDir::new()?;
        let inner = folder.path().join("backups");
        let session = DraftSession::default();
        for (name, number) in [("first.pdf", "RE-1"), ("second.pdf", "RE-2")] {
            let pdf = folder.path().join(name);
            std::fs::write(&pdf, pdf_of(&[&invoice_page(number)]))?;
            let _drafted = draft_file(&session, Some(&pdf));
        }
        let backups = Backups::open(Some(inner.clone()));
        for id in session.ids() {
            assert!(backups.write_now(&session, id, true));
        }
        assert!(backups.end(&session, false, Instant::now() + PATIENCE));
        drop(backups);
        assert_eq!(found_later(&inner), 0);
        Ok(())
    }

    #[test]
    fn a_backup_that_is_gone_is_answered_as_gone() -> std::io::Result<()> {
        let folder = TempDir::new()?;
        let backups = Backups::open(Some(folder.path().to_path_buf()));
        assert_eq!(
            backups.recover(&DraftSession::default(), "none", ON, |_| false),
            DraftOutcome::Gone
        );
        Ok(())
    }
}
