// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Watching the web view the user interface is drawn in, and keeping it on
//! the page of the program.
//!
//! The web view runs in a process of its own. If that process ends, the
//! window stays open and shows nothing: without a working graphics driver,
//! for instance, it ends before it has drawn anything. The application
//! cannot be used from then on. The reason is written to stderr at once, a
//! dialog of the operating system says so as well, and when the dialog is
//! closed the application ends. The dialog is needed because nobody may be
//! reading stderr: a program started from a menu would otherwise just vanish.
//!
//! The application waits for the dialog to be closed, however long that
//! takes. That is a decision: a window that is gone when its user comes back
//! is what the dialog is there to prevent. A start nobody watches, from a
//! script, therefore does not end by itself; the line on stderr is what tells
//! such a caller what happened.
//!
//! This holds wherever the process ends, also in the middle of a session. That
//! is a decision: nothing here can bring the user interface back, and a window
//! that silently shows nothing is the worse failure.
//!
//! The web view reports the loss of its process on Linux only. On the other
//! platforms nothing is watched.
//!
//! The web view shows the page of the program and goes nowhere else
//! ([`stay_on_own_page`]). The window does not take what is dragged onto it
//! from the web view (`dragDropEnabled` in `tauri.conf.json`), so that text
//! can be dragged within it; a web view may then open a file dropped on it in
//! place of the page it shows. The interface refuses such files, and this
//! holds where that fails or does not run yet.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Runtime, Url};

#[cfg(target_os = "linux")]
use crate::texts::{self, Text};

/// The name of what keeps the web view on the page of the program, among the
/// plugins of the application.
const STAY_PLUGIN: &str = "stay-on-own-page";

/// The scheme the page of the program is served by where the platform
/// serves it by a scheme of its own, as `tauri://localhost/`.
const OWN_SCHEME: &str = "tauri";

/// The host the page of the program is served at where the platform serves
/// it over HTTP, as `http://tauri.localhost/`.
const OWN_HOST: &str = "tauri.localhost";

/// The host the page is served at while the program is developed, by the
/// server `devUrl` in `tauri.conf.json` names.
const DEV_HOST: &str = "localhost";

/// The address of the empty page a web view may start from.
const EMPTY_PAGE: &str = "about:blank";

/// Whether `url` is of the page of the program, which the web view may go
/// to; `dev` says whether the program is being developed.
///
/// | Address                               | `dev` | Of the program |
/// | ------------------------------------- | ----- | -------------- |
/// | `tauri://localhost/`, any path        | any   | yes            |
/// | `http://tauri.localhost/`, or https   | any   | yes            |
/// | `http://localhost:1420/`              | yes   | yes            |
/// | `http://localhost:1420/`              | no    | no             |
/// | `about:blank`                         | any   | yes: empty     |
/// | `file:///home/user/invoice.pdf`       | any   | no             |
/// | `https://example.org/`                | any   | no             |
/// | `http://tauri.localhost.example.org/` | any   | no             |
/// | `data:text/html,...`                  | any   | no             |
#[must_use]
pub fn is_own_page(url: &Url, dev: bool) -> bool {
    url.scheme() == OWN_SCHEME
        || url.host_str() == Some(OWN_HOST)
        || (dev && url.host_str() == Some(DEV_HOST))
        || url.as_str() == EMPTY_PAGE
}

/// Keeps every web view of the application on the page of the program: it
/// goes to no other address ([`is_own_page`]), whatever asks it to, as a
/// file dropped on the window.
pub fn stay_on_own_page<R: Runtime>() -> TauriPlugin<R> {
    tauri::plugin::Builder::new(STAY_PLUGIN)
        .on_navigation(|_, url| is_own_page(url, tauri::is_dev()))
        .build()
}

/// What stderr says when the web view was lost.
#[cfg(target_os = "linux")]
const LOST_ON_STDERR: &str = "the web view that draws the window ended unexpectedly, \
    the user interface cannot be shown; a graphics driver that does not work is a common cause";

/// Status the event loop is asked to end with when the web view was lost. The
/// caller decides by [`Watch::web_view_lost`], not by this value.
#[cfg(target_os = "linux")]
const LOST_EXIT_CODE: i32 = 1;

/// Remembers whether the web view was lost.
#[derive(Debug, Clone, Default)]
pub(crate) struct Watch {
    lost: Arc<AtomicBool>,
}

impl Watch {
    /// Whether the process of the web view ended while the application ran.
    pub(crate) fn web_view_lost(&self) -> bool {
        self.lost.load(Ordering::SeqCst)
    }

