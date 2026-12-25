//! Atomic filesystem implementation of `LocalStore` (`ADR-0005`, `Persistence-and-Transport.md`).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use automerge::{ActorId, ChangeHash};
use uuid::Uuid;

use crate::change_log::{read_changes, BaseId, ChangeLog};
use crate::error::WeftError;
use crate::traits::LocalStore;
use crate::types::{DocumentId, LocalProfile, LocalUserId};

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

const DOCS_DIR: &str = "docs";
const DOC_FILE: &str = "doc.automerge";
/// Changes made since [`DOC_FILE`] was last written (`ADR-0011` §9).
const CHANGE_LOG_FILE: &str = "changes.log";
/// The actor id of this copy, in hex (`ADR-0009` §6).
const ACTOR_FILE: &str = "actor";
const LAST_SEEN_FILE: &str = "last_seen.json";
const SYNC_STATES_DIR: &str = "sync_states";
const LOCAL_PROFILE_FILE: &str = "local_profile.json";
/// Where a profile that cannot be read is put.
const DAMAGED_PROFILE_FILE: &str = "local_profile.damaged.json";
/// Infix of a document directory renamed away by `delete_document` and awaiting removal (`ADR-0009`).
const DELETING_MARKER: &str = ".deleting.";
/// Bounded backoff for transient Windows `PermissionDenied` on `rename` (antivirus, indexer).
const RENAME_RETRY_BACKOFFS_MS: [u64; 5] = [5, 10, 15, 20, 20];

/// Encodes a `peer_key` deterministically as lowercase UTF-8 hex (`NFR-009`).
///
/// Guarantees collision-free, cross-OS valid filenames for endpoints containing
/// characters forbidden on Windows NTFS such as `:`, `/`, `\`, `?`, and `*`.
pub fn encode_peer_key_hex(peer_key: &str) -> String {
    let mut out = String::with_capacity(peer_key.len() * 2);
    for byte in peer_key.as_bytes() {
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

/// Filesystem-backed `LocalStore` using atomic temp-file writes and isolated per-document directories.
#[derive(Debug)]
pub struct FsLocalStore {
    root_dir: PathBuf,
    write_lock: Mutex<()>,
    /// Change logs opened in this run. Kept open: opening costs ten times an append.
    change_logs: Mutex<BTreeMap<DocumentId, Arc<ChangeLog>>>,
    /// Documents whose last save survives a power loss (Windows only, see `flush_doc_changes`).
    settled: Mutex<BTreeSet<DocumentId>>,
    /// Held over a disk flush, so that callers waiting for the same changes share one.
    flushing: Mutex<()>,
}

impl FsLocalStore {
    /// Initializes an `FsLocalStore` rooted at `root_dir`, creating directories and sweeping stale
    /// `*.tmp.*` files and `docs/*.deleting.*` directories left by an interrupted delete.
    pub fn new(root_dir: impl Into<PathBuf>) -> Result<Self, WeftError> {
        let root_dir = root_dir.into();
        fs::create_dir_all(root_dir.join(DOCS_DIR))
            .map_err(|e| persistence_err("init_store", e))?;
        sweep_deleting_dirs(&root_dir.join(DOCS_DIR));
        sweep_stale_temps_under(&root_dir);
        set_aside_damaged_profile(&root_dir);
        Ok(Self {
            root_dir,
            write_lock: Mutex::new(()),
            change_logs: Mutex::new(BTreeMap::new()),
            settled: Mutex::new(BTreeSet::new()),
            flushing: Mutex::new(()),
        })
    }

    /// Returns the configured store root directory.
    pub fn root_dir(&self) -> &Path {
        &self.root_dir
    }

    fn local_profile_path(&self) -> PathBuf {
        self.root_dir.join(LOCAL_PROFILE_FILE)
    }

    fn docs_dir(&self) -> PathBuf {
        self.root_dir.join(DOCS_DIR)
    }

    fn doc_dir(&self, doc_id: &DocumentId) -> PathBuf {
        self.docs_dir().join(doc_id.to_string())
    }

    fn doc_bytes_path(&self, doc_id: &DocumentId) -> PathBuf {
        self.doc_dir(doc_id).join(DOC_FILE)
    }

    fn change_log_path(&self, doc_id: &DocumentId) -> PathBuf {
        self.doc_dir(doc_id).join(CHANGE_LOG_FILE)
    }

    fn change_log(&self, doc_id: &DocumentId) -> Result<Arc<ChangeLog>, WeftError> {
        let mut logs = lock(&self.change_logs);
        if let Some(log) = logs.get(doc_id) {
            return Ok(Arc::clone(log));
        }
        let open_err = |e| persistence_err("append_doc_changes", e);
        let base = match BaseId::of_file(&self.doc_bytes_path(doc_id)) {
            Ok(base) => base,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                return Err(WeftError::DocumentNotFound(*doc_id));
            }
            Err(e) => return Err(open_err(e)),
        };
        let log = ChangeLog::open(&self.change_log_path(doc_id), base).map_err(open_err)?;
        let log = Arc::new(log);
        #[cfg(unix)]
        fs::File::open(self.doc_dir(doc_id))
            .and_then(|dir| dir.sync_all())
            .map_err(open_err)?;
        logs.insert(*doc_id, Arc::clone(&log));
        Ok(log)
    }

    fn last_seen_path(&self, doc_id: &DocumentId) -> PathBuf {
        self.doc_dir(doc_id).join(LAST_SEEN_FILE)
    }

    fn sync_states_dir(&self, doc_id: &DocumentId) -> PathBuf {
        self.doc_dir(doc_id).join(SYNC_STATES_DIR)
    }

    fn sync_state_path(&self, doc_id: &DocumentId, peer_key: &str) -> PathBuf {
        self.sync_states_dir(doc_id)
            .join(format!("{}.bin", encode_peer_key_hex(peer_key)))
    }

    fn lock_writes(&self, operation: &str) -> Result<std::sync::MutexGuard<'_, ()>, WeftError> {
        self.write_lock
            .lock()
            .map_err(|_| WeftError::PersistenceError {
                operation: operation.to_string(),
                detail: "filesystem store write mutex poisoned".to_string(),
            })
    }
}

