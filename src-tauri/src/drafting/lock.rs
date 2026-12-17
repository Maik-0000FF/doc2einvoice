// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Two writers on one draft file: a draft file can be open in two windows of
//! the program at once, or on two computers where it lies in a shared or
//! synchronised folder, and the one saved last would replace the other's work
//! without a word.
//!
//! While a window holds a draft from a draft file, it keeps a small file
//! beside it, `.~<file name>.lock` ([`lock_path`]): the computer, by its name
//! and its identifier ([`super::machine`]), the user, the version of the
//! program, its process and when the draft was opened and the lock last
//! written again. The lock is written again every [`REFRESH_SECS`] and
//! removed when the draft is closed, so one left by a crash or a lost
//! connection goes stale ([`Lock::is_stale`]) and is ignored instead of
//! keeping anyone out; so is one whose process has ended or whose process
//! number another program took over ([`Lock::status`]). Failing to write a
//! lock, as in a folder that may not be written to, never keeps a draft file
//! from opening. What cannot be read as a lock holds the draft file: nothing
//! is removed that was not read and judged left behind.
//!
//! Opening a draft file whose lock another window holds is asked about
//! ([`holder`]): opened read-only, opened all the same, or not at all.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock, PoisonError, TryLockError, mpsc};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sysinfo::{Pid, ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, System};

use super::machine;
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
    /// What tells the computer from another ([`machine::id`]), also where
    /// its name is missing, changed or shared; none where the system does
    /// not tell, or in a lock of an older version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
}

/// On which computer a lock was written, as far as it tells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Computer {
    /// This one.
    This,
    /// Another one.
    Other,
    /// This one or another, both without a name and one of them without
    /// an identifier: only the process it names can tell.
    Unnamed,
    /// This one renamed, or a copy of it made from one image without a new
    /// identifier: the same identifier, but two names. Only the process it
    /// names can tell.
    Twin,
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

/// Why a lock holds its draft file no longer. The program itself only asks
/// whether a lock is left behind; the reasons name each row of the table of
/// [`Lock::status_by`], so that its tests say which rule decided.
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
            machine: machine::id().map(str::to_owned),
        }
    }

    /// On which computer the lock was written ([`Self::computer_by`] with
    /// this computer's identifier and name).
    #[must_use]
    pub fn computer(&self) -> Computer {
        self.computer_by(machine::id(), &host_name())
    }

    /// On which computer the lock was written, for a computer with the
    /// identifier `machine` and the name `host`.
    ///
    /// | The identifiers of the lock and of this computer | The names       | Computer |
    /// | ------------------------------------------------ | --------------- | -------- |
    /// | both known, the same                             | the same, or    | this     |
    /// |                                                  | one empty       |          |
    /// | both known, the same                             | two, different  | twin     |
    /// | both known, different                            | any             | other    |
    /// | one or both unknown                              | the same, not   | this     |
    /// |                                                  | empty           |          |
    /// | one or both unknown                              | both empty      | unnamed  |
    /// | one or both unknown                              | different, or   | other    |
    /// |                                                  | one empty       |          |
    ///
    /// A computer renamed while the program runs still knows its own locks
    /// as a twin, by the start and program of its process; one renamed
    /// after a crash waits for the lock to go stale, as a copy from one
    /// image does, which keeps a running lock of such a copy from being
    /// taken over. A computer that had no name at the crash and has one
    /// now, or the other way round, knows its lock at once; a copy without
    /// a name is therefore taken for this computer: that is accepted. Where
    /// only one side has an identifier, as in a container without one, the
    /// names decide as before, and two computers sharing a name are taken
    /// for one: that is accepted too.
    #[must_use]
    pub fn computer_by(&self, machine: Option<&str>, host: &str) -> Computer {
        let written = self.machine.as_deref().filter(|id| !id.is_empty());
        let same_name = self.host == host;
        let one_unnamed = self.host.is_empty() || host.is_empty();
        match (written, machine.filter(|id| !id.is_empty())) {
            (Some(written), Some(own)) if written != own => Computer::Other,
            (Some(_), Some(_)) if same_name || one_unnamed => Computer::This,
            (Some(_), Some(_)) => Computer::Twin,
            _ if !same_name => Computer::Other,
            _ if host.is_empty() => Computer::Unnamed,
            _ => Computer::This,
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
    /// | not known for certain to be of this computer       | unknown, not      |
    /// | ([`Self::computer`]), or of another user, fresh    | looked up         |
    /// | the same, expired or far ahead                     | stale: expired    |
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
        // that may come from another computer ([`Self::computer`]) is never
        // looked up here. A program in a sandbox that sees the identifier of
        // the computer but numbers its processes apart would take a running
        // lock of the system for one left behind, and the system one of the
        // sandbox: the program is not built that way.
        if self.computer() != Computer::This || self.user != user_name() {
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

    /// Written by this process: its number, on this computer. Where the
    /// computer is not told for certain, as by two missing names
    /// ([`Computer::Unnamed`]) or by one identifier under two names
    /// ([`Computer::Twin`]), its number alone could be another computer's:
    /// its start and program must agree as well.
    #[must_use]
    pub fn is_mine(&self) -> bool {
        if self.pid != std::process::id() {
            return false;
        }
        match self.computer() {
            Computer::This => true,
            Computer::Other => false,
            Computer::Unnamed | Computer::Twin => {
                let own = own_identity();
                self.process_started == own.started && self.process_exe == own.exe
            }
        }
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
    Unreadable {
        /// When it was written last, in seconds since 1970; none where
        /// that is not known.
        modified: Option<u64>,
    },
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
/// | a file that may not be read, or a failure of | unreadable, its   |
/// | the disk or the share while it is looked at  | time if known     |
/// | a file swapped for anything else between the | judged by what    |
/// | look and the opening                         | was opened        |
#[must_use]
pub fn look(path: &Path) -> Found {
    let place = lock_path(path);
    let meta = match fs::symlink_metadata(&place) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Found::Nothing,
        Err(_) => return Found::Unreadable { modified: None },
    };
    let unreadable = Found::Unreadable {
        modified: meta
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|since| since.as_secs()),
    };
    if !meta.is_file() || meta.len() > MAX_LOCK_BYTES {
        return unreadable;
    }
    let Ok(opened) = File::open(&place) else {
        return unreadable;
    };
    if !opened.metadata().is_ok_and(|meta| meta.is_file()) {
        return unreadable;
    }
    let mut bytes = Vec::new();
    if opened
        .take(MAX_LOCK_BYTES + 1)
        .read_to_end(&mut bytes)
        .is_err()
        || bytes.len() as u64 > MAX_LOCK_BYTES
    {
        return unreadable;
    }
    serde_json::from_slice(&bytes).map_or(unreadable, Found::Lock)
}

/// The lock beside the draft file at `path`, if a readable one is there.
#[must_use]
pub fn read(path: &Path) -> Option<Lock> {
    match look(path) {
        Found::Lock(lock) => Some(lock),
        Found::Nothing | Found::Unreadable { .. } => None,
    }
}

/// Who holds the draft file, as its lock says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Holder {
    /// Nobody: no lock, or one left behind.
    Nobody,
    /// This process.
    Mine(Lock),
    /// Another window: the one its lock names, or one that is not known
    /// where the lock cannot be read.
    Elsewhere(Option<Lock>),
}

/// Who holds the draft file at `path` at `now`.
///
/// | At the place of the lock                     | Holder            |
/// | -------------------------------------------- | ----------------- |
/// | nothing                                      | nobody            |
/// | this process's lock                          | this process      |
/// | a lock left behind ([`LockStatus::Stale`])   | nobody            |
/// | a late lock of a process that still runs, as | elsewhere: its    |
/// | on a computer that was asleep                | status says so    |
/// | any other lock                               | elsewhere, named  |
/// | something unreadable, written in the last    | elsewhere, not    |
/// | [`STALE_SECS`] or at a time not known        | named             |
/// | something unreadable, older, as a lock half  | nobody: left      |
/// | written when the power failed                | behind, never     |
/// |                                              | keeping the file  |
/// |                                              | locked for good   |
/// | something unreadable, dated further ahead    | nobody: a wrong   |
/// | than [`STALE_SECS`]                          | clock never keeps |
/// |                                              | a file locked     |
#[must_use]
pub fn holder(path: &Path, now: u64) -> Holder {
    holder_of(look(path), now)
}

/// Who holds a draft file whose lock is `found`, at `now`, as the table of
/// [`holder`] says.
fn holder_of(found: Found, now: u64) -> Holder {
    match found {
        Found::Nothing => Holder::Nobody,
        Found::Unreadable {
            modified: Some(modified),
        } if now.abs_diff(modified) > STALE_SECS => Holder::Nobody,
        Found::Unreadable { .. } => Holder::Elsewhere(None),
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

/// Whether a lock was taken ([`take`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Took {
    /// This process holds the draft file now.
    Taken,
    /// Another window holds it: the one its lock names, or one not known
    /// where it cannot be read.
    Held(Option<Lock>),
}

/// Takes the lock beside the draft file at `path` for this process, as
/// `lock`, at `now`: a new lock is written in one step, only where nothing
/// stands at its place, so that of two windows taking it at the very same
/// moment only one does.
///
/// | At the place of the lock                     | Done              |
/// | -------------------------------------------- | ----------------- |
/// | nothing                                      | written: taken    |
/// | nothing, as another window writes its lock   | one of the two    |
/// | at the same moment                           | written; the      |
/// |                                              | other held        |
/// | this process's lock                          | written again:    |
/// |                                              | taken             |
/// | a lock that holds, or something unreadable   | held, as          |
/// | that holds ([`holder`])                      | [`holder`] says;  |
/// |                                              | nothing written   |
/// | a lock left behind, the same when read again | removed, then     |
/// |                                              | written as where  |
/// |                                              | nothing stood     |
/// | a lock left behind, changed when read again  | held: another     |
/// |                                              | window took it    |
/// | a lock left behind, gone when read again     | written as where  |
/// |                                              | nothing stood     |
/// | a link, or the folder gone, or writing       | held where        |
/// | refused, as a folder that may not be written | [`holder`] says   |
/// | to or a share that makes no file in one step | another window    |
/// |                                              | holds it; else    |
/// |                                              | the error         |
/// | a failure while writing                      | the same; what    |
/// |                                              | was begun is      |
/// |                                              | taken away; where |
/// |                                              | it cannot be, it  |
/// |                                              | counts as another |
/// |                                              | window's until it |
/// |                                              | is old            |
///
/// Writing only where nothing stands is one step on a local disk; over NFS
/// from version 3 and over SMB the protocols promise it, though a server
/// may not keep that promise. A folder a sync service keeps alike on several
/// computers brings another computer's lock only later, if at all: two
/// computers may take one draft file there. Between
/// reading a lock left behind again and removing it, another window that
/// takes it is not told apart: a plain file system offers no step that looks
/// and removes at once. On a share whose clock is wrong by more than
/// [`STALE_SECS`], a lock just being written, read unfinished, is taken for
/// one left behind.
///
/// # Errors
///
/// Why the lock was not written.
pub fn take(path: &Path, lock: &Lock, now: u64) -> std::io::Result<Took> {
    taking(path, lock, now).or_else(|error| match holder(path, now) {
        Holder::Elsewhere(held) => Ok(Took::Held(held)),
        Holder::Nobody | Holder::Mine(_) => Err(error),
    })
}

/// [`take`] before a failure is looked at again: the steps, each ending in
/// the error where it fails.
fn taking(path: &Path, lock: &Lock, now: u64) -> std::io::Result<Took> {
    let place = lock_path(path);
    if let Some(unfit) = unfit_place(&place) {
        return Err(unfit);
    }
    let bytes = serde_json::to_vec_pretty(lock).map_err(std::io::Error::other)?;
    match write_new(&place, &bytes) {
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
        written => return written.map(|()| Took::Taken),
    }
    let found = look(path);
    match holder_of(found.clone(), now) {
        Holder::Mine(_) => write(path, lock).map(|()| Took::Taken),
        Holder::Elsewhere(held) => Ok(Took::Held(held)),
        Holder::Nobody => {
            let again = look(path);
            if again != found && again != Found::Nothing {
                return Ok(Took::Held(read(path)));
            }
            match fs::remove_file(&place) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
                _ => {}
            }
            match write_new(&place, &bytes) {
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                    Ok(Took::Held(read(path)))
                }
                written => written.map(|()| Took::Taken),
            }
        }
    }
}

