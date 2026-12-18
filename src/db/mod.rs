//! Database connection and identity key management
//!
//! This module manages `SQLite` connections. To avoid connection overhead,
//! a single connection is established and reused for the lifetime of the application.
//! While this is not suitable for high-concurrency scenarios, it's appropriate for
//! this single-threaded TUI application.
//!
//! For future multi-threaded use, consider using r2d2 connection pooling.

use crate::generated::columns::SCHEMA_ENTRIES;
use crate::generated::models_queryable::Identity;
use crate::generated::schema::identities::dsl::identities;
use color_eyre::eyre::{Context, eyre};
use diesel::{
    Connection as _, QueryDsl, RunQueryDsl as _, SelectableHelper as _, SqliteConnection,
};
use diesel_migrations::MigrationHarness;
use std::cell::RefCell;
use std::sync::OnceLock;

pub use crate::MIGRATIONS;

thread_local! {
    /// Database path for the current thread.
    ///
    /// Each test (and each runtime task) runs on its own OS thread, so storing the
    /// URL here — instead of a process-global variable or a `DATABASE_URL` env var —
    /// keeps callers fully isolated: no test can observe or stomp another test's
    /// database. The FRB/mobile entry points set this once on their worker thread.
    static DB_URL: RefCell<Option<String>> = const { RefCell::new(None) };

    /// Per-thread directory owning every auto-selected test database file.
    /// Dropped when the test thread ends, so repeated `cargo test` runs do not
    /// accumulate thousands of orphaned `.db` files in the system temp dir.
    #[cfg(test)]
    static TEST_DB_DIR: RefCell<Option<TestDbDir>> = const { RefCell::new(None) };
}

/// Owner of one thread's auto-selected test databases.
///
/// `unique_test_db_path` places each fresh per-thread SQLite file inside a
/// dedicated directory held here. When the test thread terminates, [`Drop`]
/// removes that directory and all of its files. The isolation scheme (pid +
/// thread id in the name, and a per-selection counter) is unchanged; this only
/// adds cleanup so test runs are idempotent on disk.
#[cfg(test)]
struct TestDbDir(std::path::PathBuf);