impl LocalStore for FsLocalStore {
    fn save_doc_bytes(&self, doc_id: &DocumentId, bytes: &[u8]) -> Result<(), WeftError> {
        let _guard = self.lock_writes("save_doc_bytes")?;
        let saved = atomic_write("save_doc_bytes", &self.doc_bytes_path(doc_id), bytes);
        lock(&self.settled).remove(doc_id);
        let mut logs = lock(&self.change_logs);
        if saved.is_err() {
            // Which version is on disk is not certain, so the next append looks again.
            logs.remove(doc_id);
            return saved;
        }
        // The document holds what the log held. The log is emptied only now, and file systems
        // that make the rename safe also keep these two in order through a power loss.
        match logs.get(doc_id) {
            Some(log) => log.restart(BaseId::of(bytes)),
            None => {
                let _ = fs::remove_file(self.change_log_path(doc_id));
            }
        }
        Ok(())
    }

    fn append_doc_changes(&self, doc_id: &DocumentId, changes: &[u8]) -> Result<(), WeftError> {
        let _guard = self.lock_writes("append_doc_changes")?;
        self.change_log(doc_id)?
            .append(changes)
            .map_err(|e| persistence_err("append_doc_changes", e))
    }

    fn flush_doc_changes(&self, doc_id: &DocumentId) -> Result<(), WeftError> {
        let _one_at_a_time = lock(&self.flushing);
        // A save ends in a rename. On Unix it then syncs the directory, which makes the rename
        // durable. Rust has no such call on Windows, where flushing the renamed file does it: here
        // and not in the save, because only a document about to be sent needs it. Noted before
        // the flush, so that a save meanwhile takes the note back.
        if cfg!(windows) && lock(&self.settled).insert(*doc_id) {
            let flushed = OpenOptions::new()
                .write(true)
                .open(self.doc_bytes_path(doc_id))
                .and_then(|file| file.sync_all());
            if let Err(e) = flushed {
                lock(&self.settled).remove(doc_id);
                if e.kind() != io::ErrorKind::NotFound {
                    return Err(persistence_err("flush_doc_changes", e));
                }
            }
        }
        let open = lock(&self.change_logs).get(doc_id).cloned();
        let log = match open {
            Some(log) => log,
            // One that an earlier run left, and may not have flushed.
            None if self.change_log_path(doc_id).is_file() => self.change_log(doc_id)?,
            None => return Ok(()),
        };
        log.flush()
            .map_err(|e| persistence_err("flush_doc_changes", e))
    }

