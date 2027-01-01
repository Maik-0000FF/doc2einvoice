// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Application core of doc2einvoice.
//!
//! Layers, from the outside in:
//!
//! - [`commands`]: the IPC boundary. Thin adapters the user interface calls;
//!   they hold no logic of their own.
//! - [`app_info`]: program identity, the data of the legal notice and the
//!   published files the validation uses.
//! - [`cli`]: the command line, interpreted before the application starts.
//! - [`checking`]: checks an invoice the user chose and describes the result.
//! - [`documents`]: what names an open draft or check, and its file.
//! - [`notices`]: the list of the libraries this build contains.
//! - `web_view`: notices when the web view of the window is lost.
//! - `texts`: the texts the core shows itself when no interface is left.
//!
//! The core never opens a network connection: every document is processed on
//! the local machine.

pub mod app_info;
pub mod checking;
pub mod cli;
pub mod commands;
pub mod documents;
pub mod drafting;
pub mod file;
pub mod notices;
pub mod preview;
pub mod recent;
pub mod reveal;
pub mod settings;
// Only the watch over the web view shows a text, and only Linux has one.
#[cfg(target_os = "linux")]
mod texts;
mod web_view;

use tauri::Manager;

/// How a run of the application ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    /// The last window was closed.
    Closed,
    /// The process that draws the user interface ended, so the window could
    /// not show the application any more. See the `web_view` module.
    WebViewLost,
}

/// Opens the backups of drafts, in a folder of their own in the data folder
/// (without one, nothing is backed up), and looks at the drafts held every
/// tick from then on. The locks beside the draft files are kept on a
/// thread of their own.
fn start_backups(app: &tauri::App) {
    let folder = app
        .path()
        .app_data_dir()
        .ok()
        .map(|folder| folder.join(drafting::backup::BACKUP_FOLDER));
    app.manage(drafting::backup::Backups::open(folder));
    app.manage(commands::LastExport::default());
    // Backups and the locks beside the draft files are kept each on a thread
    // of its own: a data folder that hangs keeps no lock from being written
    // again, and a share that hangs no backup.
    let handle = app.handle().clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(drafting::backup::TICK);
            commands::back_up(&handle);
        }
    });
    let handle = app.handle().clone();
    std::thread::spawn(move || {
        loop {
            handle
                .state::<drafting::lock::Locks>()
                .wait(drafting::backup::TICK);
            commands::keep_locks(&handle);
        }
    });
}

/// The commands the interface calls in the core, by their names.
fn commands_of_the_window() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        commands::add_draft_places,
        commands::answer_open_elsewhere,
        commands::app_info,
        commands::check_invoice,
        commands::check_invoice_again,
        commands::check_recent,
        commands::open_start_file,
        commands::draft_asked,
        commands::check_asked,
        commands::document_xml,
        commands::check_pages,
        commands::document_xml_place,
        commands::document_xml_repeated,
        commands::document_xml_search,
        commands::document_xml_value,
        commands::document_xml_tag,
        commands::document_xml_copy,
        commands::close_window,
        commands::close_window_anyway,
        commands::close_asked_heard,
        commands::backups_left,
        commands::recover_backup,
        commands::release_documents,
        commands::discard_backup,
        commands::clipboard_text,
        commands::close_check,
        commands::copy_text,
        commands::close_draft,
        commands::page_text,
        commands::set_window_title,
        commands::discard_draft_group,
        commands::draft_invoice,
        commands::draft_checked,
        commands::draft_untaken,
        commands::draft_stated_place,
        commands::save_draft,
        commands::export_invoice,
        commands::reveal_export,
        commands::draft_recent,
        commands::forget_all_recent,
        commands::forget_recent,
        commands::library_notices,
        commands::recent_files,
        commands::reveal_recent,
        commands::settings,
        commands::keep_settings,
        commands::remove_draft_value,
        commands::restore_draft_value,
        commands::set_draft_profile,
        commands::set_draft_tax_law,
        commands::set_draft_value,
        commands::history_back,
        commands::history_on,
        commands::history_seek,
        commands::history_suppress,
        commands::history_take_alone,
        commands::history_apply,
        commands::history_delete,
        commands::history_clear,
        commands::history_reorder,
        commands::history_rename,
        commands::history_group,
        commands::history_rename_folder,
        commands::history_ungroup,
        commands::history_revise,
        commands::history_dependents,
        commands::zoom_interface,
    ]
}

