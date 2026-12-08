// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Two writers on one draft file: a draft file can be open in two windows of
//! the program at once, or on two computers where it lies in a shared or
//! synchronised folder, and the one saved last would replace the other's work
//! without a word.
//!
//! While a window holds a draft from a draft file, it keeps a small file
//! beside it, `.~<file name>.lock` ([`lock_path`]): the computer, the user,
//! the version of the program, its process and when the draft was opened and
//! the lock last written again. The lock is written again every
//! [`REFRESH_SECS`] and removed when the draft is closed, so one left by a
//! crash or a lost connection goes stale ([`Lock::is_stale`]) and is ignored
//! instead of keeping anyone out; so is one whose process has ended or whose
//! process number another program took over ([`Lock::status`]). Failing to
//! write a lock, as in a folder that may not be written to, never keeps a
//! draft file from opening. What cannot be read as a lock holds the draft
//! file: nothing is removed that was not read and judged left behind.
//!
//! Opening a draft file whose lock another window holds is asked about
//! ([`holder`]): opened read-only, opened all the same, or not at all.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sysinfo::{Pid, ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, System};

use crate::file;

/// How often the lock of a draft file open is written again, in seconds.
pub const REFRESH_SECS: u64 = 60;

/// How long a lock not written again belongs to a window that is gone, in
/// seconds: three refreshes missed.
pub const STALE_SECS: u64 = 3 * REFRESH_SECS;

/// The largest lock that is read; a real one holds a few hundred bytes.
const MAX_LOCK_BYTES: u64 = 4096;

/// How far two readings of the start of one process may lie apart, in
/// seconds: the start is read from the clock of the system and, on Linux,
/// from the time it booted, which can differ by a second between readings.
const START_SLACK_SECS: u64 = 5;

/// How many characters of the name of a program count: Linux lists a
/// program under no more than these.
const PROGRAM_NAME_CHARS: usize = 15;

/// What the name of a lock begins and ends with, around the name of its
/// draft file.
const LOCK_PREFIX: &str = ".~";
const LOCK_SUFFIX: &str = ".lock";

/// The name a lock gives the draft file whose own name cannot be read.
const UNNAMED_DRAFT: &str = "draft";

/// Where the name of the user is looked for, in this order.
const USER_VARIABLES: [&str; 3] = ["USER", "USERNAME", "LOGNAME"];

/// The lock of the draft file at `path`: `.~<file name>.lock` in the same
/// folder.
#[must_use]
pub fn lock_path(path: &Path) -> PathBuf {
    let name = path.file_name().map_or_else(
        || UNNAMED_DRAFT.to_owned(),
        |name| name.to_string_lossy().into_owned(),
    );
    path.with_file_name(format!("{LOCK_PREFIX}{name}{LOCK_SUFFIX}"))
}

/// Seconds since 1970; none before, where the clock is that far off.
#[must_use]
pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// Who holds a draft file open, as its lock says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lock {
    /// The name of the computer.
    pub host: String,
    /// The name of the user.
    pub user: String,
    /// The version of the program that wrote it.
    pub app: String,
    /// The number of the process that wrote it.
    pub pid: u32,
    /// When the draft was opened, in seconds since 1970.
    pub opened: u64,
    /// When the lock was written last, in seconds since 1970.
    pub refreshed: u64,
    /// When the process that wrote it started, in seconds since 1970, so
    /// that a later process with the same number is told apart; none where
    /// the system does not tell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub process_started: Option<u64>,
    /// The name of the program that wrote it, for the same purpose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub process_exe: Option<String>,
}

/// What tells one process from a later one with the same number. What the
/// system does not tell is none and never compared.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProcessIdentity {
    /// When the process started, in seconds since 1970.
    pub started: Option<u64>,
    /// The name of the program, as the system lists it.
    pub exe: Option<String>,
}

/// What looking up a process number found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProcessState {
    /// A process with this number runs.
    Running(ProcessIdentity),
    /// No process has this number, or it has ended and waits to be
    /// collected.
    Gone,
    /// It cannot be told: a number of 0, or a system the lookup does not
    /// know.
    Unknown,
}

/// Why a lock holds its draft file no longer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StaleReason {
    /// Not written again for [`STALE_SECS`], or dated that far ahead: the
    /// window is gone.
    Expired,
    /// Written on this computer by a process that runs no longer.
    DeadProcess,
    /// The number runs again, but as another process: its start or its
    /// program differs from the lock's.
    RecycledPid,
}

/// Whether a lock still holds its draft file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockStatus {
    /// Fresh, and its process is this one or was seen running on this
    /// computer.
    Live,
    /// Left behind: no window holds the draft file, so the lock is ignored.
    Stale(StaleReason),
    /// Fresh, but its process cannot be looked up, as on another computer or
    /// of another user: it holds the draft file.
    Unknown,
}

impl Lock {
    /// The lock of this process on a draft file opened at `opened`.
    #[must_use]
    pub fn mine(opened: u64) -> Self {
        let own = own_identity();
        Self {
            host: host_name(),
            user: user_name(),
            app: env!("CARGO_PKG_VERSION").to_owned(),
            pid: std::process::id(),
            opened,
            refreshed: opened,
            process_started: own.started,
            process_exe: own.exe.clone(),
        }
    }

    /// Whether the lock still holds its draft file at `now`
    /// ([`Self::status_by`] with the processes of the system).
    #[must_use]
    pub fn status(&self, now: u64) -> LockStatus {
        self.status_by(now, process_state)
    }

