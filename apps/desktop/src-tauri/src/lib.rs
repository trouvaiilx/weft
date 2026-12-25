pub mod commands;
pub mod error;
pub mod live;
pub mod opened;
pub mod saver;
pub mod state;
pub mod updates;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub use error::{parse_heads_hex, IpcError};
pub use state::{AppState, StudyMode, WorkspaceSnapshot};

use tauri::{Emitter, Manager, RunEvent, WindowEvent};
use weft_core::{PeerAddress, WeftError};

use opened::{files_in_args, WaitingFiles};

/// Sends events to the webview (`live::LIVE_EVENT`, `live::SYNC_APPLIED_EVENT`).
struct TauriEmitter(tauri::AppHandle);

impl live::UiEmitter for TauriEmitter {
    fn emit_json(&self, event: &str, payload: serde_json::Value) {
        let _ = self.0.emit(event, payload);
    }
}

/// Says in a system dialog why Weft cannot start: an installed Weft has no console to print to.
fn show_startup_error(text: &str) {
    eprintln!("[weft-desktop] {text}");
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("Weft")
        .set_description(text)
        .show();
}

/// Opens the window that `tauri.conf.json` describes, or on macOS `tauri.macos.conf.json`. One
/// without `"create": false` is there already: Tauri opened it.
fn open_window(app: &tauri::App) -> tauri::Result<()> {
    let windows = &app.config().app.windows;
    for config in windows.iter().filter(|config| !config.create) {
        tauri::WebviewWindowBuilder::from_config(app, config)?.build()?;
    }
    Ok(())
}

fn window_error_text(err: &tauri::Error) -> String {
    let help = if cfg!(windows) {
        "Restart the computer and try again. If that does not help, install Microsoft Edge \
         WebView2 again: Weft draws its window with it."
    } else {
        "Restart the computer and try again."
    };
    format!("Weft could not open its window. Your documents are unchanged.\n\n{help}\n\n{err}")
}

fn startup_error_text(workspace_dir: &Path, err: &WeftError) -> String {
    match err {
        WeftError::WorkspaceInUse => "Weft is already open.\n\nYour documents can be open in \
            only one copy of Weft at a time. Close the other one, then start Weft again."
            .to_string(),
        WeftError::WorkspaceTooNew => "Your documents were last used with a newer version of \
            Weft, and this one could damage them. Nothing was changed.\n\nInstall the newest \
            version of Weft, then start it again."
            .to_string(),
        err => {
            let detail = match err {
                WeftError::PersistenceError { detail, .. } => detail.clone(),
                other => other.to_string(),
            };
            format!(
                "Weft could not open your documents.\n\nThey are kept in this folder, and \
                 nothing in it was changed:\n{}\n\n{detail}",
                workspace_dir.display()
            )
        }
    }
}

/// Asks what to do about documents that cannot be saved, when the window is being closed.
///
/// Not with the dialog plugin, which reports closing the question with Escape or its X as the
/// second button. Only choosing to lose the edits may lose them.
fn ask_before_losing_edits(window: &tauri::Window, titles: &[String]) {
    const KEEP: &str = "Keep Weft open";
    const DISCARD: &str = "Close without saving";
    let names = titles
        .iter()
        .map(|title| format!("\u{201c}{title}\u{201d}"))
        .collect::<Vec<_>>()
        .join(", ");
    // Enter presses the first button. GTK reports only which of the two it was, and Escape as
    // the second.
    let (first, second) = if cfg!(windows) {
        (KEEP, DISCARD)
    } else {
        (DISCARD, KEEP)
    };
    let question = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Warning)
        .set_title("Weft")
        .set_description(format!(
            "Your latest changes to {names} are not saved. The disk may be full, or another \
             program may be using the file.\n\nWeft keeps trying to save while it is open."
        ))
        .set_buttons(rfd::MessageButtons::OkCancelCustom(
            first.to_string(),
            second.to_string(),
        ))
        .set_parent(window);
    let window = window.clone();
    // The answer may take a while, and saving goes on meanwhile.
    std::thread::spawn(move || {
        let discard = match question.show() {
            rfd::MessageDialogResult::Custom(label) => label == DISCARD,
            rfd::MessageDialogResult::Ok => first == DISCARD,
            _ => false,
        };
        if discard {
            let _ = window.destroy();
        }
    });
}

/// Brings the window to the front, for someone who started Weft while it was running.
fn show_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Keeps files to open for the window, and tells it that they are there.
fn open_files(app: &tauri::AppHandle, files: Vec<PathBuf>) {
    if app.state::<WaitingFiles>().add(files) {
        let _ = app.emit(opened::FILES_WAITING_EVENT, ());
    }
}