#[cfg(test)]
impl Drop for TestDbDir {
    fn drop(&mut self) {
        // Best-effort: a crashed process leaves the dir for the OS temp cleaner,
        // but a normal test thread exit removes every file it created.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Process-wide primary database URL.
///
/// `get_database_url` is called from many threads (the tokio swarm handler, the
/// FRB worker thread, etc.) and tokio tasks migrate between worker threads, so a
/// thread-local URL alone would force every thread to independently re-run DB
/// selection and lock its own `sqlite_N.db`. We cache the selected URL here so the
/// application reuses a single database across all threads.
#[cfg(not(test))]
static PRIMARY_DB_URL: OnceLock<std::sync::Mutex<Option<String>>> = OnceLock::new();

/// The process-wide primary database URL, if one has been selected.
#[cfg(not(test))]
fn primary_db_url() -> Option<String> {
    PRIMARY_DB_URL
        .get()
        .and_then(|m| m.lock().ok().and_then(|g| g.clone()))
}

/// The process-wide primary database URL is not tracked in test builds.
#[cfg(test)]
const fn primary_db_url() -> Option<String> {
    None
}

#[cfg(not(test))]
fn set_primary_db_url(url: String) {
    let slot = PRIMARY_DB_URL.get_or_init(|| std::sync::Mutex::new(None));
    if let Ok(mut g) = slot.lock() {
        *g = Some(url);
    }
}

/// Override the database path for the current thread.
///
/// Preferred over any global/env mechanism: it cannot race with other threads
/// and keeps tests independent of each other.
#[cfg(test)]
pub fn set_db_url(url: &str) {
    DB_URL.with(|u| *u.borrow_mut() = Some(url.to_string()));
    crate::nickname::clear_display_names();
}

/// Production (non-test) override: set both the thread-local and the shared
/// primary URL so every thread in the process converges on the same database.
///
/// Claims a PID lock file for the requested path (and, if another live process
/// already owns it, diverges to a process-unique variant) so two app instances
/// — e.g. the Flutter desktop app and the TUI — never open the same database,
/// share one identity/peer id, or contend on the same SQLite file.
#[cfg(not(test))]
pub fn set_db_url(url: &str) {
    let actual = claim_db_url_with_lock(url);
    DB_URL.with(|u| *u.borrow_mut() = Some(actual.clone()));
    set_primary_db_url(actual);
    crate::nickname::clear_display_names();
}

/// Test-only reset: drop the thread-local URL and clear cached display names.
#[cfg(test)]
pub fn reset_db_url() {
    DB_URL.with(|u| *u.borrow_mut() = None);
    crate::nickname::clear_display_names();
}

/// Production (non-test) reset: drop the thread-local URL and release the
/// lock file so another instance may reclaim the database.
#[cfg(not(test))]
pub fn reset_db_url() {
    if let Some(url) = DB_URL.with(|u| u.borrow().clone()) {
        let _ = std::fs::remove_file(format!("{url}.lock"));
    }
    DB_URL.with(|u| *u.borrow_mut() = None);
    if let Some(slot) = PRIMARY_DB_URL.get()
        && let Ok(mut g) = slot.lock()
    {
        *g = None;
    }
    crate::nickname::clear_display_names();
}

thread_local! {
    /// Per-thread count of test-DB auto-selections, so each selection (after a
    /// `reset_db_url`) yields a fresh file rather than reusing stale data.
    #[cfg(test)]
    static TEST_DB_SELECTION_COUNTER: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// The auto-selected test database path for the current thread.
///
/// Tests never share a database across processes or threads: the directory and
/// file name embed the process id and this thread's unique id, so the lib, bin,
/// and integration test targets racing under `cargo test --all-features` — and
/// any test threads within them — each get their own `SQLite` file. This
/// eliminates the old behaviour of scanning the shared working directory for
/// `.db`/`.lock` files, which let parallel processes delete each other's live
/// lock files and then select the same database. The per-thread counter keeps
/// each fresh selection (after `reset_db_url`) on a brand-new file, so no test
/// ever sees rows left over from an earlier test on the same thread.
///
/// Every file lives inside a per-thread [`TestDbDir`] that is removed when the
/// thread ends. The old flat-file layout leaked thousands of databases into the
/// system temp dir (enough to fill a disk after a few full test runs); the guard
/// makes repeated runs idempotent without changing the isolation guarantees.
#[cfg(test)]
fn unique_test_db_path() -> String {
    let pid = std::process::id();
    let tid = format!("{:?}", std::thread::current().id());
    let dir = TEST_DB_DIR.with(|slot| {
        let mut slot = slot.borrow_mut();
        let owner = slot.get_or_insert_with(|| {
            let path = std::env::temp_dir().join(format!("p2p-chat-test-{pid}-{tid}"));
            // A prior process killed before its thread-local guard ran may have
            // left files behind under a reused pid/thread-id pair. Start clean
            // so no stale rows leak into this run. If creation fails, the
            // subsequent connection surfaces the error; do not panic here.
            let _ = std::fs::remove_dir_all(&path);
            let _ = std::fs::create_dir_all(&path);
            TestDbDir(path)
        });
        owner.0.clone()
    });
    let n = TEST_DB_SELECTION_COUNTER.with(|c| {
        let current = c.get();
        c.set(current.saturating_add(1));
        current
    });
    dir.join(format!("db-{n}.db"))
        .to_string_lossy()
        .into_owned()
}

/// Establish a connection to the `SQLite` database and run pending migrations.
///
/// Uses the per-thread database URL set via [`set_db_url`] (or the default
/// auto-selected database when none is set). Because the URL is per-thread,
/// each test (and each runtime task) opens its own database file, so concurrent
/// connections never race on the same migrations table.
///
/// # Returns
/// A new `SqliteConnection` with all migrations applied, or an error if connection/migration fails
///
/// # Errors
/// - If database file cannot be found or created
/// - If migrations fail to execute
pub fn sqlite_connect() -> color_eyre::Result<SqliteConnection> {
    static PANIC_HOOK_SET: OnceLock<()> = OnceLock::new();
    static MIGRATION_LOCK: OnceLock<std::sync::Mutex<()>> = OnceLock::new();

    let db_path = get_database_url();

    // Register cleanup on panic (to ensure the lock file is released on crash)
    let () = PANIC_HOOK_SET.get_or_init(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            crate::logging::p2plog_debug(format!("[DB] panic: {info}"));
            if let Some(db_path) = DB_URL.with(|u| u.borrow().clone()) {
                let lock_path = format!("{db_path}.lock");
                let _ = std::fs::remove_file(&lock_path);
                crate::logging::p2plog_debug(format!("[DB] released lock on panic: {lock_path}"));
            }
            prev(info);
        }));
    });

    // Ensure the parent directory exists before opening the database.
    // SQLite creates missing files but not missing directories, which breaks
    // first launch on Android where the app `databases` folder doesn't exist yet.
    if let Some(parent) = std::path::Path::new(&db_path).parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .wrap_err_with(|| format!("Error creating directory {}", parent.display()))?;
    }

    let mut conn = SqliteConnection::establish(&db_path)
        .wrap_err_with(|| format!("Error connecting to {db_path}"))?;

    // At-rest encryption (opt-in `db-encryption` feature, SQLCipher). The key is
    // derived from the configured mode; modes that need user input (passphrase,
    // OS keychain) fall back to identity-derived when the input is unavailable
    // at connection time. Plain-text mode sets no key (only meaningful without
    // the feature, where stock SQLite is used).
    #[cfg(feature = "db-encryption")]
    {
        use crate::db_encryption::{self, DbEncryptionMode};
        let mut config = db_encryption::load_config(&db_path);
        if config.mode == DbEncryptionMode::PlainText {
            config.mode = DbEncryptionMode::IdentityDerived;
        }
        let identity_secret = db_encryption::ensure_identity_key(&db_path);
        let passphrase = get_db_passphrase();
        #[cfg(feature = "db-encryption")]
        let keychain: &dyn db_encryption::Keychain =
            if config.mode == db_encryption::DbEncryptionMode::OsKeychain {
                // Leak a long-lived keychain handle; it is small and lives for the
                // process. Avoids needing a generic over the connection function.
                Box::leak(Box::new(db_encryption::OsKeychain::new(
                    "p2p-chat", "db-key",
                )))
            } else {
                &db_encryption::UnavailableKeychain {}
            };
        #[cfg(not(feature = "db-encryption"))]
        let keychain: &dyn db_encryption::Keychain = &db_encryption::UnavailableKeychain {};
        let key = db_encryption::derive_key(
            &config,
            Some(&identity_secret),
            passphrase.as_deref(),
            keychain,
        )
        .ok()
        .flatten()
        .unwrap_or_else(|| db_encryption::derive_identity_key(&identity_secret));
        let pragma = format!("PRAGMA key = {}", db_encryption::pragma_key_hex(&key));
        diesel::sql_query(&pragma).execute(&mut conn).ok();
    }

    // Set busy timeout so we retry instead of getting "database is locked"
    diesel::sql_query("PRAGMA busy_timeout = 5000")
        .execute(&mut conn)
        .ok();

    // Run migrations first to create tables, then ensure columns that may be
    // missing from older schemas. Serialized process-wide: concurrent first
    // connects (swarm task + FRB worker, parallel tests sharing one file)
    // would otherwise race the migration list and fail with duplicate-column
    // errors when both apply the same ALTER TABLE.
    let _migration_guard = MIGRATION_LOCK
        .get_or_init(|| std::sync::Mutex::new(()))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    conn.run_pending_migrations(MIGRATIONS)
        .map_err(|e| eyre!(format!("Error executing migrations on {db_path}: {e}")))?;

    ensure_columns(&mut conn);

    Ok(conn)
}

