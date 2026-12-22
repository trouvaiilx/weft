//! The per-document change log: edits written before they are sent to a collaborator, so that a
//! crash cannot take back what someone else already has (`ADR-0011` §9).
//!
//! `docs/<doc_id>/changes.log` holds what the document has gained since `doc.automerge` was
//! last written. It starts with the bytes `WFL1` and the 8-byte [`BaseId`] of that file, and a
//! log that belongs to any other `doc.automerge` is ignored: either a save was interrupted
//! before it emptied the log, and the document holds these changes already, or something else,
//! such as an older build, wrote the document since. Records follow, one after another:
//!
//! | Bytes | Field |
//! |---|---|
//! | 4 | Length of the changes, unsigned big-endian, not zero |
//! | 8 | FNV-1a 64 of the changes, big-endian |
//! | n | Encoded Automerge changes |
//!
//! A crash can leave the last record cut short. Reading stops at the first record that is not
//! whole, and opening the log to write cuts it off there. That loses nothing a collaborator
//! has: a change is sent only once its record is complete and flushed.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read as _, Seek as _, SeekFrom, Write as _};
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

const MAGIC: &[u8; 4] = b"WFL1";
/// Bytes before the first record, and before the changes in each record.
const HEADER: usize = 12;
/// How much of a document [`BaseId::of`] looks at.
const BASE_PREFIX: usize = 64;

/// Which saved document a log extends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BaseId([u8; 8]);

impl BaseId {
    /// Identifies a document by its length and first bytes, which is enough because Automerge
    /// starts a saved document with a checksum of the rest.
    pub(crate) fn of(document: &[u8]) -> Self {
        let mut id = document[..document.len().min(BASE_PREFIX)].to_vec();
        id.extend_from_slice(&(document.len() as u64).to_be_bytes());
        Self(fnv1a(&id).to_be_bytes())
    }

    /// The same for a document on disk, without reading all of it.
    pub(crate) fn of_file(path: &Path) -> io::Result<Self> {
        let file = File::open(path)?;
        let length = file.metadata()?.len();
        let mut id = Vec::with_capacity(BASE_PREFIX + 8);
        file.take(BASE_PREFIX as u64).read_to_end(&mut id)?;
        id.extend_from_slice(&length.to_be_bytes());
        Ok(Self(fnv1a(&id).to_be_bytes()))
    }
}

/// An open change log.
#[derive(Debug)]
pub(crate) struct ChangeLog {
    file: File,
    state: Mutex<State>,
}

#[derive(Debug)]
struct State {
    base: BaseId,
    /// Where the next record goes: the end of the last whole one, or 0 in an empty log.
    end: u64,
    /// Counts records written, and how many of them are known to survive a power loss.
    written: u64,
    flushed: u64,
}

impl ChangeLog {
    /// Opens or creates the log at `path` for the document `base`, keeping the whole records an
    /// earlier run left for it.
    pub(crate) fn open(path: &Path, base: BaseId) -> io::Result<Self> {
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        let end = records(&bytes, base).last().map_or(0, |r| r.end) as u64;
        if end < bytes.len() as u64 {
            file.set_len(end)?;
        }
        Ok(Self {
            file,
            state: Mutex::new(State {
                base,
                end,
                // The earlier run may not have flushed them.
                written: 1,
                flushed: 0,
            }),
        })
    }

    /// Adds one record. It survives the app crashing from here on, and a power loss once
    /// [`Self::flush`] has returned.
    pub(crate) fn append(&self, changes: &[u8]) -> io::Result<()> {
        if changes.is_empty() {
            return Ok(());
        }
        let length = u32::try_from(changes.len())
            .map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
        let mut state = self.state();
        let mut record = Vec::with_capacity(2 * HEADER + changes.len());
        if state.end == 0 {
            record.extend_from_slice(MAGIC);
            record.extend_from_slice(&state.base.0);
        }
        record.extend_from_slice(&length.to_be_bytes());
        record.extend_from_slice(&fnv1a(changes).to_be_bytes());
        record.extend_from_slice(changes);

        // A failed write leaves `end` alone, so the next record overwrites what it left.
        let mut file = &self.file;
        file.seek(SeekFrom::Start(state.end))?;
        file.write_all(&record)?;
        state.end += record.len() as u64;
        state.written += 1;
        Ok(())
    }

    /// Empties the log, which from now on extends the document `base`: that one was just written
    /// and holds everything the log held.
    pub(crate) fn restart(&self, base: BaseId) {
        let mut state = self.state();
        if state.end > 0 {
            // Should this fail, the old records do no harm. They are ignored until the next one
            // is written over them, and Automerge skips changes it already has.
            let _ = self.file.set_len(0);
        }
        state.base = base;
        state.end = 0;
    }