    /// Whether the lock still holds its draft file at `now`, with `lookup`
    /// finding the process of a number.
    ///
    /// | The lock                                           | Status            |
    /// | -------------------------------------------------- | ----------------- |
    /// | this process's own                                 | live, not looked up |
    /// | another computer or user, fresh                    | unknown, not looked up |
    /// | another computer or user, expired or far ahead     | stale: expired    |
    /// | this computer and user, no such process, fresh     | stale: dead process |
    /// | the same, expired                                  | stale: expired    |
    /// | the lookup cannot tell, fresh                      | unknown           |
    /// | the lookup cannot tell, expired                    | stale: expired    |
    /// | a process runs that started after the lock was     | stale: recycled   |
    /// | written last, or, without both starts, is another  |                   |
    /// | program                                            |                   |
    /// | the process runs, fresh                            | live              |
    /// | the process runs and is the one that wrote it      | live: late, not   |
    /// | (a start or a program both know agrees), expired   | left behind       |
    /// | the process runs but is not known to be that one,  | stale: expired    |
    /// | expired                                            |                   |
    /// | without start and program (an older lock)          | judged by the     |
    /// |                                                    | number alone      |
    #[must_use]
    pub fn status_by(&self, now: u64, lookup: impl FnOnce(u32) -> ProcessState) -> LockStatus {
        if self.is_mine() {
            return LockStatus::Live;
        }
        let expired = self.is_stale(now);
        // The processes of another user may be hidden from this one. A lock
        // written on a computer without a name may come from any other such
        // computer, and is never looked up here.
        if self.host.is_empty() || self.host != host_name() || self.user != user_name() {
            return if expired {
                LockStatus::Stale(StaleReason::Expired)
            } else {
                LockStatus::Unknown
            };
        }
        match lookup(self.pid) {
            ProcessState::Gone | ProcessState::Unknown if expired => {
                LockStatus::Stale(StaleReason::Expired)
            }
            ProcessState::Gone => LockStatus::Stale(StaleReason::DeadProcess),
            ProcessState::Unknown => LockStatus::Unknown,
            ProcessState::Running(running) if self.recycled_by(&running) => {
                LockStatus::Stale(StaleReason::RecycledPid)
            }
            // Late, but the same process still runs, as on a computer that
            // was asleep: not left behind.
            ProcessState::Running(running) if expired && !self.confirmed_by(&running) => {
                LockStatus::Stale(StaleReason::Expired)
            }
            ProcessState::Running(_) => LockStatus::Live,
        }
    }

    /// The process running under the lock's number is not the one that
    /// wrote it. Where both starts are known they decide: they differ, and
    /// the process started after the lock was written last, since no process
    /// writes a lock before it exists; the starts alone drift when the clock
    /// of the system is set. Where a start is missing, the names of the
    /// programs decide.
    fn recycled_by(&self, running: &ProcessIdentity) -> bool {
        match (
            self.process_started.filter(|start| *start > 0),
            running.started,
        ) {
            (Some(written), Some(now)) => {
                written.abs_diff(now) > START_SLACK_SECS
                    && now > self.refreshed.saturating_add(START_SLACK_SECS)
            }
            _ => matches!(
                (
                    self.process_exe.as_deref().filter(|exe| !exe.is_empty()),
                    running.exe.as_deref(),
                ),
                (Some(written), Some(now)) if !same_exe(written, now)
            ),
        }
    }

    /// The process running is positively the one that wrote the lock: a
    /// start or a name of a program both know agrees. A lock without either
    /// is never confirmed.
    fn confirmed_by(&self, running: &ProcessIdentity) -> bool {
        let starts = matches!(
            (
                self.process_started.filter(|start| *start > 0),
                running.started
            ),
            (Some(_), Some(_))
        );
        let programs = matches!(
            (
                self.process_exe.as_deref().filter(|exe| !exe.is_empty()),
                running.exe.as_deref(),
            ),
            (Some(_), Some(_))
        );
        !self.recycled_by(running) && (starts || programs)
    }

    /// Not written again for [`STALE_SECS`] at `now`. A lock dated further
    /// ahead than that, by a computer whose clock is far off, is stale too:
    /// a wrong clock never keeps a draft file locked.
    #[must_use]
    pub const fn is_stale(&self, now: u64) -> bool {
        now.saturating_sub(self.refreshed) > STALE_SECS
            || self.refreshed.saturating_sub(now) > STALE_SECS
    }

    /// Written by this process. On a computer without a name, its number
    /// alone could be another nameless computer's: its start and program
    /// must agree as well.
    #[must_use]
    pub fn is_mine(&self) -> bool {
        if self.pid != std::process::id() || self.host != host_name() {
            return false;
        }
        let own = own_identity();
        !self.host.is_empty()
            || (self.process_started == own.started && self.process_exe == own.exe)
    }
}

/// The name of this computer; empty where it has none, which the window
/// names in its own language.
#[must_use]
pub fn host_name() -> String {
    gethostname::gethostname()
        .to_string_lossy()
        .trim()
        .to_owned()
}

/// The name of the user, as the environment says; empty where it does not.
fn user_name() -> String {
    USER_VARIABLES
        .iter()
        .find_map(|variable| {
            std::env::var(variable)
                .ok()
                .filter(|value| !value.trim().is_empty())
        })
        .unwrap_or_default()
}

/// The process with this number, if one runs, with its start and the name of
/// its program as the system lists them.
#[must_use]
pub fn process_state(pid: u32) -> ProcessState {
    if pid == 0 {
        return ProcessState::Unknown;
    }
    let pid = Pid::from_u32(pid);
    let Ok(mut system) = System::new() else {
        return ProcessState::Unknown;
    };
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        true,
        ProcessRefreshKind::nothing(),
    );
    match system.process(pid) {
        // A zombie has ended and only waits to be collected.
        Some(process) if process.status() != ProcessStatus::Zombie => {
            let exe = process.name().to_string_lossy().trim().to_owned();
            ProcessState::Running(ProcessIdentity {
                started: Some(process.start_time()).filter(|start| *start > 0),
                exe: Some(exe).filter(|exe| !exe.is_empty()),
            })
        }
        _ => ProcessState::Gone,
    }
}

