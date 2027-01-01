// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The IPC boundary: every function the user interface may call.
//!
//! Commands only translate between the interface and the core. Each one must be
//! registered in [`crate::run`] to be reachable.
//!
//! The interface never names a file. The file dialog of the operating system
//! is opened here, and the path the user chose stays in the core. The same
//! holds for a file the program was started with: the interface asks for its
//! check, not for its name.

use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use doc2einvoice_model::DraftSource;
use doc2einvoice_validation::XmlLines;
use serde::Serialize;
use tauri::http::header::{CACHE_CONTROL, CONTENT_TYPE, HeaderValue};
use tauri::http::{Response, StatusCode};
use tauri::{
    AppHandle, CloseRequestApi, Emitter, Manager, Runtime, UriSchemeContext, UriSchemeResponder,
    WebviewWindow, Window,
};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_dialog::DialogExt;

use ts_rs::TS;

use crate::app_info::AppInfo;
use crate::checking;
use crate::checking::document::INVOICE_EXTENSION;
use crate::checking::lines::{self, ShownXml, XmlHits, XmlOutcome, XmlPlace, XmlPosition};
use crate::checking::outcome::{CheckOutcome, ProfileKind, Refusal, SyntaxKind};
use crate::checking::pages::CheckPage;
use crate::checking::service::ValidationService;
use crate::checking::session::CheckSession;
use crate::documents::{DocumentId, normalized};
use crate::drafting;
use crate::drafting::backup::{self, BackupEntry, Backups};
use crate::drafting::document::PDF_EXTENSION;
use crate::drafting::edit::{Change, NamedPlace};
use crate::drafting::export::{self, ExportOutcome};
use crate::drafting::lock::{self, AskedOpens, Holder, Locks, Took};
use crate::drafting::pages::{self, DrawError, DrawingTurns, Original};
use crate::drafting::saved;
use crate::drafting::session::DraftSession;
use crate::drafting::text::PageText;
use crate::drafting::view::{
    DraftOutcome, DraftRefusal, EditOutcome, EditRefusal, EntryScheme, GroupOccurrence, GroupPlace,
    HoldsInvoiceDraft, LockHolder, OpenElsewhereAnswer, PlaceAt, SaveFailure, SaveOutcome,
    TaxLawChoiceView, UntakenList,
};
use crate::file;
use crate::notices;
use crate::preview::{self, Previews};
use crate::recent::{RecentEntry, RecentFiles, RecentKind};
use crate::reveal;
use crate::settings::{Settings, SettingsStore, ZOOM_STEPS, ZOOM_WHOLE};
use crate::web_view;

/// The kind of file the dialog offers for a check, as it names it.
const INVOICE_FILE_KIND: &str = "XML";

/// The name of the kind of files an e-invoice is checked in: it is written
/// in XML, or embedded in a PDF.
const CHECKED_FILE_KIND: &str = "XML, PDF";

/// The kind of file the dialog offers to read an invoice from, as it names
/// it.
const PDF_FILE_KIND: &str = "PDF";

/// The kind of file a draft is saved to, as the dialogs name it.
const DRAFT_FILE_KIND: &str = "doc2einvoice";

/// What became of a file dialog.
enum Chosen {
    /// The user closed the dialog without choosing a file.
    Nothing,
    /// The dialog returned something that is no path in the file system, and
    /// so cannot be read as a file.
    NoPath,
    /// The file the user chose.
    File(PathBuf),
}

/// Lets the user choose a file of one kind.
///
/// The dialog is given the window that asked as its parent. Windows and macOS
/// then keep it in front of that window, which takes no input until the dialog
/// is closed. The dialogs of GTK on Linux take no parent: there the window
/// stays usable, and a second request opens a second dialog. Nothing here
/// relies on the window being blocked.
fn choose<R: Runtime>(
    app: &AppHandle<R>,
    window: &WebviewWindow<R>,
    kinds: &[(&str, &[&str])],
) -> Chosen {
    let dialog = kinds.iter().fold(
        app.dialog().file().set_parent(window),
        |dialog, (kind, extensions)| dialog.add_filter(*kind, extensions),
    );
    let Some(chosen) = dialog.blocking_pick_file() else {
        return Chosen::Nothing;
    };
    chosen.into_path().map_or(Chosen::NoPath, Chosen::File)
}

/// Lets the user choose where a draft is saved, suggesting a name, and gives
/// the path with the extension of a draft file.
///
/// | Name chosen            | Saved to             | Asked again                |
/// | ---------------------- | -------------------- | -------------------------- |
/// | `a.d2e`                | `a.d2e`              | no: the dialog asked       |
/// |                        |                      | before writing over it     |
/// | `a`, `a.v2`            | `a.d2e`, `a.v2.d2e`  | no, where no file is there |
/// | `a`, with a file       | nothing yet          | yes, with `a.d2e`, so that |
/// | `a.d2e` there already  |                      | the dialog asks before     |
/// |                        |                      | writing over it            |
fn choose_draft_file<R: Runtime>(
    app: &AppHandle<R>,
    window: &WebviewWindow<R>,
    suggested: &str,
) -> Chosen {
    let mut suggested = suggested.to_owned();
    loop {
        let kind = (DRAFT_FILE_KIND, saved::EXTENSION);
        let path = match choose_place(app, window, kind, &suggested) {
            Chosen::File(path) => path,
            nothing => return nothing,
        };
        let completed = with_extension(path.clone(), saved::EXTENSION);
        if completed == path || !completed.exists() {
            return Chosen::File(completed);
        }
        suggested = completed
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    }
}

/// Lets the user choose a place for a file of a kind, named for the dialog and
/// by its extension, suggesting a name. The dialog asks before a file there is
/// written over.
fn choose_place<R: Runtime>(
    app: &AppHandle<R>,
    window: &WebviewWindow<R>,
    (kind, extension): (&str, &str),
    suggested: &str,
) -> Chosen {
    let chosen = app
        .dialog()
        .file()
        .set_parent(window)
        .add_filter(kind, &[extension])
        .set_file_name(suggested)
        .blocking_save_file();
    chosen.map_or(Chosen::Nothing, |chosen| {
        chosen.into_path().map_or(Chosen::NoPath, Chosen::File)
    })
}

/// The path with an extension: as it is where it has it, in any case, else
/// with it added after whatever the name ends in.
fn with_extension(path: PathBuf, wanted: &str) -> PathBuf {
    if path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case(wanted))
    {
        return path;
    }
    let mut name = path.clone().into_os_string();
    name.push(".");
    name.push(wanted);
    PathBuf::from(name)
}

/// The file the program was started with, until the interface has asked for
/// it. It is handed out once: a window that loads again does not check the
/// file a second time on its own.
#[derive(Debug, Default)]
pub struct StartFile(Mutex<Option<PathBuf>>);

impl StartFile {
    /// Keeps the file the command line named, if it named one.
    #[must_use]
    pub fn new(file: Option<PathBuf>) -> Self {
        Self(Mutex::new(file))
    }

    /// The file, the first time this is asked; nothing ever after.
    ///
    /// | State                                       | Result      |
    /// |---------------------------------------------|-------------|
    /// | started with a file, asked for the first time | the file  |
    /// | asked again                                 | nothing     |
    /// | started without a file                      | nothing     |
    /// | a thread panicked while it held the file    | nothing: no |
    /// |                                             | file is     |
    /// |                                             | checked     |
    /// |                                             | unasked     |
    fn take(&self) -> Option<PathBuf> {
        self.0.lock().ok()?.take()
    }
}

/// Returns the program identity for the legal notice.
#[tauri::command]
#[must_use]
pub fn app_info() -> AppInfo {
    AppInfo::current()
}

/// Returns the list of the libraries this build contains as JSON, in the form
/// its generator defines, or nothing if the build carries no list.
#[tauri::command]
#[must_use]
pub fn library_notices() -> Option<&'static str> {
    notices::embedded()
}

/// What the window is told when it is to be closed while a draft is held:
/// it asks whether to save the draft first, and closes by
/// [`close_window_anyway`] if it is to.
pub const CLOSE_ASKED_EVENT: &str = "close-asked";

/// How long after the window was told to ask, without saying it heard, a
/// second request to close closes it without asking: a window that does not
/// answer, as one whose interface hangs, can still be closed. Long enough for
/// a second click on the ×, short enough that a later one asks again.
const UNHEARD_CLOSE_WITHIN: Duration = Duration::from_secs(5);

/// What decides whether the window may close without asking.
#[derive(Debug, Default)]
pub struct CloseGuard {
    /// Set once the user answered the question, or the draft had nothing to
    /// lose.
    allowed: AtomicBool,
    /// When the window was told to ask and has not said yet that it heard;
    /// none once it did.
    unheard_since: Mutex<Option<Instant>>,
}

/// Whether the window, or the program, is to stay open while it asks about
/// the draft it holds. The window is told to ask.
///
/// Whether the draft has changes is the window's to say: what is typed in a
/// field and not sent yet is known only there.
#[must_use]
pub fn keeps_open<R: Runtime>(app: &AppHandle<R>) -> bool {
    let held = app.state::<DraftSession>().holds();
    let guard = app.state::<CloseGuard>();
    let allowed = guard.allowed.load(Ordering::SeqCst);
    let now = Instant::now();
    let Ok(mut unheard) = guard.unheard_since.lock() else {
        return false;
    };
    let asks = asks_first(held, allowed, *unheard, now);
    if asks {
        *unheard = Some(now);
        let _told = app.emit(CLOSE_ASKED_EVENT, ());
    }
    asks
}

/// Whether closing waits for the question about the draft.
///
/// | Draft held | Answered | Told to ask before, unheard | Closing          |
/// | ---------- | -------- | --------------------------- | ---------------- |
/// | no         | any      | any                         | at once          |
/// | yes        | yes      | any                         | at once          |
/// | yes        | no       | no, or heard                | waits; the       |
/// |            |          |                             | window asks      |
/// | yes        | no       | up to 5 s ago               | at once: the     |
/// |            |          |                             | window does not  |
/// |            |          |                             | answer           |
/// | yes        | no       | longer ago                  | waits; asked     |
/// |            |          |                             | again            |
///
/// The frame, Ctrl+Q, the system ending the session and Command and Q on
/// macOS all ask the same way.
fn asks_first(held: bool, allowed: bool, unheard_since: Option<Instant>, now: Instant) -> bool {
    if !held || allowed {
        return false;
    }
    unheard_since.is_none_or(|told| now.duration_since(told) > UNHEARD_CLOSE_WITHIN)
}

