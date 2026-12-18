//! Integration coverage for direct invite helpers.

use p2p_app::direct_invite;

#[test]
fn accept_rejects_invalid_invite() {
    assert!(direct_invite::accept("not-a-valid-invite").is_err());
}