/// Writes `bytes` to a new file at `place`, only where nothing stands
/// there; a file begun but not written whole is taken away again.
fn write_new(place: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(place)?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    if written.is_err() {
        drop(file);
        let _removed = fs::remove_file(place);
    }
    written
}

/// Removes this process's lock on the draft file at `path`; another
/// window's lock stays.
pub fn remove(path: &Path) {
    if read(path).is_some_and(|lock| lock.is_mine()) {
        let _removed = fs::remove_file(lock_path(path));
    }
}

/// How long the program waits at its end, in all, for what it leaves
/// behind, counted from when the end began: at the same time for the
/// backups of the drafts it held, as one being written and their removal,
/// and for its locks, as a lock another thread is writing and their removal
/// on a share that hangs.
/// It ends all the same then; the locks it leaves go stale, and a backup
/// left is offered again.
pub const LET_GO_WAIT: Duration = Duration::from_secs(2);

/// How often a wait for the table of locks held, or for the end, looks
/// again meanwhile.
pub const LET_GO_POLL: Duration = Duration::from_millis(20);

/// How long a draft file opened or saved to waits for the table of locks
/// held, while the locks are written again: long enough for a local disk,
/// short enough that a share that hangs does not hold up the window.
pub const TAKE_WAIT: Duration = Duration::from_millis(500);

/// The work on the files of the locks, apart from what is decided about
/// them, so that a test can make it hang on one draft file as a share does.
pub trait LockFiles: Sync {
    /// Takes the lock of the draft file at `path` ([`take`]).
    ///
    /// # Errors
    ///
    /// Why the lock was not written.
    fn take(&self, path: &Path, lock: &Lock, now: u64) -> std::io::Result<Took>;
    /// Writes the lock of the draft file at `path` again, unless another
    /// window holds it ([`write`]).
    fn write_again(&self, path: &Path, lock: &Lock, now: u64);
    /// Removes this process's lock of the draft file at `path` ([`remove`]).
    fn remove(&self, path: &Path);
    /// Told just before the work on the draft file at `path` is marked, so
    /// that a test can let the program end in that very moment; nothing is
    /// done on the disk.
    fn before_marking(&self, _path: &Path) {}
}

/// The files of the locks on the disk.
#[derive(Debug, Clone, Copy, Default)]
pub struct OnDisk;

impl LockFiles for OnDisk {
    fn take(&self, path: &Path, lock: &Lock, now: u64) -> std::io::Result<Took> {
        take(path, lock, now)
    }

    fn write_again(&self, path: &Path, lock: &Lock, now: u64) {
        if !matches!(holder(path, now), Holder::Elsewhere(_)) {
            let _written = write(path, lock);
        }
    }

    fn remove(&self, path: &Path) {
        remove(path);
    }
}

