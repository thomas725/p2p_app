//! Integration coverage for share store CRUD.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use p2p_app::shares::ShareKind;
use p2p_app_test_support as test_utils;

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