/// Initialize the database once at startup.
/// Logs the database path and local peer ID.
/// Returns the connection for use by the application.
///
/// This should be called once at application startup before any other DB operations.
///
/// # Errors
/// Returns an error if the database cannot be connected to or migrations fail.
pub fn init_database() -> color_eyre::Result<SqliteConnection> {
    let db_path = get_database_url();
    #[cfg(feature = "db-encryption")]
    {
        let _ = crate::db_encryption::migrate_plaintext_to_encrypted(&db_path);
    }
    let conn = sqlite_connect()?;

    // Log startup info once
    crate::logging::p2plog_info(format!("[Startup] Database: {db_path}"));
    if let Ok(id) = get_local_peer_id() {
        crate::logging::p2plog_info(format!("[Startup] Local peer ID: {id}"));
    }

    Ok(conn)
}

/// Ensures all columns exist in the database schema.
/// This is needed because `SQLite` doesn't support "ADD COLUMN IF NOT EXISTS".
/// We check each table/column pair and add missing ones.
///
/// This handles legacy databases created before certain columns were added.
fn ensure_columns(conn: &mut SqliteConnection) {
    use diesel::RunQueryDsl;
    use diesel::sql_query;

    for (table, column, col_type) in SCHEMA_ENTRIES {
        let sql = format!("ALTER TABLE {table} ADD COLUMN {column} {col_type}");
        match sql_query(&sql).execute(conn) {
            Ok(_) => {
                crate::logging::p2plog_debug(format!("[DB] added {column} to table {table}"));
            }
            Err(e) => {
                // SQLite has no "ADD COLUMN IF NOT EXISTS". The common/expected failure modes
                // are "duplicate column name" (already exists) or "no such table" (fresh DB).
                // Don't spam logs for expected cases.
                let msg = e.to_string();
                if msg.contains("duplicate column name") || msg.contains("no such table") {
                    continue;
                }
                crate::logging::p2plog_debug(format!(
                    "[DB] failed to add column {column} to table {table}: {msg}"
                ));
            }
        }
    }
}

