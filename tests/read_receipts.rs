//! Read-receipt policy and persistence (opt-in "seen", kind 2).

use p2p_app::messages::{
    RECEIPT_KIND_DELIVERY_BROADCAST, RECEIPT_KIND_DELIVERY_DM, RECEIPT_KIND_DELIVERY_GROUP,
    RECEIPT_KIND_SEEN, RECEIPT_KIND_SEEN_GROUP, save_receipt, seen_message_ids,
};
use p2p_app_test_support as test_utils;

#[test]
fn receipt_kinds_keep_their_wire_values() {
    assert_eq!(RECEIPT_KIND_DELIVERY_BROADCAST, 0);
    assert_eq!(RECEIPT_KIND_DELIVERY_DM, 1);
    assert_eq!(RECEIPT_KIND_SEEN, 2);
    assert_eq!(RECEIPT_KIND_DELIVERY_GROUP, 3);
    assert_eq!(RECEIPT_KIND_SEEN_GROUP, 4);

    assert!(p2p_app::messages::is_seen_receipt_kind(RECEIPT_KIND_SEEN));
    assert!(p2p_app::messages::is_seen_receipt_kind(
        RECEIPT_KIND_SEEN_GROUP
    ));
    assert!(!p2p_app::messages::is_seen_receipt_kind(
        RECEIPT_KIND_DELIVERY_DM
    ));
    assert!(!p2p_app::messages::is_seen_receipt_kind(
        RECEIPT_KIND_DELIVERY_BROADCAST
    ));
    assert!(!p2p_app::messages::is_seen_receipt_kind(
        RECEIPT_KIND_DELIVERY_GROUP
    ));
}

#[test]
fn read_receipts_are_off_by_default_and_toggle_persistently() {
    test_utils::with_test_db(|| {
        assert!(
            !p2p_app::settings::read_receipts_enabled(),
            "a fresh install never reports reading behaviour without consent"
        );
        p2p_app::settings::set_read_receipts_enabled(true).expect("enable");
        assert!(p2p_app::settings::read_receipts_enabled());
        p2p_app::settings::set_read_receipts_enabled(false).expect("disable");
        assert!(!p2p_app::settings::read_receipts_enabled());
    });
}

#[test]
fn seen_receipts_are_queryable_and_imply_delivery() {
    test_utils::with_test_db(|| {
        let at = p2p_app::current_timestamp();
        save_receipt("m-seen", "peer-r", RECEIPT_KIND_SEEN, at).expect("save seen");
        save_receipt("m-acked", "peer-r", RECEIPT_KIND_DELIVERY_DM, at).expect("save ack");

        let seen = seen_message_ids(&["m-seen".into(), "m-acked".into()]).expect("query");
        assert!(
            seen.contains("m-seen"),
            "a kind-2 row is returned by the seen query"
        );
        assert!(
            !seen.contains("m-acked"),
            "a delivery ack is not a read receipt"
        );

        // A read implies delivery, so the batched confirmed tick also fires.
        let confirmed =
            p2p_app::messages::confirmed_message_ids(&["m-seen".into(), "m-acked".into()])
                .expect("query");
        assert!(confirmed.contains("m-seen") && confirmed.contains("m-acked"));
    });
}

#[test]
fn mark_dm_seen_respects_the_privacy_toggle_without_a_node() {
    test_utils::with_test_db(|| {
        // Disabled (the default): no node needed, nothing is queued.
        let sent = p2p_app::api::mark_dm_seen("peer-x".into(), "m1".into()).expect("call");
        assert!(!sent, "disabled read receipts never queue a receipt");

        // Enabled: the queue attempt happens and reports the missing node.
        p2p_app::settings::set_read_receipts_enabled(true).expect("enable");
        let err = p2p_app::api::mark_dm_seen("peer-x".into(), "m1".into())
            .expect_err("no node is running");
        assert!(err.contains("node not running"), "{err}");
    });
}

#[test]
fn group_seen_receipts_are_queryable_and_imply_delivery() {
    test_utils::with_test_db(|| {
        let at = p2p_app::current_timestamp();
        save_receipt("g-seen", "peer-r", RECEIPT_KIND_SEEN_GROUP, at).expect("save group seen");
        save_receipt("g-acked", "peer-r", RECEIPT_KIND_DELIVERY_GROUP, at).expect("save group ack");

        let seen = seen_message_ids(&["g-seen".into(), "g-acked".into()]).expect("query");
        assert!(
            seen.contains("g-seen"),
            "a kind-4 row is returned by the seen query"
        );
        assert!(
            !seen.contains("g-acked"),
            "a group delivery ack is not a read receipt"
        );

        let confirmed =
            p2p_app::messages::confirmed_message_ids(&["g-seen".into(), "g-acked".into()])
                .expect("query");
        assert!(confirmed.contains("g-seen") && confirmed.contains("g-acked"));
    });
}