/// What identifies this process, looked up once. Where the system does not
/// tell, the name of the program is that of this executable, and the start
/// stays unknown.
fn own_identity() -> &'static ProcessIdentity {
    static OWN: OnceLock<ProcessIdentity> = OnceLock::new();
    OWN.get_or_init(|| {
        let found = match process_state(std::process::id()) {
            ProcessState::Running(identity) => identity,
            ProcessState::Gone | ProcessState::Unknown => ProcessIdentity::default(),
        };
        let exe = found.exe.or_else(|| {
            std::env::current_exe().ok().and_then(|path| {
                path.file_name()
                    .map(|name| name.to_string_lossy().into_owned())
            })
        });
        ProcessIdentity {
            started: found.started,
            exe,
        }
    })
}

/// Two names of programs are the same: case does not matter, and only the
/// first [`PROGRAM_NAME_CHARS`] count.
fn same_exe(one: &str, other: &str) -> bool {
    let cut = |name: &str| {
        name.chars()
            .take(PROGRAM_NAME_CHARS)
            .collect::<String>()
            .to_lowercase()
    };
    cut(one) == cut(other)
}

/// What stands at the place of the lock of a draft file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    /// Nothing: no window holds the draft file.
    Nothing,
    /// A lock, read whole.
    Lock(Lock),
    /// Something that could not be read as a lock: not a file, too large,
    /// garbled, empty, or not readable just now. Who holds the draft file
    /// is not known.
    Unreadable,
}

/// What stands at the place of the lock beside the draft file at `path`.
///
/// | At the place of the lock                     | Found             |
/// | -------------------------------------------- | ----------------- |
/// | nothing                                      | nothing           |
/// | a file holding a lock                        | the lock          |
/// | a file larger than a lock, or one growing    | unreadable        |
/// | beyond while it is read                      |                   |
/// | a file that holds no lock (empty, garbled)   | unreadable        |
/// | a symbolic link, a folder, a device, a pipe  | unreadable, not   |
/// |                                              | opened            |
/// | a file that may not be read, or a failure of | unreadable        |
/// | the disk or the share while it is looked at  |                   |
/// | a file swapped for anything else between the | judged by what    |
/// | look and the opening                         | was opened        |
#[must_use]
pub fn look(path: &Path) -> Found {
    let place = lock_path(path);
    let meta = match fs::symlink_metadata(&place) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Found::Nothing,
        Err(_) => return Found::Unreadable,
    };
    if !meta.is_file() || meta.len() > MAX_LOCK_BYTES {
        return Found::Unreadable;
    }
    let Ok(opened) = File::open(&place) else {
        return Found::Unreadable;
    };
    if !opened.metadata().is_ok_and(|meta| meta.is_file()) {
        return Found::Unreadable;
    }
    let mut bytes = Vec::new();
    if opened
        .take(MAX_LOCK_BYTES + 1)
        .read_to_end(&mut bytes)
        .is_err()
        || bytes.len() as u64 > MAX_LOCK_BYTES
    {
        return Found::Unreadable;
    }
    serde_json::from_slice(&bytes).map_or(Found::Unreadable, Found::Lock)
}

/// The lock beside the draft file at `path`, if a readable one is there.
#[must_use]
pub fn read(path: &Path) -> Option<Lock> {
    match look(path) {
        Found::Lock(lock) => Some(lock),
        Found::Nothing | Found::Unreadable => None,
    }
}

/// Who holds the draft file, as its lock says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Holder {
    /// Nobody: no lock, or one left behind ([`LockStatus::Stale`]).
    Nobody,
    /// This process.
    Mine(Lock),
    /// Another window: the one its lock names, or one that is not known
    /// where the lock cannot be read. What is not known to be left behind
    /// holds the draft file.
    Elsewhere(Option<Lock>),
}

/// Who holds the draft file at `path` at `now`. Whether a late lock is left
/// behind, its status says, so that a window on a computer that was asleep
/// keeps its draft file.
#[must_use]
pub fn holder(path: &Path, now: u64) -> Holder {
    match look(path) {
        Found::Nothing => Holder::Nobody,
        Found::Unreadable => Holder::Elsewhere(None),
        Found::Lock(lock) if lock.is_mine() => Holder::Mine(lock),
        Found::Lock(lock) if matches!(lock.status(now), LockStatus::Stale(_)) => Holder::Nobody,
        Found::Lock(lock) => Holder::Elsewhere(Some(lock)),
    }
}

/// Whether anything but a file stands at the place of the lock, or its
/// folder is gone: no lock is written there.
fn unfit_place(place: &Path) -> Option<std::io::Error> {
    if fs::symlink_metadata(place).is_ok_and(|meta| !meta.is_file()) {
        return Some(std::io::Error::other("no lock at the place of the lock"));
    }
    if !place.parent().is_some_and(Path::is_dir) {
        return Some(std::io::ErrorKind::NotFound.into());
    }
    None
}

/// Writes `lock` beside the draft file at `path`, whole, in place of any
/// lock there.
///
/// | The place of the lock, and its folder        | Done              |
/// | -------------------------------------------- | ----------------- |
/// | nothing, or a lock                           | written           |
/// | a symbolic link                              | refused: what it  |
/// |                                              | leads to is not   |
/// |                                              | the program's     |
/// | anything else but a file                     | refused           |
/// | the folder is gone                           | refused: it is    |
/// |                                              | not made for a    |
/// |                                              | lock              |
/// | the folder may not be written to             | the error         |
///
/// # Errors
///
/// Why the lock was not written.
pub fn write(path: &Path, lock: &Lock) -> std::io::Result<()> {
    let place = lock_path(path);
    if let Some(unfit) = unfit_place(&place) {
        return Err(unfit);
    }
    let bytes = serde_json::to_vec_pretty(lock).map_err(std::io::Error::other)?;
    file::write_whole(&place, &bytes)
}

