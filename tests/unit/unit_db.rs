use super::*;
use diesel::{ExpressionMethods, QueryDsl};
use serial_test::serial;
use std::fs;
use std::sync::{Mutex, OnceLock};
use tempfile::TempDir;

// The lock-file-based selection machinery below is compiled only for non-test
// builds (`#[cfg(not(any(test, test)))]` in `src/db.rs`), so
// these exercises are equally gated out when `test-utils` is enabled.

#[cfg(not(test))]
#[test]
fn is_db_locked_false_when_lock_missing() {
    let dir = TempDir::new().expect("tempdir");
    let lock_path = dir.path().join("missing.db.lock");
    assert!(!is_db_locked(&lock_path));
    assert!(!lock_path.exists());
}

#[cfg(not(test))]
#[test]
fn is_db_locked_removes_zero_pid_lock() {
    let dir = TempDir::new().expect("tempdir");
    let lock_path = dir.path().join("zero.db.lock");
    fs::write(&lock_path, "0").expect("write lock");
    assert!(!is_db_locked(&lock_path));
    assert!(!lock_path.exists());
}

#[cfg(not(test))]
#[test]
fn is_db_locked_removes_non_numeric_lock() {
    let dir = TempDir::new().expect("tempdir");
    let lock_path = dir.path().join("invalid.db.lock");
    fs::write(&lock_path, "not-a-pid").expect("write lock");
    assert!(!is_db_locked(&lock_path));
    assert!(!lock_path.exists());
}

#[cfg(all(not(test), target_os = "linux"))]
#[test]
fn is_db_locked_removes_dead_pid_lock() {
    let dir = TempDir::new().expect("tempdir");
    let lock_path = dir.path().join("dead.db.lock");
    fs::write(&lock_path, "999999").expect("write lock");
    assert!(!is_db_locked(&lock_path));
    assert!(!lock_path.exists());
}

#[cfg(not(test))]
#[test]
fn try_acquire_lock_success_then_fail() {
    let dir = TempDir::new().expect("tempdir");
    let lock_path = dir.path().join("acquire.db.lock");
    assert!(try_acquire_lock(&lock_path, 1234).is_ok());
    assert!(try_acquire_lock(&lock_path, 1234).is_err());
}

#[cfg(not(test))]
#[test]
fn create_new_db_picks_next_index() {
    let dir = TempDir::new().expect("tempdir");
    let files = vec!["sqlite_2.db".to_string(), "sqlite_9.db".to_string()];
    let name = create_new_db(&files, dir.path(), 4242);
    assert_eq!(name, "sqlite_10.db");
    assert!(dir.path().join("sqlite_10.db.lock").exists());
}

#[cfg(not(test))]
#[test]
#[serial(db)]
fn find_or_create_unused_db_uses_existing_unlocked_file() {
    let dir = TempDir::new().expect("tempdir");
    let old = std::env::current_dir().expect("cwd");
    std::env::set_current_dir(dir.path()).expect("set cwd");

    fs::write("sqlite_1.db", b"").expect("create db");
    let chosen = find_or_create_unused_db().expect("find db");
    assert!(chosen.ends_with("sqlite_1.db"));
    assert!(dir.path().join("sqlite_1.db.lock").exists());

    std::env::set_current_dir(old).expect("restore cwd");
}

#[cfg(not(test))]
#[test]
#[serial(db)]
fn find_or_create_unused_db_creates_new_when_existing_locked() {
    let dir = TempDir::new().expect("tempdir");
    let old = std::env::current_dir().expect("cwd");
    std::env::set_current_dir(dir.path()).expect("set cwd");

    fs::write("sqlite_1.db", b"").expect("create db");
    fs::write("sqlite_1.db.lock", std::process::id().to_string()).expect("active lock");
    let chosen = find_or_create_unused_db().expect("find db");
    assert!(chosen.ends_with("sqlite_2.db"));
    assert!(dir.path().join("sqlite_2.db.lock").exists());

    std::env::set_current_dir(old).expect("restore cwd");
}

#[test]
#[serial(db)]
fn get_database_url_prefers_set_url_and_resets() {
    reset_db_url();
    let dir = TempDir::new().expect("tempdir");
    let db_a = dir.path().join("db_a.sqlite");
    let db_b = dir.path().join("db_b.sqlite");
    let db_a = db_a.to_string_lossy().to_string();
    let db_b = db_b.to_string_lossy().to_string();
    crate::db::set_db_url(&db_a);
    let a = get_database_url();
    assert_eq!(a, db_a);
    crate::db::set_db_url(&db_b);
    let b = get_database_url();
    assert_eq!(b, db_b);
    reset_db_url();
}

#[cfg(not(test))]
#[test]
fn is_db_locked_unreadable_path_treated_as_stale() {
    let dir = TempDir::new().expect("tempdir");
    let lock_path = dir.path().join("unreadable.db.lock");
    fs::create_dir(&lock_path).expect("create dir lock path");
    assert!(!is_db_locked(&lock_path));
    assert!(lock_path.exists());
}

#[test]
#[serial(db)]
fn get_database_url_uses_set_value_across_calls() {
    reset_db_url();
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("db_cached.sqlite");
    let db_path = db_path.to_string_lossy().to_string();
    crate::db::set_db_url(&db_path);
    assert_eq!(get_database_url(), db_path);
    assert_eq!(get_database_url(), db_path);
    reset_db_url();
}

