//! Taking turns on a library database across processes (R314). A second
//! DevPULSE window may run on the same library, so the library's databases
//! (the index, the chat account and profile ledgers) must not be written by
//! two windows at once. Each operation takes its database's turn: an
//! exclusive lock on a file beside it (`<database>.lock`), held while the
//! operation runs and released when the [`Turn`] drops. The standard
//! library's file locks behave the same on Windows and Linux (R315).

use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How long an operation waits for the other window's turn to end.
pub const WAIT: Duration = Duration::from_secs(3);

/// This window's turn on one database: held until dropped.
#[derive(Debug)]
pub struct Turn {
    _held: File,
}

/// The lock file beside `database`.
pub fn lock_path(database: &Path) -> PathBuf {
    let mut name = database.as_os_str().to_os_string();
    name.push(".lock");
    PathBuf::from(name)
}

/// Take `database`'s turn, waiting up to [`WAIT`] for another window's to
/// end. A turn still held after that is "busy" — said in those words, so
/// a caller never mistakes another window's work for a damaged file.
pub fn take(database: &Path) -> Result<Turn, String> {
    take_within(database, WAIT)
}

/// [`take`], waiting up to `wait`.
pub fn take_within(database: &Path, wait: Duration) -> Result<Turn, String> {
    let path = lock_path(database);
    let file = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(&path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let deadline = Instant::now() + wait;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Turn { _held: file }),
            Err(TryLockError::WouldBlock) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(TryLockError::WouldBlock) => {
                return Err(format!(
                    "busy: another DevPULSE window is using {}",
                    database.display()
                ));
            }
            Err(TryLockError::Error(e)) => return Err(format!("{}: {e}", path.display())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One turn at a time; the second waits, then says "busy"; a dropped
    /// turn frees the database.
    #[test]
    fn one_window_at_a_time() {
        let dir = std::env::temp_dir().join(format!("dpl-roots-turn-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("index.db");
        let first = take(&db).unwrap();
        let started = Instant::now();
        let second = take_within(&db, Duration::from_millis(150));
        let error = second.expect_err("held by the first");
        assert!(error.starts_with("busy"), "{error}");
        assert!(started.elapsed() >= Duration::from_millis(150), "it waited");
        drop(first);
        assert!(take_within(&db, Duration::from_millis(150)).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