    fn load_doc_bytes(&self, doc_id: &DocumentId) -> Result<Option<Vec<u8>>, WeftError> {
        let Some(mut bytes) = read_optional_bytes("load_doc_bytes", &self.doc_bytes_path(doc_id))?
        else {
            return Ok(None);
        };
        let changes = read_changes(&self.change_log_path(doc_id), BaseId::of(&bytes))
            .map_err(|e| persistence_err("load_doc_bytes", e))?;
        bytes.extend_from_slice(&changes);
        Ok(Some(bytes))
    }

    fn save_doc_actor(&self, doc_id: &DocumentId, actor_id_hex: &str) -> Result<(), WeftError> {
        let _guard = self.lock_writes("save_doc_actor")?;
        let path = self.doc_dir(doc_id).join(ACTOR_FILE);
        atomic_write("save_doc_actor", &path, actor_id_hex.as_bytes())
    }

    fn load_doc_actor(&self, doc_id: &DocumentId) -> Result<Option<String>, WeftError> {
        let bytes = read_optional_bytes("load_doc_actor", &self.doc_dir(doc_id).join(ACTOR_FILE))?;
        Ok(bytes.map(|b| String::from_utf8_lossy(&b).into_owned()))
    }

    fn save_last_seen(
        &self,
        doc_id: &DocumentId,
        user_id: &LocalUserId,
        heads: &[ChangeHash],
    ) -> Result<(), WeftError> {
        let _guard = self.lock_writes("save_last_seen")?;
        let path = self.last_seen_path(doc_id);
        let mut map = read_last_seen_map(&path, "save_last_seen")?.unwrap_or_default();
        let hex_heads: Vec<String> = heads.iter().map(ToString::to_string).collect();
        map.insert(user_id.to_string(), hex_heads);
        let payload =
            serde_json::to_vec_pretty(&map).map_err(|e| persistence_err("save_last_seen", e))?;
        atomic_write("save_last_seen", &path, &payload)
    }

    fn load_last_seen(
        &self,
        doc_id: &DocumentId,
        user_id: &LocalUserId,
    ) -> Result<Option<Vec<ChangeHash>>, WeftError> {
        let path = self.last_seen_path(doc_id);
        let Some(map) = read_last_seen_map(&path, "load_last_seen")? else {
            return Ok(None);
        };
        let Some(hex_heads) = map.get(&user_id.to_string()) else {
            return Ok(None);
        };
        // As in `read_last_seen_map`, what is damaged is left out.
        let parsed: Vec<ChangeHash> = hex_heads
            .iter()
            .filter_map(|hex| ChangeHash::from_str(hex).ok())
            .collect();
        Ok((!parsed.is_empty()).then_some(parsed))
    }

    fn save_sync_state(
        &self,
        doc_id: &DocumentId,
        peer_key: &str,
        encoded_state: &[u8],
    ) -> Result<(), WeftError> {
        let _guard = self.lock_writes("save_sync_state")?;
        atomic_write(
            "save_sync_state",
            &self.sync_state_path(doc_id, peer_key),
            encoded_state,
        )
    }

    fn load_sync_state(
        &self,
        doc_id: &DocumentId,
        peer_key: &str,
    ) -> Result<Option<Vec<u8>>, WeftError> {
        read_optional_bytes("load_sync_state", &self.sync_state_path(doc_id, peer_key))
    }

    fn save_local_profile(&self, profile: &LocalProfile) -> Result<(), WeftError> {
        let _guard = self.lock_writes("save_local_profile")?;
        let payload = serde_json::to_vec_pretty(profile)
            .map_err(|e| persistence_err("save_local_profile", e))?;
        atomic_write("save_local_profile", &self.local_profile_path(), &payload)
    }

    fn load_local_profile(&self) -> Result<Option<LocalProfile>, WeftError> {
        let Some(bytes) = read_optional_bytes("load_local_profile", &self.local_profile_path())?
        else {
            return Ok(None);
        };
        let profile =
            serde_json::from_slice(&bytes).map_err(|e| persistence_err("load_local_profile", e))?;
        Ok(Some(profile))
    }

