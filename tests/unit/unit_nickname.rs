use super::*;
use crate::nickname;
use serial_test::serial;
use std::sync::{Mutex, OnceLock};
use tempfile::TempDir;

fn db_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

fn with_test_db(f: impl FnOnce()) {
    let _guard = db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("test.db");
    crate::db::set_db_url(db_path.to_str().expect("db path"));
    crate::db::init_database().expect("init db");
    f();
    crate::db::release_db_lock();
    crate::db::reset_db_url();
}

#[test]
#[serial(db)]
fn self_nickname_roundtrip() {
    with_test_db(|| {
        set_self_nickname("my-nick").expect("set");
        let loaded = get_self_nickname().expect("get");
        assert_eq!(loaded.as_deref(), Some("my-nick"));
    });
}

#[test]
#[serial(db)]
fn set_self_nickname_propagates_to_the_announced_users_row() {
    with_test_db(|| {
        // Unprovisioned: the identity nickname is still persisted; the users
        // seam is a no-op.
        set_self_nickname("pre-provision").expect("set");
        assert_eq!(
            get_self_nickname().expect("get").as_deref(),
            Some("pre-provision")
        );

        // Provisioned (seeded nickname) → editing propagates to the users row.
        let user_id = crate::identity::provision_my_user(None, Some("Launch")).expect("provision");
        set_self_nickname("Renamed").expect("set");
        let user = crate::identity::find_user(&user_id)
            .expect("find user")
            .expect("user exists");
        assert_eq!(user.self_nickname.as_deref(), Some("Renamed"));
        assert_eq!(
            get_self_nickname().expect("get").as_deref(),
            Some("Renamed")
        );
    });
}

#[test]
#[serial(db)]
fn ensure_self_nickname_sets_if_missing() {
    with_test_db(|| {
        let nick = ensure_self_nickname().expect("ensure");
        assert_ne!(nick, "");
        let loaded = get_self_nickname().expect("get");
        assert_eq!(loaded.as_deref(), Some(nick.as_str()));
    });
}

#[test]
#[serial(db)]
fn ensure_self_nickname_returns_existing() {
    with_test_db(|| {
        set_self_nickname("already-set").expect("set");
        let nick = ensure_self_nickname().expect("ensure");
        assert_eq!(nick, "already-set");
    });
}

#[test]
#[serial(db)]
fn peer_nickname_precedence_local_over_received() {
    with_test_db(|| {
        set_peer_received_nickname("peer-1", "received").expect("set received");
        set_peer_local_nickname("peer-1", "local").expect("set local");
        assert_eq!(
            get_peer_received_nickname("peer-1").expect("get received"),
            Some("received".to_string())
        );
        assert_eq!(
            get_peer_local_nickname("peer-1").expect("get local"),
            Some("local".to_string())
        );
        let display = get_peer_display_name("peer-1").expect("display");
        assert!(display.starts_with("local "));
    });
}

#[test]
#[serial(db)]
fn peer_self_nickname_for_peer_roundtrip() {
    with_test_db(|| {
        set_peer_self_nickname_for_peer("peer-2", "remote-self").expect("set");
        let loaded = get_peer_self_nickname_for_peer("peer-2").expect("get");
        assert_eq!(loaded.as_deref(), Some("remote-self"));
    });
}

#[test]
#[serial(db)]
fn peer_self_nickname_for_peer_none_initially() {
    with_test_db(|| {
        let loaded = get_peer_self_nickname_for_peer("nobody").expect("get");
        assert!(loaded.is_none());
    });
}

#[test]
#[serial(db)]
fn peer_self_nickname_for_peer_overwrite() {
    with_test_db(|| {
        set_peer_self_nickname_for_peer("peer-overwrite", "old-name").expect("set old");
        set_peer_self_nickname_for_peer("peer-overwrite", "new-name").expect("set new");
        let loaded = get_peer_self_nickname_for_peer("peer-overwrite").expect("get");
        assert_eq!(loaded.as_deref(), Some("new-name"));
    });
}

#[test]
#[serial(db)]
fn peer_self_nickname_for_peer_multiple_peers() {
    with_test_db(|| {
        set_peer_self_nickname_for_peer("peer-a", "My1").expect("set first");
        set_peer_self_nickname_for_peer("peer-b", "My2").expect("set second");
        let first = get_peer_self_nickname_for_peer("peer-a").expect("get first");
        let second = get_peer_self_nickname_for_peer("peer-b").expect("get second");
        assert_eq!(first.as_deref(), Some("My1"));
        assert_eq!(second.as_deref(), Some("My2"));
    });
}

