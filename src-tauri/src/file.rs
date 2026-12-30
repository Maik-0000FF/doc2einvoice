// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading a file the user chose into memory, whatever kind of file it is.
//!
//! What the bytes are is decided by whoever asked for them; so is the largest
//! size that is read, which differs from one kind of file to the other.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use sha2::{Digest, Sha256};

/// A file read into memory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileBytes {
    /// The name of the file, without its directory.
    pub file_name: String,
    /// The content of the file.
    pub bytes: Vec<u8>,
}

/// How much of a file tells what kind it is: as far into it the mark of a PDF
/// may stand, as readers of PDFs tolerate it.
pub const HEAD_BYTES: usize = 1024;

/// Why a file was not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileRefusal {
    /// The path leads to a directory, a device or anything else but a file.
    NotAFile,
    /// The file does not exist or may not be read.
    Unreadable,
    /// The file is larger than what is read.
    TooLarge {
        /// The largest size that is read, in bytes.
        limit_bytes: u64,
    },
}

/// The ending of a file written beside its place before it takes that
/// place (`write_whole`).
pub const PENDING_EXTENSION: &str = "pending";

/// Counts the files this program wrote beside their place, so that no two
/// of them have the same name.
static PENDING_FILES: AtomicU64 = AtomicU64::new(0);

/// Where a file is written before it takes its place: beside it, under a
/// name no other write has, of this program or of another one running.
fn pending_beside(path: &Path) -> PathBuf {
    let count = PENDING_FILES.fetch_add(1, Ordering::Relaxed);
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(
        ".{}.{count}.{PENDING_EXTENSION}",
        std::process::id()
    ));
    path.with_file_name(name)
}

/// Writes a file whole or not at all: beside its place first, handed to
/// the disk there, then renamed into its place, which replaces an old file
/// on every system. The folder is made if missing.
///
/// | What happens                                  | Afterwards                         |
/// |-----------------------------------------------|------------------------------------|
/// | all goes well                                 | the file holds the bytes, nothing stands beside it |
/// | the folder is missing                         | it is made, then as above          |
/// | an old file stands there                      | replaced as a whole                |
/// | writing beside the place fails                | the error; the old file as it was, nothing beside it |
/// | the place cannot be taken (it is a folder)    | the error; the place as it was, nothing beside it |
/// | the folder cannot be made                     | the error; nothing written         |
/// | two write the same file at the same time      | each beside the place under a name of its own; the file is whole, with the bytes of the one that took the place last |
/// | the power fails before the renaming           | the old file, whole; what was written beside it may be left |
/// | the power fails after the renaming            | the old file or the new one, whole: the bytes were on the disk before, the renaming may not be yet |
///
/// # Errors
///
/// The error of making the folder, writing or renaming.
pub fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let pending = pending_beside(path);
    let written = write_to_disk(&pending, bytes).and_then(|()| fs::rename(&pending, path));
    if written.is_err() {
        // What stands beside the place is of no use to anyone; that it
        // cannot be taken away either changes nothing about the error.
        let _removed = fs::remove_file(&pending);
    }
    written
}

/// Writes a file where none is yet; one that is there is never touched.
///
/// | What happens                    | Afterwards                               |
/// |---------------------------------|------------------------------------------|
/// | nothing is at the path          | the file holds the bytes, on the disk    |
/// | anything is there, also a       | the error; it is as it was               |
/// | folder or a link to nothing     |                                          |
/// | the folder is missing           | the error; none is made                  |
/// | writing fails                   | the error; what was begun is taken away  |
/// | the power fails while it writes | the file may hold only a part            |
///
/// # Errors
///
/// The error of making or writing the file; [`io::ErrorKind::AlreadyExists`]
/// where something is there, also a folder, for which Windows says that access
/// is denied.
pub fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = File::create_new(path).map_err(|error| {
        if fs::symlink_metadata(path).is_ok() {
            io::ErrorKind::AlreadyExists.into()
        } else {
            error
        }
    })?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    if written.is_err() {
        drop(file);
        let _removed = fs::remove_file(path);
    }
    written
}

/// Writes a file the interface reads beside the bindings, whole, and only
/// where its text changed: a file written anew, even unchanged, makes the
/// development server load the window again, and one caught half written
/// fails to load.
#[cfg(test)]
pub(crate) fn write_beside_bindings(name: &str, text: &str) -> io::Result<()> {
    let path = Path::new(env!("TS_RS_EXPORT_DIR")).join(name);
    if fs::read(&path).is_ok_and(|kept| kept == text.as_bytes()) {
        return Ok(());
    }
    write_whole(&path, text.as_bytes())
}