/// After an update, the new Weft starts while the old one is still ending, so documents that are
/// in use get a moment to be let go.
fn open_workspace(workspace_dir: &Path) -> Result<AppState, WeftError> {
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        let state = tauri::async_runtime::block_on(AppState::bootstrap(
            workspace_dir.to_path_buf(),
            PeerAddress {
                host: "0.0.0.0".to_string(),
                port: 0,
            },
        ));
        match state {
            Err(WeftError::WorkspaceInUse) if Instant::now() < until => {
                std::thread::sleep(Duration::from_millis(200));
            }
            state => return state,
        }
    }
}

/// Launches the Tauri v2 desktop application shell over `AppState` and the typed IPC commands.
pub fn run() {
    let waiting = WaitingFiles::default();
    waiting.add(files_in_args(
        std::env::args_os(),
        &std::env::current_dir().unwrap_or_default(),
    ));
    let app = tauri::Builder::default()
        // First, so that a second Weft ends before it opens anything.
        .plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
            show_main_window(app);
            let args = args.into_iter().map(OsString::from);
            open_files(app, files_in_args(args, Path::new(&cwd)));
        }))
        .manage(waiting)
        .plugin(tauri_plugin_dialog::init())
        // Opens link targets in the system browser (Stage 6e, `ADR-0010` §6); the capability
        // scopes it to http, https and mailto URLs.
        .plugin(tauri_plugin_opener::init())
        // Only `updates` uses it: the window has no permission to.
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(updates::Updates::default())
        .setup(|app| {
            // Made here and not by Tauri, which panics when it cannot.
            if let Err(err) = open_window(app) {
                show_startup_error(&window_error_text(&err));
                std::process::exit(1);
            }
            let app_data_dir = app.path().app_data_dir()?;
            let workspace_dir = app_data_dir.join("workspace");
            let state = match open_workspace(&workspace_dir) {
                Ok(state) => state,
                Err(err) => {
                    // Returning the error would make Tauri panic, which nobody would see.
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.hide();
                    }
                    show_startup_error(&startup_error_text(&workspace_dir, &err));
                    std::process::exit(1);
                }
            };
            state
                .events
                .attach(Arc::new(TauriEmitter(app.handle().clone())));
            app.manage(state);
            // Documents that were live when Weft closed go live again (`FR-037`); with none,
            // nothing touches the network.
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let state = handle.state::<AppState>();
                state.live.resume_saved().await;
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if let Some(state) = window.try_state::<AppState>() {
                    let unsaved = state.saver.save_all();
                    if unsaved.is_empty() {
                        state.close();
                    } else {
                        api.prevent_close();
                        ask_before_losing_edits(window, &unsaved);
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_workspace_snapshot,
            commands::list_documents,
            commands::count_unreadable_documents,
            commands::create_document,
            commands::rename_document,
            commands::delete_document,
            commands::open_document,
            commands::add_node,
            commands::edit_node_body,
            commands::edit_node_body_blocks,
            commands::rename_node,
            commands::settle_clash,
            commands::delete_node_subtree,
            commands::move_node,
            commands::reorder_node,
            commands::set_local_profile,
            commands::add_rationale_checkpoint,
            commands::compute_digest,
            commands::mark_reviewed,
            commands::set_doc_shared,
            commands::toggle_mdns,
            commands::list_discovered_peers,
            commands::fetch_peer_catalog,
            commands::sync_with_peer,
            commands::export_weft_archive,
            commands::import_weft_archive,
            commands::open_waiting_files,
            commands::set_study_mode,
            commands::get_projected_tree,
            commands::get_document_view,
            commands::live_go,
            commands::live_join,
            commands::live_stop,
            commands::live_invite,
            commands::live_reset_invite,
            commands::preview_invite,
            commands::live_overview,
            commands::live_presence,
            commands::live_update_presence,
            updates::update_way,
            updates::check_for_update,
            updates::install_update,
            updates::cancel_update,
        ])
        .build(tauri::generate_context!());

    let app = match app {
        Ok(app) => app,
        Err(err) => {
            show_startup_error(&format!("Weft could not start.\n\n{err}"));
            std::process::exit(1);
        }
    };

    app.run(|app_handle, event| {
        #[cfg(target_os = "macos")]
        if let RunEvent::Opened { urls } = &event {
            open_files(
                app_handle,
                urls.iter().filter_map(opened::file_of_url).collect(),
            );
        }
        if matches!(event, RunEvent::ExitRequested { .. } | RunEvent::Exit) {
            if let Some(state) = app_handle.try_state::<AppState>() {
                state.close();
            }
        }
    });
}
