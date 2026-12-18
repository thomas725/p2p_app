//! Integration coverage for friend-request notice helpers.

use p2p_app::friend_request::result_notice;

#[test]
fn result_notice_reflects_acceptance() {
    assert!(result_notice("peer-1", true).contains("accepted"));
    assert!(result_notice("peer-1", false).contains("declined"));
}