/// The files left beside their place in a folder, which a write that ended
/// well or failed never leaves.
#[cfg(test)]
pub(crate) fn left_pending(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let mut left = Vec::new();
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path
            .extension()
            .is_some_and(|ending| ending == PENDING_EXTENSION)
        {
            left.push(path);
        }
    }
    Ok(left)
}

/// Writes a file and has the disk take its bytes before it returns.
fn write_to_disk(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// Reads the file at the given path, up to `limit_bytes` bytes.
///
/// | Path leads to                                  | Result                       |
/// |------------------------------------------------|------------------------------|
/// | a file up to the size limit                    | its bytes and its name       |
/// | an empty file                                  | no bytes and its name        |
/// | a symbolic link to such a file                 | the bytes it leads to        |
/// | a file of exactly the size limit               | its bytes                    |
/// | a file larger than the size limit              | refused: too large           |
/// | a file that grows beyond the limit while read  | refused: too large           |
/// | a directory, on every operating system         | refused: not a file          |
/// | a path replaced between the look and the read  | judged by what was opened    |
/// | a device or a pipe, which may never end        | refused: not a file          |
/// | nothing, or a file that may not be read        | refused: not readable        |
/// | a file whose name is not valid Unicode         | its bytes, the name shown    |
/// |                                                | with replacement characters  |
///
/// # Errors
///
/// Returns the [`FileRefusal`] that says why the file was not read.
pub fn read(path: &Path, limit_bytes: u64) -> Result<FileBytes, FileRefusal> {
    read_as(path, |_| limit_bytes)
}

/// Reads a file as [`read`] does, up to a size that what it begins with tells:
/// `limit_of` is given its first [`HEAD_BYTES`], or all of a shorter one, before
/// the rest is read.
///
/// # Errors
///
/// As [`read`].
pub fn read_as(path: &Path, limit_of: impl FnOnce(&[u8]) -> u64) -> Result<FileBytes, FileRefusal> {
    // Asked of the path before anything is opened: some systems refuse to open
    // a directory at all, which would look like a file that may not be read.
    if !fs::metadata(path)
        .map_err(|_| FileRefusal::Unreadable)?
        .is_file()
    {
        return Err(FileRefusal::NotAFile);
    }
    let mut file = File::open(path).map_err(|_| FileRefusal::Unreadable)?;
    // Asked again of what was opened: the path may lead elsewhere by now.
    let metadata = file.metadata().map_err(|_| FileRefusal::Unreadable)?;
    if !metadata.is_file() {
        return Err(FileRefusal::NotAFile);
    }
    let mut bytes = Vec::new();
    (&mut file)
        .take(HEAD_BYTES as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| FileRefusal::Unreadable)?;
    let limit_bytes = limit_of(&bytes);
    let too_large = FileRefusal::TooLarge { limit_bytes };
    if metadata.len() > limit_bytes {
        return Err(too_large);
    }

    // One byte more than allowed is asked for, so that a file that grew after
    // its size was read is noticed. A limit of the largest number there is
    // has no byte more, and no file reaches it.
    let rest = limit_bytes
        .saturating_add(1)
        .saturating_sub(bytes.len() as u64);
    file.take(rest)
        .read_to_end(&mut bytes)
        .map_err(|_| FileRefusal::Unreadable)?;
    if u64::try_from(bytes.len()).map_or(true, |length| length > limit_bytes) {
        return Err(too_large);
    }

    Ok(FileBytes {
        file_name: path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
        bytes,
    })
}

/// What a file was like when it was read or written last: its size, the
/// time it was changed, and a digest of what it held where that is known.
/// Another stamp later says that something else wrote it since.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileStamp {
    len: u64,
    /// None where the file system keeps no time.
    modified: Option<SystemTime>,
    /// None where what the file held was not read.
    digest: Option<[u8; 32]>,
}

impl FileStamp {
    /// Whether another stamp is of the same file as this one by its size and
    /// time, whatever is known of what it holds.
    fn same_size_and_time(&self, other: &Self) -> bool {
        self.len == other.len && self.modified == other.modified
    }
}

/// The stamp of the file at `path` now, by its size and time; none where
/// there is no file there or it cannot be looked at. A symbolic link is
/// followed, as writing follows it.
#[must_use]
pub fn stamp(path: &Path) -> Option<FileStamp> {
    let meta = fs::metadata(path).ok()?;
    meta.is_file().then(|| FileStamp {
        len: meta.len(),
        modified: meta.modified().ok(),
        digest: None,
    })
}

