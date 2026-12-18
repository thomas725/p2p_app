//! Integration coverage for share manifest revision builders.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use p2p_app::shares::{ShareEntry, ShareKind, ShareManifest};
use p2p_app_test_support as test_utils;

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