/// Keeps the window open where it is to ask first ([`keeps_open`]). A
/// window that closes ends the program ([`end_program`]): the backups as
/// [`at_end`] says, removed where what it held was saved or the user said
/// not to, kept as the only copy where the user interface was lost or
/// nobody answered.
pub fn on_close_requested<R: Runtime>(window: &Window<R>, api: &CloseRequestApi) {
    if keeps_open(window.app_handle()) {
        api.prevent_close();
    } else {
        end_program(window.app_handle());
    }
}

/// Ends what the program leaves behind as it ends, by the window closed or
/// otherwise: the locks beside the draft files held are let go and the
/// backups end (`end_backups`) at the same time (`at_once`), so that each
/// has the whole wait of the end ([`EndBy`]) and neither goes without where
/// the other took it, as far as a thread can be started. Asked again, as by
/// the end of the run after the window closed, neither waits again.
pub fn end_program<R: Runtime>(app: &AppHandle<R>) {
    let until = app.state::<EndBy>().until();
    let locks = app.state::<lock::Locks>();
    let locks = locks.inner();
    at_once(|| locks.let_go_all(until), || end_backups(app));
}

/// Does `apart` on a thread of its own while `here` is done on this one, and
/// returns once both are done: as far as a thread can be started, each has
/// the whole time it is given, and neither goes without where the other
/// takes it all.
///
/// | Meanwhile                    | Done                                    |
/// | ---------------------------- | --------------------------------------- |
/// | both quick                   | both                                    |
/// | `here` takes its whole time  | `apart` all the same, meanwhile         |
/// | `apart` takes its whole time | `here` all the same, meanwhile          |
/// | no thread can be started     | `here`, then `apart`, on this thread:   |
/// |                              | `apart` has only what `here` left of    |
/// |                              | its time                                |
/// | either fails in the program  | the other all the same                  |
fn at_once(apart: impl FnOnce() + Send, here: impl FnOnce()) {
    at_once_by(true, apart, here);
}

/// [`at_once`], starting a thread only where `starts`, so that a test can
/// stand for a system that starts none.
fn at_once_by(starts: bool, apart: impl FnOnce() + Send, here: impl FnOnce()) {
    let waiting = Mutex::new(Some(apart));
    let take = || {
        waiting
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    };
    std::thread::scope(|scope| {
        let started = starts
            .then(|| {
                std::thread::Builder::new()
                    .spawn_scoped(scope, || {
                        if let Some(apart) = take() {
                            despite_failure(apart);
                        }
                    })
                    .ok()
            })
            .flatten();
        despite_failure(here);
        match started {
            Some(started) => {
                let _done = started.join();
            }
            None => {
                if let Some(apart) = take() {
                    despite_failure(apart);
                }
            }
        }
    });
}

/// Does `side`, and goes on where it fails in the program.
fn despite_failure(side: impl FnOnce()) {
    let _done = catch_unwind(AssertUnwindSafe(side));
}

/// How things stand as the program ends, as far as its backups go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Ending {
    /// The user interface was lost.
    lost: bool,
    /// The end of the backups began already, by the window closed.
    began: bool,
    /// The drafts held, and whether the user answered the question about
    /// them.
    drafts: Drafts,
}

/// The drafts held as the program ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Drafts {
    /// None.
    None,
    /// Some, and the user answered: they were saved or thrown away.
    Answered,
    /// Some, and the user did not answer, as where the window hangs.
    Unanswered,
}

/// What becomes of the backups as the program ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AtEnd {
    /// They end ([`Backups::end`]): none written from then, those of the
    /// drafts held removed, and every removal waited for a while.
    End,
    /// None written from then; those of the drafts held stay, to be offered
    /// at the next start; those of tabs closed before are removed, waited
    /// for a while ([`Backups::end`], keeping them).
    Keep,
    /// Nothing more: the end began already, by the window closed.
    Done,
}

/// What becomes of the backups as the program ends, by the window closed or
/// otherwise, as by Command and Q on macOS: the same either way.
///
/// | User interface | Begun         | Drafts held      | Backups               |
/// | -------------- | ------------- | ---------------- | --------------------- |
/// | any            | yes           | any              | done: as the first    |
/// |                |               |                  | end left them, not    |
/// |                |               |                  | waited for twice      |
/// | lost           | no            | any              | kept: the only copy;  |
/// |                |               |                  | those of tabs closed  |
/// |                |               |                  | removed               |
/// | there          | no            | some, unanswered | kept: the only copy,  |
/// |                |               |                  | as where the window   |
/// |                |               |                  | hangs; those of tabs  |
/// |                |               |                  | closed removed        |
/// | there          | no            | some, answered   | end: saved or thrown  |
/// |                |               |                  | away                  |
/// | there          | no            | none             | end: what tabs closed |
/// |                |               |                  | left is removed       |
///
/// That the user interface was lost is noticed on Linux only; elsewhere a
/// window that does not answer keeps the backups as unanswered.
fn at_end(standing: Ending) -> AtEnd {
    if standing.began {
        AtEnd::Done
    } else if standing.lost || standing.drafts == Drafts::Unanswered {
        AtEnd::Keep
    } else {
        AtEnd::End
    }
}

/// When the program ends at the latest, once its end began: the backups
/// and the locks, let go at the same time ([`end_program`]), are waited for
/// until then, in all, not each for a while of its own after the other. The
/// whole wait is [`lock::LET_GO_WAIT`] long.
#[derive(Debug, Default)]
pub struct EndBy(OnceLock<Instant>);

impl EndBy {
    /// The moment the end is waited for until, set the first time asked.
    pub fn until(&self) -> Instant {
        *self.0.get_or_init(|| Instant::now() + lock::LET_GO_WAIT)
    }
}

/// Ends the backups as the program ends, as [`at_end`] says: either way none
/// is written from then; the window waits for a backup being written and for
/// the removals handed on, as of a tab closed right before, no longer than
/// [`EndBy`] says, so that a data folder that hangs does not keep it open. A
/// backup not removed in time is offered again at the next start.
fn end_backups<R: Runtime>(app: &AppHandle<R>) {
    let backups = app.state::<Backups>();
    let session = app.state::<DraftSession>();
    let drafts = if !session.holds() {
        Drafts::None
    } else if app.state::<CloseGuard>().allowed.load(Ordering::SeqCst) {
        Drafts::Answered
    } else {
        Drafts::Unanswered
    };
    let standing = Ending {
        lost: app.state::<web_view::Watch>().web_view_lost(),
        began: backups.end_began(),
        drafts,
    };
    let until = app.state::<EndBy>().until();
    let _ended = match at_end(standing) {
        AtEnd::End => backups.end(&session, false, until),
        AtEnd::Keep => backups.end(&session, true, until),
        AtEnd::Done => true,
    };
}

/// Looks at each draft held and backs it up, or removes its backup, as it is
/// due ([`Backups::tick`]). Called every
/// [`backup::TICK`](crate::drafting::backup::TICK) while the program runs.
pub fn back_up<R: Runtime>(app: &AppHandle<R>) {
    app.state::<Backups>()
        .tick(&app.state::<DraftSession>(), backups_chosen(app));
}

/// What the settings choose for the backups.
fn backups_chosen<R: Runtime>(app: &AppHandle<R>) -> backup::Chosen {
    let settings = app.state::<SettingsStore>().settings();
    backup::Chosen {
        switched_on: settings.auto_backup,
        with_history: settings.history_in_file.in_backups(),
    }
}

/// The backups left by programs that ended without removing them, the
/// newest first, to be offered for recovery.
#[tauri::command]
#[must_use]
#[expect(
    clippy::needless_pass_by_value,
    reason = "the framework hands a command its arguments only by value"
)]
pub fn backups_left(app: AppHandle) -> Vec<BackupEntry> {
    app.state::<Backups>().left()
}

/// Takes up the draft a backup left behind holds ([`Backups::recover`]).
#[tauri::command]
pub async fn recover_backup(app: AppHandle, id: String) -> DraftOutcome {
    off_the_event_loop(
        move || {
            let chosen = backups_chosen(&app);
            let now = lock::now_secs();
            let locks = app.state::<Locks>();
            let taken = RefCell::new(Vec::new());
            // The lock of the draft file it was saved to is taken in one step,
            // as where a draft file is opened, and held until it is taken up.
            let outcome =
                app.state::<Backups>()
                    .recover(&app.state::<DraftSession>(), &id, chosen, |path| {
                        let path = normalized(path);
                        let held = matches!(locks.take(&path, now), Took::Held(_));
                        taken.borrow_mut().push(path);
                        held
                    });
            for path in taken.into_inner() {
                locks.settle(&path);
            }
            outcome
        },
        DRAFT_LOST,
    )
    .await
}

/// Removes a backup left behind without taking it up.
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "the framework hands a command its arguments only by value"
)]
pub fn discard_backup(app: AppHandle, id: String) {
    app.state::<Backups>().discard(&id);
}

/// The text of a page of the draft or check named, counted from 0, to lay over
/// the drawn page so that it can be selected; asked for the pages in view
/// only. None for one not held, or a page it does not have; a page without
/// text has no lines.
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "the framework hands a command its arguments only by value"
)]
#[must_use]
pub fn page_text(app: AppHandle, document: u64, page: usize) -> Option<PageText> {
    let id = DocumentId::from_number(document);
    // A document is one or the other: both take their numbers from one count.
    // The pages of a check are read before the window asks for their text.
    app.state::<DraftSession>()
        .change(id, |held| held.text.get(page).cloned())
        .or_else(|| {
            app.state::<CheckSession>()
                .with_pages(id, |pages| pages.text.get(page).cloned())
        })
        .flatten()
}

