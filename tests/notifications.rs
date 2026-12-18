//! Integration coverage for notification focus-key rules.

use p2p_app::notifications::conversation_key_for_tab;
use p2p_app::tui_tabs::TabContent;

#[test]
fn conversation_key_for_tab_matches_message_focus_rules() {
    assert_eq!(
        conversation_key_for_tab(&TabContent::Chat),
        Some("broadcast".to_string())
    );
    assert_eq!(
        conversation_key_for_tab(&TabContent::Direct("peer-1".to_string())),
        Some("dm:peer-1".to_string())
    );
    assert_eq!(
        conversation_key_for_tab(&TabContent::GroupChat("g1".to_string())),
        Some("group:g1".to_string())
    );
    assert_eq!(
        conversation_key_for_tab(&TabContent::PeerInfo("p".to_string())),
        None
    );
    assert_eq!(conversation_key_for_tab(&TabContent::Log), None);
    assert_eq!(conversation_key_for_tab(&TabContent::Settings), None);
}
