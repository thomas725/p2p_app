//! Integration coverage for TUI tab helpers.

use p2p_app::tui_tabs::TabContent;

#[test]
fn tab_content_peer_id_only_for_peer_tabs() {
    assert_eq!(TabContent::Direct("p1".to_string()).peer_id(), Some("p1"));
    assert_eq!(TabContent::PeerInfo("p2".to_string()).peer_id(), Some("p2"));
    assert_eq!(TabContent::Chat.peer_id(), None);
}
