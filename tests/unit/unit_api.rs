#![allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    clippy::restriction,
    clippy::used_underscore_binding,
    clippy::significant_drop_tightening
)]

use super::*;
use serial_test::serial;

fn db_lock() -> std::sync::MutexGuard<'static, ()> {
    p2p_app_test_support::test_db_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[test]
#[serial(db)]
fn set_peer_local_nickname_validates_and_persists() {
    let _guard = db_lock();
    let dir = tempfile::tempdir().expect("tempdir");
    crate::db::reset_db_url();
    crate::mobile_api::init_mobile_database(
        dir.path().join("api.sqlite").to_string_lossy().into_owned(),
    )
    .expect("mobile init");

    // Valid: persisted and readable back through the canonical getter.
    set_peer_local_nickname("peer-1", "alice-1").expect("valid nickname");
    assert_eq!(
        crate::nickname::get_peer_local_nickname("peer-1")
            .expect("read back")
            .as_deref(),
        Some("alice-1")
    );

    // Both frontends trim this field before sending it. Keep the Rust/web
    // boundary consistent for clients that submit the raw editor value.
    set_peer_local_nickname("peer-1", "  bob-2  ").expect("trimmed nickname");
    assert_eq!(
        crate::nickname::get_peer_local_nickname("peer-1")
            .expect("read back")
            .as_deref(),
        Some("bob-2")
    );

    // Invalid input is rejected by the same canonical rules everywhere
    // (empty, over the length cap, non-alphanumeric/dash characters).
    for bad in ["", "a-very-long-nickname-over-20", "has space", "bad!"] {
        assert!(
            set_peer_local_nickname("peer-1", bad).is_err(),
            "expected rejection for {bad:?}"
        );
    }
    // A rejected name never overwrites the stored one.
    assert_eq!(
        crate::nickname::get_peer_local_nickname("peer-1")
            .expect("read back")
            .as_deref(),
        Some("bob-2")
    );
}

#[test]
#[serial(db)]
fn set_self_nickname_validates_and_persists() {
    let _guard = db_lock();
    let dir = tempfile::tempdir().expect("tempdir");
    crate::db::reset_db_url();
    crate::mobile_api::init_mobile_database(
        dir.path().join("api.sqlite").to_string_lossy().into_owned(),
    )
    .expect("mobile init");

    // Valid: trimmed and readable back through the canonical getter.
    set_self_nickname("  alice-1  ").expect("valid nickname");
    assert_eq!(
        crate::nickname::get_self_nickname()
            .expect("read back")
            .as_deref(),
        Some("alice-1")
    );

    // Invalid input is rejected by the same canonical rules the Flutter and
    // TUI frontends use, and never overwrites the stored nickname.
    for bad in [
        "",
        "a-very-long-nickname-over-20",
        "has space",
        "bad!",
        "Alice👋",
    ] {
        assert!(
            set_self_nickname(bad).is_err(),
            "expected rejection for {bad:?}"
        );
    }
    assert_eq!(
        crate::nickname::get_self_nickname()
            .expect("read back")
            .as_deref(),
        Some("alice-1")
    );
}

#[test]
#[serial(db)]
fn delete_group_removes_group_and_membership() {
    let _guard = db_lock();
    let dir = tempfile::tempdir().expect("tempdir");
    crate::db::reset_db_url();
    crate::mobile_api::init_mobile_database(
        dir.path().join("api.sqlite").to_string_lossy().into_owned(),
    )
    .expect("mobile init");

    let group = crate::groups::create_public_group("Team Rocket").expect("create group");
    crate::groups::record_group_member(&group.group_id, "peer-1").expect("member");
    assert_eq!(
        crate::groups::get_group_member_count(&group.group_id).expect("count"),
        1
    );

    delete_group(group.group_id.clone()).expect("leave group");

    assert!(
        crate::groups::find_group(&group.group_id)
            .expect("lookup")
            .is_none(),
        "group row must be gone"
    );
    assert_eq!(
        crate::groups::get_group_member_count(&group.group_id).expect("count"),
        0,
        "membership must be gone"
    );

    // Unknown group: idempotent success (nothing to delete).
    delete_group("does-not-exist".to_string()).expect("idempotent leave");
}