/// Builds the application and runs it until the last window closes or the
/// user interface is lost. If `file` names a file, the window checks it as
/// soon as it is up.
///
/// # Errors
///
/// Returns the Tauri error if the validation thread cannot be started or the
/// application cannot be built.
///
/// # Panics
///
/// Panics if a window of the configuration cannot be created or the watch
/// over the web view cannot be started. Both happen inside the event loop,
/// where the framework turns a failed setup into a panic instead of returning
/// it.
pub fn run(file: Option<std::path::PathBuf>) -> tauri::Result<Ending> {
    let watch = web_view::Watch::default();
    let watch_at_setup = watch.clone();
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(web_view::stay_on_own_page())
        .manage(checking::service::ValidationService::start()?)
        .manage(commands::StartFile::new(file))
        .manage(checking::session::CheckSession::default())
        .manage(drafting::session::DraftSession::default())
        .manage(drafting::lock::Locks::default())
        .manage(drafting::lock::AskedOpens::default())
        .manage(drafting::pages::DrawingTurns::default())
        .manage(commands::CloseGuard::default())
        .manage(commands::EndBy::default())
        .manage(watch.clone())
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                commands::on_close_requested(window, api);
            }
        })
        .register_asynchronous_uri_scheme_protocol(commands::PAGE_SCHEME, commands::answer_page)
        .register_asynchronous_uri_scheme_protocol(
            preview::PREVIEW_SCHEME,
            commands::answer_preview,
        )
        .invoke_handler(commands_of_the_window())
        .setup(move |app| {
            // The list of the files opened last is kept in the data folder of
            // the application; without one, it is held for this run only.
            let kept = app
                .path()
                .app_data_dir()
                .ok()
                .map(|folder| folder.join(recent::RECENT_FILE));
            let home = app.path().home_dir().ok();
            app.manage(recent::RecentFiles::load(kept, home));
            // The pictures of the list are kept in the cache folder; without
            // one, they are drawn each time.
            let pictures = app
                .path()
                .app_cache_dir()
                .ok()
                .map(|folder| folder.join(preview::PREVIEW_FOLDER));
            app.manage(preview::Previews::new(pictures));
            // The settings are kept in the configuration folder, apart from
            // the list of files opened last in the data folder.
            let settings = app
                .path()
                .app_config_dir()
                .ok()
                .map(|folder| folder.join(settings::SETTINGS_FILE));
            app.manage(settings::SettingsStore::load(settings));
            start_backups(app);
            Ok(watch_at_setup.start(app.handle())?)
        })
        .build(tauri::generate_context!())?;

    // The status the event loop names is not looked at: how the run ended is
    // what the watch saw.
    let _status = app.run_return(|app, event| on_run_event(app, &event));

    Ok(if watch.web_view_lost() {
        Ending::WebViewLost
    } else {
        Ending::Closed
    })
}

/// What the program does on an event of its run.
///
/// Command and Q on macOS ends the program without closing the window first:
/// it is asked about as closing the window is, while the window is there to
/// ask. An end the program asks for itself, with a code, is not; nor one
/// after the last window is gone, which nothing could answer.
///
/// However the program ends, it ends here as where the window is closed
/// ([`commands::end_program`]), once: the locks beside the draft files it
/// held are removed and the backups end at the same time, within the one
/// wait of the whole end ([`commands::EndBy`]). Where a share hangs, the
/// program ends without the locks, which go stale; the backups never go
/// where they are the only copy of work not answered for.
fn on_run_event(app: &tauri::AppHandle, event: &tauri::RunEvent) {
    match event {
        tauri::RunEvent::ExitRequested {
            code: None, api, ..
        } if !app.webview_windows().is_empty() && commands::keeps_open(app) => {
            api.prevent_exit();
        }
        tauri::RunEvent::Exit => {
            commands::end_program(app);
        }
        _ => {}
    }
}