    /// Notes the loss, writes the reason to stderr, says so in a dialog and
    /// ends the application when the dialog is closed.
    ///
    /// | The process of the web view                    | Result                 |
    /// |------------------------------------------------|------------------------|
    /// | crashed                                        | noted, dialog, the end |
    /// | was ended for using too much memory            | noted, dialog, the end |
    /// | was ended on request                           | noted, dialog, the end |
    /// | ended for a reason this program does not know  | noted, dialog, the end |
    /// | of another window is lost while the dialog is  | nothing more: one      |
    /// | open                                           | dialog, one end        |
    ///
    /// The application never ends the process itself, so every reason is a
    /// loss.
    ///
    /// The dialog belongs to the window whose web view was lost, which keeps
    /// it in front of that window. If the operating system cannot show the
    /// dialog, nothing reports that here, and the application stays open with
    /// its empty window until it is closed. That is a known limit.
    #[cfg(target_os = "linux")]
    fn note_loss(&self, app: &AppHandle, window: &tauri::WebviewWindow) {
        use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

        if self.lost.swap(true, Ordering::SeqCst) {
            return;
        }
        // At once, not when the dialog is closed: whoever reads stderr
        // learns the reason while the application still waits.
        eprintln!("{}: {LOST_ON_STDERR}", env!("CARGO_PKG_NAME"));
        let ending = app.clone();
        app.dialog()
            .message(texts::text(Text::WebViewLostText))
            .title(texts::text(Text::WebViewLostTitle))
            .kind(MessageDialogKind::Error)
            .parent(window)
            .show(move |_| ending.exit(LOST_EXIT_CODE));
    }

    /// Starts watching the web view of every window that exists.
    ///
    /// # Errors
    ///
    /// Returns the Tauri error if a web view cannot be reached. Called from
    /// the setup of the application, such an error does not reach the caller
    /// of [`crate::run`]: the framework turns a failed setup into a panic.
    #[cfg(target_os = "linux")]
    pub(crate) fn start(&self, app: &AppHandle) -> tauri::Result<()> {
        use tauri::Manager;
        use webkit2gtk::WebViewExt;

        for window in app.webview_windows().values() {
            let watch = self.clone();
            let app = app.clone();
            let owner = window.clone();
            window.with_webview(move |web_view| {
                web_view
                    .inner()
                    .connect_web_process_terminated(move |_, _| watch.note_loss(&app, &owner));
            })?;
        }
        Ok(())
    }

    /// Nothing is watched on this platform.
    ///
    /// # Errors
    ///
    /// Never fails; the signature is that of the platform that watches.
    #[cfg(not(target_os = "linux"))]
    pub(crate) fn start(&self, _: &AppHandle) -> tauri::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a test fails with where an address of its own cannot be read.
    type Failed = Box<dyn std::error::Error>;

    /// Whether the address `text` is of the page of the program.
    fn own(text: &str, dev: bool) -> Result<bool, Failed> {
        Ok(is_own_page(&Url::parse(text)?, dev))
    }

    // The table of `is_own_page`, row by row.
    #[test]
    fn the_page_of_the_program_is_its_own_by_scheme_or_host() -> Result<(), Failed> {
        for dev in [false, true] {
            assert!(own("tauri://localhost/", dev)?);
            assert!(own("tauri://localhost/draft?file=1", dev)?);
            assert!(own("http://tauri.localhost/", dev)?);
            assert!(own("https://tauri.localhost/draft", dev)?);
        }
        Ok(())
    }

    #[test]
    fn the_server_of_development_is_its_own_only_while_developing() -> Result<(), Failed> {
        assert!(own("http://localhost:1420/", true)?);
        assert!(!own("http://localhost:1420/", false)?);
        Ok(())
    }

    #[test]
    fn the_empty_page_is_allowed() -> Result<(), Failed> {
        assert!(own("about:blank", false)?);
        assert!(own("about:blank", true)?);
        Ok(())
    }

    #[test]
    fn a_file_another_site_and_data_are_not_its_own() -> Result<(), Failed> {
        for dev in [false, true] {
            assert!(!own("file:///home/user/invoice.pdf", dev)?);
            assert!(!own("https://example.org/", dev)?);
            assert!(!own("http://tauri.localhost.example.org/", dev)?);
            assert!(!own("data:text/html,<p>page</p>", dev)?);
        }
        Ok(())
    }
}