/// The locks this program holds, one for each draft file a draft held was
/// opened from or saved to, except a draft opened read-only. Draft files are
/// named as [`crate::documents::normalized`] names them, so that a file
/// reached by a link is locked and looked up where it lies.
///
/// The table of what is held is only ever held for a moment, never while a
/// file is written: what is to be done is decided under it, the files are
/// written apart, and a draft file whose lock is being written, taken or
/// removed is marked busy meanwhile. The files are written by the thread
/// that keeps the locks ([`Self::keep`]); the window only takes a lock as a
/// draft is opened or saved ([`Self::take`]) and wakes that thread
/// ([`Self::wake`]). A share that hangs so holds up only its own draft
/// files.
///
/// | What happens                                 | Done                |
/// | -------------------------------------------- | ------------------- |
/// | a draft file newly wanted                    | its lock written    |
/// |                                              | as the thread is    |
/// |                                              | woken               |
/// | a draft file wanted, refresh due, also after | its lock written    |
/// | the clock was set back                       | again               |
/// | a draft file wanted, another window holds it | its lock left as it |
/// | (opened all the same), or its lock cannot be | is until it is      |
/// | read                                         | left behind, then   |
/// |                                              | taken               |
/// | a draft file no longer wanted, as its draft  | its lock removed    |
/// | closes                                       | as the thread is    |
/// |                                              | woken               |
/// | the lock cannot be written                   | the draft stays     |
/// |                                              | open without one    |
/// | the lock of Q is written on a share that     | P taken at once, in |
/// | hangs; the window takes P on a local disk    | one step            |
/// | the same, P planned later in the same round  | P taken at once;    |
/// |                                              | the work planned on |
/// |                                              | it finds it taken   |
/// | the lock of P is written on a share that     | waits up to         |
/// | hangs; the window takes P                    | [`TAKE_WAIT`], then |
/// |                                              | only looks; held    |
/// |                                              | where nobody else   |
/// |                                              | holds it            |
/// | the lock of P is removed, slowly; the window | waits for the       |
/// | takes P                                      | removing, then      |
/// |                                              | takes it in one     |
/// |                                              | step                |
/// | the same, the removing longer than           | taken again at once |
/// | [`TAKE_WAIT`]                                | once it ends, not   |
/// |                                              | at the next refresh |
/// | the window takes P while the thread keeps    | P left alone this   |
/// | the locks                                    | round, then put     |
/// |                                              | right               |
/// | the thread keeps the locks while P is taken  | P not removed until |
/// | for saving and no draft wants it yet         | it is settled       |
/// | settled while the thread hangs on a share    | at once             |
/// | the lock of Q hangs; the draft of P closes   | P removed once Q    |
/// |                                              | answers: the work   |
/// |                                              | is done in turn     |
/// | the lock of Q hangs longer than              | the locks on other  |
/// | [`STALE_SECS`]                               | shares are not      |
/// |                                              | written again and   |
/// |                                              | go stale            |
/// | the program ends ([`Self::let_go_all`])      | all removed; none   |
/// |                                              | written after;      |
/// |                                              | waits no longer     |
/// |                                              | than the time       |
/// |                                              | given, that of the  |
/// |                                              | whole end           |
/// | the program ends, nothing held               | ends at once        |
/// | the program ends while a lock is written,    | ends at the time    |
/// | past the time given                          | given; that lock    |
/// |                                              | goes stale          |
/// | the program ends while a lock is written,    | that lock removed   |
/// | done before the time given                   | after               |
/// | the program ends while the window takes P    | P removed by the    |
/// |                                              | window once taken   |
/// | the program ends while removing a lock hangs | ends at the time    |
/// | past the time given                          | given; the          |
/// |                                              | removing goes on    |
/// |                                              | apart, those left   |
/// |                                              | go stale            |
/// | the program ends, and no thread can be       | removed on this     |
/// | started                                      | thread, until the   |
/// |                                              | time given; those   |
/// |                                              | left go stale; one  |
/// |                                              | removal that hangs  |
/// |                                              | is waited for       |
///
/// A new lock is taken in one step, only where nothing stands at its place
/// ([`take`]): of two windows that open or save one draft file at the very
/// same moment, one takes it and the other is told. Two that take one lock
/// left behind at once may both get it, as [`take`] says; and a draft taken
/// up from its backup leaves a draft file whose lock cannot be read just
/// then as held elsewhere, so that saving asks for a file. What saving over
/// a file another window wrote meanwhile would lose, the question before
/// saving over a file changed elsewhere catches.
#[derive(Debug, Default)]
pub struct Locks {
    holding: Mutex<Holding>,
    /// Told whenever a draft file stops being busy.
    freed: Condvar,
    /// The program ends: no lock is written any more. Apart from the table,
    /// so that it is said at once even while a lock is being written.
    ended: AtomicBool,
    /// Whether the thread that keeps the locks was woken since it last
    /// looked, and what tells it.
    woken: Mutex<bool>,
    waking: Condvar,
}

#[derive(Debug, Default)]
struct Holding {
    /// Each draft file held, with when it was opened.
    held: BTreeMap<PathBuf, u64>,
    /// The draft files whose locks were taken ([`Locks::take`]) for a draft
    /// not yet saved to or taken up from them: held though no draft wants
    /// them yet, until [`Locks::settle`].
    pending: BTreeSet<PathBuf>,
    /// The draft files whose locks are being written, taken or removed just
    /// now, apart from the table.
    busy: BTreeSet<PathBuf>,
    /// When the locks were written again last.
    refreshed: u64,
}

/// What is done about the lock of one draft file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Work {
    /// Taken, as it is newly wanted.
    Take,
    /// Written again, as a refresh is due.
    Refresh,
    /// Removed, as it is wanted no longer.
    Remove,
}

impl Holding {
    /// Whether `work` on `path` is still to be done, for the draft files
    /// `wanted`: what the window did since it was planned may have done it,
    /// or made it wrong.
    fn still_due(&self, path: &Path, work: Work, wanted: &BTreeSet<PathBuf>) -> bool {
        let wants = wanted.contains(path) || self.pending.contains(path);
        match work {
            Work::Take => wants,
            Work::Refresh => wants && self.held.contains_key(path),
            Work::Remove => !wants && self.held.contains_key(path),
        }
    }
}

impl Locks {
    /// Holds a lock for each of the draft files `wanted`, and none for
    /// another, as at `now`.
    pub fn keep(&self, wanted: &BTreeSet<PathBuf>, now: u64) {
        self.keep_by(wanted, now, &OnDisk);
    }

    /// [`Self::keep`] with `files` doing the work on the files.
    fn keep_by(&self, wanted: &BTreeSet<PathBuf>, now: u64, files: &impl LockFiles) {
        let mut work: VecDeque<(PathBuf, Work)> = {
            let mut holding = self.holding();
            if self.has_ended() {
                return;
            }
            let refresh = now.abs_diff(holding.refreshed) >= REFRESH_SECS;
            if refresh {
                holding.refreshed = now;
            }
            let removed = holding
                .held
                .keys()
                .filter(|path| !wanted.contains(*path) && !holding.pending.contains(*path))
                .map(|path| (path.clone(), Work::Remove));
            let taken = wanted
                .iter()
                .filter(|path| !holding.held.contains_key(*path))
                .map(|path| (path.clone(), Work::Take));
            let written = wanted
                .iter()
                .filter(|path| refresh && holding.held.contains_key(*path))
                .map(|path| (path.clone(), Work::Refresh));
            removed.chain(taken).chain(written).collect()
        };
        while let Some((path, due)) = work.pop_front() {
            // Marked busy only now, and only where it is still to be done:
            // work planned later is not held up by work that hangs before it.
            // Whether the program ends is asked under the table, which the
            // end takes only after it said so: work marked here is waited
            // for by the end, and none is marked after it.
            files.before_marking(&path);
            let opened = {
                let mut holding = self.holding();
                if self.has_ended() {
                    return;
                }
                if holding.busy.contains(&path) || !holding.still_due(&path, due, wanted) {
                    continue;
                }
                holding.busy.insert(path.clone());
                if due == Work::Remove {
                    holding.held.remove(&path);
                    0
                } else {
                    *holding.held.entry(path.clone()).or_insert(now)
                }
            };
            let lock = Lock {
                refreshed: now,
                ..Lock::mine(opened)
            };
            match due {
                Work::Take => {
                    let _took = files.take(&path, &lock, now);
                }
                Work::Refresh => files.write_again(&path, &lock, now),
                Work::Remove => files.remove(&path),
            }
            // Put right what the window did meanwhile: a lock removed that
            // it holds again is taken again at once.
            let mut holding = self.holding();
            holding.busy.remove(&path);
            if due == Work::Remove && holding.held.contains_key(&path) {
                work.push_back((path, Work::Take));
            } else if due != Work::Remove && holding.still_due(&path, Work::Remove, wanted) {
                work.push_back((path, Work::Remove));
            }
            drop(holding);
            self.freed.notify_all();
        }
    }

    /// Takes the lock of the draft file at `path` at once, as a draft is
    /// opened from it or saved to it ([`take`]), and holds it from then,
    /// though no draft wants it yet, until [`Self::settle`]: the locks kept
    /// meanwhile do not let it go before the draft is saved to it. Answers
    /// whether another window holds it; failing to write the lock, or a
    /// program that ends, never keeps the draft file from opening.
    ///
    /// Only work on this very draft file is waited for, no longer than
    /// [`TAKE_WAIT`], as a share that hangs keeps it waiting: then whether
    /// another window holds the file is only looked at, and its lock written
    /// as soon as that work ends, not in one step; two windows at that very
    /// moment are not told apart.
    pub fn take(&self, path: &Path, now: u64) -> Took {
        self.take_by(path, now, TAKE_WAIT, &OnDisk)
    }

