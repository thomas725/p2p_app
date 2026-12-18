//! Integration coverage for adding files to a share manifest.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use p2p_app::shares::{ShareKind, add_files_to_share, load_manifest};
use p2p_app_test_support as test_utils;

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
