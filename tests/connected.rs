//! Integration coverage for shared connected-peer selection helpers.

use p2p_app::connected::select_preferred_peer;

#[test]
fn select_preferred_peer_prefers_still_connected_else_first() {
    let connected = vec!["peer-a".to_string(), "peer-b".to_string()];
    assert_eq!(
        select_preferred_peer(&connected, Some("peer-b")),
        Some("peer-b")
    );
    assert_eq!(
        select_preferred_peer(&connected, Some("peer-missing")),
        Some("peer-a")
    );
    assert_eq!(select_preferred_peer(&connected, None), Some("peer-a"));
    assert_eq!(select_preferred_peer(&[], Some("peer-a")), None);
}
