//! Integration coverage for share snapshot/add/offer operations.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use p2p_app::shares::{
    ShareEntry, ShareKind, ShareManifest, ShareOffer, add_files_to_share, apply_manifest,
    load_manifest, snapshot_share,
};
use p2p_app_test_support as test_utils;

#[test]
fn snapshot_then_apply_round_trips_files() {
    test_utils::with_test_db(|| {
        let src = tempfile::tempdir().expect("src dir");
        std::fs::write(src.path().join("a.txt"), "hello").expect("write source");
        let share =
            p2p_app::shares::create_share("Docs", "user-owner", ShareKind::Private, false, None)
                .expect("create share");

        let manifest = snapshot_share(&share.share_id, src.path()).expect("snapshot");
        assert_eq!(manifest.revision, 1);
        assert_eq!(manifest.entries.len(), 1);
        assert_eq!(manifest.entries[0].path, "a.txt");

        let dst = tempfile::tempdir().expect("dst dir");
        let stats = apply_manifest(&share.share_id, dst.path(), None, &manifest).expect("apply");
        assert_eq!(stats.written, 1);
        assert_eq!(
            std::fs::read_to_string(dst.path().join("a.txt")).expect("read applied"),
            "hello"
        );
    });
}

#[test]
fn add_files_to_share_stages_and_persists_entry() {
    test_utils::with_test_db(|| {
        let share =
            p2p_app::shares::create_share("Docs", "user-owner", ShareKind::Private, false, None)
                .expect("create share");
        let dir = tempfile::tempdir().expect("src dir");
        let src = dir.path().join("note.txt");
        std::fs::write(&src, "hello share").expect("write source");

        let manifest = add_files_to_share(
            &share.share_id,
            &[src.to_string_lossy().into_owned()],
            false,
        )
        .expect("add file");
        assert_eq!(manifest.revision, 1);
        assert_eq!(manifest.entries.len(), 1);
        assert_eq!(manifest.entries[0].path, "note.txt");

        let loaded = load_manifest(&share.share_id).expect("load manifest");
        assert_eq!(loaded.entries.len(), 1);
        assert_eq!(loaded.entries[0].size, 11);

        assert!(
            add_files_to_share(&share.share_id, &[], false).is_err(),
            "empty selection must be rejected"
        );
    });
}

#[test]
fn accept_offer_materialises_unverified_stub_and_round_trips() {
    test_utils::with_test_db(|| {
        let offer = ShareOffer {
            share_id: "share-offer-1".to_string(),
            name: "Docs".to_string(),
            kind: ShareKind::Private,
            revision: 3,
            public_write: false,
            owner_user_id: Some("claimed-owner".to_string()),
        };
        let share = p2p_app::shares::accept_offer(&offer, None).expect("accept offer");
        assert_eq!(share.share_id, "share-offer-1");
        assert_eq!(share.name, "Docs");
        // A claimed owner is recorded unverified, never trusted as verified.
        assert!(
            share
                .owner_user_id
                .starts_with("unknown:claim:claimed-owner")
        );

        // Idempotent: accepting again returns the same local row.
        let again = p2p_app::shares::accept_offer(&offer, None).expect("accept again");
        assert_eq!(again.share_id, share.share_id);

        // Re-advertising reports no verified owner for the stub.
        let advertised = p2p_app::shares::offer_for_share("share-offer-1")
            .expect("offer lookup")
            .expect("offer present");
        assert_eq!(advertised.name, "Docs");
        assert_eq!(advertised.owner_user_id, None);
    });
}

#[test]
fn manifest_with_deletions_and_rename_bump_revision() {
    test_utils::with_test_db(|| {
        let share =
            p2p_app::shares::create_share("Docs", "user-owner", ShareKind::Private, false, None)
                .expect("create share");
        let manifest = ShareManifest {
            share_id: share.share_id.clone(),
            name: "Docs".to_string(),
            revision: 0,
            entries: vec![
                ShareEntry::new("a.txt".to_string(), "a".repeat(64), 1, None),
                ShareEntry::new("b.txt".to_string(), "b".repeat(64), 1, None),
            ],
        };
        p2p_app::shares::save_manifest(&share.share_id, &manifest).expect("save manifest");

        let after_delete =
            p2p_app::shares::manifest_with_deletions(&share.share_id, &["a.txt".to_string()])
                .expect("delete revision");
        assert_eq!(after_delete.revision, 1);
        assert_eq!(after_delete.entries.len(), 1);
        assert_eq!(after_delete.entries[0].path, "b.txt");

        let after_rename =
            p2p_app::shares::manifest_with_renamed_entry(&share.share_id, "b.txt", "c.txt")
                .expect("rename revision");
        assert_eq!(after_rename.revision, 1);
        // Rename builds from the stored snapshot (deletion above was not
        // persisted), so both entries remain with b.txt renamed.
        assert_eq!(after_rename.entries.len(), 2);
        assert_eq!(after_rename.entries[1].path, "c.txt");

        assert!(
            p2p_app::shares::manifest_with_deletions(&share.share_id, &[]).is_err(),
            "empty deletion must be rejected"
        );
    });
}

#[test]
fn share_store_crud_round_trip() {
    test_utils::with_test_db(|| {
        let share =
            p2p_app::shares::create_share("Docs", "owner-1", ShareKind::Private, true, None)
                .expect("create");
        // Private shares can never be publicly writable.
        assert!(!share.public_write);

        let fetched = p2p_app::shares::get_share(&share.share_id)
            .expect("get")
            .expect("present");
        assert_eq!(fetched.name, "Docs");
        assert_eq!(p2p_app::shares::list_shares().expect("list").len(), 1);

        let updated =
            p2p_app::shares::set_visibility(&share.share_id, "owner-1", ShareKind::Public, true)
                .expect("set visibility");
        assert_eq!(updated.kind, ShareKind::Public);
        assert!(updated.public_write);
        assert!(
            p2p_app::shares::set_visibility(
                &share.share_id,
                "someone-else",
                ShareKind::Private,
                false,
            )
            .is_err(),
            "non-owner must not reclassify"
        );

        p2p_app::shares::set_local_root(&share.share_id, Some("/tmp")).expect("bind root");
        let bound = p2p_app::shares::get_share(&share.share_id)
            .expect("get bound")
            .expect("present");
        assert_eq!(bound.local_root.as_deref(), Some("/tmp"));

        p2p_app::shares::delete_share(&share.share_id).expect("delete");
        assert!(
            p2p_app::shares::get_share(&share.share_id)
                .expect("get after delete")
                .is_none()
        );
    });
}