/// What linking a lock into its place came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Linked {
    /// The lock is in its place, whole, and no other window put one there.
    Yes,
    /// Something stands at the place already.
    Taken,
    /// Linking failed otherwise: the file system makes no links, or the
    /// disk or the share failed. What stands at the place is not known.
    Failed,
}

/// Puts `lock` in its place beside the draft file at `path` where nothing
/// stands there: written whole beside the place first, then linked into it,
/// which only one of several windows doing so at once can.
///
/// | The place of the lock, and its folder        | Linked             |
/// | -------------------------------------------- | ------------------ |
/// | nothing                                      | yes: whole at once |
/// | anything                                     | taken: nothing     |
/// |                                              | changed            |
/// | linking fails otherwise                      | failed: nothing    |
/// |                                              | written there      |
/// | the folder is gone, unfit, may not be        | the error: nothing |
/// | written to, or the disk is full              | left behind        |
fn link_new(path: &Path, lock: &Lock) -> std::io::Result<Linked> {
    let place = lock_path(path);
    if let Some(unfit) = unfit_place(&place) {
        return Err(unfit);
    }
    let bytes = serde_json::to_vec_pretty(lock).map_err(std::io::Error::other)?;
    let beside = file::pending_beside(&place);
    if let Err(error) = fs::write(&beside, &bytes) {
        let _removed = fs::remove_file(&beside);
        return Err(error);
    }
    let linked = fs::hard_link(&beside, &place);
    let _removed = fs::remove_file(&beside);
    Ok(match linked {
        Ok(()) => Linked::Yes,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Linked::Taken,
        Err(_) => Linked::Failed,
    })
}

/// Removes this process's lock on the draft file at `path`; another
/// window's lock stays.
pub fn remove(path: &Path) {
    if read(path).is_some_and(|lock| lock.is_mine()) {
        let _removed = fs::remove_file(lock_path(path));
    }
}

/// The locks this program holds, one for each draft file a draft held was
/// opened from or saved to, except a draft opened read-only, and one for
/// each draft file being opened or saved to just now. Draft files are named
/// as [`crate::documents::normalized`] names them, so that a file reached by
/// a link is locked and looked up where it lies.
///
/// What is not known to be left behind holds its draft file: a lock is
/// never removed or written over unless it was read and judged so.
///
/// Claiming ([`Self::claim`]), before the file is read or written:
///
/// | The place of the lock                        | Claim                 |
/// | -------------------------------------------- | --------------------- |
/// | nothing                                      | the lock linked in,   |
/// |                                              | whole; claimed        |
/// | nothing, two windows at once                 | one links it in; the  |
/// |                                              | other finds its lock: |
/// |                                              | refused               |
/// | this window's own lock                       | claimed; written      |
/// |                                              | again as opened then  |
/// | another window's lock that holds             | refused with it       |
/// | something that cannot be read               | refused, holder not   |
/// |                                              | known                 |
/// | a lock left behind                           | written over;         |
/// |                                              | claimed               |
/// | linking fails, the place found free or a     | written over;         |
/// | lock there left behind                       | claimed               |
/// | linking fails, a lock there that holds, or   | refused               |
/// | something that cannot be read                |                       |
/// | no lock can be written (unfit, folder gone   | claimed without a     |
/// | or not writable, disk full), none holds      | lock: the draft opens |
/// | the same, a lock there holds or is           | refused               |
/// | unreadable                                   |                       |
/// | the program ends                             | claimed, nothing      |
/// |                                              | written               |
///
/// Where nothing is linked, as for a lock left behind or on a file system
/// without links, the lock is written over, not linked in: two windows that
/// take the same place at the very same moment there are not told apart.
/// That is the limit of a lock in a file: it holds only as far as the file
/// system offers an operation that cannot be split.
///
/// A claim lasts as long as its [`Claimed`]: the draft file is kept locked
/// while it is read or written, whatever [`Self::keep`] is told meanwhile,
/// and from then on as long as it is wanted.
///
/// Keeping ([`Self::keep`]):
///
/// | The draft file                               | Done                  |
/// | -------------------------------------------- | --------------------- |
/// | newly wanted, nobody holds it, or this one   | its lock written      |
/// | wanted, refresh due, nobody else holds it    | written again         |
/// | wanted, another window holds it (opened all  | its lock left until   |
/// | the same), or its lock cannot be read        | stale, then taken     |
/// | claimed just now, not wanted yet             | kept                  |
/// | neither wanted nor claimed                   | its lock removed      |
/// | the program ends ([`Self::let_go_all`])      | all removed; none     |
/// |                                              | written after         |
#[derive(Debug, Default)]
pub struct Locks(Mutex<Holding>);

#[derive(Debug, Default)]
struct Holding {
    /// Each draft file held, with when it was opened.
    held: BTreeMap<PathBuf, u64>,
    /// How many claims of each draft file are still being opened or saved.
    claimed: BTreeMap<PathBuf, usize>,
    /// When the locks were written again last.
    refreshed: u64,
    /// The program ends: no lock is written any more.
    ended: bool,
}

/// A claim of a draft file: kept locked while it lasts.
#[derive(Debug)]
pub struct Claimed<'locks> {
    locks: &'locks Locks,
    path: PathBuf,
}

impl Drop for Claimed<'_> {
    fn drop(&mut self) {
        let mut holding = self.locks.holding();
        if let Some(count) = holding.claimed.get_mut(&self.path) {
            *count = count.saturating_sub(1);
            if *count == 0 {
                holding.claimed.remove(&self.path);
            }
        }
    }
}