    fn list_document_ids(&self) -> Result<Vec<DocumentId>, WeftError> {
        let _guard = self.lock_writes("list_document_ids")?;
        sweep_deleting_dirs(&self.docs_dir());
        sweep_stale_temps_under(&self.root_dir);

        let docs_dir = self.docs_dir();
        let entries = match fs::read_dir(&docs_dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(persistence_err("list_document_ids", e)),
        };

        let mut doc_ids = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|e| persistence_err("list_document_ids", e))?;
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let Ok(uuid) = Uuid::parse_str(name) else {
                continue;
            };
            if path.join(DOC_FILE).is_file() {
                doc_ids.push(DocumentId(uuid));
            }
        }
        doc_ids.sort();
        Ok(doc_ids)
    }

    /// Deletes `docs/<doc_id>/` with a single directory rename as the commit point (`ADR-0009` §4):
    /// 1. Rename `docs/<doc_id>/` to `docs/<doc_id>.deleting.<pid>.<counter>/`. From here on the
    ///    document is neither listed nor loadable (`list_document_ids` only accepts bare UUIDs).
    /// 2. `#[cfg(unix)]` sync `docs/` so the rename is durable.
    /// 3. Best-effort `remove_dir_all` of the renamed directory; a leftover is swept by
    ///    [`FsLocalStore::new`] or the next `list_document_ids`.
    fn delete_document(&self, doc_id: &DocumentId) -> Result<(), WeftError> {
        let _guard = self.lock_writes("delete_document")?;
        let doc_dir = self.doc_dir(doc_id);
        match fs::symlink_metadata(&doc_dir) {
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(persistence_err("delete_document", e)),
        }

        // Windows does not rename a directory while a file in it is open, so wait for a flush
        // that is running and close the change log.
        let _no_flush = lock(&self.flushing);
        lock(&self.change_logs).remove(doc_id);
        lock(&self.settled).remove(doc_id);

        let pid = std::process::id();
        let counter = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let doomed = self
            .docs_dir()
            .join(format!("{doc_id}{DELETING_MARKER}{pid}.{counter}"));
        rename_with_retry("delete_document", &doc_dir, &doomed)?;

        #[cfg(unix)]
        {
            let dir = fs::File::open(self.docs_dir())
                .map_err(|e| persistence_err("delete_document", e))?;
            dir.sync_all()
                .map_err(|e| persistence_err("delete_document", e))?;
        }

        let _ = fs::remove_dir_all(&doomed);
        Ok(())
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn persistence_err(operation: &str, detail: impl std::fmt::Display) -> WeftError {
    WeftError::PersistenceError {
        operation: operation.to_string(),
        detail: detail.to_string(),
    }
}

fn read_optional_bytes(operation: &str, path: &Path) -> Result<Option<Vec<u8>>, WeftError> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(persistence_err(operation, e)),
    }
}

/// The review frontiers of a document. A damaged file reads as none, so that the document still
/// opens: what was reviewed is forgotten, and the next review writes the file again.
fn read_last_seen_map(
    path: &Path,
    operation: &str,
) -> Result<Option<BTreeMap<String, Vec<String>>>, WeftError> {
    let Some(bytes) = read_optional_bytes(operation, path)? else {
        return Ok(None);
    };
    match serde_json::from_slice(&bytes) {
        Ok(map) => Ok(Some(map)),
        Err(e) => {
            eprintln!("[weft-core] ignoring a damaged {LAST_SEEN_FILE}: {e}");
            Ok(None)
        }
    }
}

