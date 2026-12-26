//! `.weft` files that someone opened with Weft from their file manager.
//!
//! They arrive before there is a window to show them in: as arguments of the first start, as
//! arguments of a later start (which ends and hands them over), or on macOS as an event. So they
//! wait here until the window asks for them.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use tauri::Url;

/// Webview event: files are waiting.
pub const FILES_WAITING_EVENT: &str = "weft://files-waiting";

/// Comes last when the Windows installer starts an updated Weft with the arguments of the old one,
/// whose files were opened already.
pub const AFTER_UPDATE_ARG: &str = "--after-update";

/// Files to open, in the order they were asked for.
#[derive(Default)]
pub struct WaitingFiles(Mutex<Vec<PathBuf>>);

impl WaitingFiles {
    /// Adds files, and says whether there were any.
    pub fn add(&self, files: Vec<PathBuf>) -> bool {
        let any = !files.is_empty();
        self.lock().extend(files);
        any
    }

    pub fn take(&self) -> Vec<PathBuf> {
        std::mem::take(&mut *self.lock())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<PathBuf>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The files among a program's arguments, the first of which is the program itself. Relative
/// ones are looked for in `cwd`, the folder that Weft was started in.
pub fn files_in_args(args: impl IntoIterator<Item = OsString>, cwd: &Path) -> Vec<PathBuf> {
    let args: Vec<OsString> = args.into_iter().skip(1).collect();
    if args.iter().any(|arg| arg == AFTER_UPDATE_ARG) {
        return Vec::new();
    }
    args.into_iter()
        .filter(|arg| !arg.is_empty() && !arg.to_string_lossy().starts_with('-'))
        .filter_map(
            |arg| match arg.to_str().filter(|a| a.starts_with("file:")) {
                Some(url) => file_of_url(&Url::parse(url).ok()?),
                None => Some(cwd.join(arg)),
            },
        )
        .collect()
}

/// The local file that a `file:` address names.
pub fn file_of_url(url: &Url) -> Option<PathBuf> {
    (url.scheme() == "file")
        .then(|| url.to_file_path().ok())
        .flatten()
        // `file:` alone is the topmost folder on Linux and macOS.
        .filter(|path| path.file_name().is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(args: &[&str]) -> Vec<PathBuf> {
        let cwd = Path::new(if cfg!(windows) { r"C:\notes" } else { "/notes" });
        files_in_args(args.iter().map(OsString::from), cwd)
    }

    #[test]
    fn finds_files_and_leaves_the_program_and_its_options_out() {
        let here =
            |name: &str| Path::new(if cfg!(windows) { r"C:\notes" } else { "/notes" }).join(name);
        assert!(files(&[]).is_empty());
        assert!(files(&["weft.weft"]).is_empty());
        assert!(files(&["weft", "plan.weft", AFTER_UPDATE_ARG]).is_empty());
        assert_eq!(
            files(&["weft", "--quiet", "", "my plan.weft", "-psn_0_1", "b.weft"]),
            [here("my plan.weft"), here("b.weft")]
        );
    }

    #[test]
    fn takes_whole_paths_and_file_addresses_as_they_are() {
        let (path, url, top) = if cfg!(windows) {
            (r"D:\a b.weft", "file:///D:/a%20b.weft", "file:///D:/")
        } else {
            ("/media/a b.weft", "file:///media/a%20b.weft", "file:///")
        };
        assert_eq!(files(&["weft", path, url]), [Path::new(path); 2]);
        assert!(files(&["weft", "file:", top]).is_empty());
        assert_eq!(
            file_of_url(&Url::parse("https://a.b/c.weft").unwrap()),
            None
        );
    }

    #[test]
    fn hands_each_file_over_once_and_in_order() {
        let waiting = WaitingFiles::default();
        assert!(!waiting.add(vec![]));
        assert!(waiting.add(vec!["a".into()]));
        assert!(waiting.add(vec!["b".into()]));
        assert_eq!(waiting.take(), [Path::new("a"), Path::new("b")]);
        assert!(waiting.take().is_empty());
    }
}
