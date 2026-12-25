//! One Weft at a time per workspace.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::Path;

use crate::error::WeftError;

const LOCK_FILE: &str = "in-use.lock";

/// Held for as long as a workspace is open.
///
/// Two copies of Weft on one workspace would each keep its documents in memory and write them
/// over the other's, and both would number their edits as the same actor, which Automerge cannot
/// merge. The operating system lets go of the lock when the process ends, however it ends, so a
/// crash leaves nothing to clean up.
#[derive(Debug)]
pub struct WorkspaceLock {
    _file: File,
}

impl WorkspaceLock {
    /// Takes the workspace in `root_dir`, or fails with [`WeftError::WorkspaceInUse`].
    pub fn acquire(root_dir: &Path) -> Result<Self, WeftError> {
        let failed = |e: io::Error| WeftError::PersistenceError {
            operation: "open_workspace".to_string(),
            detail: e.to_string(),
        };
        fs::create_dir_all(root_dir).map_err(failed)?;
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(root_dir.join(LOCK_FILE))
            .map_err(failed)?;
        match file.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Err(WeftError::WorkspaceInUse),
            // Some network drives have no locks. Weft worked there before it asked for one.
            Err(TryLockError::Error(e)) if e.kind() == io::ErrorKind::Unsupported => {}
            Err(TryLockError::Error(e)) => return Err(failed(e)),
        }
        Ok(Self { _file: file })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_workspace_is_free_again_once_let_go() {
        let dir = std::env::temp_dir().join(format!("weft-lock-{}", uuid::Uuid::new_v4()));
        let held = WorkspaceLock::acquire(&dir).expect("free");
        assert_eq!(
            WorkspaceLock::acquire(&dir).err(),
            Some(WeftError::WorkspaceInUse)
        );
        drop(held);
        WorkspaceLock::acquire(&dir).expect("free again");
        let _ = fs::remove_dir_all(&dir);
    }
}