/// Lets go of the draft named: its tab was closed. Nothing of it is kept,
/// its backup neither. A draft not held is left as it is.
///
/// | Done right after the tab was closed          | Comes of it           |
/// | -------------------------------------------- | --------------------- |
/// | its file opened again                        | read anew: the draft  |
/// |                                              | was let go before     |
/// | the program ends, its window closed or not,  | its backup is gone,   |
/// | as by Command and Q on macOS                 | the work thrown away  |
/// |                                              | not offered again,    |
/// |                                              | whatever `at_end`     |
/// |                                              | says of the others;   |
/// |                                              | where the data folder |
/// |                                              | hangs, it is left and |
/// |                                              | offered, as `Backups` |
/// |                                              | says                  |
/// | a backup is being written just then, or the  | the window goes on:   |
/// | data folder or the share of the draft file   | the backup is stopped |
/// | hangs                                        | at once, its files    |
/// |                                              | and the lock are      |
/// |                                              | removed apart         |
///
/// Neither waits on the main thread: the backup is only marked stopped and
/// the draft let go there; removing files is done apart. Which of the
/// requests of the window comes first is left open by the web view, so the
/// window has the next reading of a file wait for the closing.
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "the framework hands a command its arguments only by value"
)]
pub fn close_draft(app: AppHandle, draft: u64) {
    let id = DocumentId::from_number(draft);
    app.state::<Backups>().stop_soon(id);
    app.state::<DraftSession>().let_go(id);
    app.state::<Locks>().wake();
}

/// Closes the window that asks, the same way the close button of its frame
/// does: a question before closing is asked on that one way
/// (`WindowEvent::CloseRequested`) for both. Command and Q on macOS ends the
/// program (`RunEvent::ExitRequested`) without closing the window first,
/// and is asked about there.
///
/// # Errors
///
/// The text of the framework, if the window cannot be closed.
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "the framework hands a command its window only by value"
)]
pub fn close_window(window: WebviewWindow) -> Result<(), String> {
    window.close().map_err(|error| error.to_string())
}

/// The window heard that it is to ask about the draft: a second request to
/// close asks again rather than closing at once.
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "the framework hands a command its window only by value"
)]
pub fn close_asked_heard(window: WebviewWindow) {
    if let Ok(mut unheard) = window
        .app_handle()
        .state::<CloseGuard>()
        .unheard_since
        .lock()
    {
        *unheard = None;
    }
}

/// Closes the window without asking again: the user answered the question
/// about the draft, or it had nothing to lose.
///
/// # Errors
///
/// The text of the framework, if the window cannot be closed.
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "the framework hands a command its window only by value"
)]
pub fn close_window_anyway(window: WebviewWindow) -> Result<(), String> {
    // The backups are stopped where the window really closes
    // (`on_close_requested`): one that stays open goes on being backed up.
    window
        .app_handle()
        .state::<CloseGuard>()
        .allowed
        .store(true, Ordering::SeqCst);
    window.close().map_err(|error| error.to_string())
}

/// Names the window in its frame, the taskbar and the switcher of windows:
/// the open document, with a mark while it is not saved, as the interface
/// writes it.
///
/// # Errors
///
/// The text of the framework, if the title cannot be set.
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "the framework hands a command its window and its text only by value"
)]
pub fn set_window_title(window: WebviewWindow, title: String) -> Result<(), String> {
    window.set_title(&title).map_err(|error| error.to_string())
}

/// Lets the user choose an invoice and checks it as the profile it suggests.
#[tauri::command]
pub async fn check_invoice(app: AppHandle, window: WebviewWindow) -> CheckOutcome {
    off_the_event_loop(
        move || match choose(
            &app,
            &window,
            &[(CHECKED_FILE_KIND, &[INVOICE_EXTENSION, PDF_EXTENSION])],
        ) {
            Chosen::Nothing => CheckOutcome::Cancelled,
            Chosen::NoPath => CheckOutcome::Refused {
                refusal: Refusal::Unreadable,
            },
            Chosen::File(path) => open_check(&app, &path),
        },
        CHECK_LOST,
    )
    .await
}

/// Lets the user choose a PDF, reads the invoice on its pages and holds it
/// as a draft beside the others.
///
/// Reading and searching the pages run off the event loop: a large file, or
/// one made to take long, does not hold up the window.
#[tauri::command]
pub async fn draft_invoice(app: AppHandle, window: WebviewWindow) -> DraftOutcome {
    off_the_event_loop(
        move || {
            let kinds: &[(&str, &[&str])] = &[
                (PDF_FILE_KIND, &[PDF_EXTENSION]),
                (DRAFT_FILE_KIND, &[saved::EXTENSION]),
            ];
            let path = match choose(&app, &window, kinds) {
                Chosen::Nothing => return DraftOutcome::Cancelled,
                Chosen::NoPath => None,
                Chosen::File(path) => Some(path),
            };
            open_draft(&app, path.as_deref(), Opening::Asking)
        },
        DRAFT_LOST,
    )
    .await
}

/// Saves the draft named: to the draft file it was saved to or opened from,
/// or, where it has none or `choose` asks for another, to a file the user
/// chooses. A file saved to is noted as opened.
///
/// | The draft file it has                    | `overwrite` | Outcome                      |
/// |------------------------------------------|-------------|------------------------------|
/// | as it was opened or saved last           | any         | saved there                  |
/// | changed elsewhere since (`file::changed_since`) | no   | changed elsewhere; nothing written |
/// | changed elsewhere since                  | yes         | saved there, over it         |
/// | gone since                               | any         | saved there: it is put back  |
/// | none, or `choose`                        | any         | saved to the file chosen; the dialog asks before it replaces one |
/// | `choose`, its own draft file chosen, changed elsewhere since | no | changed elsewhere; nothing written: the dialog only asks whether to replace it |
/// | `choose`, its own draft file chosen, changed elsewhere since | yes | saved there, over it |
/// | its own, its history not taken up on opening | no      | loses that history; nothing written |
/// | the same                                 | yes         | saved there, over it         |
/// | one the draft was opened read-only from  | any         | saved to the file chosen, offered as `copy_name` |
/// | chosen: one another window holds, not the draft's own (opened all the same) | any | failed: held elsewhere; nothing written |
///
/// Whether the history of the draft goes into the file is answered by
/// `with_history`, else by the settings; where neither says, it is asked
/// before a file is chosen (`HistoryInFile::saves`).
#[tauri::command]
pub async fn save_draft(
    app: AppHandle,
    window: WebviewWindow,
    draft: u64,
    choose: bool,
    overwrite: bool,
    with_history: Option<bool>,
    copy_name: Option<String>,
) -> SaveOutcome {
    off_the_event_loop(
        move || {
            let session = app.state::<DraftSession>();
            let id = DocumentId::from_number(draft);
            let Some(held) = session.held(id) else {
                return SaveOutcome::Closed;
            };
            let set = app.state::<SettingsStore>().settings().history_in_file;
            let has_history = !held.history.steps().is_empty();
            let Some(with_history) = set.saves(with_history, has_history) else {
                return SaveOutcome::AsksHistory;
            };
            let (known, stamp) = (held.saved_as, held.saved_stamp);
            let (file_name, read_only) = (held.file_name, held.read_only);
            let unread = held.history_unread.is_some();
            let path = match known.clone() {
                Some(path) if !choose && !read_only => path,
                _ => {
                    // The name of a copy may hold a dot of its own: the
                    // extension is put after it, not in place of what
                    // follows that dot.
                    let suggested = copy_name.filter(|_| read_only).map_or_else(
                        || {
                            Path::new(&file_name)
                                .with_extension(saved::EXTENSION)
                                .to_string_lossy()
                                .into_owned()
                        },
                        |name| format!("{name}.{}", saved::EXTENSION),
                    );
                    match choose_draft_file(&app, &window, &suggested) {
                        Chosen::Nothing => return SaveOutcome::Cancelled,
                        Chosen::NoPath => {
                            return SaveOutcome::Failed {
                                reason: SaveFailure::Unwritable,
                            };
                        }
                        Chosen::File(path) => path,
                    }
                }
            };
            // Another window's work is never saved over by choice: only a
            // draft opened all the same keeps saving to its own draft file.
            let own = !read_only && known.as_deref().map(normalized) == Some(normalized(&path));
            if let Some(asks) = asks_before_writing(&path, own, stamp.as_ref(), unread, overwrite) {
                return asks;
            }
            if held_for_saving(&app.state::<Locks>(), &path, own, lock::now_secs()) {
                return SaveOutcome::Failed {
                    reason: SaveFailure::HeldElsewhere,
                };
            }
            let outcome = drafting::save_draft(&session, id, &path, with_history);
            if matches!(outcome, SaveOutcome::Saved { .. }) {
                note_opened(&app, RecentKind::Draft, &path);
                app.state::<Backups>().draft_saved(id);
            }
            // Saved, the lock taken is kept; not saved, it goes at once.
            app.state::<Locks>().settle(&normalized(&path));
            outcome
        },
        SAVE_LOST,
    )
    .await
}

/// The file an e-invoice was exported to last, to be shown in its folder. The
/// path stays in the core.
#[derive(Debug, Default)]
pub struct LastExport(Mutex<Option<PathBuf>>);

impl LastExport {
    fn note(&self, path: PathBuf) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(path);
    }

    fn path(&self) -> Option<PathBuf> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// Exports the e-invoice the draft named becomes, in the syntax given, to a
/// new file the user chooses (`drafting::export`), if the draft is still at
/// the revision given, the one the user compared. It is written and checked
/// first: a file is asked for only once there is something to put there.
#[tauri::command]
pub async fn export_invoice(
    app: AppHandle,
    window: WebviewWindow,
    draft: u64,
    revision: u64,
    syntax: SyntaxKind,
) -> ExportOutcome {
    off_the_event_loop(
        move || {
            let session = app.state::<DraftSession>();
            let Some(held) = session.held(DocumentId::from_number(draft)) else {
                return ExportOutcome::Closed;
            };
            let suggested = Path::new(&held.file_name)
                .with_extension(INVOICE_EXTENSION)
                .to_string_lossy()
                .into_owned();
            let service = app.state::<ValidationService>();
            let bytes = match export::checked(&service, &held, revision, syntax, &suggested) {
                Ok(bytes) => bytes,
                Err(outcome) => return outcome,
            };
            let kind = (INVOICE_FILE_KIND, INVOICE_EXTENSION);
            let path = match choose_place(&app, &window, kind, &suggested) {
                Chosen::Nothing => return ExportOutcome::Cancelled,
                Chosen::NoPath => return ExportOutcome::Unwritable,
                Chosen::File(path) => with_extension(path, INVOICE_EXTENSION),
            };
            let outcome = export::put(&path, &bytes);
            if matches!(outcome, ExportOutcome::Exported { .. }) {
                app.state::<LastExport>().note(path);
            }
            outcome
        },
        ExportOutcome::Internal,
    )
    .await
}

