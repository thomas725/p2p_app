//! Test-support helpers for p2p_app integration tests.
//!
//! This crate is test-only support code and is not part of the production app.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::panic_in_result_fn,
    clippy::unreachable,
    clippy::todo,
    clippy::unimplemented
)]

use std::sync::{Mutex, OnceLock};
use tempfile::TempDir;

/// Acquire this lock before opening a `SQLite` DB in tests.
pub fn test_db_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

/// Run a test closure with an isolated temp database.
pub fn with_test_db(f: impl FnOnce()) {
    let _guard = test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("test.db");
    p2p_app::db::set_db_url(db_path.to_str().unwrap());
    p2p_app::db::init_database().unwrap();
    f();
    p2p_app::db::release_db_lock();
    p2p_app::db::reset_db_url();
}