mod lock;
#[cfg(not(test))]
use lock::{claim_db_url_with_lock, find_or_create_unused_db};

/// Get the database URL for the current thread.
///
/// Returns the URL set via [`set_db_url`], or auto-selects a unique database
/// when none has been set. Because the URL is per-thread, this is isolated
/// across tests and runtime tasks.
#[must_use]
pub fn get_database_url() -> String {
    if let Some(url) = DB_URL.with(|u| u.borrow().clone()) {
        return url;
    }

    // Tests auto-select a per-thread database in the system temp dir (see
    // `unique_test_db_path`) and cache it in the thread-local, so repeated calls
    // within a test resolve to the same file. Test processes never scan the
    // working directory or race on shared lock files, so the parallel test
    // targets under `cargo test --all-features` stay independent. Production
    // reuses the single primary database shared across all threads (set via
    // `set_db_url` or on first selection).
    #[cfg(test)]
    {
        let url = unique_test_db_path();
        DB_URL.with(|u| *u.borrow_mut() = Some(url.clone()));
        url
    }

    #[cfg(not(test))]
    {
        if let Some(url) = primary_db_url() {
            return url;
        }
        let slot = PRIMARY_DB_URL.get_or_init(|| std::sync::Mutex::new(None));
        let mut guard = slot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(url) = guard.clone() {
            return url;
        }
        let url = find_or_create_unused_db().unwrap_or_else(|_| "sqlite.db".to_owned());
        *guard = Some(url.clone());
        url
    }
}

/// Release the database lock file by deleting the .lock file.
/// Called on normal exit to clean up the lock file.
pub fn release_db_lock() {
    // The URL is thread-local, but shutdown may run on a different thread than
    // the one that selected/set it (e.g. an FRB stop call on a thread-pool
    // worker). Fall back to the process-wide primary URL so the lock for the
    // real database is released wherever the release happens.
    let db_path = DB_URL.with(|u| u.borrow().clone()).or_else(primary_db_url);
    if let Some(db_path) = db_path {
        let lock_path = format!("{db_path}.lock");
        if std::path::Path::new(&lock_path).exists() && std::fs::remove_file(&lock_path).is_ok() {
            crate::logging::p2plog_debug(format!("[DB] released lock on exit: {lock_path}"));
        }
    }
}