/// Shows the file exported last in the file manager of the system.
///
/// # Errors
///
/// Why it could not be shown, as for an entry of the files opened last
/// ([`reveal_recent`]).
#[tauri::command]
pub async fn reveal_export(app: AppHandle) -> Result<(), String> {
    off_the_event_loop(
        move || match app.state::<LastExport>().path() {
            Some(path) if path.is_file() => {
                reveal::reveal(&path).map_err(|error| error.to_string())
            }
            _ => Err(GONE.to_owned()),
        },
        Err(GONE.to_owned()),
    )
    .await
}

/// Whether another window holds the draft file at `path` chosen to save to,
/// its lock taken for this window in one step where none does: of two
/// windows saving to one file at the same moment, only one does. The
/// draft's own draft file (`own`) is saved to as it is held, a draft opened
/// all the same included, and not taken again.
///
/// | The file chosen                         | Held elsewhere | Its lock         |
/// | --------------------------------------- | -------------- | ---------------- |
/// | the draft's own                         | no             | left as it is    |
/// | another, nobody holds it                | no             | taken: this one  |
/// | another, another window holds it        | yes            | left: theirs     |
fn held_for_saving(locks: &Locks, path: &Path, own: bool, now: u64) -> bool {
    !own && matches!(locks.take(&normalized(path), now), Took::Held(_))
}

/// What is asked before saving to `path` writes over the draft's own draft
/// file, by Save and by Save as alike: the dialog of Save as asks only
/// whether to replace a file, not that another program or window changed it
/// since `stamp`, nor that it keeps a history that was not taken up
/// (`unread`). Only the draft's own file is looked at, as only its state is
/// known; `overwrite` is the answer to either question.
///
/// | The file saved to                          | `overwrite` | Asked first    |
/// | ------------------------------------------- | ----------- | -------------- |
/// | its own, as it was opened or saved last     | any         | nothing        |
/// | the same, its history not taken up          | no          | loses history  |
/// | its own, changed elsewhere since            | no          | changed        |
/// | the same, its history not taken up          | no          | changed: one   |
/// |                                             |             | question is    |
/// |                                             |             | enough         |
/// | any of these                                | yes         | nothing        |
/// | its own, gone since                         | any         | nothing        |
/// | another file, or a draft opened read-only   | any         | nothing        |
fn asks_before_writing(
    path: &Path,
    own: bool,
    stamp: Option<&file::FileStamp>,
    unread: bool,
    overwrite: bool,
) -> Option<SaveOutcome> {
    if !own || overwrite {
        None
    } else if file::changed_since(path, stamp) {
        Some(SaveOutcome::ChangedElsewhere)
    } else {
        (unread && path.exists()).then_some(SaveOutcome::LosesHistory)
    }
}

/// Sets the value of the user at a place of the draft named: the business
/// term `term` at the occurrences `within`. It takes the place of what stood
/// there.
#[tauri::command]
pub async fn set_draft_value(
    app: AppHandle,
    draft: u64,
    term: u16,
    within: Vec<GroupOccurrence>,
    text: String,
    scheme: Option<EntryScheme>,
) -> EditOutcome {
    let change = Change::Set {
        text,
        scheme: scheme.map(Into::into),
    };
    change_draft(app, draft, term, within, change).await
}

/// Removes what stands at a place of the draft named: the value does not
/// belong into the invoice.
#[tauri::command]
pub async fn remove_draft_value(
    app: AppHandle,
    draft: u64,
    term: u16,
    within: Vec<GroupOccurrence>,
) -> EditOutcome {
    change_draft(app, draft, term, within, Change::Remove).await
}

/// Brings back what was read at a place of the draft named.
#[tauri::command]
pub async fn restore_draft_value(
    app: AppHandle,
    draft: u64,
    term: u16,
    within: Vec<GroupOccurrence>,
) -> EditOutcome {
    change_draft(app, draft, term, within, Change::Restore).await
}

/// Adds places to the draft named, empty, for the user to fill: one field,
/// or those a group begins with, as one change.
#[tauri::command]
pub async fn add_draft_places(app: AppHandle, draft: u64, places: Vec<PlaceAt>) -> EditOutcome {
    let places: Vec<NamedPlace> = places.into_iter().map(Into::into).collect();
    off_the_event_loop(
        move || {
            drafting::add_places(
                &app.state::<DraftSession>(),
                DocumentId::from_number(draft),
                &places,
            )
        },
        EDIT_LOST,
    )
    .await
}

/// Takes the last action on the history of the draft named back.
#[tauri::command]
pub async fn history_back(app: AppHandle, draft: u64) -> EditOutcome {
    off_the_event_loop(
        move || drafting::back_change(&app.state::<DraftSession>(), DocumentId::from_number(draft)),
        EDIT_LOST,
    )
    .await
}

/// Does the last action on the history of the draft named again that was
/// taken back.
#[tauri::command]
pub async fn history_on(app: AppHandle, draft: u64) -> EditOutcome {
    off_the_event_loop(
        move || drafting::on_change(&app.state::<DraftSession>(), DocumentId::from_number(draft)),
        EDIT_LOST,
    )
    .await
}

/// Suppresses the steps named of the history of the draft named, or takes
/// the suppression back.
#[tauri::command]
pub async fn history_suppress(
    app: AppHandle,
    draft: u64,
    steps: Vec<u64>,
    suppressed: bool,
) -> EditOutcome {
    off_the_event_loop(
        move || {
            drafting::suppress_history(
                &app.state::<DraftSession>(),
                DocumentId::from_number(draft),
                &steps,
                suppressed,
            )
        },
        EDIT_LOST,
    )
    .await
}

/// Takes one step of the history of the draft named back alone, with those
/// that rest on it, or makes one taken back so again, without any other.
#[tauri::command]
pub async fn history_take_alone(app: AppHandle, draft: u64, step: u64, back: bool) -> EditOutcome {
    off_the_event_loop(
        move || {
            drafting::take_alone_in_history(
                &app.state::<DraftSession>(),
                DocumentId::from_number(draft),
                step,
                back,
            )
        },
        EDIT_LOST,
    )
    .await
}

/// Applies a step of the history of the draft named: no longer suppressed, and
/// before the marker.
#[tauri::command]
pub async fn history_apply(app: AppHandle, draft: u64, step: u64) -> EditOutcome {
    off_the_event_loop(
        move || {
            drafting::apply_in_history(
                &app.state::<DraftSession>(),
                DocumentId::from_number(draft),
                step,
            )
        },
        EDIT_LOST,
    )
    .await
}

/// Deletes the steps named of the history of the draft named.
#[tauri::command]
pub async fn history_delete(app: AppHandle, draft: u64, steps: Vec<u64>) -> EditOutcome {
    off_the_event_loop(
        move || {
            drafting::delete_history(
                &app.state::<DraftSession>(),
                DocumentId::from_number(draft),
                &steps,
            )
        },
        EDIT_LOST,
    )
    .await
}

/// Deletes every step of the history of the draft named and leaves its values
/// as they are.
#[tauri::command]
pub async fn history_clear(app: AppHandle, draft: u64) -> EditOutcome {
    off_the_event_loop(
        move || {
            drafting::clear_history(&app.state::<DraftSession>(), DocumentId::from_number(draft))
        },
        EDIT_LOST,
    )
    .await
}

/// Puts a step of the history of the draft named at another place.
#[tauri::command]
pub async fn history_reorder(
    app: AppHandle,
    draft: u64,
    step: u64,
    slot: usize,
    before: bool,
    into: Option<u64>,
) -> EditOutcome {
    off_the_event_loop(
        move || {
            drafting::reorder_history(
                &app.state::<DraftSession>(),
                DocumentId::from_number(draft),
                step,
                slot,
                before,
                into,
            )
        },
        EDIT_LOST,
    )
    .await
}

/// Names a step of the history of the draft named, or takes its name away.
#[tauri::command]
pub async fn history_rename(app: AppHandle, draft: u64, step: u64, name: String) -> EditOutcome {
    off_the_event_loop(
        move || {
            drafting::rename_in_history(
                &app.state::<DraftSession>(),
                DocumentId::from_number(draft),
                step,
                &name,
            )
        },
        EDIT_LOST,
    )
    .await
}

/// Puts steps of the history of the draft named into a new folder.
#[tauri::command]
pub async fn history_group(
    app: AppHandle,
    draft: u64,
    steps: Vec<u64>,
    name: String,
) -> EditOutcome {
    off_the_event_loop(
        move || {
            drafting::group_history(
                &app.state::<DraftSession>(),
                DocumentId::from_number(draft),
                &steps,
                &name,
            )
        },
        EDIT_LOST,
    )
    .await
}

/// Names a folder of the history of the draft named.
#[tauri::command]
pub async fn history_rename_folder(
    app: AppHandle,
    draft: u64,
    folder: u64,
    name: String,
) -> EditOutcome {
    off_the_event_loop(
        move || {
            drafting::rename_folder(
                &app.state::<DraftSession>(),
                DocumentId::from_number(draft),
                folder,
                &name,
            )
        },
        EDIT_LOST,
    )
    .await
}

/// Takes a folder of the history of the draft named away, its steps left.
#[tauri::command]
pub async fn history_ungroup(app: AppHandle, draft: u64, folder: u64) -> EditOutcome {
    off_the_event_loop(
        move || {
            drafting::ungroup_history(
                &app.state::<DraftSession>(),
                DocumentId::from_number(draft),
                folder,
            )
        },
        EDIT_LOST,
    )
    .await
}

/// Begins to revise a step of the history of the draft named, or ends it
/// where none is named.
#[tauri::command]
pub async fn history_revise(app: AppHandle, draft: u64, step: Option<u64>) -> EditOutcome {
    off_the_event_loop(
        move || {
            drafting::revise_history(
                &app.state::<DraftSession>(),
                DocumentId::from_number(draft),
                step,
            )
        },
        EDIT_LOST,
    )
    .await
}

