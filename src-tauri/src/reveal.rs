// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shows a file in the file manager of the system, with the tools every
//! system brings: no library is needed for it, and the path is handed over
//! as one argument, never through a shell.
//!
//! | System  | Command                 | What the user sees                  |
//! |---------|-------------------------|-------------------------------------|
//! | Windows | `explorer /select,"…"`  | the folder, the file selected       |
//! | macOS   | `open -R …`             | the folder, the file selected       |
//! | others  | `xdg-open <folder>`     | the folder; the file is not marked, |
//! |         |                         | which `xdg-open` cannot do          |

use std::io;
use std::path::Path;
use std::process::Command;

/// Opens the folder of a file in the file manager. The manager runs on its
/// own; this does not wait for it.
///
/// # Errors
///
/// The error of starting the command: the tool of the system is missing, or
/// the file has no folder.
pub fn reveal(file: &Path) -> io::Result<()> {
    let mut child = command_for(file)?.spawn()?;
    // Waited for on a thread of its own, so that the finished command leaves
    // nothing behind and the caller does not wait.
    std::thread::spawn(move || child.wait());
    Ok(())
}

#[cfg(target_os = "windows")]
fn command_for(file: &Path) -> io::Result<Command> {
    use std::os::windows::process::CommandExt;

    // The explorer reads `/select,` and the quoted path as one word of its
    // own making; a path on Windows holds no quotation mark. It does not
    // understand the prefix of a canonical path (`\\?\`), which the paths
    // of the list carry, so the path is written without it.
    let mut command = Command::new("explorer");
    command.raw_arg(select_argument(file));
    Ok(command)
}

/// The one argument the explorer selects a file with.
///
/// | File                            | Argument                       |
/// |---------------------------------|--------------------------------|
/// | `\\?\C:\Invoices 2026\x.pdf`     | `/select,"C:\Invoices 2026\x.pdf"` |
/// | `\\?\UNC\server\share\x.pdf`     | `/select,"\\server\share\x.pdf"` |
#[cfg_attr(
    not(target_os = "windows"),
    allow(dead_code, reason = "tested on every system")
)]
fn select_argument(file: &Path) -> String {
    format!("/select,\"{}\"", crate::recent::plain(file))
}

#[cfg(target_os = "macos")]
fn command_for(file: &Path) -> io::Result<Command> {
    let mut command = Command::new("open");
    command.arg("-R").arg(file);
    Ok(command)
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn command_for(file: &Path) -> io::Result<Command> {
    let folder = file
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "the file has no folder"))?;
    let mut command = Command::new("xdg-open");
    command.arg(folder);
    Ok(command)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    #[test]
    fn the_folder_of_the_file_is_opened() -> io::Result<()> {
        let command = command_for(Path::new("/srv/invoices/x.pdf"))?;
        assert_eq!(command.get_program(), "xdg-open");
        assert_eq!(command.get_args().collect::<Vec<_>>(), ["/srv/invoices"]);
        Ok(())
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    #[test]
    fn a_file_without_a_folder_is_refused() {
        assert!(command_for(Path::new("x.pdf")).is_err());
    }

    #[test]
    fn the_explorer_is_given_the_file_without_the_prefix() {
        assert_eq!(
            select_argument(Path::new(r"\\?\C:\Invoices 2026\x.pdf")),
            r#"/select,"C:\Invoices 2026\x.pdf""#
        );
        assert_eq!(
            select_argument(Path::new(r"\\?\UNC\server\share\x.pdf")),
            r#"/select,"\\server\share\x.pdf""#
        );
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn the_explorer_selects_the_file() -> io::Result<()> {
        let command = command_for(Path::new(r"\\?\C:\Invoices 2026\x.pdf"))?;
        assert_eq!(command.get_program(), "explorer");
        Ok(())
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_finder_selects_the_file() -> io::Result<()> {
        let command = command_for(Path::new("/Users/a/x.pdf"))?;
        assert_eq!(command.get_program(), "open");
        assert_eq!(
            command.get_args().collect::<Vec<_>>(),
            ["-R", "/Users/a/x.pdf"]
        );
        Ok(())
    }
}