#[test]
#[serial(db)]
fn share_facade_covers_the_full_local_lifecycle() {
    let _guard = db_lock();
    let dir = tempfile::tempdir().expect("tempdir");
    crate::db::reset_db_url();
    crate::mobile_api::init_mobile_database(
        dir.path().join("api.sqlite").to_string_lossy().into_owned(),
    )
    .expect("mobile init");
    let owner = crate::identity::provision_my_user(None, None).expect("provision");

    let created = create_share(CreateShareParams {
        name: "Photos".to_string(),
        kind: "private".to_string(),
        public_write: false,
        local_root: None,
    })
    .expect("create share");
    assert_eq!(created.owner_user_id, owner);
    assert_eq!(created.kind, "private");
    assert_eq!(created.revision, 0);

    assert_eq!(list_shares().expect("list").len(), 1);
    assert_eq!(
        get_share(&created.share_id)
            .expect("get")
            .expect("present")
            .name,
        "Photos"
    );
    assert!(get_share("missing").expect("get missing").is_none());

    // Re-advertising is Rust-owned: the caller supplies ids only, and an
    // unknown share fails before any command can be queued.
    let err = readvertise_share("missing", "peer-1").expect_err("unknown share");
    assert!(err.contains("unknown share"), "{err}");

    let root = dir.path().join("photos");
    std::fs::create_dir(&root).expect("root dir");
    bind_share(BindShareParams {
        share_id: created.share_id.clone(),
        local_root: Some(root.to_string_lossy().into_owned()),
    })
    .expect("bind");
    assert_eq!(
        get_share(&created.share_id)
            .expect("get")
            .expect("present")
            .local_root
            .as_deref(),
        Some(root.to_str().expect("root str"))
    );

    set_share_grant(&created.share_id, "alice", "readwrite").expect("grant");
    let grants = list_share_grants(&created.share_id).expect("grants");
    assert_eq!(grants.len(), 1);
    assert_eq!(grants[0].user_id, "alice");
    assert_eq!(grants[0].mode, "readwrite");
    assert!(set_share_grant(&created.share_id, "alice", "bogus").is_err());
    remove_share_grant(&created.share_id, "alice").expect("revoke");
    assert!(
        list_share_grants(&created.share_id)
            .expect("grants")
            .is_empty()
    );

    let manifest = crate::shares::ShareManifest {
        share_id: created.share_id.clone(),
        name: created.name.clone(),
        revision: 1,
        entries: vec![],
    };
    save_share_manifest(&created.share_id, manifest.clone()).expect("save manifest");
    assert_eq!(
        load_share_manifest(&created.share_id)
            .expect("load manifest")
            .as_ref(),
        Some(&manifest)
    );
    assert!(
        load_share_manifest("missing")
            .expect("load missing")
            .is_none()
    );

    let offer = crate::shares::ShareOffer {
        share_id: "remote-share".to_string(),
        name: "Remote".to_string(),
        kind: crate::shares::ShareKind::Public,
        revision: 3,
        public_write: false,
        owner_user_id: Some("bob".to_string()),
    };
    let accepted = accept_share_offer(offer).expect("accept offer");
    assert_eq!(accepted.share_id, "remote-share");
    // The offer's revision is remote metadata; the local row starts at 0
    // until its manifest is fetched and saved.
    assert_eq!(accepted.revision, 0);

    delete_share(&accepted.share_id).expect("delete");
    assert!(get_share(&accepted.share_id).expect("get").is_none());
}

#[test]
fn share_facade_rejects_invalid_inputs_without_a_node() {
    assert!(parse_share_kind("secret").is_err());
    assert!(parse_share_mode("admin").is_err());
    assert!(
        publish_share_snapshot(
            "peer-1",
            -1,
            crate::shares::ShareManifest {
                share_id: "s".to_string(),
                name: "S".to_string(),
                revision: 1,
                entries: vec![],
            },
        )
        .unwrap_err()
        .contains("non-negative")
    );
    // Command wrappers fail cleanly when the node is not running.
    assert!(request_peer_shares("peer-1").is_err());
    assert!(request_share_manifest("peer-1", "s").is_err());
}