/// The steps of the history of the draft named that rest on those named and
/// would be deleted with them.
#[tauri::command]
pub async fn history_dependents(app: AppHandle, draft: u64, steps: Vec<u64>) -> Vec<u64> {
    off_the_event_loop(
        move || {
            drafting::history_dependents(
                &app.state::<DraftSession>(),
                DocumentId::from_number(draft),
                &steps,
            )
        },
        Vec::new(),
    )
    .await
}

/// Moves the marker of the history of the draft named to the place given,
/// counted among its steps; `moving` while it is dragged or played.
#[tauri::command]
pub async fn history_seek(app: AppHandle, draft: u64, slot: usize, moving: bool) -> EditOutcome {
    off_the_event_loop(
        move || {
            drafting::seek_history(
                &app.state::<DraftSession>(),
                DocumentId::from_number(draft),
                slot,
                moving,
            )
        },
        EDIT_LOST,
    )
    .await
}

/// Discards a group of the draft named whole.
#[tauri::command]
pub async fn discard_draft_group(app: AppHandle, draft: u64, group: GroupPlace) -> EditOutcome {
    let group = group.into();
    off_the_event_loop(
        move || {
            drafting::discard_group(
                &app.state::<DraftSession>(),
                DocumentId::from_number(draft),
                &group,
            )
        },
        EDIT_LOST,
    )
    .await
}

/// Writes the draft named for another profile.
#[tauri::command]
pub async fn set_draft_profile(app: AppHandle, draft: u64, profile: ProfileKind) -> EditOutcome {
    off_the_event_loop(
        move || {
            drafting::change_profile(
                &app.state::<DraftSession>(),
                DocumentId::from_number(draft),
                profile.into(),
            )
        },
        EDIT_LOST,
    )
    .await
}

/// Checks the draft named against another tax law.
#[tauri::command]
pub async fn set_draft_tax_law(
    app: AppHandle,
    draft: u64,
    tax_law: TaxLawChoiceView,
) -> EditOutcome {
    off_the_event_loop(
        move || {
            drafting::change_tax_law(
                &app.state::<DraftSession>(),
                DocumentId::from_number(draft),
                tax_law.chosen(),
            )
        },
        EDIT_LOST,
    )
    .await
}

/// Makes a change at a place of a draft. It runs off the event loop like
/// the other work on a draft: answers can then arrive in another order than
/// the changes were made in, and the revision they carry tells which is the
/// latest.
async fn change_draft(
    app: AppHandle,
    draft: u64,
    term: u16,
    within: Vec<GroupOccurrence>,
    change: Change,
) -> EditOutcome {
    let place = NamedPlace {
        term,
        within: within.into_iter().map(Into::into).collect(),
    };
    off_the_event_loop(
        move || {
            drafting::change_value(
                &app.state::<DraftSession>(),
                DocumentId::from_number(draft),
                &place,
                change,
            )
        },
        EDIT_LOST,
    )
    .await
}

/// What opening the file the program was started with led to.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "kind", content = "outcome", rename_all = "camelCase")]
#[ts(export)]
pub enum StartOutcome {
    /// It is a PDF or a draft file, opened as one.
    Draft(DraftOutcome),
    /// It is anything else, checked as an e-invoice.
    Check(CheckOutcome),
}

/// Opens the file the program was started with: a PDF or a draft file as if
/// it had been chosen to be opened, anything else as an e-invoice to check.
/// Answers with nothing if the program was started without a file, or if the
/// file was asked for before.
#[tauri::command]
pub async fn open_start_file(app: AppHandle) -> Option<StartOutcome> {
    let file = app.state::<StartFile>().take()?;
    let opened = move || {
        if drafting::is_drafted(&file) {
            StartOutcome::Draft(open_draft(&app, Some(&file), Opening::Asking))
        } else {
            StartOutcome::Check(open_check(&app, &file))
        }
    };
    Some(off_the_event_loop(opened, StartOutcome::Check(CHECK_LOST)).await)
}

/// The files opened last, newest first.
#[tauri::command]
pub async fn recent_files(app: AppHandle) -> Vec<RecentEntry> {
    off_the_event_loop(move || listed(&app), Vec::new()).await
}

/// The list as the interface sees it. The pictures of files no longer in it
/// are taken away on the way.
fn listed(app: &AppHandle) -> Vec<RecentEntry> {
    let recent = app.state::<RecentFiles>();
    app.state::<Previews>().keep_only(&recent.paths());
    recent.entries()
}

/// Reads the PDF of the entry named into a draft, as if it had been chosen.
///
/// Whether the file is there is asked before anything else: the window lets
/// go of the draft it shows once a file is refused, and a click on an
/// entry whose file is gone must not cost that. Such an entry, one that names
/// no PDF and one not in the list are answered as gone, the draft untouched.
/// A file that vanishes between this look and the reading is refused like
/// any file that cannot be read.
#[tauri::command]
pub async fn draft_recent(app: AppHandle, id: u64) -> DraftOutcome {
    off_the_event_loop(
        move || match app.state::<RecentFiles>().path_of(id) {
            Some((RecentKind::Pdf | RecentKind::Draft, path)) if path.is_file() => {
                open_draft(&app, Some(&path), Opening::Asking)
            }
            _ => DraftOutcome::Gone,
        },
        DRAFT_LOST,
    )
    .await
}

/// Checks the invoice of the entry named, as if it had been chosen. An entry
/// that is gone, or names no invoice, is refused as unreadable.
#[tauri::command]
pub async fn check_recent(app: AppHandle, id: u64) -> CheckOutcome {
    off_the_event_loop(
        move || match app.state::<RecentFiles>().path_of(id) {
            Some((RecentKind::Xml, path)) => open_check(&app, &path),
            _ => CheckOutcome::Refused {
                refusal: Refusal::Unreadable,
            },
        },
        CHECK_LOST,
    )
    .await
}

/// Shows the file of the entry named in the file manager of the system. The
/// path stays in the core; the interface names the entry only.
///
/// # Errors
///
/// Why it could not be shown: the entry is not in the list, its file is
/// gone, or the file manager could not be started (its own text).
#[tauri::command]
pub async fn reveal_recent(app: AppHandle, id: u64) -> Result<(), String> {
    off_the_event_loop(
        move || match app.state::<RecentFiles>().path_of(id) {
            Some((_, path)) if path.is_file() => {
                reveal::reveal(&path).map_err(|error| error.to_string())
            }
            _ => Err(GONE.to_owned()),
        },
        Err(GONE.to_owned()),
    )
    .await
}

/// The text of an entry whose file is gone; the interface says it in its
/// own words, this is for the record only.
const GONE: &str = "the file is no longer there";

/// The settings kept.
#[tauri::command]
pub async fn settings(app: AppHandle) -> Settings {
    off_the_event_loop(
        move || app.state::<SettingsStore>().settings(),
        Settings::default(),
    )
    .await
}

/// Keeps the settings the user applied, and answers with them.
///
/// # Errors
///
/// The text of the error of writing them; those kept before stay then, held
/// and on the disk.
#[tauri::command]
pub async fn keep_settings(app: AppHandle, settings: Settings) -> Result<Settings, String> {
    off_the_event_loop(
        move || {
            let store = app.state::<SettingsStore>();
            store.keep(settings).map_err(|error| error.to_string())?;
            Ok(store.settings())
        },
        Err(LOST.to_owned()),
    )
    .await
}

/// Shows the whole interface in a size, in percent, without keeping it, and
/// answers with the scale of the screen the window is on. Whether a web view
/// counts the size into the pixel density it tells its page differs between
/// engines and versions: the interface finds out by that scale.
///
/// | The size                     | Answer                             |
/// |------------------------------|------------------------------------|
/// | one of [`ZOOM_STEPS`]        | shown; the scale of the screen     |
/// | any other, also 0            | refused; the size before stays     |
/// | the web view does not take it| its error; the size before stays   |
///
/// # Errors
///
/// The text of why the size is not shown.
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "the framework hands a command its arguments only by value"
)]
pub fn zoom_interface(window: tauri::WebviewWindow, zoom: u16) -> Result<f64, String> {
    if !ZOOM_STEPS.contains(&zoom) {
        return Err(format!("{zoom} is no size of the interface"));
    }
    window
        .set_zoom(f64::from(zoom) / f64::from(ZOOM_WHOLE))
        .and_then(|()| window.scale_factor())
        .map_err(|error| error.to_string())
}

/// What a command answers whose work ended without an answer.
const LOST: &str = "the work ended without an answer";

/// Takes the entry named out of the list, and answers with the list.
#[tauri::command]
pub async fn forget_recent(app: AppHandle, id: u64) -> Vec<RecentEntry> {
    off_the_event_loop(
        move || {
            let recent = app.state::<RecentFiles>();
            // The list held is changed even if it could not be written.
            let _written = recent.forget(id);
            listed(&app)
        },
        Vec::new(),
    )
    .await
}

/// Empties the list, and answers with it.
#[tauri::command]
pub async fn forget_all_recent(app: AppHandle) -> Vec<RecentEntry> {
    off_the_event_loop(
        move || {
            let recent = app.state::<RecentFiles>();
            // The list held is emptied even if it could not be written.
            let _written = recent.forget_all();
            listed(&app)
        },
        Vec::new(),
    )
    .await
}