#[test]
#[serial(db)]
fn received_name_changes_archive_previous_names() {
    with_test_db(|| {
        // The first announced name is the current one, with nothing archived.
        record_peer_received_name_change("peer-hist", "Alice").expect("record Alice");
        let empty = get_peer_name_history("peer-hist").expect("empty history");
        assert_eq!(empty, Vec::new());

        std::thread::sleep(std::time::Duration::from_millis(2));
        record_peer_received_name_change("peer-hist", "Bob").expect("record Bob");
        let history = get_peer_name_history("peer-hist").expect("history after Bob");
        let names: Vec<&str> = history.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(names, vec!["Alice"]);
        assert!(history.iter().all(|entry| entry.name_kind == "received"));

        // A second change archives Bob too; the newest entry comes first.
        std::thread::sleep(std::time::Duration::from_millis(2));
        record_peer_received_name_change("peer-hist", "Carol").expect("record Carol");
        let history = get_peer_name_history("peer-hist").expect("history after Carol");
        let names: Vec<&str> = history.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(names, vec!["Bob", "Alice"]);

        // Re-announcing the same name is a no-op, not another history row.
        record_peer_received_name_change("peer-hist", "Carol").expect("record Carol again");
        let history = get_peer_name_history("peer-hist").expect("history after repeat");
        assert_eq!(history.len(), 2);
    });
}

#[test]
#[serial(db)]
fn record_peer_received_name_change_ignores_invalid_names() {
    with_test_db(|| {
        record_peer_received_name_change("peer-bad", "Alice").expect("record Alice");
        record_peer_received_name_change("peer-bad", "bad name!").expect("invalid ignored");
        record_peer_received_name_change("peer-bad", "").expect("empty ignored");

        assert_eq!(
            get_peer_received_nickname("peer-bad").expect("get"),
            Some("Alice".to_string())
        );
        let history = get_peer_name_history("peer-bad").expect("history");
        assert_eq!(history.as_slice(), []);
    });
}

#[test]
#[serial(db)]
fn peer_display_name_received_then_fallback() {
    with_test_db(|| {
        set_peer_received_nickname("peer-r", "recv").expect("set received");
        let received_display = get_peer_display_name("peer-r").expect("display");
        assert!(received_display.starts_with("recv "));

        let fallback = get_peer_display_name("peer-fallback").expect("fallback");
        // Unknown (never-seen) peers get an auto-generated petname rather than
        // the raw short ID, so the display name is always human-friendly.
        assert_ne!(fallback, crate::fmt::short_peer_id("peer-fallback"));
        assert!(
            fallback.contains('('),
            "expected a petname with an ID suffix"
        );
    });
}

#[test]
#[serial(db)]
fn peer_display_name_stable_until_setter_invalidates() {
    with_test_db(|| {
        // Repeated resolution is stable (memoized), not re-generated per call.
        let first = get_peer_display_name("peer-cache").expect("display");
        let second = get_peer_display_name("peer-cache").expect("display");
        assert_eq!(first, second);

        // Changing a nickname busts the cached name so the next resolution
        // reflects the new value.
        set_peer_local_nickname("peer-cache", "renamed").expect("set");
        let renamed = get_peer_display_name("peer-cache").expect("display");
        assert!(renamed.starts_with("renamed "));
        assert_ne!(first, renamed);
    });
}

/// Validate a nickname: alphanumeric and dash only, max 20 chars.
#[test]
#[serial(db)]
fn validate_nickname_valid() {
    with_test_db(|| {
        assert!(nickname::validate_nickname("valid-nick"));
        assert!(nickname::validate_nickname("abc123"));
        assert!(nickname::validate_nickname("a"));
    });
}

/// Validate a nickname: rejects empty, too long, or special chars
#[test]
#[serial(db)]
fn validate_nickname_invalid() {
    with_test_db(|| {
        assert!(!nickname::validate_nickname(""));
        assert!(!nickname::validate_nickname(
            "this-nickname-is-way-too-long-exceeds-twenty-chars"
        ));
        assert!(!nickname::validate_nickname("nick with spaces"));
        assert!(!nickname::validate_nickname("nick@special"));
        assert!(!nickname::validate_nickname("nick$dollar"));
        assert!(!nickname::validate_nickname("nick%percent"));
    });
}

#[test]
#[serial(db)]
fn peer_nickname_setters_reject_invalid_names() {
    with_test_db(|| {
        for bad in ["", "has space", "bad!", "this-name-is-way-too-long"] {
            assert!(
                set_peer_local_nickname("peer-v", bad).is_err(),
                "local should reject {bad:?}"
            );
            assert!(
                set_peer_received_nickname("peer-v", bad).is_err(),
                "received should reject {bad:?}"
            );
            assert!(
                set_peer_self_nickname_for_peer("peer-v", bad).is_err(),
                "self-for-peer should reject {bad:?}"
            );
        }
        assert_eq!(get_peer_local_nickname("peer-v").expect("get"), None);
        assert_eq!(get_peer_received_nickname("peer-v").expect("get"), None);
        assert_eq!(
            get_peer_self_nickname_for_peer("peer-v").expect("get"),
            None
        );
    });
}

#[test]
fn name_origin_prefers_local_then_received_then_generated() {
    let local = name_origin(true, true);
    assert_eq!(local.kind, NameOriginKind::LocalNickname);
    assert_eq!(local.label, "Local nickname");

    let received = name_origin(false, true);
    assert_eq!(received.kind, NameOriginKind::ReceivedNickname);
    assert_eq!(received.label, "Received nickname");
    assert!(received.detail.contains("Announced"));

    let generated = name_origin(false, false);
    assert_eq!(generated.kind, NameOriginKind::GeneratedPetname);
    assert_eq!(generated.label, "Generated petname");
    assert!(generated.detail.contains("petname"));
}