impl Locks {
    /// Takes the lock of the draft file at `path` at `now`, before it is
    /// read or written, unless another window holds it.
    ///
    /// # Errors
    ///
    /// The lock of the window that holds the draft file; none where what
    /// stands at its place cannot be read.
    pub fn claim(&self, path: &Path, now: u64) -> Result<Claimed<'_>, Option<Box<Lock>>> {
        let mut holding = self.holding();
        if !holding.ended {
            let opened = take(path, now)?;
            holding.held.entry(path.to_path_buf()).or_insert(opened);
        }
        *holding.claimed.entry(path.to_path_buf()).or_default() += 1;
        Ok(Claimed {
            locks: self,
            path: path.to_path_buf(),
        })
    }

    /// Holds a lock for each of the draft files `wanted` and each claimed,
    /// and none for another, as at `now`.
    pub fn keep(&self, wanted: &BTreeSet<PathBuf>, now: u64) {
        let mut holding = self.holding();
        if holding.ended {
            return;
        }
        let refresh = now.saturating_sub(holding.refreshed) >= REFRESH_SECS;
        if refresh {
            holding.refreshed = now;
        }
        let Holding { held, claimed, .. } = &mut *holding;
        held.retain(|path, _| {
            let keep = wanted.contains(path) || claimed.contains_key(path);
            if !keep {
                remove(path);
            }
            keep
        });
        for path in wanted.iter().chain(claimed.keys()) {
            let new = !held.contains_key(path);
            let opened = *held.entry(path.clone()).or_insert(now);
            if (new || refresh) && !matches!(holder(path, now), Holder::Elsewhere(_)) {
                let _written = write(
                    path,
                    &Lock {
                        refreshed: now,
                        ..Lock::mine(opened)
                    },
                );
            }
        }
    }

    /// Removes every lock held, and writes none from now on: the program
    /// ends.
    pub fn let_go_all(&self) {
        let mut holding = self.holding();
        holding.ended = true;
        for path in holding.held.keys() {
            remove(path);
        }
        holding.held.clear();
    }

    /// The draft files held, also after a thread failed while it held the
    /// table: no work is done under it that could leave it half changed.
    fn holding(&self) -> MutexGuard<'_, Holding> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Takes the place of the lock of the draft file at `path` for this
/// process at `now`, as the table of [`Locks`] says. Answers when the draft
/// file counts as opened: then, or as its own lock says.
///
/// # Errors
///
/// The lock of the window that holds the draft file; none where what stands
/// at its place cannot be read.
fn take(path: &Path, now: u64) -> Result<u64, Option<Box<Lock>>> {
    let mine = Lock::mine(now);
    let linked = link_new(path, &mine);
    if matches!(linked, Ok(Linked::Yes)) {
        return Ok(now);
    }
    match holder(path, now) {
        Holder::Elsewhere(other) => Err(other.map(Box::new)),
        Holder::Mine(own) => {
            let _written = write(
                path,
                &Lock {
                    refreshed: now,
                    ..own.clone()
                },
            );
            Ok(own.opened)
        }
        Holder::Nobody => {
            // Left behind, or free where nothing could be linked: written
            // over. Where no lock can be written at all, the draft opens
            // without one.
            if linked.is_ok() {
                let _written = write(path, &mine);
            }
            Ok(now)
        }
    }
}

/// The draft files whose opening waits for the user's answer to "open
/// elsewhere", each under a number of its own. The path stays here; the
/// interface names the request by its number only.
#[derive(Debug, Default)]
pub struct AskedOpens {
    asked: Mutex<BTreeMap<u64, PathBuf>>,
    next: AtomicU64,
}

impl AskedOpens {
    /// Keeps the draft file at `path` to be asked about, and names it.
    #[must_use]
    pub fn ask(&self, path: PathBuf) -> u64 {
        let number = self.next.fetch_add(1, Ordering::Relaxed);
        self.asked().insert(number, path);
        number
    }

    /// The draft file asked about under `number`, taken out; none for a
    /// number answered already or never given.
    #[must_use]
    pub fn take(&self, number: u64) -> Option<PathBuf> {
        self.asked().remove(&number)
    }

    /// Forgets every question: the window that was to answer them starts
    /// anew and knows none of them.
    pub fn forget_all(&self) {
        self.asked().clear();
    }

    fn asked(&self) -> MutexGuard<'_, BTreeMap<u64, PathBuf>> {
        self.asked.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use tempfile::TempDir;

    use super::*;

    /// A process number no process has: far above what any system hands out.
    const NO_SUCH_PID: u32 = u32::MAX - 7;

    /// The name of another computer.
    const OTHER_HOST: &str = "OFFICE-PC";

    /// The name of another user.
    const OTHER_USER: &str = "someone-else";

    /// The name of the program in the locks of the tests.
    const PROGRAM: &str = "doc2einvoice";

    /// The name of another program.
    const OTHER_PROGRAM: &str = "notepad.exe";

    /// How long before `now` the process of the tests started.
    const STARTED_AGO: u64 = 3600;

    /// The name of the draft file of the tests.
    const DRAFT: &str = "invoice.d2e";

    /// A lock of this computer and user, of another process, fresh at `now`.
    fn theirs(now: u64) -> Lock {
        Lock {
            pid: std::process::id().wrapping_add(1),
            opened: now - STARTED_AGO + REFRESH_SECS,
            refreshed: now - REFRESH_SECS,
            process_started: Some(now - STARTED_AGO),
            process_exe: Some(PROGRAM.to_owned()),
            ..Lock::mine(now)
        }
    }

    /// The same lock, written on another computer.
    fn elsewhere(lock: Lock) -> Lock {
        Lock {
            host: OTHER_HOST.to_owned(),
            ..lock
        }
    }

    fn running(started: Option<u64>, exe: Option<&str>) -> ProcessState {
        ProcessState::Running(ProcessIdentity {
            started,
            exe: exe.map(String::from),
        })
    }

    fn never(_: u32) -> ProcessState {
        unreachable!("the process was looked up")
    }

    /// A lock as it lies on the disk.
    fn json(lock: &Lock) -> io::Result<Vec<u8>> {
        serde_json::to_vec(lock).map_err(io::Error::other)
    }