/// Reads the invoice on a PDF, or the draft of a draft file, into a draft
/// held beside the others. A file a draft came of, even one without any
/// value found, is noted as opened; one that was refused is not. Every way
/// the user opens a file to draft goes through here.
///
/// | The file                                         | Answer               |
/// | ------------------------------------------------ | -------------------- |
/// | open in a tab of this window, and no e-invoice   | open: that tab       |
/// | is embedded in it                                |                      |
/// | a file another window holds a lock on, whatever  | open elsewhere: kept |
/// | its name, also reached by a link                 | to be asked about,   |
/// |                                                  | nothing read         |
/// | the same, answered already (`Opening::Answered`) | read; read-only      |
/// |                                                  | where answered so    |
/// | a draft file another window took at the very     | open elsewhere: let  |
/// | same moment, once read                           | go again, to be      |
/// |                                                  | asked about          |
/// | a PDF an e-invoice is embedded in                | holds an invoice:    |
/// |                                                  | kept to be asked     |
/// |                                                  | about, nothing held  |
/// | any other                                        | read                 |
fn open_draft(app: &AppHandle, path: Option<&Path>, opening: Opening) -> DraftOutcome {
    let session = app.state::<DraftSession>();
    // Whether another window holds the file is looked at where it lies once
    // links are followed, as its lock is kept, whatever the file is named:
    // beside a PDF no lock is ever written.
    let open = path.is_some_and(|path| session.open_at(path, DraftSource::Pages).is_some());
    let asking = opening == Opening::Asking && !open;
    if asking
        && let Some(path) = path
        && let Holder::Elsewhere(held) = lock::holder(&normalized(path), lock::now_secs())
    {
        return open_elsewhere(app, path, held);
    }
    // Asked also while a draft of its printed text is open: another may be
    // made of the e-invoice, and that way leads to the tab of the first.
    if opening == Opening::Asking
        && let Some(path) = path
        && let Some(ways) = drafting::beside_an_invoice(path)
    {
        return DraftOutcome::HoldsInvoice {
            asked: app.state::<AskedOpens>().ask(path.to_path_buf()),
            name: name_of(path),
            invoice_refused: ways.invoice_refused,
            pages_refused: ways.pages_refused,
        };
    }
    let read_only = matches!(opening, Opening::Answered { read_only: true });
    let outcome = drafting::draft_file_as(&session, path, read_only);
    // The lock of a draft file is taken at once, in one step: another
    // window that opened the same file at the very same moment holds it,
    // and this one asks after all.
    if asking
        && let (DraftOutcome::Drafted { draft }, Some(path)) = (&outcome, path)
        && draft.saved_name.is_some()
        && let Took::Held(held) = app
            .state::<Locks>()
            .take(&normalized(path), lock::now_secs())
    {
        session.let_go(DocumentId::from_number(draft.id));
        return open_elsewhere(app, path, held);
    }
    if let (DraftOutcome::Drafted { draft }, Some(path)) = (&outcome, path) {
        let kind = if draft.saved_name.is_some() {
            RecentKind::Draft
        } else {
            RecentKind::Pdf
        };
        note_opened(app, kind, path);
        app.state::<Locks>().settle(&normalized(path));
    }
    outcome
}

/// The answer to opening the draft file at `path` that another window
/// holds, as its lock `held` names it: kept to be asked about.
fn open_elsewhere(app: &AppHandle, path: &Path, held: Option<lock::Lock>) -> DraftOutcome {
    DraftOutcome::OpenElsewhere {
        asked: app.state::<AskedOpens>().ask(path.to_path_buf()),
        name: name_of(path),
        holder: held.map(|lock| LockHolder {
            host: lock.host,
            user: lock.user,
            app: lock.app,
            opened: lock.opened,
        }),
    }
}

/// The name of a file, without its directory.
fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Makes the draft chosen of the PDF asked about as `asked`, in which an
/// e-invoice is embedded, or lets go of it where the user cancelled.
///
/// | The request                    | Answer            | Afterwards            |
/// |--------------------------------|-------------------|-----------------------|
/// | answered already, or never     | gone              | nothing asked about   |
/// | made                           |                   |                       |
/// | cancelled                      | cancelled         | no longer asked about |
/// | a draft of the e-invoice or of | drafted, or open  | no longer asked about |
/// | the printed text               |                   |                       |
/// | the same, refused              | refused           | still asked about: the |
/// |                                |                   | user may choose again |
#[tauri::command]
pub async fn draft_asked(app: AppHandle, asked: u64, answer: HoldsInvoiceDraft) -> DraftOutcome {
    off_the_event_loop(
        move || {
            let opens = app.state::<AskedOpens>();
            let Some(path) = opens.path_of(asked) else {
                return DraftOutcome::Gone;
            };
            let outcome = match answer {
                HoldsInvoiceDraft::Cancel => DraftOutcome::Cancelled,
                HoldsInvoiceDraft::Pages => {
                    let answered = Opening::Answered { read_only: false };
                    open_draft(&app, Some(&path), answered)
                }
                HoldsInvoiceDraft::Invoice => draft_embedded(&app, &path),
            };
            if !matches!(outcome, DraftOutcome::Refused { .. }) {
                let _answered = opens.take(asked);
            }
            outcome
        },
        DRAFT_LOST,
    )
    .await
}

/// Makes a draft of the e-invoice embedded in the PDF at `path`, and notes the
/// PDF as opened.
fn draft_embedded(app: &AppHandle, path: &Path) -> DraftOutcome {
    let outcome = drafting::draft_embedded(&app.state::<DraftSession>(), path);
    if matches!(outcome, DraftOutcome::Drafted { .. }) {
        note_opened(app, RecentKind::Pdf, path);
    }
    outcome
}

/// Makes a draft of the e-invoice of the check named: of the document that was
/// checked, not of the file as it is now. A check that is not held is answered
/// as gone.
#[tauri::command]
pub async fn draft_checked(app: AppHandle, check: u64) -> DraftOutcome {
    off_the_event_loop(
        move || {
            let id = DocumentId::from_number(check);
            app.state::<CheckSession>().read_from(id).map_or(
                DraftOutcome::Gone,
                |(path, document)| {
                    drafting::draft_invoice(&app.state::<DraftSession>(), &path, &document)
                },
            )
        },
        DRAFT_LOST,
    )
    .await
}

/// The values of the e-invoice the draft named was made from that are not in
/// it; none for one not held, or read from printed pages.
#[tauri::command]
pub async fn draft_untaken(app: AppHandle, draft: u64) -> UntakenList {
    off_the_event_loop(
        move || {
            app.state::<DraftSession>()
                .change(DocumentId::from_number(draft), |held| {
                    let invoice = held.source.invoice()?;
                    Some(UntakenList::of(invoice, held))
                })
                .flatten()
                .unwrap_or_default()
        },
        UntakenList::default(),
    )
    .await
}

/// Where the e-invoice the draft named was made from states a value read at a
/// place of it ([`drafting::stated_place`]); none where it states none.
#[tauri::command]
pub async fn draft_stated_place(
    app: AppHandle,
    draft: u64,
    term: u16,
    within: Vec<GroupOccurrence>,
    value: usize,
) -> Option<String> {
    let place = NamedPlace {
        term,
        within: within.into_iter().map(Into::into).collect(),
    };
    off_the_event_loop(
        move || {
            app.state::<DraftSession>()
                .change(DocumentId::from_number(draft), |held| {
                    drafting::stated_place(held, &place, value)
                })
                .flatten()
        },
        None,
    )
    .await
}

/// Checks the e-invoice embedded in the PDF asked about as `asked`. A request
/// answered already, or never made, has nothing to check; one refused is still
/// asked about, as for [`draft_asked`].
#[tauri::command]
pub async fn check_asked(app: AppHandle, asked: u64) -> CheckOutcome {
    off_the_event_loop(
        move || {
            let opens = app.state::<AskedOpens>();
            let Some(path) = opens.path_of(asked) else {
                return CheckOutcome::Refused {
                    refusal: Refusal::NothingToCheck,
                };
            };
            let outcome = open_check(&app, &path);
            if !matches!(outcome, CheckOutcome::Refused { .. }) {
                let _answered = opens.take(asked);
            }
            outcome
        },
        CHECK_LOST,
    )
    .await
}

/// Whether opening a file asks first, where another window holds it or an
/// e-invoice is embedded in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Opening {
    /// Asks: the user opened the file just now.
    Asking,
    /// Asked and answered: opened, read-only or not.
    Answered { read_only: bool },
}

/// Opens the draft file asked about as `asked`, as the user answered: read-only,
/// all the same, or not at all. A request answered already, or never made,
/// is answered as gone.
#[tauri::command]
pub async fn answer_open_elsewhere(
    app: AppHandle,
    asked: u64,
    answer: OpenElsewhereAnswer,
) -> DraftOutcome {
    off_the_event_loop(
        move || {
            let Some(path) = app.state::<AskedOpens>().take(asked) else {
                return DraftOutcome::Gone;
            };
            let read_only = match answer {
                OpenElsewhereAnswer::Cancel => return DraftOutcome::Cancelled,
                OpenElsewhereAnswer::ReadOnly => true,
                OpenElsewhereAnswer::Anyway => false,
            };
            open_draft(&app, Some(&path), Opening::Answered { read_only })
        },
        DRAFT_LOST,
    )
    .await
}

/// Holds a lock beside each draft file a draft held may be saved to, and
/// none beside another ([`Locks::keep`]). Called only by the thread that keeps
/// the locks, every [`backup::TICK`](crate::drafting::backup::TICK) and at
/// once when it is woken ([`Locks::wake`]), as a draft is opened, saved or
/// closed: a share that hangs never holds up the window.
pub fn keep_locks<R: Runtime>(app: &AppHandle<R>) {
    app.state::<Locks>()
        .keep(&app.state::<DraftSession>().lockable(), lock::now_secs());
}

/// Checks an invoice. A file that was checked, whatever the result, is noted
/// as opened; one that was refused is not. Every way to check a file goes
/// through here.
fn open_check(app: &AppHandle, path: &Path) -> CheckOutcome {
    let outcome = checking::check_file(
        &app.state::<ValidationService>(),
        &app.state::<CheckSession>(),
        path,
    );
    if matches!(outcome, CheckOutcome::Checked { .. }) {
        note_opened(app, RecentKind::Xml, path);
    }
    outcome
}

/// Puts a file opened on top of the list. A list that cannot be written is
/// held all the same: it only misses the next start.
fn note_opened(app: &AppHandle, kind: RecentKind, path: &Path) {
    let _written = app.state::<RecentFiles>().note(kind, path);
}

/// Checks the invoice of the check named again, as the given profile.
#[tauri::command]
pub async fn check_invoice_again(app: AppHandle, check: u64, profile: ProfileKind) -> CheckOutcome {
    off_the_event_loop(
        move || {
            checking::check_again(
                &app.state::<ValidationService>(),
                &app.state::<CheckSession>(),
                DocumentId::from_number(check),
                profile.into(),
            )
        },
        CHECK_LOST,
    )
    .await
}

/// The XML of the document named, a check or the e-invoice a draft was made from:
/// the two are numbered as one.
fn xml_of(app: &AppHandle, document: u64) -> Option<ShownXml> {
    let id = DocumentId::from_number(document);
    app.state::<CheckSession>()
        .xml(id)
        .or_else(|| app.state::<DraftSession>().xml(id))
}