    /// [`Self::take`] waiting for other work on the draft file for `wait` at
    /// most, with `files` doing the work on the files.
    fn take_by(&self, path: &Path, now: u64, wait: Duration, files: &impl LockFiles) -> Took {
        let Some(opened) = self.claim(path, now, Instant::now() + wait) else {
            return self.take_by_looking(path, now);
        };
        if self.has_ended() {
            self.free(path);
            return Took::Taken;
        }
        let lock = Lock {
            refreshed: now,
            ..Lock::mine(opened)
        };
        let took = files.take(path, &lock, now);
        let mut holding = self.holding();
        holding.busy.remove(path);
        // The program ended while the lock was written: it is not held, and
        // removed here, as the end removes only those held.
        let ended = self.has_ended();
        if !ended && !matches!(took, Ok(Took::Held(_))) {
            holding.held.entry(path.to_path_buf()).or_insert(now);
            holding.pending.insert(path.to_path_buf());
        }
        drop(holding);
        self.freed.notify_all();
        if ended && matches!(took, Ok(Took::Taken)) {
            files.remove(path);
        }
        self.wake();
        match took {
            Ok(Took::Held(held)) => Took::Held(held),
            Ok(Took::Taken) | Err(_) => Took::Taken,
        }
    }

    /// Marks the draft file at `path` busy for the window, once no other
    /// work is done on it, waiting until `until` at most; when it was opened
    /// as held, or `now`. None where the time is over first, or the table
    /// cannot be had.
    fn claim(&self, path: &Path, now: u64, until: Instant) -> Option<u64> {
        let mut holding = self.holding_until(until)?;
        loop {
            if !holding.busy.contains(path) {
                holding.busy.insert(path.to_path_buf());
                return Some(holding.held.get(path).copied().unwrap_or(now));
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return None;
            }
            holding = self
                .freed
                .wait_timeout(holding, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    /// Takes the draft file at `path` by looking only, where the work on it
    /// hangs: held where nobody else holds it, so that its lock is written
    /// once that work ends; never over another window's.
    fn take_by_looking(&self, path: &Path, now: u64) -> Took {
        match holder(path, now) {
            Holder::Elsewhere(held) => Took::Held(held),
            Holder::Nobody | Holder::Mine(_) => {
                if let Some(mut holding) = self.holding_until(Instant::now() + TAKE_WAIT)
                    && !self.has_ended()
                {
                    holding.held.entry(path.to_path_buf()).or_insert(now);
                    holding.pending.insert(path.to_path_buf());
                }
                self.wake();
                Took::Taken
            }
        }
    }

    /// Lets the draft file at `path` be worked on again.
    fn free(&self, path: &Path) {
        self.holding().busy.remove(path);
        self.freed.notify_all();
    }

    /// The draft taken for `path` ([`Self::take`]) was saved to it, taken
    /// up from it, or not: its lock is held from now on only while a draft
    /// wants it, as the locks kept next say.
    pub fn settle(&self, path: &Path) {
        self.holding().pending.remove(path);
        self.wake();
    }

    /// Wakes the thread that keeps the locks, so that it keeps them at
    /// once: a draft opened, saved or closed.
    pub fn wake(&self) {
        *self.woken() = true;
        self.waking.notify_all();
    }

    /// Waits until the thread that keeps the locks is woken, or `longest`
    /// is over, whichever comes first; a waiting that ends early without a
    /// wake, as a condition variable allows, is waited through.
    pub fn wait(&self, longest: Duration) {
        let mut woken = self
            .waking
            .wait_timeout_while(self.woken(), longest, |woken| !*woken)
            .unwrap_or_else(PoisonError::into_inner)
            .0;
        *woken = false;
    }

    /// The table of locks held, waited for until `until` at most; also after
    /// a thread failed while it held it, as no work is done under it that
    /// could leave it half changed.
    fn holding_until(&self, until: Instant) -> Option<MutexGuard<'_, Holding>> {
        loop {
            match self.holding.try_lock() {
                Ok(holding) => return Some(holding),
                Err(TryLockError::Poisoned(poisoned)) => return Some(poisoned.into_inner()),
                Err(TryLockError::WouldBlock) if Instant::now() < until => {
                    std::thread::sleep(LET_GO_POLL);
                }
                Err(TryLockError::WouldBlock) => return None,
            }
        }
    }

    /// Removes every lock held, and writes none from now on: the program
    /// ends. Waits until `until` at most, for a lock being written and for
    /// the removing, which is done apart so that a share that hangs does not
    /// keep the program from ending; where no thread can be started, it is
    /// done here, and one removal that hangs is waited for.
    pub fn let_go_all(&self, until: Instant) {
        self.let_go_all_by(until, true, remove);
    }

    /// [`Self::let_go_all`] with `removing` removing each lock, so that a
    /// test can make it hang, and starting a thread only where `starts`, so
    /// that a test can stand for a system that starts none.
    fn let_go_all_by(&self, until: Instant, starts: bool, removing: fn(&Path)) {
        self.ended.store(true, Ordering::SeqCst);
        self.wake();
        let Some(mut holding) = self.holding_until(until) else {
            return;
        };
        let held = std::mem::take(&mut holding.held);
        // A lock being written is waited for, so that it is not written
        // after it was removed; one that is not done by then goes stale.
        loop {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() || !held.keys().any(|path| holding.busy.contains(path)) {
                break;
            }
            holding = self
                .freed
                .wait_timeout(holding, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        let paths: Vec<PathBuf> = held
            .into_keys()
            .filter(|path| !holding.busy.contains(path))
            .collect();
        drop(holding);
        if paths.is_empty() {
            return;
        }
        let apart = paths.clone();
        let (removed, done) = mpsc::channel();
        let started = starts
            && std::thread::Builder::new()
                .spawn(move || {
                    for path in &apart {
                        removing(path);
                    }
                    let _told = removed.send(());
                })
                .is_ok();
        if !started {
            // No thread could be started: removed here, one after the other,
            // until the time given; those left then go stale. A removal that
            // hangs on a share cannot be left, and is waited for.
            for path in &paths {
                if Instant::now() >= until {
                    break;
                }
                removing(path);
            }
            return;
        }
        let _waited = done.recv_timeout(until.saturating_duration_since(Instant::now()));
    }

    fn has_ended(&self) -> bool {
        self.ended.load(Ordering::SeqCst)
    }

    /// The draft files held, also after a thread failed while it held the
    /// table: no work is done under it that could leave it half changed.
    fn holding(&self) -> MutexGuard<'_, Holding> {
        self.holding.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn woken(&self) -> MutexGuard<'_, bool> {
        self.woken.lock().unwrap_or_else(PoisonError::into_inner)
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

/// What the tests of this module and of others write as another computer's.
#[cfg(test)]
pub(crate) mod testing {
    use super::Lock;

    /// The name of another computer.
    pub const OTHER_HOST: &str = "OFFICE-PC";

    /// The identifier of another computer, as a lock holds it.
    pub const OTHER_MACHINE: &str = "0123456789abcdef0123456789abcdef";

    /// The same lock, written on another computer: another name, and
    /// another identifier where it has one.
    #[must_use]
    pub fn elsewhere(lock: Lock) -> Lock {
        Lock {
            host: OTHER_HOST.to_owned(),
            machine: lock.machine.as_ref().map(|_| OTHER_MACHINE.to_owned()),
            ..lock
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use tempfile::TempDir;

    use super::testing::{OTHER_HOST, OTHER_MACHINE, elsewhere};
    use super::*;

    /// A process number no process has: far above what any system hands out.
    const NO_SUCH_PID: u32 = u32::MAX - 7;

    /// The identifier and the name of this computer in the tests of
    /// [`Lock::computer_by`].
    const MACHINE: &str = "fedcba9876543210fedcba9876543210";
    const HOST: &str = "WORKSHOP";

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
    fn the_computer_is_told_by_its_identifier_and_else_by_its_name() {
        let written = |machine: Option<&str>, host: &str| Lock {
            machine: machine.map(str::to_owned),
            host: host.to_owned(),
            ..Lock::mine(now_secs())
        };
        let ours = Some(MACHINE);
        let other = Some(OTHER_MACHINE);
        for (lock, machine, host, computer) in [
            // Both identifiers: they decide where they differ, or the names
            // agree or one is missing.
            (written(ours, HOST), ours, HOST, Computer::This),
            (written(ours, ""), ours, HOST, Computer::This),
            (written(ours, HOST), ours, "", Computer::This),
            (written(ours, ""), ours, "", Computer::This),
            // One identifier under two names: renamed, or a copy.
            (written(ours, OTHER_HOST), ours, HOST, Computer::Twin),
            (written(other, HOST), ours, HOST, Computer::Other),
            (written(other, ""), ours, "", Computer::Other),
            // One side without: the names decide.
            (written(None, HOST), ours, HOST, Computer::This),
            (written(ours, HOST), None, HOST, Computer::This),
            (written(Some(""), HOST), ours, HOST, Computer::This),
            (written(None, OTHER_HOST), ours, HOST, Computer::Other),
            (written(ours, OTHER_HOST), None, HOST, Computer::Other),
            (written(None, ""), ours, HOST, Computer::Other),
            (written(None, HOST), ours, "", Computer::Other),
            (written(None, ""), ours, "", Computer::Unnamed),
            (written(None, ""), None, "", Computer::Unnamed),
        ] {
            assert_eq!(
                lock.computer_by(machine, host),
                computer,
                "{lock:?} on {machine:?} {host:?}"
            );
        }
    }

    #[test]
    fn a_computer_given_another_name_keeps_and_lets_go_its_own_locks() -> io::Result<()> {
        if machine::id().is_none() {
            return Ok(());
        }
        let (_folder, draft) = draft_in_folder()?;
        let now = now_secs();
        let renamed = Lock {
            host: OTHER_HOST.to_owned(),
            ..Lock::mine(now)
        };
        assert!(renamed.is_mine());
        write(&draft, &renamed)?;
        assert_eq!(holder(&draft, now), Holder::Mine(renamed));
        remove(&draft);
        assert_eq!(look(&draft), Found::Nothing, "removed as the draft closes");
        // Left by a crash under the name before: it may be a copy of this
        // computer's, so it is not looked up and goes stale.
        let crashed = Lock {
            host: OTHER_HOST.to_owned(),
            pid: NO_SUCH_PID,
            ..theirs(now)
        };
        assert_eq!(crashed.status_by(now, never), LockStatus::Unknown);
        Ok(())
    }

    #[test]
    fn two_computers_of_one_name_are_told_apart() -> io::Result<()> {
        if machine::id().is_none() {
            return Ok(());
        }
        let (_folder, draft) = draft_in_folder()?;
        let now = now_secs();
        let theirs = Lock {
            machine: Some(OTHER_MACHINE.to_owned()),
            pid: NO_SUCH_PID,
            ..theirs(now)
        };
        assert_eq!(theirs.status_by(now, never), LockStatus::Unknown);
        let same_number = Lock {
            machine: Some(OTHER_MACHINE.to_owned()),
            ..Lock::mine(now)
        };
        assert!(!same_number.is_mine(), "the same number on the other one");
        write(&draft, &theirs)?;
        assert_eq!(holder(&draft, now), Holder::Elsewhere(Some(theirs.clone())));
        remove(&draft);
        assert_eq!(look(&draft), Found::Lock(theirs), "not removed");
        Ok(())
    }

    #[test]
    fn a_copy_of_this_computer_under_another_name_keeps_its_locks() -> io::Result<()> {
        if machine::id().is_none() {
            return Ok(());
        }
        let (_folder, draft) = draft_in_folder()?;
        let now = now_secs();
        let copy = Lock {
            host: OTHER_HOST.to_owned(),
            pid: NO_SUCH_PID,
            ..theirs(now)
        };
        assert_eq!(copy.status_by(now, never), LockStatus::Unknown);
        let same_number = Lock {
            host: OTHER_HOST.to_owned(),
            process_started: Some(now - STARTED_AGO),
            process_exe: Some(OTHER_PROGRAM.to_owned()),
            ..Lock::mine(now)
        };
        assert!(!same_number.is_mine(), "the same number, another process");
        write(&draft, &same_number)?;
        assert_eq!(
            holder(&draft, now),
            Holder::Elsewhere(Some(same_number.clone()))
        );
        remove(&draft);
        assert_eq!(look(&draft), Found::Lock(same_number), "not removed");
        Ok(())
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
        assert!(matches!(look(&draft), Found::Unreadable { .. }), "empty");
        fs::write(&place, b"{garbled")?;
        assert!(matches!(look(&draft), Found::Unreadable { .. }), "garbled");
        let large = vec![b' '; usize::try_from(MAX_LOCK_BYTES + 1).map_err(io::Error::other)?];
        fs::write(&place, large)?;
        assert!(
            matches!(look(&draft), Found::Unreadable { .. }),
            "too large"
        );
        fs::remove_file(&place)?;
        fs::create_dir(&place)?;
        assert!(matches!(look(&draft), Found::Unreadable { .. }), "a folder");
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

        locks.let_go_all(Instant::now() + LET_GO_WAIT);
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
        locks.let_go_all(Instant::now() + LET_GO_WAIT);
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

    // The table of holder, row by row.
    #[test]
    fn something_unreadable_holds_until_it_is_old() -> io::Result<()> {
        let (_folder, draft) = draft_in_folder()?;
        fs::write(lock_path(&draft), b"")?;
        let now = now_secs();
        assert_eq!(holder(&draft, now), Holder::Elsewhere(None), "just written");
        assert_eq!(
            holder(&draft, now + STALE_SECS + REFRESH_SECS),
            Holder::Nobody,
            "half written when the power failed"
        );
        // Dated far ahead by a wrong clock: never locked for good.
        let ahead = UNIX_EPOCH + Duration::from_secs(now + STALE_SECS + REFRESH_SECS);
        File::options()
            .write(true)
            .open(lock_path(&draft))?
            .set_modified(ahead)?;
        assert_eq!(holder(&draft, now), Holder::Nobody, "dated far ahead");
        // Written at a time not known: held.
        assert_eq!(
            holder_of(Found::Unreadable { modified: None }, now),
            Holder::Elsewhere(None)
        );
        Ok(())
    }

    #[test]
    fn something_unreadable_and_old_is_written_over() -> io::Result<()> {
        let (_folder, draft) = draft_in_folder()?;
        fs::write(lock_path(&draft), b"{garbled")?;
        let later = now_secs() + STALE_SECS + REFRESH_SECS;
        Locks::default().keep(&BTreeSet::from([draft.clone()]), later);
        assert!(read(&draft).is_some_and(|lock| lock.is_mine()));
        Ok(())
    }

    #[test]
    fn a_lock_is_written_again_after_the_clock_was_set_back() -> io::Result<()> {
        let (_folder, draft) = draft_in_folder()?;
        let now = now_secs();
        let locks = Locks::default();
        locks.keep(&BTreeSet::from([draft.clone()]), now);
        let back = now - REFRESH_SECS;
        locks.keep(&BTreeSet::from([draft.clone()]), back);
        assert!(read(&draft).is_some_and(|lock| lock.refreshed == back));
        Ok(())
    }

    #[test]
    fn the_program_ends_without_waiting_long_for_a_lock_being_removed() -> io::Result<()> {
        /// Removing a lock on a share that hangs.
        fn hanging(_: &Path) {
            std::thread::sleep(LET_GO_WAIT * 3);
        }
        let (_folder, draft) = draft_in_folder()?;
        let locks = Locks::default();
        locks.keep(&BTreeSet::from([draft]), now_secs());
        std::thread::scope(|scope| {
            let ending =
                scope.spawn(|| locks.let_go_all_by(Instant::now() + LET_GO_WAIT, true, hanging));
            let give_up = Instant::now() + LET_GO_WAIT * 2;
            while !ending.is_finished() && Instant::now() < give_up {
                std::thread::sleep(LET_GO_POLL);
            }
            assert!(
                ending.is_finished(),
                "did not end while removing a lock hung"
            );
        });
        Ok(())
    }

    #[test]
    fn without_a_thread_the_locks_are_removed_here_until_the_time_given() -> io::Result<()> {
        /// How long removing a lock takes on a slow share.
        const SLOW: Duration = Duration::from_secs(1);
        /// Removing a lock on a slow share.
        fn slow(path: &Path) {
            std::thread::sleep(SLOW);
            remove(path);
        }
        let folders = [
            tempfile::tempdir()?,
            tempfile::tempdir()?,
            tempfile::tempdir()?,
        ];
        let drafts: BTreeSet<PathBuf> = folders
            .iter()
            .map(|folder| folder.path().join(DRAFT))
            .collect();
        let left = || {
            drafts
                .iter()
                .filter(|draft| lock_path(draft).exists())
                .count()
        };
        // Time for all: all removed.
        let locks = Locks::default();
        locks.keep(&drafts, now_secs());
        locks.let_go_all_by(Instant::now() + SLOW * 10, false, slow);
        assert_eq!(left(), 0);
        // Time for the first only: the rest is left to go stale.
        let locks = Locks::default();
        locks.keep(&drafts, now_secs());
        locks.let_go_all_by(Instant::now() + SLOW / 2, false, slow);
        assert_eq!(left(), drafts.len() - 1);
        // The time over before the first: none removed, all left.
        let locks = Locks::default();
        locks.keep(&drafts, now_secs());
        locks.let_go_all_by(Instant::now(), false, slow);
        assert_eq!(left(), drafts.len());
        Ok(())
    }

    #[test]
    fn the_program_ends_without_waiting_long_for_a_lock_being_written() -> io::Result<()> {
        let (_folder, draft) = draft_in_folder()?;
        let now = now_secs();
        let locks = Locks::default();
        locks.keep(&BTreeSet::from([draft.clone()]), now);
        std::thread::scope(|scope| {
            // Another thread writes a lock and does not come back.
            let writing = locks.holding();
            let ending = scope.spawn(|| locks.let_go_all(Instant::now() + LET_GO_WAIT));
            let give_up = Instant::now() + LET_GO_WAIT * 3;
            while !ending.is_finished() && Instant::now() < give_up {
                std::thread::sleep(LET_GO_POLL);
            }
            assert!(
                ending.is_finished(),
                "did not end while the lock was still written"
            );
            drop(writing);
        });
        // It ended without removing the lock, which goes stale; none is
        // written after.
        locks.keep(&BTreeSet::from([draft.clone()]), now + REFRESH_SECS);
        assert!(read(&draft).is_some_and(|lock| lock.refreshed == now));
        Ok(())
    }

    #[test]
    fn a_lock_left_behind_is_taken_and_one_that_holds_is_left() -> io::Result<()> {
        let (_folder, draft) = draft_in_folder()?;
        let now = now_secs();
        let locks = Locks::default();
        let dead = Lock {
            pid: NO_SUCH_PID,
            ..theirs(now)
        };
        write(&draft, &dead)?;
        locks.keep(&BTreeSet::from([draft.clone()]), now);
        assert!(read(&draft).is_some_and(|lock| lock.is_mine()));

        let other = elsewhere(Lock::mine(now));
        write(&draft, &other)?;
        locks.keep(&BTreeSet::from([draft.clone()]), now + REFRESH_SECS);
        assert_eq!(read(&draft), Some(other));

        fs::write(lock_path(&draft), b"{garbled")?;
        locks.keep(&BTreeSet::from([draft.clone()]), now + 2 * REFRESH_SECS);
        assert_eq!(
            fs::read(lock_path(&draft))?,
            b"{garbled",
            "not known to be left"
        );
        Ok(())
    }

    // The table of take, row by row, as far as one process can stand for
    // two windows.
    #[test]
    fn a_lock_is_taken_where_nothing_holds_and_left_where_something_does() -> io::Result<()> {
        let (_folder, draft) = draft_in_folder()?;
        let now = now_secs();
        let mine = Lock::mine(now);
        // Nothing there: taken.
        assert_eq!(take(&draft, &mine, now)?, Took::Taken);
        assert_eq!(read(&draft), Some(mine.clone()));
        // Its own: written again.
        let later = Lock {
            refreshed: now + REFRESH_SECS,
            ..mine
        };
        assert_eq!(take(&draft, &later, now)?, Took::Taken);
        assert_eq!(read(&draft), Some(later.clone()));
        // Another window's: held, nothing written.
        let other = elsewhere(Lock::mine(now));
        write(&draft, &other)?;
        assert_eq!(take(&draft, &later, now)?, Took::Held(Some(other.clone())));
        assert_eq!(read(&draft), Some(other));
        // Something unreadable written just now: held by one not known.
        fs::write(lock_path(&draft), b"{garbled")?;
        assert_eq!(take(&draft, &later, now)?, Took::Held(None));
        // A lock left behind: removed and taken.
        write(
            &draft,
            &Lock {
                pid: NO_SUCH_PID,
                ..theirs(now)
            },
        )?;
        assert_eq!(take(&draft, &later, now)?, Took::Taken);
        assert_eq!(read(&draft), Some(later));
        Ok(())
    }

    #[test]
    fn something_unreadable_and_old_is_taken_over() -> io::Result<()> {
        let (_folder, draft) = draft_in_folder()?;
        let now = now_secs();
        let garbled = lock_path(&draft);
        fs::write(&garbled, b"{garbled")?;
        let long_ago = SystemTime::now() - Duration::from_secs(STALE_SECS * 2);
        File::options()
            .write(true)
            .open(&garbled)?
            .set_modified(long_ago)?;
        let mine = Lock::mine(now);
        assert_eq!(take(&draft, &mine, now)?, Took::Taken);
        assert_eq!(read(&draft), Some(mine));
        Ok(())
    }

    #[test]
    fn a_lock_not_written_is_held_where_another_window_holds_it() -> io::Result<()> {
        let (folder, draft) = draft_in_folder()?;
        let now = now_secs();
        // The folder gone: nobody holds it, the error.
        let gone = folder.path().join("gone").join(DRAFT);
        assert!(take(&gone, &Lock::mine(now), now).is_err());
        // Something else but a file at the place of the lock, written just
        // now: held by one not known, not written over.
        fs::create_dir(lock_path(&draft))?;
        assert_eq!(take(&draft, &Lock::mine(now), now)?, Took::Held(None));
        assert!(lock_path(&draft).is_dir());
        Ok(())
    }

    #[test]
    fn the_window_only_looks_where_the_table_of_locks_is_held_long() -> io::Result<()> {
        let (_folder, draft) = draft_in_folder()?;
        let now = now_secs();
        let locks = Locks::default();
        let other = elsewhere(Lock::mine(now));
        write(&draft, &other)?;
        std::thread::scope(|scope| {
            // Another thread writes the locks again on a share that hangs.
            let writing = locks.holding();
            let taking = scope.spawn(|| locks.take(&draft, now));
            let taken = taking.join().ok();
            drop(writing);
            assert_eq!(taken, Some(Took::Held(Some(other.clone()))));
        });
        // Nobody holds it: answered as taken, written as the locks are kept.
        fs::remove_file(lock_path(&draft))?;
        let writing = locks.holding();
        let taken = std::thread::scope(|scope| scope.spawn(|| locks.take(&draft, now)).join().ok());
        drop(writing);
        assert_eq!(taken, Some(Took::Taken));
        assert_eq!(read(&draft), None, "written without the table");
        Ok(())
    }

    // Saving to a draft file takes its lock first; the locks kept meanwhile,
    // with no draft wanting it yet, do not let it go until it is settled.
    #[test]
    fn a_lock_taken_for_saving_stays_until_it_is_settled() -> io::Result<()> {
        let (_folder, draft) = draft_in_folder()?;
        let now = now_secs();
        let locks = Locks::default();
        assert_eq!(locks.take(&draft, now), Took::Taken);
        locks.keep(&BTreeSet::new(), now + REFRESH_SECS);
        assert!(
            read(&draft).is_some_and(|lock| lock.is_mine()),
            "let go while saving"
        );
        // Saved: wanted from then, and kept.
        locks.settle(&draft);
        locks.keep(&BTreeSet::from([draft.clone()]), now + REFRESH_SECS);
        assert!(read(&draft).is_some_and(|lock| lock.is_mine()));
        // Not saved: let go once settled.
        let (_other_folder, other) = draft_in_folder()?;
        assert_eq!(locks.take(&other, now), Took::Taken);
        locks.settle(&other);
        locks.keep(&BTreeSet::from([draft]), now + REFRESH_SECS);
        assert_eq!(read(&other), None);
        Ok(())
    }

    #[test]
    fn of_two_taking_a_new_lock_at_once_only_one_writes_it() -> io::Result<()> {
        let (_folder, draft) = draft_in_folder()?;
        let place = lock_path(&draft);
        let both = std::sync::Barrier::new(2);
        let written = std::thread::scope(|scope| {
            let takers = [b"first".as_slice(), b"second".as_slice()].map(|bytes| {
                let (place, both) = (&place, &both);
                scope.spawn(move || {
                    both.wait();
                    write_new(place, bytes).is_ok()
                })
            });
            takers.map(|taker| taker.join().unwrap_or(false))
        });
        assert_eq!(written.iter().filter(|&&wrote| wrote).count(), 1);
        Ok(())
    }

    #[test]
    fn the_window_takes_a_lock_at_once_and_is_told_where_another_holds_it() -> io::Result<()> {
        let (_folder, draft) = draft_in_folder()?;
        let now = now_secs();
        let locks = Locks::default();
        assert_eq!(locks.take(&draft, now), Took::Taken);
        assert!(read(&draft).is_some_and(|lock| lock.is_mine()));
        // Held from then: kept as it is, removed once settled and no longer
        // wanted.
        locks.keep(&BTreeSet::from([draft.clone()]), now);
        assert!(read(&draft).is_some_and(|lock| lock.is_mine()));
        locks.settle(&draft);
        locks.keep(&BTreeSet::new(), now);
        assert_eq!(read(&draft), None);
        let other = elsewhere(Lock::mine(now));
        write(&draft, &other)?;
        assert_eq!(locks.take(&draft, now), Took::Held(Some(other)));
        Ok(())
    }

    #[test]
    fn no_lock_is_written_once_the_program_ends() -> io::Result<()> {
        let (_folder, draft) = draft_in_folder()?;
        let now = now_secs();
        let locks = Locks::default();
        locks.keep(&BTreeSet::from([draft.clone()]), now);
        locks.let_go_all(Instant::now() + LET_GO_WAIT);
        assert!(read(&draft).is_none());
        locks.keep(&BTreeSet::from([draft.clone()]), now + REFRESH_SECS);
        assert!(
            read(&draft).is_none(),
            "the thread that keeps locks came late"
        );
        Ok(())
    }

    #[test]
    fn a_lock_of_a_computer_without_a_name_is_told_by_its_identifier() {
        let now = now_secs();
        let nameless = Lock {
            host: String::new(),
            machine: None,
            ..theirs(now)
        };
        assert_eq!(nameless.status_by(now, never), LockStatus::Unknown);
        if machine::id().is_some() {
            let ours = Lock {
                host: String::new(),
                ..theirs(now)
            };
            assert_eq!(
                ours.status_by(now, |_| ProcessState::Gone),
                LockStatus::Stale(StaleReason::DeadProcess),
                "left by a crash on this computer"
            );
        }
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

    /// The longest the work of a test hangs, and the longest it is waited
    /// for: a test that fails before it lets the work go ends all the same,
    /// as its threads come back. No slow machine reaches it.
    const HANG_LONGEST: Duration = Duration::from_secs(20);

    /// The files of the locks on the disk, except that the work on one draft
    /// file hangs until it is let go, as on a share that hangs, or until
    /// [`HANG_LONGEST`] is over.
    struct Hanging {
        at: PathBuf,
        /// Whether it hangs just before the work is marked, not in it.
        marking: bool,
        reached: AtomicBool,
        /// Whether it went on by itself, as it was never let go.
        gave_up: AtomicBool,
        open: Mutex<bool>,
        opened: Condvar,
    }

    impl Hanging {
        fn at(path: &Path) -> Self {
            Self {
                at: path.to_path_buf(),
                marking: false,
                reached: AtomicBool::new(false),
                gave_up: AtomicBool::new(false),
                open: Mutex::new(false),
                opened: Condvar::new(),
            }
        }

        /// Hangs just before the work on `path` is marked instead.
        fn before_marking(path: &Path) -> Self {
            Self {
                marking: true,
                ..Self::at(path)
            }
        }

        /// Hangs where `path` is the draft file it hangs at, until let go,
        /// for [`HANG_LONGEST`] at most.
        fn hang(&self, path: &Path) {
            if path != self.at {
                return;
            }
            self.reached.store(true, Ordering::SeqCst);
            let open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
            let (_open, waited) = self
                .opened
                .wait_timeout_while(open, HANG_LONGEST, |open| !*open)
                .unwrap_or_else(PoisonError::into_inner);
            self.gave_up.store(waited.timed_out(), Ordering::SeqCst);
        }

        /// Whether the work, not let go yet, still hangs: what returned
        /// meanwhile did not wait for it, however slow the machine is.
        fn still_hangs(&self) -> bool {
            !self.gave_up.load(Ordering::SeqCst)
        }

        /// Waits until the work on its draft file hangs; fails where it does
        /// not within [`HANG_LONGEST`].
        fn reached(&self) {
            let until = Instant::now() + HANG_LONGEST;
            while !self.reached.load(Ordering::SeqCst) {
                assert!(Instant::now() < until, "the work was never begun");
                std::thread::sleep(LET_GO_POLL);
            }
        }

        /// Lets the work go on.
        fn let_go(&self) {
            *self.open.lock().unwrap_or_else(PoisonError::into_inner) = true;
            self.opened.notify_all();
        }
    }

    impl LockFiles for Hanging {
        fn take(&self, path: &Path, lock: &Lock, now: u64) -> io::Result<Took> {
            if !self.marking {
                self.hang(path);
            }
            take(path, lock, now)
        }

        fn write_again(&self, path: &Path, lock: &Lock, now: u64) {
            if !self.marking {
                self.hang(path);
            }
            OnDisk.write_again(path, lock, now);
        }

        fn remove(&self, path: &Path) {
            if !self.marking {
                self.hang(path);
            }
            remove(path);
        }

        fn before_marking(&self, path: &Path) {
            if self.marking {
                self.hang(path);
            }
        }
    }

    /// Two draft files in one folder, `first` before `second` in the order
    /// their work is planned in.
    fn two_drafts() -> io::Result<(TempDir, PathBuf, PathBuf)> {
        let folder = tempfile::tempdir()?;
        let first = folder.path().join("a.d2e");
        let second = folder.path().join("b.d2e");
        Ok((folder, first, second))
    }

    /// Whether this process holds a lock beside `path`.
    fn locked(path: &Path) -> bool {
        read(path).is_some_and(|lock| lock.is_mine())
    }

    #[test]
    fn a_share_that_hangs_holds_up_no_other_draft_file() -> io::Result<()> {
        let (_folder, share, local) = two_drafts()?;
        let now = now_secs();
        let locks = Locks::default();
        let files = Hanging::at(&share);
        std::thread::scope(|scope| {
            let keeping = scope.spawn(|| {
                locks.keep_by(&BTreeSet::from([share.clone(), local.clone()]), now, &files);
            });
            files.reached();
            // The local one is planned after the one that hangs. Its lock
            // written as this returns shows that it was not waited for: past
            // the wait it is only looked at.
            assert_eq!(locks.take(&local, now), Took::Taken);
            assert!(locked(&local));
            // Saving it is settled at once as well.
            locks.settle(&local);
            assert!(files.still_hangs());
            files.let_go();
            let _kept = keeping.join();
        });
        assert!(locked(&share) && locked(&local));
        Ok(())
    }

    #[test]
    fn a_draft_file_whose_own_lock_hangs_is_looked_at_and_written_after() -> io::Result<()> {
        let (_folder, draft) = draft_in_folder()?;
        let now = now_secs();
        let locks = Locks::default();
        let files = Hanging::at(&draft);
        std::thread::scope(|scope| {
            let keeping =
                scope.spawn(|| locks.keep_by(&BTreeSet::from([draft.clone()]), now, &files));
            files.reached();
            let began = Instant::now();
            assert_eq!(locks.take(&draft, now), Took::Taken);
            assert!(began.elapsed() >= TAKE_WAIT);
            assert!(locks.holding().pending.contains(&draft));
            files.let_go();
            let _kept = keeping.join();
        });
        assert!(locked(&draft));
        Ok(())
    }

    #[test]
    fn a_draft_file_another_window_holds_is_not_held_while_its_lock_hangs() -> io::Result<()> {
        let (_folder, draft) = draft_in_folder()?;
        let now = now_secs();
        let theirs = elsewhere(Lock::mine(now));
        write(&draft, &theirs)?;
        let locks = Locks::default();
        let files = Hanging::at(&draft);
        std::thread::scope(|scope| {
            let keeping =
                scope.spawn(|| locks.keep_by(&BTreeSet::from([draft.clone()]), now, &files));
            files.reached();
            assert_eq!(locks.take(&draft, now), Took::Held(Some(theirs.clone())));
            assert!(!locks.holding().pending.contains(&draft));
            files.let_go();
            let _kept = keeping.join();
        });
        assert_eq!(read(&draft), Some(theirs));
        Ok(())
    }

    #[test]
    fn a_lock_being_removed_is_waited_for_and_then_taken_in_one_step() -> io::Result<()> {
        /// How long removing the lock takes on a slow share.
        const SLOW: Duration = Duration::from_millis(100);
        let (_folder, draft) = draft_in_folder()?;
        let now = now_secs();
        let locks = Locks::default();
        locks.keep(&BTreeSet::from([draft.clone()]), now);
        let files = Hanging::at(&draft);
        std::thread::scope(|scope| {
            let keeping = scope.spawn(|| locks.keep_by(&BTreeSet::new(), now, &files));
            files.reached();
            // The time is taken before the thread that waits starts: the
            // lock is let go no sooner than the wait after this.
            let began = Instant::now();
            scope.spawn(|| {
                std::thread::sleep(SLOW);
                files.let_go();
            });
            // Waited for as long as a slow machine may take. Its lock written
            // as this returns shows that it was taken in one step: past the
            // wait it is only looked at.
            assert_eq!(
                locks.take_by(&draft, now, HANG_LONGEST, &OnDisk),
                Took::Taken
            );
            assert!(began.elapsed() >= SLOW);
            assert!(locked(&draft));
            let _kept = keeping.join();
        });
        assert!(locked(&draft));
        Ok(())
    }

    #[test]
    fn a_lock_removed_longer_than_the_window_waits_is_taken_again_once_removed() -> io::Result<()> {
        let (_folder, draft) = draft_in_folder()?;
        let now = now_secs();
        let locks = Locks::default();
        locks.keep(&BTreeSet::from([draft.clone()]), now);
        let files = Hanging::at(&draft);
        std::thread::scope(|scope| {
            let keeping = scope.spawn(|| locks.keep_by(&BTreeSet::new(), now, &files));
            files.reached();
            assert_eq!(locks.take(&draft, now), Took::Taken);
            files.let_go();
            let _kept = keeping.join();
        });
        // Removed, then taken again by the same round, not at a refresh.
        assert!(locked(&draft));
        Ok(())
    }

    #[test]
    fn the_locks_are_kept_while_the_window_takes_one() -> io::Result<()> {
        let (_folder, taken, other) = two_drafts()?;
        let now = now_secs();
        let locks = Locks::default();
        let files = Hanging::at(&taken);
        std::thread::scope(|scope| {
            let taking = scope.spawn(|| locks.take_by(&taken, now, TAKE_WAIT, &files));
            files.reached();
            locks.keep(&BTreeSet::from([taken.clone(), other.clone()]), now);
            assert!(files.still_hangs());
            assert!(locked(&other));
            files.let_go();
            assert_eq!(taking.join().ok(), Some(Took::Taken));
        });
        assert!(locked(&taken));
        Ok(())
    }

    #[test]
    fn a_closed_draft_waits_for_a_share_that_hangs_before_it() -> io::Result<()> {
        let (_folder, share, closed) = two_drafts()?;
        let now = now_secs();
        let locks = Locks::default();
        locks.keep(&BTreeSet::from([closed.clone()]), now);
        let files = Hanging::at(&share);
        std::thread::scope(|scope| {
            // The round that hangs began before the draft closed.
            let keeping = scope.spawn(|| {
                locks.keep_by(
                    &BTreeSet::from([share.clone(), closed.clone()]),
                    now,
                    &files,
                );
            });
            files.reached();
            assert!(locked(&closed), "kept while the round hangs");
            files.let_go();
            let _kept = keeping.join();
        });
        locks.keep(&BTreeSet::from([share.clone()]), now);
        assert!(!locked(&closed), "removed once the share answers");
        Ok(())
    }

    #[test]
    fn the_end_waits_for_a_lock_being_written_and_removes_it() -> io::Result<()> {
        /// How long writing the lock takes on a slow share.
        const SLOW: Duration = Duration::from_millis(200);
        let (_folder, draft) = draft_in_folder()?;
        let now = now_secs();
        let locks = Locks::default();
        let files = Hanging::at(&draft);
        std::thread::scope(|scope| {
            let keeping =
                scope.spawn(|| locks.keep_by(&BTreeSet::from([draft.clone()]), now, &files));
            files.reached();
            scope.spawn(|| {
                std::thread::sleep(SLOW);
                files.let_go();
            });
            locks.let_go_all(Instant::now() + LET_GO_WAIT);
            let _kept = keeping.join();
        });
        assert!(!locked(&draft));
        Ok(())
    }

    #[test]
    fn the_end_leaves_a_lock_written_past_its_time_to_go_stale() -> io::Result<()> {
        let (_folder, draft) = draft_in_folder()?;
        let now = now_secs();
        let locks = Locks::default();
        let files = Hanging::at(&draft);
        std::thread::scope(|scope| {
            let keeping =
                scope.spawn(|| locks.keep_by(&BTreeSet::from([draft.clone()]), now, &files));
            files.reached();
            locks.let_go_all(Instant::now() + TAKE_WAIT);
            assert!(files.still_hangs());
            files.let_go();
            let _kept = keeping.join();
        });
        // Written after the end, it goes stale; none is written again.
        locks.keep(&BTreeSet::from([draft.clone()]), now + REFRESH_SECS);
        assert!(read(&draft).is_some_and(|lock| lock.refreshed == now));
        Ok(())
    }

    #[test]
    fn a_lock_the_window_takes_as_the_program_ends_is_removed_by_it() -> io::Result<()> {
        let (_folder, draft) = draft_in_folder()?;
        let now = now_secs();
        let locks = Locks::default();
        let files = Hanging::at(&draft);
        std::thread::scope(|scope| {
            let taking = scope.spawn(|| locks.take_by(&draft, now, TAKE_WAIT, &files));
            files.reached();
            locks.let_go_all(Instant::now() + LET_GO_WAIT);
            files.let_go();
            assert_eq!(taking.join().ok(), Some(Took::Taken));
        });
        assert!(!locked(&draft));
        Ok(())
    }

    #[test]
    fn the_thread_that_keeps_the_locks_is_woken_at_once() {
        let locks = Locks::default();
        locks.wake();
        let began = Instant::now();
        locks.wait(HANG_LONGEST);
        assert!(began.elapsed() < HANG_LONGEST);
        // Woken once, it waits again the next time.
        let began = Instant::now();
        locks.wait(TAKE_WAIT);
        assert!(began.elapsed() >= TAKE_WAIT);
    }

    #[test]
    fn no_lock_is_written_when_the_program_ends_just_before_its_work_is_marked() -> io::Result<()> {
        let (_folder, draft) = draft_in_folder()?;
        let now = now_secs();
        let locks = Locks::default();
        let files = Hanging::before_marking(&draft);
        std::thread::scope(|scope| {
            let keeping =
                scope.spawn(|| locks.keep_by(&BTreeSet::from([draft.clone()]), now, &files));
            files.reached();
            // The end comes after the round looked whether it ends, and
            // before the work is marked: it finds nothing held or busy and
            // removes nothing, so the round must not write after it.
            locks.let_go_all(Instant::now() + LET_GO_WAIT);
            files.let_go();
            let _kept = keeping.join();
        });
        assert!(!locked(&draft), "written after the end");
        assert!(!locks.holding().held.contains_key(&draft));
        Ok(())
    }
}
