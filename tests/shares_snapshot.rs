//! Integration coverage for share snapshot/apply round-trip.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use p2p_app::shares::{ShareKind, apply_manifest, snapshot_share};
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