    /// Waits until every record written so far is on the disk itself. Other calls are not held
    /// up meanwhile; the caller makes sure that two flushes do not run at once.
    pub(crate) fn flush(&self) -> io::Result<()> {
        let written = {
            let state = self.state();
            if state.flushed == state.written {
                return Ok(());
            }
            state.written
        };
        self.file.sync_data()?;
        self.state().flushed = written;
        Ok(())
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// The changes the log at `path` adds to the document `base`, oldest first and joined; nothing
/// without a log for it.
pub(crate) fn read_changes(path: &Path, base: BaseId) -> io::Result<Vec<u8>> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    Ok(records(&bytes, base).fold(Vec::new(), |mut out, record| {
        out.extend_from_slice(record.changes);
        out
    }))
}

struct Record<'a> {
    changes: &'a [u8],
    /// Offset just past this record.
    end: usize,
}

/// The records of a log for `base`, up to the first that is cut short or damaged.
fn records(bytes: &[u8], base: BaseId) -> impl Iterator<Item = Record<'_>> {
    let ours = bytes.starts_with(MAGIC) && bytes[MAGIC.len()..].starts_with(&base.0);
    let mut at = if ours { HEADER } else { bytes.len() };
    std::iter::from_fn(move || {
        let header = bytes.get(at..at + HEADER)?;
        let (length, sum) = header.split_at(4);
        let length = u32::from_be_bytes(length.try_into().ok()?) as usize;
        let start = at + HEADER;
        let end = start.checked_add(length)?;
        let changes = bytes.get(start..end)?;
        if length == 0 || fnv1a(changes).to_be_bytes() != sum {
            return None;
        }
        at = end;
        Some(Record { changes, end })
    })
}

/// FNV-1a 64: enough to notice a record that was only partly written.
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    struct TempLog(PathBuf);

    impl TempLog {
        fn new() -> Self {
            Self(std::env::temp_dir().join(format!("weft-log-{}", uuid::Uuid::new_v4())))
        }
    }

    impl Drop for TempLog {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    #[test]
    fn a_missing_log_reads_as_nothing() {
        let base = BaseId::of(b"document");
        assert_eq!(read_changes(&TempLog::new().0, base).expect("read"), b"");
    }

    #[test]
    fn a_document_has_the_same_id_in_memory_and_on_disk() {
        for document in [&b""[..], b"short", &[7; 64], &[7; 65], &[7; 500]] {
            let path = TempLog::new();
            fs::write(&path.0, document).expect("write");
            let on_disk = BaseId::of_file(&path.0).expect("id");
            assert_eq!(on_disk, BaseId::of(document));
            assert_ne!(on_disk, BaseId::of(&[document, b"+"].concat()));
        }
    }

    #[test]
    fn records_are_read_back_in_order_for_their_document_only() {
        let path = TempLog::new();
        let (old, new) = (BaseId::of(b"old"), BaseId::of(b"new"));
        let log = ChangeLog::open(&path.0, old).expect("open");
        for part in [&b"one"[..], b"", b"two"] {
            log.append(part).expect("append");
        }
        assert_eq!(read_changes(&path.0, old).expect("read"), b"onetwo");
        assert_eq!(read_changes(&path.0, new).expect("read"), b"");
        log.flush().expect("flush");
        log.restart(new);
        assert_eq!(read_changes(&path.0, new).expect("read"), b"");
        log.append(b"three").expect("append");
        assert_eq!(read_changes(&path.0, new).expect("read"), b"three");
        assert_eq!(read_changes(&path.0, old).expect("read"), b"");
        drop(log);

        // Opened for another document, it starts empty.
        let log = ChangeLog::open(&path.0, old).expect("open");
        log.append(b"four").expect("append");
        assert_eq!(read_changes(&path.0, old).expect("read"), b"four");
    }

    /// Whatever a crash leaves at the end, the records before it survive, and what is written
    /// after a restart can be read.
    #[test]
    fn a_torn_end_is_dropped_and_written_over() {
        let base = BaseId::of(b"document");
        let whole = TempLog::new();
        let log = ChangeLog::open(&whole.0, base).expect("open");
        log.append(b"first").expect("append");
        let first = fs::metadata(&whole.0).expect("size").len() as usize;
        log.append(b"second").expect("append");
        let bytes = fs::read(&whole.0).expect("read");

        let mut torn: Vec<Vec<u8>> = (first..bytes.len()).map(|n| bytes[..n].to_vec()).collect();
        // The length arrived but not the data, or the file grew without either.
        let mut hollow = bytes.clone();
        hollow[first + HEADER..].fill(0);
        torn.push(hollow);
        torn.push([&bytes[..first], &[0u8; 64]].concat());
        for left in torn {
            let path = TempLog::new();
            fs::write(&path.0, &left).expect("write");
            assert_eq!(read_changes(&path.0, base).expect("read"), b"first");
            let log = ChangeLog::open(&path.0, base).expect("open");
            log.append(b"+").expect("append");
            assert_eq!(read_changes(&path.0, base).expect("read"), b"first+");
        }
    }
}