/// What `look` makes of the lines of the XML of the document named, off the
/// event loop; `none` for one that is not held, has none or cannot be cut into
/// lines.
async fn look_at_lines<Seen: Send + Clone + 'static>(
    app: AppHandle,
    document: u64,
    none: Seen,
    look: impl FnOnce(&XmlLines) -> Seen + Send + 'static,
) -> Seen {
    let otherwise = none.clone();
    off_the_event_loop(
        move || {
            let xml = xml_of(&app, document);
            xml.and_then(|xml| xml.lines().ok().map(look))
                .unwrap_or(none)
        },
        otherwise,
    )
    .await
}

/// The XML of the document named, line by line.
#[tauri::command]
pub async fn document_xml(app: AppHandle, document: u64) -> XmlOutcome {
    off_the_event_loop(
        move || {
            xml_of(&app, document).map_or(XmlOutcome::Closed, |xml| XmlOutcome::of(xml.lines()))
        },
        XmlOutcome::Internal,
    )
    .await
}

/// The size of each page of the PDF the invoice of the check named is embedded
/// in, read at the first ask; none where they cannot be shown.
#[tauri::command]
pub async fn check_pages(app: AppHandle, check: u64) -> Option<Vec<CheckPage>> {
    off_the_event_loop(
        move || {
            app.state::<CheckSession>()
                .with_pages(DocumentId::from_number(check), |pages| pages.sizes.clone())
        },
        None,
    )
    .await
}

/// The line of the XML of the document named a finding is about, by the place it
/// names; none where it names none the document has.
#[tauri::command]
pub async fn document_xml_place(
    app: AppHandle,
    document: u64,
    location: String,
) -> Option<XmlPlace> {
    look_at_lines(app, document, None, move |cut| {
        cut.place(&location).map(XmlPlace::from)
    })
    .await
}

/// Which elements on the way to the places given are one of several of their
/// name in the XML of the document named.
#[tauri::command]
pub async fn document_xml_repeated(
    app: AppHandle,
    document: u64,
    locations: Vec<String>,
) -> Vec<String> {
    look_at_lines(app, document, Vec::new(), move |cut| {
        cut.repeated(locations.iter().map(String::as_str))
            .into_iter()
            .map(str::to_owned)
            .collect()
    })
    .await
}

/// Where a text stands in the XML of the document named.
#[tauri::command]
pub async fn document_xml_search(app: AppHandle, document: u64, asked: String) -> XmlHits {
    look_at_lines(app, document, XmlHits::default(), move |cut| {
        lines::hits(cut, &asked)
    })
    .await
}

/// The whole value of a line of the XML of the document named, of which the
/// interface shows the beginning.
#[tauri::command]
pub async fn document_xml_value(app: AppHandle, document: u64, line: usize) -> Option<String> {
    look_at_lines(app, document, None, move |cut| {
        cut.lines().get(line).map(|line| cut.value(line).to_owned())
    })
    .await
}

/// The whole tag a line of the XML of the document named begins with, of which the
/// interface shows the beginning.
#[tauri::command]
pub async fn document_xml_tag(app: AppHandle, document: u64, line: usize) -> Option<String> {
    look_at_lines(app, document, None, move |cut| {
        cut.lines()
            .get(line)
            .map(|line| cut.head(line).into_owned())
    })
    .await
}

/// Puts the text between two places of the XML of the document named on the
/// clipboard, whole, whatever is folded or shortened in its view. Answers
/// whether that worked.
#[tauri::command]
pub async fn document_xml_copy(
    app: AppHandle,
    document: u64,
    from: XmlPosition,
    to: XmlPosition,
) -> bool {
    let text = look_at_lines(app.clone(), document, None, move |cut| {
        Some(cut.copied(from.into(), to.into()))
    })
    .await;
    match text {
        Some(text) => copy_text(app, text).await,
        None => false,
    }
}

/// Lets go of the check named: its tab was closed. A check not held is left
/// as it is.
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "the framework hands a command its arguments only by value"
)]
pub fn close_check(app: AppHandle, check: u64) {
    app.state::<CheckSession>()
        .let_go(DocumentId::from_number(check));
}

/// Lets go of every draft and check the core holds: the window has just
/// started and holds none of them, as after it was loaded anew. Their
/// backups are not removed: a draft with changes not saved is offered again
/// at the next start, as after a failure. Their locks go, and the questions
/// about draft files open elsewhere that the window before never answered.
/// Done off the event loop, as closing a draft is.
#[tauri::command]
pub async fn release_documents(app: AppHandle) {
    off_the_event_loop(
        move || {
            app.state::<DraftSession>().let_go_all();
            app.state::<CheckSession>().let_go_all();
            app.state::<AskedOpens>().forget_all();
            app.state::<Locks>().wake();
        },
        (),
    )
    .await;
}

/// The address scheme the window loads the pages of a draft from: `page`,
/// reached as `page://localhost/...` or, on Windows, as
/// `http://page.localhost/...`. The content security policy names both.
pub const PAGE_SCHEME: &str = "page";

/// Answers the window's request for a drawn page of a draft or check held.
///
/// | Request                                         | Answer                  |
/// |-------------------------------------------------|-------------------------|
/// | a page of a document held, a width              | 200, the page as PNG    |
/// | a path that names no page (see `request_of`)    | 400                     |
/// | one no longer held, a page beyond the last      | 404                     |
/// | a page the interpreter fails on                 | 500: the window shows that the page could not be drawn |
///
/// The page is drawn on a thread of its own, in turn with the others (at most
/// as many at once as `DrawingTurns` lets), so that the window, on whose
/// thread the request arrives, is not held up.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature Tauri asks of the handler of a scheme"
)]
pub fn answer_page<R: Runtime>(
    context: UriSchemeContext<'_, R>,
    request: tauri::http::Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let app = context.app_handle().clone();
    let asked = pages::request_of(request.uri().path());
    tauri::async_runtime::spawn_blocking(move || {
        let answer = answer_of(|| {
            asked.map_or_else(
                || status(StatusCode::BAD_REQUEST),
                |asked| {
                    let draw = |original: &Original| {
                        let turns = app.state::<DrawingTurns>();
                        let _turn = turns.wait();
                        match pages::draw(original, asked.page, asked.width) {
                            Ok(png) => png_answer(png),
                            Err(DrawError::NoSuchPage) => status(StatusCode::NOT_FOUND),
                            Err(DrawError::Failed) => status(StatusCode::INTERNAL_SERVER_ERROR),
                        }
                    };
                    match app.state::<DraftSession>().original(asked.document) {
                        Some(original) => draw(&original),
                        None => app
                            .state::<CheckSession>()
                            .with_pages(asked.document, |pages| draw(&pages.original))
                            .unwrap_or_else(|| status(StatusCode::NOT_FOUND)),
                    }
                },
            )
        });
        responder.respond(answer);
    });
}

/// The media type of a drawn page.
const PNG_TYPE: &str = "image/png";

/// An answer that carries only its status.
/// Answers the window's request for a picture of the first page of a PDF
/// opened last, by the number of its entry.
///
/// | Request                                    | Answer                   |
/// |--------------------------------------------|--------------------------|
/// | an entry of a PDF in the list, a width     | 200, the picture as PNG  |
/// | a path that names no entry and width       | 400                      |
/// | an entry not in the list, or of an XML file | 404                     |
/// | a PDF gone, or none that can be drawn      | 404: the row shows its   |
/// |                                            | icon dimmed              |
///
/// Drawn on a thread of its own, in turn with the pages of a draft.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature Tauri asks of the handler of a scheme"
)]
pub fn answer_preview<R: Runtime>(
    context: UriSchemeContext<'_, R>,
    request: tauri::http::Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let app = context.app_handle().clone();
    let asked = preview::request_of(request.uri().path());
    tauri::async_runtime::spawn_blocking(move || {
        let answer = answer_of(|| {
            asked.map_or_else(
                || status(StatusCode::BAD_REQUEST),
                |(entry, width)| match app.state::<RecentFiles>().path_of(entry) {
                    Some((RecentKind::Pdf, path)) => {
                        let turns = app.state::<DrawingTurns>();
                        let _turn = turns.wait();
                        app.state::<Previews>().picture(&path, width).map_or_else(
                            || status(StatusCode::NOT_FOUND),
                            |png| {
                                // The same address shows a new picture once the
                                // file changed: the window must not keep the old.
                                let mut answer = png_answer(png);
                                answer
                                    .headers_mut()
                                    .insert(CACHE_CONTROL, HeaderValue::from_static(NO_STORE));
                                answer
                            },
                        )
                    }
                    _ => status(StatusCode::NOT_FOUND),
                },
            )
        });
        responder.respond(answer);
    });
}

/// What tells the window not to keep a picture.
const NO_STORE: &str = "no-store";

fn png_answer(png: Vec<u8>) -> Response<Vec<u8>> {
    Response::builder()
        .status(StatusCode::OK)
        .header(CONTENT_TYPE, PNG_TYPE)
        .body(png)
        .unwrap_or_else(|_| status(StatusCode::INTERNAL_SERVER_ERROR))
}

/// The answer to a request for a picture, whatever becomes of the work
/// behind it. A request that is never answered leaves the window waiting
/// for its picture for good.
///
/// | The work                 | Answer                          |
/// |--------------------------|---------------------------------|
/// | gives an answer          | that answer                     |
/// | stops the thread         | 500                             |
fn answer_of(work: impl FnOnce() -> Response<Vec<u8>>) -> Response<Vec<u8>> {
    catch_unwind(AssertUnwindSafe(work))
        .unwrap_or_else(|_| status(StatusCode::INTERNAL_SERVER_ERROR))
}

fn status(code: StatusCode) -> Response<Vec<u8>> {
    let mut answer = Response::new(Vec::new());
    *answer.status_mut() = code;
    answer
}

/// What a check answers whose work ended without an answer.
const CHECK_LOST: CheckOutcome = CheckOutcome::Refused {
    refusal: Refusal::Internal,
};

/// What a request for a draft answers whose work ended without an answer.
const DRAFT_LOST: DraftOutcome = DraftOutcome::Refused {
    refusal: DraftRefusal::Internal,
};

/// The answer to saving where its work ended without one.
const SAVE_LOST: SaveOutcome = SaveOutcome::Failed {
    reason: SaveFailure::Internal,
};

