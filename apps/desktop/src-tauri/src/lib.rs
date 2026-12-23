pub mod commands;
pub mod error;
pub mod live;
pub mod state;

use std::sync::Arc;

pub use error::{parse_heads_hex, IpcError};
pub use state::{AppState, StudyMode, WorkspaceSnapshot};

use tauri::{Emitter, Manager, RunEvent, WindowEvent};
use weft_core::PeerAddress;

/// Sends events to the webview (`live::LIVE_EVENT`, `live::SYNC_APPLIED_EVENT`).
struct TauriEmitter(tauri::AppHandle);

impl live::UiEmitter for TauriEmitter {
    fn emit_json(&self, event: &str, payload: serde_json::Value) {
        let _ = self.0.emit(event, payload);
    }
}

/// Launches the Tauri v2 desktop application shell over `AppState` and the typed IPC commands.
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        // Opens link targets in the system browser (Stage 6e, `ADR-0010` §6); the capability
        // scopes it to http, https and mailto URLs.
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let app_data_dir = app.path().app_data_dir()?;
            let workspace_dir = app_data_dir.join("workspace");
            let state = tauri::async_runtime::block_on(AppState::bootstrap(
                workspace_dir,
                PeerAddress {
                    host: "0.0.0.0".to_string(),
                    port: 0,
                },
            ))?;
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
            if let WindowEvent::CloseRequested { .. } = event {
                if let Some(state) = window.try_state::<AppState>() {
                    state.close();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_workspace_snapshot,
            commands::list_documents,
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
        ])
        .build(tauri::generate_context!());

    let app = match app {
        Ok(app) => app,
        Err(err) => {
            eprintln!("[weft-desktop] application startup error: {err}");
            return;
        }
    };

    app.run(|app_handle, event| {
        if matches!(event, RunEvent::ExitRequested { .. } | RunEvent::Exit) {
            if let Some(state) = app_handle.try_state::<AppState>() {
                state.close();
            }
        }
    });
}
