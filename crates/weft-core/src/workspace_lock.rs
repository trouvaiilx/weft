//! Opening a workspace: one Weft at a time, and none that is too old for it.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::Path;

use crate::error::WeftError;
use crate::fs_store::atomic_write;

const LOCK_FILE: &str = "in-use.lock";
const FORMAT_FILE: &str = "format";

/// How this Weft keeps a workspace. It goes up when an older Weft would damage what a newer one
/// wrote. A workspace without a number is from before there was one, and is format 1.
const WORKSPACE_FORMAT: u32 = 1;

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
    /// Takes the workspace in `root_dir`, or fails with [`WeftError::WorkspaceInUse`] or
    /// [`WeftError::WorkspaceTooNew`].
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
        check_format(root_dir)?;
        Ok(Self { _file: file })
    }
}

/// Refuses a workspace of a newer format, and writes the number into one that has none. A number
/// that cannot be read or written keeps nobody from their documents.
fn check_format(root_dir: &Path) -> Result<(), WeftError> {
    let file = root_dir.join(FORMAT_FILE);
    match fs::read_to_string(&file) {
        Ok(text) if text.trim().parse().is_ok_and(|n: u32| n > WORKSPACE_FORMAT) => {
            Err(WeftError::WorkspaceTooNew)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let _ = atomic_write(
                "workspace_format",
                &file,
                format!("{WORKSPACE_FORMAT}\n").as_bytes(),
            );
            Ok(())
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_workspace_of_a_newer_weft_is_refused_and_left_alone() {
        let dir = std::env::temp_dir().join(format!("weft-format-{}", uuid::Uuid::new_v4()));
        let file = dir.join(FORMAT_FILE);
        drop(WorkspaceLock::acquire(&dir).expect("new"));
        assert_eq!(fs::read_to_string(&file).unwrap(), "1\n");

        fs::write(&file, "2\n").unwrap();
        assert_eq!(
            WorkspaceLock::acquire(&dir).err(),
            Some(WeftError::WorkspaceTooNew)
        );
        assert_eq!(fs::read_to_string(&file).unwrap(), "2\n");

        fs::write(&file, "\0\0").unwrap();
        WorkspaceLock::acquire(&dir).expect("a damaged number is no reason to stop");
        let _ = fs::remove_dir_all(&dir);
    }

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