/// What a change of a draft answers whose work ended without an answer.
const EDIT_LOST: EditOutcome = EditOutcome::Refused {
    refusal: EditRefusal::Internal,
};

/// Runs work that waits (for the user, for the validation, for a file to be
/// read) where it does not hold up the window. Work that ends without an
/// answer failed inside the program; `lost` is what is answered then.
async fn off_the_event_loop<Outcome: Send + 'static>(
    work: impl FnOnce() -> Outcome + Send + 'static,
    lost: Outcome,
) -> Outcome {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .unwrap_or(lost)
}

/// The text on the clipboard of the system, for the menu of a text field to
/// paste: the web view hands its clipboard to a script only on a paste of
/// the keys. None where the clipboard holds no text or cannot be read. Read
/// off the event loop: on Linux the reading waits for the program the
/// clipboard belongs to.
#[tauri::command]
pub async fn clipboard_text(app: AppHandle) -> Option<String> {
    off_the_event_loop(move || app.clipboard().read_text().ok(), None).await
}

/// Puts the text on the clipboard of the system, for the menu of a text
/// field to cut or copy. Returns whether it is there.
#[tauri::command]
pub async fn copy_text(app: AppHandle, text: String) -> bool {
    off_the_event_loop(move || app.clipboard().write_text(text).is_ok(), false).await
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Mutex, PoisonError};
    use std::time::{Duration, Instant};

    use tauri::http::StatusCode;

    use super::{
        AtEnd, Drafts, EndBy, Ending, PAGE_SCHEME, StartFile, answer_of, asks_before_writing,
        asks_first, at_end, at_once, at_once_by, held_for_saving, preview, status, with_extension,
    };
    use crate::drafting::lock::testing::elsewhere;
    use crate::drafting::lock::{self, Lock, Locks};
    use crate::drafting::saved;
    use crate::drafting::view::SaveOutcome;
    use crate::file;

    // The table of held_for_saving, row by row.
    #[test]
    fn a_file_another_window_holds_is_never_saved_to_by_choice() -> io::Result<()> {
        let folder = tempfile::tempdir()?;
        let now = lock::now_secs();
        let locks = Locks::default();
        // The draft's own: not taken again, nothing written beside it.
        let own = folder.path().join("own.d2e");
        assert!(!held_for_saving(&locks, &own, true, now));
        assert_eq!(lock::read(&own), None);
        // Another that nobody holds: taken for this window.
        let free = folder.path().join("free.d2e");
        assert!(!held_for_saving(&locks, &free, false, now));
        assert!(lock::read(&free).is_some_and(|lock| lock.is_mine()));
        // Another that another computer holds: left as it is.
        let held = folder.path().join("held.d2e");
        let theirs = elsewhere(Lock::mine(now));
        lock::write(&held, &theirs)?;
        assert!(held_for_saving(&locks, &held, false, now));
        assert_eq!(lock::read(&held), Some(theirs));
        Ok(())
    }

    // The table of asks_before_writing, row by row.
    #[test]
    fn the_own_draft_file_changed_elsewhere_is_asked_about_by_save_and_save_as() -> io::Result<()> {
        let folder = tempfile::tempdir()?;
        let path = folder.path().join("invoice.d2e");
        std::fs::write(&path, b"as saved")?;
        let stamp = file::stamp(&path);
        let asks = |own: bool, unread: bool, overwrite: bool| {
            asks_before_writing(&path, own, stamp.as_ref(), unread, overwrite)
        };
        assert_eq!(asks(true, false, false), None, "as saved");
        assert_eq!(asks(true, true, false), Some(SaveOutcome::LosesHistory));
        assert_eq!(asks(true, true, true), None, "loses history, overwrite");
        assert_eq!(asks(false, true, false), None, "not its own");
        std::fs::write(&path, b"changed by another program")?;
        for unread in [false, true] {
            assert_eq!(
                asks(true, unread, false),
                Some(SaveOutcome::ChangedElsewhere)
            );
            assert_eq!(asks(true, unread, true), None, "overwrite");
            assert_eq!(asks(false, unread, false), None, "not its own");
        }
        std::fs::remove_file(&path)?;
        for unread in [false, true] {
            assert_eq!(asks(true, unread, false), None, "gone");
        }
        Ok(())
    }

    // The table of at_end, row by row.
    #[test]
    fn the_backups_end_only_where_nothing_unanswered_is_lost() {
        let at = |lost, began, drafts| {
            at_end(Ending {
                lost,
                began,
                drafts,
            })
        };
        let all = [Drafts::None, Drafts::Answered, Drafts::Unanswered];
        for drafts in all {
            for lost in [false, true] {
                assert_eq!(at(lost, true, drafts), AtEnd::Done, "begun already");
            }
            assert_eq!(at(true, false, drafts), AtEnd::Keep, "interface lost");
        }
        assert_eq!(
            at(false, false, Drafts::Unanswered),
            AtEnd::Keep,
            "not answered"
        );
        assert_eq!(at(false, false, Drafts::Answered), AtEnd::End, "answered");
        assert_eq!(at(false, false, Drafts::None), AtEnd::End, "none held");
    }

    /// How long a side of `at_once` waits at most for the other.
    const OTHER_SIDE_WAIT: Duration = Duration::from_secs(10);

    /// Waits until `flag` is set, `OTHER_SIDE_WAIT` at most; answers whether
    /// it was.
    fn waited_for(flag: &AtomicBool) -> bool {
        let until = Instant::now() + OTHER_SIDE_WAIT;
        while !flag.load(Ordering::SeqCst) && Instant::now() < until {
            std::thread::sleep(crate::drafting::lock::LET_GO_POLL);
        }
        flag.load(Ordering::SeqCst)
    }

    /// A side that fails in the program.
    fn failing() {
        std::panic::resume_unwind(Box::new(()));
    }

    // The table of at_once, row by row. Each side is done while the other
    // waits for it: one after the other, the first would wait in vain.
    #[test]
    fn either_is_done_while_the_other_takes_its_whole_time() {
        let (apart_done, here_done) = (AtomicBool::new(false), AtomicBool::new(false));
        let (mut here_saw, mut apart_saw) = (false, false);
        at_once(
            || apart_done.store(true, Ordering::SeqCst),
            || here_saw = waited_for(&apart_done),
        );
        assert!(
            here_saw,
            "the locks were not let go while the backups waited"
        );
        at_once(
            || apart_saw = waited_for(&here_done),
            || here_done.store(true, Ordering::SeqCst),
        );
        assert!(apart_saw, "the backups did not end while the locks waited");
    }

    #[test]
    fn without_a_thread_here_is_done_first_then_apart() {
        let order = Mutex::new(Vec::new());
        at_once_by(
            false,
            || {
                order
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push("apart");
            },
            || {
                order
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push("here");
            },
        );
        assert_eq!(
            order.into_inner().unwrap_or_else(PoisonError::into_inner),
            ["here", "apart"]
        );
    }

    #[test]
    fn either_side_is_done_where_the_other_fails() {
        for starts in [true, false] {
            let (apart_done, here_done) = (AtomicBool::new(false), AtomicBool::new(false));
            at_once_by(starts, failing, || here_done.store(true, Ordering::SeqCst));
            at_once_by(starts, || apart_done.store(true, Ordering::SeqCst), failing);
            assert!(
                here_done.load(Ordering::SeqCst),
                "here skipped, starts {starts}"
            );
            assert!(
                apart_done.load(Ordering::SeqCst),
                "apart skipped, starts {starts}"
            );
        }
    }

    // The backups and the locks wait until one moment, not each a while.
    #[test]
    fn the_end_is_waited_for_until_one_moment() {
        let end = EndBy::default();
        let first = end.until();
        std::thread::sleep(Duration::from_millis(1));
        assert_eq!(end.until(), first);
    }

    #[test]
    fn a_request_for_a_picture_is_answered_whatever_becomes_of_its_work() {
        assert_eq!(
            answer_of(|| status(StatusCode::NOT_FOUND)).status(),
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            answer_of(|| std::panic::resume_unwind(Box::new(()))).status(),
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }

    /// The file the address schemes of the core are written to, next to the
    /// bindings: the interface builds its addresses from them, so that a
    /// scheme is named once.
    const SCHEMES_FILE: &str = "schemes.json";

    #[test]
    fn the_schemes_are_written_for_the_interface() -> io::Result<()> {
        let names = serde_json::json!({ "page": PAGE_SCHEME, "preview": preview::PREVIEW_SCHEME });
        crate::file::write_beside_bindings(
            SCHEMES_FILE,
            &format!("{}\n", serde_json::to_string_pretty(&names)?),
        )
    }

    #[test]
    fn the_start_file_is_handed_out_once() {
        let file = PathBuf::from("invoice.xml");
        let start = StartFile::new(Some(file.clone()));

        assert_eq!(start.take(), Some(file));
        assert_eq!(start.take(), None);
    }

    #[test]
    fn without_a_start_file_there_is_nothing_to_hand_out() {
        assert_eq!(StartFile::new(None).take(), None);
        assert_eq!(StartFile::default().take(), None);
    }

    #[test]
    fn a_draft_file_keeps_the_name_chosen_and_ends_in_its_extension() {
        let named = |name: &str| with_extension(PathBuf::from(name), saved::EXTENSION);
        assert_eq!(named("a.d2e"), PathBuf::from("a.d2e"));
        assert_eq!(named("a.D2E"), PathBuf::from("a.D2E"));
        assert_eq!(named("a"), PathBuf::from("a.d2e"));
        assert_eq!(named("a.v2"), PathBuf::from("a.v2.d2e"));
        assert_eq!(named("a.pdf"), PathBuf::from("a.pdf.d2e"));
    }

    // The table of asks_first, row by row.
    #[test]
    fn closing_waits_for_the_question_unless_the_window_does_not_answer() {
        let now = Instant::now();
        let ago = |seconds: u64| now.checked_sub(Duration::from_secs(seconds));
        assert!(!asks_first(false, false, None, now));
        assert!(!asks_first(true, true, None, now));
        assert!(asks_first(true, false, None, now));
        assert!(!asks_first(true, false, ago(1), now));
        assert!(!asks_first(true, false, ago(5), now));
        assert!(asks_first(true, false, ago(6), now));
    }
}
