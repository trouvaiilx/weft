//! Finding a newer Weft, and installing it when the person says so (`FR-057`).
//!
//! The release page has a list of the newest version's files (`latest.json`). A file is installed
//! only when its signature is from Weft's own key and was made for the version it claims to be;
//! `tauri-plugin-updater` checks both before it writes anything. Nothing is downloaded before the
//! person chose to install.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::Serialize;
use tauri::utils::config::BundleType;
use tauri::utils::platform::bundle_type;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Error, Update, Updater, UpdaterExt};
use tokio::sync::{Mutex, Notify};

use crate::error::IpcError;
use crate::opened::AFTER_UPDATE_ARG;
use crate::state::AppState;

/// Webview event: how much of the update is here.
pub const UPDATE_PROGRESS_EVENT: &str = "weft://update-progress";

const CHECK_TIMEOUT: Duration = Duration::from_secs(20);
/// For the whole download, on a slow connection.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(60 * 60);
/// Without a single byte.
const STALLED: Duration = Duration::from_secs(60);

/// Set once Weft has let go of its documents for the installer.
static CLOSED: AtomicBool = AtomicBool::new(false);

/// How this copy of Weft gets a newer one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateWay {
    /// Weft installs it.
    Install,
    /// The person downloads it. A system package belongs to the system's package manager, which
    /// needs an administrator.
    Download,
    /// Not at all: this Weft was not installed, or was built without the key that says which
    /// updates are real.
    None,
}

fn way(has_key: bool, bundle: Option<BundleType>) -> UpdateWay {
    match bundle {
        Some(BundleType::Nsis | BundleType::App | BundleType::Dmg | BundleType::AppImage)
            if has_key =>
        {
            UpdateWay::Install
        }
        Some(_) if has_key => UpdateWay::Download,
        _ => UpdateWay::None,
    }
}

/// A newer version than this one.
#[derive(Debug, Serialize)]
pub struct AvailableUpdate {
    pub version: String,
}

#[derive(Clone, Serialize)]
struct Progress {
    received: u64,
    total: Option<u64>,
}

#[derive(Default)]
pub struct Updates {
    /// The update that was found last.
    found: Mutex<Option<Update>>,
    cancel: Notify,
}

fn updater(app: &AppHandle) -> Result<Updater, Error> {
    let handle = app.clone();
    app.updater_builder()
        .timeout(CHECK_TIMEOUT)
        .configure_client(|client| client.read_timeout(STALLED))
        .installer_arg(AFTER_UPDATE_ARG)
        // On Windows the installer replaces a Weft that has ended.
        .on_before_exit(move || {
            CLOSED.store(true, Ordering::SeqCst);
            handle.state::<AppState>().close();
            handle.cleanup_before_exit();
        })
        .build()
}

fn failed(err: &Error) -> IpcError {
    eprintln!("[weft-desktop] update: {err}");
    let message = match err {
        Error::PreviousAppNotRestored(path) => &format!(
            "Weft could not be updated, and the old one was moved. It is here, and works: {}",
            path.display()
        ),
        Error::Reqwest(_) | Error::Network(_) => {
            "Weft could not reach GitHub. Check your internet connection, then try again."
        }
        Error::ReleaseNotFound | Error::TargetNotFound(_) | Error::TargetsNotFound(_) => {
            "GitHub has no update for this computer right now. Try again later."
        }
        Error::Minisign(_)
        | Error::Base64(_)
        | Error::SignatureUtf8(_)
        | Error::MissingSignedVersion
        | Error::SignedVersionMismatch { .. } => {
            "The download is damaged or not from Weft's authors, so it was not installed."
        }
        _ => "The update could not be installed. Weft is as it was.",
    };
    IpcError {
        code: "UpdateError".into(),
        message: message.into(),
        recoverable: true,
    }
}

