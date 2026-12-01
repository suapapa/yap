//! Application-level errors for `yap-core`.

use std::sync::{Mutex, MutexGuard, RwLock, RwLockReadGuard, RwLockWriteGuard};
use thiserror::Error;

/// Top-level error for yap-core fallible operations.
///
/// Library callers should match on variants when recovery differs by domain.
/// Opaque message variants (`Audio`, `Stt`, …) carry human-readable detail;
/// transparent `#[from]` variants preserve the underlying `std::error::Error` source.
#[derive(Debug, Error)]
pub enum AppError {
    /// Microphone / capture failures.
    #[error("Audio error: {0}")]
    Audio(String),

    /// Speech-to-text provider failures.
    #[error("STT error: {0}")]
    Stt(String),

    /// LLM polish / ask failures.
    #[error("LLM error: {0}")]
    Llm(String),

    /// Domain storage failures with a message (including lock poison on the DB).
    #[error("Storage error: {0}")]
    Storage(String),

    /// SQLite / rusqlite failures (source-preserving).
    #[error("Storage error: {0}")]
    Database(#[from] rusqlite::Error),

    /// Configuration / path / keychain message failures.
    #[error("Configuration error: {0}")]
    Config(String),

    /// JSON (de)serialization failures (source-preserving).
    #[error("Configuration error: {0}")]
    Json(#[from] serde_json::Error),

    /// Global / native hotkey setup failures.
    #[error("Hotkey error: {0}")]
    Hotkey(String),

    /// Clipboard / keyboard output failures.
    #[error("Output error: {0}")]
    Output(String),

    /// macOS permission prompts / denials.
    #[error("Permission required: {0}")]
    Permission(String),

    /// Generic network message failures.
    #[error("Network error: {0}")]
    Network(String),

    /// HTTP client failures (source-preserving).
    #[error("Network error: {0}")]
    Http(#[from] reqwest::Error),

    /// Shared mutex /rwlock poisoned.
    #[error("Internal lock poisoned: {0}")]
    LockPoisoned(&'static str),

    /// Caller cancelled an in-flight operation.
    #[error("Operation cancelled")]
    Cancelled,
}

impl AppError {
    /// Builds a [`AppError::LockPoisoned`] for a named lock.
    pub fn lock_poisoned(what: &'static str) -> Self {
        Self::LockPoisoned(what)
    }
}

/// Locks a [`Mutex`], mapping poison to [`AppError::LockPoisoned`].
///
/// # Errors
///
/// Returns [`AppError::LockPoisoned`] when another thread panicked while holding the lock.
pub fn mutex_lock<'a, T>(
    mutex: &'a Mutex<T>,
    what: &'static str,
) -> Result<MutexGuard<'a, T>, AppError> {
    mutex.lock().map_err(|_| AppError::lock_poisoned(what))
}

/// Locks a [`Mutex`], recovering the inner guard after poison and logging.
pub fn recover_mutex<'a, T>(mutex: &'a Mutex<T>, what: &'static str) -> MutexGuard<'a, T> {
    match mutex.lock() {
        Ok(guard) => guard,
        Err(poisoned) => {
            tracing::error!("{what} mutex poisoned; recovering inner value");
            poisoned.into_inner()
        }
    }
}

/// Read-locks an [`RwLock`], recovering after poison and logging.
pub fn recover_read<'a, T>(lock: &'a RwLock<T>, what: &'static str) -> RwLockReadGuard<'a, T> {
    match lock.read() {
        Ok(guard) => guard,
        Err(poisoned) => {
            tracing::error!("{what} RwLock poisoned on read; recovering inner value");
            poisoned.into_inner()
        }
    }
}

/// Write-locks an [`RwLock`], recovering after poison and logging.
pub fn recover_write<'a, T>(lock: &'a RwLock<T>, what: &'static str) -> RwLockWriteGuard<'a, T> {
    match lock.write() {
        Ok(guard) => guard,
        Err(poisoned) => {
            tracing::error!("{what} RwLock poisoned on write; recovering inner value");
            poisoned.into_inner()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::error::Error as _;

    #[test]
    fn database_from_preserves_rusqlite_source() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        let sqlite_err = conn
            .execute("SELECT * FROM missing", [])
            .expect_err("query on missing table");
        let err: AppError = sqlite_err.into();
        assert!(matches!(err, AppError::Database(_)));
        assert!(err.source().is_some());
        assert!(err.to_string().starts_with("Storage error:"));
    }

    #[test]
    fn recover_mutex_returns_inner_after_poison() {
        let mutex = Mutex::new(7_u32);
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = mutex.lock().unwrap();
            panic!("poison");
        }));
        let guard = recover_mutex(&mutex, "test");
        assert_eq!(*guard, 7);
    }
}