/// Executes the 8-step atomic write sequence (`Persistence-and-Transport.md` §2.1):
/// 1. `create_dir_all(parent)`
/// 2. Create same-directory unique temp file (`create_new(true)`)
/// 3. `write_all(payload)`
/// 4. `file.sync_all()` (cleaning up temp file on error)
/// 5. Explicit `drop(file)` before rename (mandatory on Windows NTFS)
/// 6. `std::fs::rename` with bounded Windows retry loop on transient `PermissionDenied`
/// 7. `#[cfg(unix)]` parent directory `sync_all()`
pub fn atomic_write(operation: &str, final_path: &Path, payload: &[u8]) -> Result<(), WeftError> {
    let parent = final_path
        .parent()
        .ok_or_else(|| persistence_err(operation, "target path has no parent directory"))?;
    fs::create_dir_all(parent).map_err(|e| persistence_err(operation, e))?;

    let file_name = final_path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| persistence_err(operation, "invalid target filename"))?;
    let pid = std::process::id();

    let mut create_attempts = 0u32;
    let (mut tmp_file, tmp_path) = loop {
        let counter = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!("{file_name}.tmp.{pid}.{counter}"));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => break (file, candidate),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && create_attempts < 16 => {
                create_attempts += 1;
            }
            Err(e) => return Err(persistence_err(operation, e)),
        }
    };

    if let Err(e) = tmp_file
        .write_all(payload)
        .and_then(|()| tmp_file.sync_all())
    {
        drop(tmp_file);
        let _ = fs::remove_file(&tmp_path);
        return Err(persistence_err(operation, e));
    }

    // Mandatory on Windows NTFS: release open file handle before calling `rename`.
    drop(tmp_file);

    if let Err(e) = rename_with_retry(operation, &tmp_path, final_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(e);
    }

    #[cfg(unix)]
    {
        let dir = fs::File::open(parent).map_err(|e| persistence_err(operation, e))?;
        dir.sync_all().map_err(|e| persistence_err(operation, e))?;
    }

    Ok(())
}

/// `fs::rename` with a bounded retry on transient Windows `PermissionDenied` (antivirus, indexer).
fn rename_with_retry(operation: &str, from: &Path, to: &Path) -> Result<(), WeftError> {
    let mut attempt = 0usize;
    loop {
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(e)
                if cfg!(windows)
                    && e.kind() == io::ErrorKind::PermissionDenied
                    && attempt < RENAME_RETRY_BACKOFFS_MS.len() =>
            {
                std::thread::sleep(std::time::Duration::from_millis(
                    RENAME_RETRY_BACKOFFS_MS[attempt],
                ));
                attempt += 1;
            }
            Err(e) => return Err(persistence_err(operation, e)),
        }
    }
}

/// Best-effort removal of `docs/*.deleting.*` directories left by an interrupted `delete_document`.
fn sweep_deleting_dirs(docs_dir: &Path) {
    let Ok(entries) = fs::read_dir(docs_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let is_dir = entry.file_type().is_ok_and(|ft| ft.is_dir());
        if is_dir
            && entry
                .file_name()
                .to_string_lossy()
                .contains(DELETING_MARKER)
        {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// Every command needs the profile, so a damaged one would lock its owner out of all their
/// documents. Weft asks for a name again instead. The new profile has a new actor id, which is
/// safe for editing any document.
fn set_aside_damaged_profile(root_dir: &Path) {
    let path = root_dir.join(LOCAL_PROFILE_FILE);
    let Ok(bytes) = fs::read(&path) else {
        return;
    };
    if serde_json::from_slice::<LocalProfile>(&bytes)
        .is_ok_and(|p| ActorId::from_str(&p.actor_id_hex).is_ok())
    {
        return;
    }
    eprintln!("[weft-core] setting a damaged {LOCAL_PROFILE_FILE} aside");
    let _ = fs::rename(&path, root_dir.join(DAMAGED_PROFILE_FILE));
}

/// Best-effort removal of orphaned `*.tmp.*` files across root, `docs/`, `<doc_id>/`, and `sync_states/`.
fn sweep_stale_temps_under(root_dir: &Path) {
    sweep_temps_in_dir(root_dir);
    let docs_dir = root_dir.join(DOCS_DIR);
    sweep_temps_in_dir(&docs_dir);

    let Ok(doc_entries) = fs::read_dir(&docs_dir) else {
        return;
    };
    for entry in doc_entries.flatten() {
        let doc_path = entry.path();
        if doc_path.is_dir() {
            sweep_temps_in_dir(&doc_path);
            sweep_temps_in_dir(&doc_path.join(SYNC_STATES_DIR));
        }
    }
}

fn sweep_temps_in_dir(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if let Ok(ft) = entry.file_type() {
            if ft.is_file() && entry.file_name().to_string_lossy().contains(".tmp.") {
                let _ = fs::remove_file(path);
            }
        }
    }
}