/// The stamp of the file at `path` now, holding `bytes` as it was just read
/// or written: its size and time from the disk, the digest from the bytes,
/// so that the file is not read a second time. Where its size is not that
/// of the bytes, something else wrote it meanwhile, and no digest is kept.
#[must_use]
pub fn stamp_holding(path: &Path, bytes: &[u8]) -> Option<FileStamp> {
    let found = stamp(path)?;
    let digest = (found.len == bytes.len() as u64).then(|| Sha256::digest(bytes).into());
    Some(FileStamp { digest, ..found })
}

/// The digest of what the file at `path` holds; none where it cannot be read.
fn digest_of(path: &Path) -> Option<[u8; 32]> {
    let bytes = fs::read(path).ok()?;
    Some(Sha256::digest(&bytes).into())
}

/// Whether the file at `path` is not the one stamped `known` any more:
/// something else wrote it since it was read or written here. A file whose
/// time alone changed holds what it held, as where a program that keeps
/// folders alike touched it, is not changed: what it holds is compared
/// then, where its digest is known.
///
/// | The file at `path` now                | `known`               | Changed |
/// |---------------------------------------|-----------------------|---------|
/// | the same size and time                | its stamp             | no      |
/// | another size                          | its stamp             | yes     |
/// | the same size, another time, what it  | its stamp, with the   | no      |
/// | holds the same                        | digest                |         |
/// | the same size, another time, what it  | its stamp, with the   | yes     |
/// | holds another                         | digest                |         |
/// | the same size, another time           | its stamp, no digest  | yes     |
/// | no time kept, now or before, the same | its stamp             | no      |
/// | size                                  |                       |         |
/// | gone                                  | any                   | no: writing puts it back and replaces nobody's work |
/// | there                                 | none                  | yes: nothing is known of what stands there |
/// | a folder, or not to be looked at      | any                   | yes     |
/// | not to be read where it is compared   | its stamp, with the   | yes     |
/// |                                       | digest                |         |
#[must_use]
pub fn changed_since(path: &Path, known: Option<&FileStamp>) -> bool {
    let now = match fs::metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return false,
        Err(_) => return true,
        Ok(_) => stamp(path),
    };
    let (Some(now), Some(known)) = (now, known) else {
        return true;
    };
    if now.len != known.len {
        return true;
    }
    if now.same_size_and_time(known) {
        return false;
    }
    match known.digest {
        Some(expected) => digest_of(path) != Some(expected),
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io;
    use std::path::{Path, PathBuf};

    use tempfile::TempDir;

    use super::{
        FileBytes, FileRefusal, changed_since, left_pending, pending_beside, read, stamp,
        stamp_holding, write_whole,
    };

    #[test]
    fn a_file_written_by_nothing_else_is_unchanged() -> io::Result<()> {
        let directory = TempDir::new()?;
        let path = directory.path().join("draft.d2e");
        fs::write(&path, b"kept")?;
        let known = stamp(&path);
        assert!(known.is_some());
        assert!(!changed_since(&path, known.as_ref()));
        Ok(())
    }

    #[test]
    fn a_file_of_another_size_or_time_is_changed() -> io::Result<()> {
        let directory = TempDir::new()?;
        let path = directory.path().join("draft.d2e");
        fs::write(&path, b"kept")?;
        let known = stamp(&path);
        fs::write(&path, b"kept longer")?;
        assert!(changed_since(&path, known.as_ref()));

        fs::write(&path, b"kept")?;
        let again = stamp(&path);
        let later = std::time::SystemTime::now() + std::time::Duration::from_mins(1);
        fs::File::options()
            .write(true)
            .open(&path)?
            .set_modified(later)?;
        assert!(changed_since(&path, again.as_ref()));
        Ok(())
    }

    #[test]
    fn a_file_whose_time_alone_changed_is_unchanged_where_what_it_holds_is_known() -> io::Result<()>
    {
        let directory = TempDir::new()?;
        let path = directory.path().join("draft.d2e");
        fs::write(&path, b"kept")?;
        let known = stamp_holding(&path, b"kept");
        let later = std::time::SystemTime::now() + std::time::Duration::from_mins(1);
        fs::File::options()
            .write(true)
            .open(&path)?
            .set_modified(later)?;
        assert!(!changed_since(&path, known.as_ref()));

        fs::write(&path, b"lost")?;
        fs::File::options()
            .write(true)
            .open(&path)?
            .set_modified(later)?;
        assert!(changed_since(&path, known.as_ref()));
        Ok(())
    }

    #[test]
    fn a_file_gone_is_unchanged_and_one_nothing_is_known_of_changed() -> io::Result<()> {
        let directory = TempDir::new()?;
        let path = directory.path().join("draft.d2e");
        fs::write(&path, b"kept")?;
        let known = stamp(&path);
        fs::remove_file(&path)?;
        assert!(!changed_since(&path, known.as_ref()));

        fs::write(&path, b"another")?;
        assert!(changed_since(&path, None));
        Ok(())
    }

    #[test]
    fn a_folder_in_place_of_the_file_is_changed() -> io::Result<()> {
        let directory = TempDir::new()?;
        let path = directory.path().join("draft.d2e");
        fs::write(&path, b"kept")?;
        let known = stamp(&path);
        fs::remove_file(&path)?;
        fs::create_dir(&path)?;
        assert!(changed_since(&path, known.as_ref()));
        assert_eq!(stamp(&path), None);
        Ok(())
    }

    #[test]
    fn a_file_is_written_whole_and_nothing_is_left_beside_it() -> io::Result<()> {
        let directory = TempDir::new()?;
        let path = directory.path().join("made").join("kept.json");

        write_whole(&path, b"first")?;
        write_whole(&path, b"second")?;

        assert_eq!(fs::read(&path)?, b"second");
        assert!(left_pending(&directory.path().join("made"))?.is_empty());
        Ok(())
    }

    #[test]
    fn a_place_that_cannot_be_taken_stays_as_it_was_with_nothing_beside_it() -> io::Result<()> {
        let directory = TempDir::new()?;
        let path = directory.path().join("kept.json");
        fs::create_dir(&path)?;
        fs::write(path.join("inside"), b"old")?;

        assert!(write_whole(&path, b"new").is_err());

        assert_eq!(fs::read(path.join("inside"))?, b"old");
        assert!(left_pending(directory.path())?.is_empty());
        Ok(())
    }

    #[test]
    fn no_two_writes_stand_beside_the_place_under_the_same_name() {
        let path = Path::new("folder").join("kept.json");
        let (first, second) = (pending_beside(&path), pending_beside(&path));

        assert_ne!(first, second);
        for pending in [first, second] {
            assert_eq!(pending.parent(), path.parent());
            assert!(pending.to_string_lossy().ends_with(".pending"));
            assert!(pending.to_string_lossy().contains("kept.json."));
        }
    }

    #[test]
    fn writes_of_one_file_at_the_same_time_leave_it_whole() -> io::Result<()> {
        /// How many threads write, and how often each.
        const WRITERS: u8 = 8;
        const ROUNDS: usize = 20;
        /// Long enough that a write cut short would show.
        const LENGTH: usize = 4096;

        let directory = TempDir::new()?;
        let path = directory.path().join("kept.bin");
        std::thread::scope(|scope| {
            for writer in 0..WRITERS {
                let path = &path;
                scope.spawn(move || {
                    for _ in 0..ROUNDS {
                        let _written = write_whole(path, &[writer; LENGTH]);
                    }
                });
            }
        });

        let kept = fs::read(&path)?;
        assert_eq!(kept.len(), LENGTH);
        assert!(kept.iter().all(|byte| *byte == kept[0]));
        assert!(left_pending(directory.path())?.is_empty());
        Ok(())
    }

    #[test]
    fn a_folder_that_cannot_be_made_writes_nothing() -> io::Result<()> {
        let directory = TempDir::new()?;
        let blocking = directory.path().join("file");
        fs::write(&blocking, b"a file, no folder")?;

        assert!(write_whole(&blocking.join("kept.json"), b"new").is_err());

        assert_eq!(fs::read(&blocking)?, b"a file, no folder");
        Ok(())
    }

    const NAME: &str = "chosen.bin";
    /// Bytes that are no text in any encoding.
    const CONTENT: [u8; 4] = [0xFF, 0x00, 0xFE, 0x80];
    /// A limit the content fits into, with room to spare.
    const LIMIT: u64 = 16;

    fn written(directory: &TempDir, content: &[u8]) -> io::Result<PathBuf> {
        let path = directory.path().join(NAME);
        fs::write(&path, content)?;
        Ok(path)
    }

    #[test]
    fn a_file_is_read_with_its_name_whatever_its_bytes_are() -> io::Result<()> {
        let directory = TempDir::new()?;
        let path = written(&directory, &CONTENT)?;

        assert_eq!(
            read(&path, LIMIT),
            Ok(FileBytes {
                file_name: NAME.to_owned(),
                bytes: CONTENT.to_vec(),
            })
        );
        Ok(())
    }

    #[test]
    fn an_empty_file_has_no_bytes() -> io::Result<()> {
        let directory = TempDir::new()?;
        let path = written(&directory, b"")?;

        assert_eq!(read(&path, LIMIT).map(|file| file.bytes), Ok(Vec::new()));
        // Nor is it too large for a limit of nothing.
        assert_eq!(read(&path, 0).map(|file| file.bytes), Ok(Vec::new()));
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn a_symbolic_link_leads_to_its_file() -> io::Result<()> {
        let directory = TempDir::new()?;
        let path = written(&directory, &CONTENT)?;
        let link = directory.path().join("link.bin");
        std::os::unix::fs::symlink(&path, &link)?;

        assert_eq!(
            read(&link, LIMIT).map(|file| file.bytes),
            Ok(CONTENT.to_vec())
        );
        Ok(())
    }

    /// A name that is not valid Unicode is shown with the character that
    /// stands for what cannot be shown; the file is read all the same.
    #[cfg(unix)]
    #[test]
    fn a_name_that_is_not_unicode_is_shown_with_replacement_characters() -> io::Result<()> {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;

        let directory = TempDir::new()?;
        // "caf", a byte that begins no character in UTF-8, ".bin".
        let name = OsString::from_vec(b"caf\xE9.bin".to_vec());
        let path = directory.path().join(name);
        // Not every file system takes such a name; where it does not, there
        // is no such file to read.
        if fs::write(&path, CONTENT).is_err() {
            return Ok(());
        }

        assert_eq!(
            read(&path, LIMIT),
            Ok(FileBytes {
                file_name: "caf\u{FFFD}.bin".to_owned(),
                bytes: CONTENT.to_vec(),
            })
        );
        Ok(())
    }

    #[test]
    fn the_size_limit_given_is_allowed_and_one_byte_more_is_not() -> io::Result<()> {
        let directory = TempDir::new()?;
        let path = written(&directory, &CONTENT)?;
        let size = u64::try_from(CONTENT.len()).unwrap_or(u64::MAX);

        assert!(read(&path, size).is_ok());
        assert_eq!(
            read(&path, size - 1),
            Err(FileRefusal::TooLarge {
                limit_bytes: size - 1
            })
        );
        // The largest limit there is has no byte more to ask for.
        assert!(read(&path, u64::MAX).is_ok());
        Ok(())
    }

    #[test]
    fn a_directory_is_not_a_file() -> io::Result<()> {
        let directory = TempDir::new()?;

        assert_eq!(read(directory.path(), LIMIT), Err(FileRefusal::NotAFile));
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn a_device_that_never_ends_is_not_a_file() {
        assert_eq!(
            read(Path::new("/dev/zero"), LIMIT),
            Err(FileRefusal::NotAFile)
        );
    }

    #[test]
    fn what_does_not_exist_is_not_readable() -> io::Result<()> {
        let directory = TempDir::new()?;

        assert_eq!(
            read(&directory.path().join("missing.bin"), LIMIT),
            Err(FileRefusal::Unreadable)
        );
        Ok(())
    }

    /// The limit is told by what the file begins with, and all of the file is
    /// read all the same.
    #[test]
    fn a_file_is_read_as_far_as_its_beginning_lets_it() -> io::Result<()> {
        let folder = tempfile::TempDir::new()?;
        let path = folder.path().join("file");
        let long = super::HEAD_BYTES + 10;
        for (first, size) in [(b'a', long), (b'b', long), (b'b', 3), (b'b', 0)] {
            let mut content = vec![b'x'; size];
            if let Some(byte) = content.first_mut() {
                *byte = first;
            }
            fs::write(&path, &content)?;
            let limit_bytes = 5;
            let read = super::read_as(&path, |head| {
                if head.first() == Some(&b'a') {
                    u64::MAX
                } else {
                    limit_bytes
                }
            });
            if first == b'a' || size <= 5 {
                assert_eq!(read.map(|read| read.bytes), Ok(content));
            } else {
                assert_eq!(read, Err(super::FileRefusal::TooLarge { limit_bytes }));
            }
        }
        Ok(())
    }
}
