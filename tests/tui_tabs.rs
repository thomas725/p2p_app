//! Integration coverage for TUI tab helpers and tab-derived focus keys.

use p2p_app::tui_tabs::TabContent;

#[test]
fn tab_content_peer_id_only_for_peer_tabs() {
    assert_eq!(TabContent::Direct("p1".to_string()).device_id(), Some("p1"));
    assert_eq!(
        TabContent::PeerInfo("p2".to_string()).device_id(),
        Some("p2")
    );
    assert_eq!(TabContent::Chat.device_id(), None);
}

#[test]
fn tab_content_group_chat_has_no_peer_id() {
    assert_eq!(TabContent::GroupChat("g1".to_string()).device_id(), None);
}

#[test]
fn render_helpers_count_and_map_rows() {
    use p2p_app::tui_render_state::{count_lines, list_item_lines, row_to_visible_index};

    assert_eq!(count_lines("", 10), 1);
    assert_eq!(count_lines("hello", 10), 1);
    assert_eq!(list_item_lines("a\nb\nc"), 3);
    assert_eq!(list_item_lines("single"), 1);

    // Rows: item0 occupies rows 1..3, item1 starts at row 3.
    assert_eq!(row_to_visible_index(&[2, 1], 1, 1), Some(0));
    assert_eq!(row_to_visible_index(&[2, 1], 1, 3), Some(1));
    assert_eq!(row_to_visible_index(&[2, 1], 1, 0), None);
    assert_eq!(row_to_visible_index(&[2, 1], 1, 9), None);
}

#[test]
fn conversation_key_for_tab_matches_message_focus_rules() {
    use p2p_app::notifications::conversation_key_for_tab;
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