    /// A folder of the tests, with the draft file in it.
    fn draft_in_folder() -> io::Result<(TempDir, PathBuf)> {
        let folder = tempfile::tempdir()?;
        let draft = folder.path().join(DRAFT);
        Ok((folder, draft))
    }

    #[test]
    fn the_lock_lies_beside_its_draft_file_with_a_dot_and_a_tilde() {
        assert_eq!(
            lock_path(Path::new("/drafts/invoice.d2e")),
            Path::new("/drafts/.~invoice.d2e.lock")
        );
    }

    #[test]
    fn a_lock_round_trips_and_leaves_out_what_is_not_known() -> io::Result<()> {
        let mine = Lock::mine(now_secs());
        assert!(
            mine.process_exe
                .as_deref()
                .is_some_and(|exe| !exe.is_empty())
        );
        let read: Lock = serde_json::from_slice(&json(&mine)?).map_err(io::Error::other)?;
        assert_eq!(read, mine);
        let bare = Lock {
            process_started: None,
            process_exe: None,
            ..mine
        };
        let text = String::from_utf8(json(&bare)?).map_err(io::Error::other)?;
        assert!(!text.contains("process"), "{text}");
        let read: Lock = serde_json::from_str(&text).map_err(io::Error::other)?;
        assert_eq!(read, bare);
        Ok(())
    }

    #[test]
    fn a_lock_is_live_dead_recycled_expired_or_unknown() {
        let now = now_secs();
        let lock = theirs(now);
        let started = now - STARTED_AGO;
        let state = |lock: &Lock, state: ProcessState| lock.status_by(now, |_| state);

        // The same process runs; starts a few seconds apart are one start.
        assert_eq!(
            state(&lock, running(Some(started), Some(PROGRAM))),
            LockStatus::Live
        );
        assert_eq!(
            state(&lock, running(Some(started + 3), Some(PROGRAM))),
            LockStatus::Live
        );
        // A clock set moved the start, but the process started before the
        // lock was written last: it is the one; its program is not looked at.
        assert_eq!(
            state(&lock, running(Some(started + 600), Some(OTHER_PROGRAM))),
            LockStatus::Live
        );
        // Nothing runs under the number.
        assert_eq!(
            state(&lock, ProcessState::Gone),
            LockStatus::Stale(StaleReason::DeadProcess)
        );
        // Another process took the number over.
        assert_eq!(
            state(&lock, running(Some(now - 10), Some(PROGRAM))),
            LockStatus::Stale(StaleReason::RecycledPid)
        );
        assert_eq!(
            state(&lock, running(None, Some(OTHER_PROGRAM))),
            LockStatus::Stale(StaleReason::RecycledPid)
        );
        assert_eq!(state(&lock, running(None, Some(PROGRAM))), LockStatus::Live);
        // Not written again for too long, or dated far ahead.
        let expired = Lock {
            refreshed: now - STALE_SECS - 1,
            ..lock.clone()
        };
        assert_eq!(
            state(&expired, ProcessState::Gone),
            LockStatus::Stale(StaleReason::Expired)
        );
        assert_eq!(
            state(&expired, ProcessState::Unknown),
            LockStatus::Stale(StaleReason::Expired)
        );
        let ahead = Lock {
            refreshed: now + STALE_SECS + 1,
            ..lock.clone()
        };
        assert_eq!(
            state(&ahead, ProcessState::Gone),
            LockStatus::Stale(StaleReason::Expired)
        );
        // Late, but positively the process that wrote it: live.
        assert_eq!(
            state(&expired, running(Some(started), Some(PROGRAM))),
            LockStatus::Live
        );
        assert_eq!(
            state(&expired, running(None, Some(PROGRAM))),
            LockStatus::Live
        );
        let unidentified = Lock {
            process_started: None,
            process_exe: None,
            ..expired.clone()
        };
        assert_eq!(
            state(&unidentified, running(Some(started), Some(PROGRAM))),
            LockStatus::Stale(StaleReason::Expired)
        );
        // Another computer or user is never looked up.
        assert_eq!(
            elsewhere(lock.clone()).status_by(now, never),
            LockStatus::Unknown
        );
        let other_user = Lock {
            user: OTHER_USER.to_owned(),
            ..lock.clone()
        };
        assert_eq!(other_user.status_by(now, never), LockStatus::Unknown);
        assert_eq!(state(&lock, ProcessState::Unknown), LockStatus::Unknown);
        assert_eq!(
            elsewhere(expired).status_by(now, never),
            LockStatus::Stale(StaleReason::Expired)
        );
        // This process's own lock is live, without a lookup.
        assert_eq!(Lock::mine(now).status_by(now, never), LockStatus::Live);
    }

    #[test]
    fn a_lock_without_start_and_program_is_judged_by_its_number() {
        let now = now_secs();
        let old = Lock {
            process_started: None,
            process_exe: None,
            ..theirs(now)
        };
        assert_eq!(
            old.status_by(now, |_| running(Some(now - 10), Some(OTHER_PROGRAM))),
            LockStatus::Live
        );
        assert_eq!(
            old.status_by(now, |_| ProcessState::Gone),
            LockStatus::Stale(StaleReason::DeadProcess)
        );
    }

    #[test]
    fn the_processes_of_the_system_are_told_apart() {
        assert_eq!(process_state(NO_SUCH_PID), ProcessState::Gone);
        assert_eq!(process_state(0), ProcessState::Unknown);
        let ProcessState::Running(own) = process_state(std::process::id()) else {
            unreachable!("this process runs");
        };
        assert!(own.exe.is_some(), "{own:?}");
        assert_eq!(Lock::mine(now_secs()).process_exe, own.exe);
    }

    #[test]
    fn names_of_programs_compare_by_their_first_characters_ignoring_case() {
        assert!(same_exe("Doc2EInvoice.exe", "doc2einvoice.EXE"));
        assert!(same_exe("doc2einvoice-desktop", "doc2einvoice-de"));
        assert!(!same_exe(PROGRAM, OTHER_PROGRAM));
    }

