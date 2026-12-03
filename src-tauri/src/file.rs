// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading a file the user chose into memory, whatever kind of file it is.
//!
//! What the bytes are is decided by whoever asked for them; so is the largest
//! size that is read, which differs from one kind of file to the other.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::Path;

/// A file read into memory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileBytes {
    /// The name of the file, without its directory.
    pub file_name: String,
    /// The content of the file.
    pub bytes: Vec<u8>,
}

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
/// | the power fails before the renaming           | the old file, whole                |
/// | the power fails after the renaming            | the new file, whole: its bytes were on the disk before it took the place |
///
/// Two writes of the same file at the same time write beside the same
/// place: whoever writes a file that others write as well keeps them apart,
/// as the settings do with their lock.
///
/// # Errors
///
/// The error of making the folder, writing or renaming.
pub fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let pending = path.with_extension(PENDING_EXTENSION);
    let written = write_to_disk(&pending, bytes).and_then(|()| fs::rename(&pending, path));
    if written.is_err() {
        // What stands beside the place is of no use to anyone; that it
        // cannot be taken away either changes nothing about the error.
        let _removed = fs::remove_file(&pending);
    }
    written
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
    // Asked of the path before anything is opened: some systems refuse to open
    // a directory at all, which would look like a file that may not be read.
    if !fs::metadata(path)
        .map_err(|_| FileRefusal::Unreadable)?
        .is_file()
    {
        return Err(FileRefusal::NotAFile);
    }
    let file = File::open(path).map_err(|_| FileRefusal::Unreadable)?;
    // Asked again of what was opened: the path may lead elsewhere by now.
    let metadata = file.metadata().map_err(|_| FileRefusal::Unreadable)?;
    if !metadata.is_file() {
        return Err(FileRefusal::NotAFile);
    }
    let too_large = FileRefusal::TooLarge { limit_bytes };
    if metadata.len() > limit_bytes {
        return Err(too_large);
    }

    // One byte more than allowed is asked for, so that a file that grew after
    // its size was read is noticed. A limit of the largest number there is
    // has no byte more, and no file reaches it.
    let mut bytes = Vec::new();
    file.take(limit_bytes.saturating_add(1))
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

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io;
    use std::path::{Path, PathBuf};

    use tempfile::TempDir;

    use super::{FileBytes, FileRefusal, PENDING_EXTENSION, read, write_whole};

    #[test]
    fn a_file_is_written_whole_and_nothing_is_left_beside_it() -> io::Result<()> {
        let directory = TempDir::new()?;
        let path = directory.path().join("made").join("kept.json");

        write_whole(&path, b"first")?;
        write_whole(&path, b"second")?;

        assert_eq!(fs::read(&path)?, b"second");
        assert!(!path.with_extension(PENDING_EXTENSION).exists());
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
        assert!(!path.with_extension(PENDING_EXTENSION).exists());
        Ok(())
    }

    #[test]
    fn what_cannot_be_written_beside_its_place_leaves_the_old_file() -> io::Result<()> {
        let directory = TempDir::new()?;
        let path = directory.path().join("kept.json");
        fs::write(&path, b"old")?;
        // A folder stands where the file would be written first.
        fs::create_dir(path.with_extension(PENDING_EXTENSION))?;

        assert!(write_whole(&path, b"new").is_err());

        assert_eq!(fs::read(&path)?, b"old");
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
}