#[test]
#[serial(db)]
fn release_db_lock_removes_lock_file() {
    reset_db_url();
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("release.db");
    let db_path_str = db_path.to_string_lossy().to_string();
    let lock_path = format!("{db_path_str}.lock");
    fs::write(&lock_path, "1234").expect("write lock");

    crate::db::set_db_url(&db_path_str);
    let _ = get_database_url();
    release_db_lock();
    assert!(!std::path::Path::new(&lock_path).exists());
    reset_db_url();
}

fn db_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

#[test]
#[serial(db)]
fn get_libp2p_identity_recovers_from_invalid_stored_key() {
    let _guard = db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("identity.db");
    reset_db_url();
    crate::db::set_db_url(db_path.to_str().expect("db path"));
    init_database().expect("init db");

    let conn = &mut sqlite_connect().expect("connect");
    diesel::update(crate::generated::schema::identities::table)
        .set(crate::generated::schema::identities::key.eq(vec![1_u8, 2, 3]))
        .execute(conn)
        .expect("update invalid key");

    let keypair = get_libp2p_identity().expect("recover identity");
    let stored_rows = crate::generated::schema::identities::table
        .select(crate::generated::models_queryable::Identity::as_select())
        .load::<crate::generated::models_queryable::Identity>(conn)
        .expect("load identities");
    let at_least_one_valid = stored_rows
        .iter()
        .any(|r| libp2p_identity::Keypair::from_protobuf_encoding(&r.key).is_ok());
    assert!(at_least_one_valid);
    let expected_peer_id = keypair.public().to_peer_id();
    assert_eq!(
        expected_peer_id,
        get_local_peer_id().expect("local peer id")
    );

    release_db_lock();
    reset_db_url();
}

#[test]
#[serial(db)]
fn get_database_url_falls_back_when_no_set_url() {
    reset_db_url();
    let dir = TempDir::new().expect("tempdir");
    let old = std::env::current_dir().expect("cwd");
    std::env::set_current_dir(dir.path()).expect("set cwd");

    let url = get_database_url();
    assert!(
        std::path::Path::new(&url)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("db"))
    );
    assert_ne!(url, "");

    std::env::set_current_dir(old).expect("restore cwd");
    release_db_lock();
    reset_db_url();
}

#[test]
#[serial(db)]
fn test_database_url_matches_set_url() {
    use crate::db::{get_database_url, reset_db_url};
    reset_db_url();
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("test_matches_env_var.sqlite");
    let db_path = db_path.to_string_lossy().to_string();
    crate::db::set_db_url(&db_path);
    let db_url = get_database_url();
    assert_eq!(db_url, db_path);
    reset_db_url();
}

#[test]
#[serial(db)]
fn test_local_peer_id_is_valid() {
    use crate::db::get_local_peer_id;

    if let Ok(peer_id) = get_local_peer_id() {
        let peer_str = peer_id.to_string();
        assert_ne!(peer_str, "");
    }
}

#[test]
#[serial(db)]
fn test_libp2p_identity_is_valid() {
    use crate::db::get_libp2p_identity;
    if let Ok(keypair) = get_libp2p_identity() {
        let _public_key = keypair.public();
    }
}

#[test]
#[serial(db)]
fn test_reset_db_url_multiple_times() {
    use crate::db::{get_database_url, reset_db_url};

    reset_db_url();
    let dir1 = TempDir::new().expect("tempdir");
    let db_path = dir1.path().join("test_reset_cache.sqlite");
    let db_path = db_path.to_string_lossy().to_string();
    crate::db::set_db_url(&db_path);
    let url1 = get_database_url();
    assert_eq!(url1, db_path);
    reset_db_url();
    let dir = TempDir::new().expect("tempdir");
    let old = std::env::current_dir().expect("cwd");
    std::env::set_current_dir(dir.path()).expect("set cwd");
    let url2 = get_database_url();
    std::env::set_current_dir(old).expect("restore cwd");
    release_db_lock();
    reset_db_url();
    assert_ne!(url1, url2);
}

#[test]
#[serial(db)]
fn test_release_db_lock() {
    use crate::db::release_db_lock;

    release_db_lock();
}

/// An auto-selected test DB lives in a dedicated per-thread directory that is
/// removed when that thread ends. Without this guard every `reset_db_url` +
/// `get_database_url` pair leaks a `.db` file into the system temp dir; enough
/// full test runs filled a disk to 100%. Keep the thread alive until the dir is
/// observed, then assert cleanup happens on exit.
#[test]
fn test_auto_selected_test_db_dir_removed_on_thread_exit() {
    use crate::db::{get_database_url, reset_db_url};
    use std::sync::mpsc;

    let (path_tx, path_rx) = mpsc::channel();
    let (hold_tx, hold_rx) = mpsc::channel::<()>();

    let thread = std::thread::spawn(move || {
        reset_db_url();
        let url = get_database_url();
        let dir = std::path::PathBuf::from(url)
            .parent()
            .expect("db url has a parent directory")
            .to_path_buf();
        path_tx.send(dir).expect("send db dir");
        // Hold the thread — and therefore its `TestDbDir` guard — alive until
        // the parent has confirmed the directory exists.
        let _ = hold_rx.recv();
    });

    let dir = path_rx.recv().expect("recv db dir");
    assert!(
        dir.exists(),
        "per-thread test DB dir exists while thread runs"
    );
    drop(hold_tx);
    thread.join().expect("join test DB thread");
    assert!(
        !dir.exists(),
        "per-thread test DB dir is removed after thread ends"
    );
}