/// Load or generate the libp2p identity keypair.
///
/// Checks the database for an existing identity. If found, deserializes and returns it.
/// If no valid identity exists, generates a new Ed25519 keypair, persists it, and returns it.
///
/// A freshly generated keypair is only returned after it is durably stored, so the
/// derived peer ID is stable across restarts even if the DB write is slow or fails.
///
/// # Errors
/// Returns an error if the database connection fails or the identity cannot be
/// generated and persisted.
pub fn get_libp2p_identity() -> color_eyre::Result<libp2p_identity::Keypair> {
    let conn = &mut sqlite_connect()?;
    if let Ok(rows) = identities.select(Identity::as_select()).load(conn) {
        for row in rows {
            match libp2p_identity::Keypair::from_protobuf_encoding(&row.key) {
                Ok(i) => {
                    return Ok(i);
                }
                Err(e) => {
                    #[cfg(feature = "tracing")]
                    tracing::error!("invalid identity stored: {row:?} - {e}");
                    #[cfg(not(feature = "tracing"))]
                    let _ = e;
                }
            }
        }
    }
    #[cfg(feature = "tracing")]
    tracing::warn!("no valid identity found in database, generating and storing new one");
    let keypair = libp2p_identity::Keypair::generate_ed25519();
    let key = keypair
        .to_protobuf_encoding()
        .map_err(|e| color_eyre::eyre::eyre!("failed to encode new identity: {e}"))?;
    let new_identity = crate::generated::models_insertable::NewIdentity {
        key,
        last_tcp_port: None,
        last_quic_port: None,
        self_nickname: None,
        account_key: None,
    };
    let identity = diesel::insert_into(crate::generated::schema::identities::table)
        .values(&new_identity)
        .returning(Identity::as_returning())
        .get_result(conn)
        .map_err(|e| color_eyre::eyre::eyre!("failed to persist new identity: {e}"))?;
    #[cfg(feature = "tracing")]
    tracing::info!("inserted new identity: {identity:?}");
    #[cfg(not(feature = "tracing"))]
    let _ = identity;
    Ok(keypair)
}

/// Get the local peer ID from the stored identity.
///
/// # Errors
/// Returns an error if the identity cannot be loaded or generated.
pub fn get_local_peer_id() -> color_eyre::Result<libp2p::PeerId> {
    let keypair = get_libp2p_identity()?;
    Ok(keypair.public().to_peer_id())
}

/// The local peer ID when an identity is already stored, without generating one.
///
/// Read paths that must recognise (and skip) this install's own device use this
/// instead of [`get_local_peer_id`]: listing peers must never provision an
/// identity as a side effect.
#[must_use]
pub fn existing_local_peer_id() -> Option<libp2p::PeerId> {
    let mut conn = sqlite_connect().ok()?;
    let rows = identities
        .select(Identity::as_select())
        .load::<Identity>(&mut conn)
        .ok()?;
    rows.into_iter().find_map(|row| {
        libp2p_identity::Keypair::from_protobuf_encoding(&row.key)
            .ok()
            .map(|keypair| keypair.public().to_peer_id())
    })
}

/// Process-wide database passphrase (for at-rest encryption passphrase mode).
static DB_PASSPHRASE: std::sync::OnceLock<std::sync::Mutex<Option<String>>> =
    std::sync::OnceLock::new();

fn db_passphrase_slot() -> &'static std::sync::Mutex<Option<String>> {
    DB_PASSPHRASE.get_or_init(|| std::sync::Mutex::new(None))
}

/// Set the database passphrase used when opening an encrypted database in
/// passphrase mode. Must be called before `sqlite_connect`.
pub fn set_db_passphrase(passphrase: &str) {
    if let Ok(mut g) = db_passphrase_slot().lock() {
        *g = Some(passphrase.to_string());
    }
}

/// Read the current database passphrase, if any.
#[must_use]
pub fn get_db_passphrase() -> Option<String> {
    db_passphrase_slot().lock().ok().and_then(|g| g.clone())
}

/// Clear the stored passphrase (test helper / logout).
pub fn reset_db_passphrase() {
    if let Ok(mut g) = db_passphrase_slot().lock() {
        *g = None;
    }
}

#[cfg(test)]
#[path = "../../tests/unit/unit_db.rs"]
mod tests;