/// Ends this Weft and starts the one that is installed now, without the files this one was opened
/// with. Not on a thread of the async runtime, like [`AppState::close`].
fn restart(app: &AppHandle) -> ! {
    app.state::<AppState>().close();
    // Or the new one would take this one for running, hand over to it and end.
    tauri_plugin_single_instance::destroy(app);
    app.cleanup_before_exit();
    let mut env = app.env();
    env.args_os.truncate(1);
    tauri::process::restart(&env)
}

#[tauri::command]
pub fn update_way(app: AppHandle) -> UpdateWay {
    let plugins = &app.config().plugins.0;
    let has_key = plugins
        .get("updater")
        .and_then(|updater| updater.get("pubkey")?.as_str())
        .is_some_and(|key| !key.is_empty());
    // On a Mac, one from a build folder counts as installed too.
    way(has_key && !cfg!(debug_assertions), bundle_type())
}

#[tauri::command]
pub async fn check_for_update(
    app: AppHandle,
    updates: State<'_, Updates>,
) -> Result<Option<AvailableUpdate>, IpcError> {
    let updater = updater(&app).map_err(|err| failed(&err))?;
    let found = updater.check().await.map_err(|err| failed(&err))?;
    let available = found.as_ref().map(|update| AvailableUpdate {
        version: update.version.clone(),
    });
    *updates.found.lock().await = found;
    Ok(available)
}

#[tauri::command]
pub fn cancel_update(updates: State<'_, Updates>) {
    updates.cancel.notify_waiters();
}

/// Downloads the update that was found, checks it, saves every document, installs it and starts
/// Weft again. `false` when the download was cancelled.
#[tauri::command]
pub async fn install_update(app: AppHandle, updates: State<'_, Updates>) -> Result<bool, IpcError> {
    // Held to the end, so that a second click waits instead of installing twice.
    let found = updates.found.lock().await;
    let Some(mut update) = found.clone() else {
        return Err(failed(&Error::ReleaseNotFound));
    };
    update.timeout = Some(DOWNLOAD_TIMEOUT);

    let mut received = 0;
    let download = update.download(
        |chunk, total| {
            received += chunk as u64;
            let _ = app.emit(UPDATE_PROGRESS_EVENT, Progress { received, total });
        },
        || {},
    );
    let bytes = tokio::select! {
        bytes = download => bytes.map_err(|err| failed(&err))?,
        () = updates.cancel.notified() => return Ok(false),
    };

    if !app.state::<AppState>().saver.save_all().is_empty() {
        return Err(IpcError {
            code: "UpdateError".into(),
            message: "Your latest changes are not saved yet, so Weft was not updated.".into(),
            recoverable: true,
        });
    }
    // Installing waits, for a password on a Mac where Weft is for everyone, and so does closing
    // the documents. Neither may happen on a thread that other tasks need.
    let installed = tauri::async_runtime::spawn_blocking(move || {
        let result = update.install(bytes);
        // Windows never gets here with an update: Weft has ended for the installer, which starts
        // it again. When the installer did not start, this Weft has closed its documents already
        // and has to start again as well.
        if result.is_ok() || CLOSED.load(Ordering::SeqCst) {
            restart(&app);
        }
        result
    });
    match installed.await {
        Ok(result) => result.map(|()| true).map_err(|err| failed(&err)),
        Err(_) => Err(failed(&Error::PackageInstallFailed)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_installed_weft_with_a_key_updates_itself() {
        for bundle in [
            BundleType::Nsis,
            BundleType::App,
            BundleType::Dmg,
            BundleType::AppImage,
        ] {
            assert_eq!(way(true, Some(bundle.clone())), UpdateWay::Install);
            assert_eq!(way(false, Some(bundle)), UpdateWay::None);
        }
        for bundle in [BundleType::Deb, BundleType::Rpm] {
            assert_eq!(way(true, Some(bundle)), UpdateWay::Download);
        }
        assert_eq!(way(true, None), UpdateWay::None);
    }

    #[test]
    fn says_when_an_update_is_not_from_weft() {
        let text = failed(&Error::MissingSignedVersion).message;
        assert!(text.contains("not from Weft's authors"), "{text}");
    }
}
