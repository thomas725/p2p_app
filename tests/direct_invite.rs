//! Integration coverage for direct invite helpers.

use p2p_app::direct_invite;

#[test]
fn accept_rejects_invalid_invite() {
    assert!(direct_invite::accept("not-a-valid-invite").is_err());
}

#[test]
fn generated_notice_mentions_copy_and_invite() {
    let summary = direct_invite::DirectInviteSummary {
        invite: "SIGNED-INVITE".to_string(),
        peer_id: "12D3KooW".to_string(),
        addresses: vec!["/ip4/1.2.3.4/tcp/1".to_string()],
        issued_at: 10,
        expires_at: 20,
    };
    let notice = direct_invite::generated_notice(&summary);
    assert!(notice.contains("copied to clipboard"));
    assert!(notice.contains("valid until 20 unix seconds"));
    assert!(notice.contains("1 address(es)"));
    assert!(notice.contains("SIGNED-INVITE"));
}