    #[test]
    fn a_draft_file_is_held_by_a_lock_that_holds_or_cannot_be_read() -> io::Result<()> {
        let (_folder, draft) = draft_in_folder()?;
        let now = now_secs();
        assert_eq!(holder(&draft, now), Holder::Nobody, "no lock");
        let dead = Lock {
            pid: NO_SUCH_PID,
            ..theirs(now)
        };
        write(&draft, &dead)?;
        assert_eq!(holder(&draft, now), Holder::Nobody, "its process is gone");
        let other = elsewhere(dead);
        write(&draft, &other)?;
        assert_eq!(
            holder(&draft, now),
            Holder::Elsewhere(Some(other)),
            "another computer"
        );
        let mine = Lock::mine(now);
        write(&draft, &mine)?;
        assert_eq!(holder(&draft, now), Holder::Mine(mine), "its own");
        fs::write(lock_path(&draft), b"{garbled")?;
        assert_eq!(holder(&draft, now), Holder::Elsewhere(None), "not readable");
        Ok(())
    }

    #[test]
    fn what_is_no_lock_is_found_unreadable() -> io::Result<()> {
        let (_folder, draft) = draft_in_folder()?;
        let place = lock_path(&draft);
        assert_eq!(look(&draft), Found::Nothing);
        fs::write(&place, b"")?;
        assert_eq!(look(&draft), Found::Unreadable, "empty");
        fs::write(&place, b"{garbled")?;
        assert_eq!(look(&draft), Found::Unreadable, "garbled");
        let large = vec![b' '; usize::try_from(MAX_LOCK_BYTES + 1).map_err(io::Error::other)?];
        fs::write(&place, large)?;
        assert_eq!(look(&draft), Found::Unreadable, "too large");
        fs::remove_file(&place)?;
        fs::create_dir(&place)?;
        assert_eq!(look(&draft), Found::Unreadable, "a folder");
        assert!(
            write(&draft, &Lock::mine(now_secs())).is_err(),
            "a folder is not replaced"
        );
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn a_link_at_the_place_of_the_lock_is_neither_read_nor_followed() -> io::Result<()> {
        let (folder, draft) = draft_in_folder()?;
        let target = folder.path().join("target");
        let held = json(&elsewhere(Lock::mine(now_secs())))?;
        fs::write(&target, &held)?;
        std::os::unix::fs::symlink(&target, lock_path(&draft))?;
        assert_eq!(read(&draft), None);
        assert!(write(&draft, &Lock::mine(now_secs())).is_err());
        assert_eq!(fs::read(&target)?, held);
        Ok(())
    }

    #[test]
    fn no_lock_is_written_where_the_folder_is_gone() -> io::Result<()> {
        let folder = tempfile::tempdir()?;
        let gone = folder.path().join("gone");
        assert!(write(&gone.join(DRAFT), &Lock::mine(now_secs())).is_err());
        assert!(!gone.exists());
        Ok(())
    }

    #[test]
    fn only_its_own_lock_is_removed() -> io::Result<()> {
        let (_folder, draft) = draft_in_folder()?;
        let now = now_secs();
        let other = elsewhere(Lock::mine(now));
        write(&draft, &other)?;
        remove(&draft);
        assert_eq!(read(&draft), Some(other));
        write(&draft, &Lock::mine(now))?;
        remove(&draft);
        assert_eq!(read(&draft), None);
        Ok(())
    }

    #[test]
    fn the_locks_held_follow_the_draft_files_wanted() -> io::Result<()> {
        let folder = tempfile::tempdir()?;
        let one = folder.path().join("one.d2e");
        let two = folder.path().join("two.d2e");
        let locks = Locks::default();
        let now = now_secs();

        locks.keep(&BTreeSet::from([one.clone(), two.clone()]), now);
        assert!(read(&one).is_some_and(|lock| lock.is_mine() && lock.opened == now));
        assert!(read(&two).is_some_and(|lock| lock.is_mine()));

        // Written again once the refresh is due, with the time it was opened.
        let later = now + REFRESH_SECS;
        locks.keep(&BTreeSet::from([one.clone(), two.clone()]), later);
        assert!(read(&one).is_some_and(|lock| (lock.opened, lock.refreshed) == (now, later)));

        // A draft file no longer wanted loses its lock.
        locks.keep(&BTreeSet::from([one.clone()]), later);
        assert!(read(&two).is_none());

        locks.let_go_all();
        assert!(read(&one).is_none());
        Ok(())
    }

    #[test]
    fn another_windows_lock_is_left_until_it_goes_stale() -> io::Result<()> {
        let (_folder, draft) = draft_in_folder()?;
        let now = now_secs();
        let other = elsewhere(Lock::mine(now));
        write(&draft, &other)?;
        let locks = Locks::default();
        locks.keep(&BTreeSet::from([draft.clone()]), now);
        assert_eq!(read(&draft), Some(other));
        locks.keep(&BTreeSet::from([draft.clone()]), now + STALE_SECS + 1);
        assert!(read(&draft).is_some_and(|lock| lock.is_mine()));
        locks.let_go_all();
        assert!(read(&draft).is_none());
        Ok(())
    }

    #[test]
    fn a_draft_file_asked_about_is_taken_once() {
        let asked = AskedOpens::default();
        let first = asked.ask(PathBuf::from("one.d2e"));
        let second = asked.ask(PathBuf::from("two.d2e"));
        assert_ne!(first, second);
        assert_eq!(asked.take(first), Some(PathBuf::from("one.d2e")));
        assert_eq!(asked.take(first), None);
        assert_eq!(asked.take(second + 1), None);
        asked.forget_all();
        assert_eq!(
            asked.take(second),
            None,
            "forgotten when the window starts anew"
        );
    }

    /// What a claim answered, without the claim itself.
    fn claimed(locks: &Locks, draft: &Path, now: u64) -> Result<(), Option<Box<Lock>>> {
        locks.claim(draft, now).map(drop)
    }

    #[test]
    fn a_lock_is_linked_into_a_free_place_only() -> io::Result<()> {
        let (folder, draft) = draft_in_folder()?;
        let now = now_secs();
        assert_eq!(link_new(&draft, &Lock::mine(now))?, Linked::Yes);
        let other = elsewhere(Lock::mine(now));
        assert_eq!(link_new(&draft, &other)?, Linked::Taken);
        assert!(read(&draft).is_some_and(|lock| lock.is_mine()));
        // Nothing is left beside it.
        assert_eq!(file::left_pending(folder.path())?, Vec::<PathBuf>::new());
        Ok(())
    }

    #[test]
    fn a_lock_not_linked_leaves_nothing_behind() -> io::Result<()> {
        let folder = tempfile::tempdir()?;
        let draft = folder.path().join("gone").join(DRAFT);
        assert!(link_new(&draft, &Lock::mine(now_secs())).is_err());
        assert_eq!(file::left_pending(folder.path())?, Vec::<PathBuf>::new());
        Ok(())
    }

    // The table of Locks, claiming row by row.
    #[test]
    fn a_draft_file_is_claimed_unless_another_window_holds_it() -> io::Result<()> {
        let (_folder, draft) = draft_in_folder()?;
        let now = now_secs();
        let locks = Locks::default();
        assert_eq!(claimed(&locks, &draft, now), Ok(()));
        assert!(read(&draft).is_some_and(|lock| lock.is_mine() && lock.opened == now));
        // Its own lock: claimed again, as opened then.
        assert_eq!(claimed(&locks, &draft, now + REFRESH_SECS), Ok(()));
        assert!(read(&draft).is_some_and(|lock| lock.opened == now));

        // Another window's lock that holds refuses the claim, with that lock.
        let other = elsewhere(Lock::mine(now));
        write(&draft, &other)?;
        assert_eq!(
            claimed(&locks, &draft, now),
            Err(Some(Box::new(other.clone())))
        );
        assert_eq!(read(&draft), Some(other));
        Ok(())
    }

    #[test]
    fn a_lock_left_behind_is_written_over() -> io::Result<()> {
        let (_folder, draft) = draft_in_folder()?;
        let now = now_secs();
        let dead = Lock {
            pid: NO_SUCH_PID,
            ..theirs(now)
        };
        write(&draft, &dead)?;
        assert_eq!(claimed(&Locks::default(), &draft, now), Ok(()));
        assert!(read(&draft).is_some_and(|lock| lock.is_mine()));
        Ok(())
    }

    #[test]
    fn what_cannot_be_read_holds_and_is_never_written_over() -> io::Result<()> {
        let (_folder, draft) = draft_in_folder()?;
        let now = now_secs();
        let locks = Locks::default();
        for left in [&b"{garbled"[..], b""] {
            fs::write(lock_path(&draft), left)?;
            assert_eq!(claimed(&locks, &draft, now), Err(None));
            locks.keep(&BTreeSet::from([draft.clone()]), now);
            assert_eq!(fs::read(lock_path(&draft))?, left, "left as it was");
        }
        Ok(())
    }

    #[test]
    fn a_claim_where_no_lock_can_be_written_opens_without_one() -> io::Result<()> {
        let folder = tempfile::tempdir()?;
        let draft = folder.path().join("gone").join(DRAFT);
        assert_eq!(claimed(&Locks::default(), &draft, now_secs()), Ok(()));
        assert_eq!(read(&draft), None);
        Ok(())
    }

    #[test]
    fn a_draft_file_being_opened_keeps_its_lock() -> io::Result<()> {
        let (_folder, draft) = draft_in_folder()?;
        let now = now_secs();
        let locks = Locks::default();
        let claim = locks
            .claim(&draft, now)
            .map_err(|_| io::Error::other("refused"))?;
        // Kept while it is read, though no draft wants it yet.
        locks.keep(&BTreeSet::new(), now);
        assert!(read(&draft).is_some_and(|lock| lock.is_mine()));
        drop(claim);
        // Read and refused: no draft wants it, and its lock goes.
        locks.keep(&BTreeSet::new(), now);
        assert_eq!(read(&draft), None);
        Ok(())
    }

    #[test]
    fn no_lock_is_written_once_the_program_ends() -> io::Result<()> {
        let (_folder, draft) = draft_in_folder()?;
        let now = now_secs();
        let locks = Locks::default();
        locks.keep(&BTreeSet::from([draft.clone()]), now);
        locks.let_go_all();
        assert!(read(&draft).is_none());
        locks.keep(&BTreeSet::from([draft.clone()]), now + REFRESH_SECS);
        assert_eq!(claimed(&locks, &draft, now), Ok(()));
        assert!(
            read(&draft).is_none(),
            "the thread that keeps locks came late"
        );
        Ok(())
    }

    #[test]
    fn a_lock_of_a_computer_without_a_name_is_another_computers() {
        let now = now_secs();
        let nameless = Lock {
            host: String::new(),
            ..theirs(now)
        };
        assert_eq!(nameless.status_by(now, never), LockStatus::Unknown);
    }

    #[cfg(unix)]
    #[test]
    fn a_late_lock_of_a_process_still_running_holds_its_draft_file() -> io::Result<()> {
        let (_folder, draft) = draft_in_folder()?;
        let now = now_secs();
        let parent = std::os::unix::process::parent_id();
        let ProcessState::Running(running) = process_state(parent) else {
            unreachable!("the process that started the tests runs");
        };
        let late = Lock {
            pid: parent,
            refreshed: now - STALE_SECS - 1,
            process_started: running.started,
            process_exe: running.exe,
            ..Lock::mine(now)
        };
        write(&draft, &late)?;
        assert_eq!(holder(&draft, now), Holder::Elsewhere(Some(late)));
        Ok(())
    }
}
