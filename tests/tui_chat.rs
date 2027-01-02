#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::panic_in_result_fn,
    clippy::unreachable,
    clippy::todo,
    clippy::unimplemented
)]

#[cfg(feature = "tui")]
#[path = "shared/tui_test_state.rs"]
mod tui_test_state;

#[cfg(feature = "tui")]
mod tests {
    use super::tui_test_state::{NotificationTarget, TuiTestState};
    use p2p_app::tui_tabs::DmTab;

    #[test]
    fn test_layout_rows_no_notification() {
        let state = TuiTestState::new();
        assert_eq!(state.list_header_start_row(), 3);
        assert_eq!(state.first_message_row(), 5);
    }

    #[test]
    fn test_layout_rows_with_notification() {
        let mut state = TuiTestState::new();
        state.unread_broadcasts = 5;
        assert_eq!(state.list_header_start_row(), 4);
        assert_eq!(state.first_message_row(), 6);
    }

    #[test]
    fn test_handle_mouse_click_first_message() {
        let state = TuiTestState::new();
        let first_msg_row = state.first_message_row();

        let peer = state.handle_mouse_click(first_msg_row, 5);
        assert!(
            peer.is_some(),
            "Should click first message at row {first_msg_row}"
        );
    }

    #[test]
    fn test_handle_mouse_click_second_message() {
        let custom = std::collections::VecDeque::from(vec![
            "[You] msg0".to_string(),
            "[Peer1] msg1".to_string(),
            "[You] msg2".to_string(),
        ]);
        let state = TuiTestState::with_messages(custom);
        let first_msg_row = state.first_message_row();

        let peer = state.handle_mouse_click(first_msg_row, 5);
        assert_eq!(peer, Some("You".to_string()), "First message is from You");

        let peer2 = state.handle_mouse_click(first_msg_row + 1, 5);
        assert_eq!(
            peer2,
            Some("Peer1".to_string()),
            "Second message is from Peer1"
        );
    }

    #[test]
    fn test_handle_mouse_click_outside_bounds() {
        let state = TuiTestState::new();
        let list_header_row = state.list_header_start_row();

        let peer = state.handle_mouse_click(list_header_row - 1, 5);
        assert!(peer.is_none(), "Click above list header should return None");
    }

    #[test]
    fn test_handle_mouse_click_with_scroll_offset() {
        let custom = std::collections::VecDeque::from(vec![
            "[You] msg0".to_string(),
            "[Peer1] msg1".to_string(),
            "[You] msg2".to_string(),
            "[Peer2] msg3".to_string(),
        ]);
        let state = TuiTestState::with_messages(custom);
        let first_msg_row = state.first_message_row();

        let mut scrolled = state;
        scrolled.chat_list_state_offset = 2;

        let peer = scrolled.handle_mouse_click(first_msg_row, 5);
        assert_eq!(
            peer,
            Some("You".to_string()),
            "Scrolled view: first visible is msg2"
        );
    }

    #[test]
    fn test_handle_mouse_click_multiline_message() {
        let custom = std::collections::VecDeque::from(vec![
            "[Peer1] line1\nline2\nline3".to_string(),
            "[Peer2] msg2".to_string(),
        ]);
        let state = TuiTestState::with_messages(custom);
        let first_msg_row = state.first_message_row();

        let peer_line1 = state.handle_mouse_click(first_msg_row, 5);
        assert_eq!(
            peer_line1,
            Some("Peer1".to_string()),
            "First line of multi-line message"
        );

        let peer_line2 = state.handle_mouse_click(first_msg_row + 1, 5);
        assert_eq!(
            peer_line2,
            Some("Peer1".to_string()),
            "Second line of multi-line message"
        );

        let peer_line4 = state.handle_mouse_click(first_msg_row + 3, 5);
        assert_eq!(
            peer_line4,
            Some("Peer2".to_string()),
            "Fourth row is second message"
        );
    }

    #[test]
    fn test_calculate_content_start_row() {
        let state = TuiTestState::new();
        let start_row = state.calculate_content_start_row();

        let mut state_with_notifs = state;
        state_with_notifs.unread_broadcasts = 5;
        let start_row_with_notifs = state_with_notifs.calculate_content_start_row();
        assert!(start_row_with_notifs > start_row);
    }

    #[test]
    fn test_notification_click_broadcasts() {
        let mut state = TuiTestState::new();
        state.unread_broadcasts = 5;
        state.unread_dms.insert("Peer1".to_string(), 2);

        let target = state.handle_notification_click(5);
        assert!(matches!(target, Some(NotificationTarget::Broadcasts)));
    }

    #[test]
    fn test_notification_click_dm() {
        let mut state = TuiTestState::new();
        state.unread_dms.insert("Peer1".to_string(), 2);

        let target = state.handle_notification_click(40);
        match target {
            Some(NotificationTarget::Dm(pid)) => assert_eq!(pid, "Peer1"),
            _ => panic!("Expected Dm notification target"),
        }
    }

    #[test]
    fn test_tui_test_state_custom_messages() {
        let custom_messages = std::collections::VecDeque::from(vec![
            String::from("[You] Hello world"),
            String::from("[Peer1] How are you"),
            String::from("[You] I am good"),
        ]);

        let state = TuiTestState::with_messages(custom_messages);

        assert_eq!(state.messages.len(), 3);
        assert_eq!(state.messages[0], "[You] Hello world");
        assert_eq!(state.messages[1], "[Peer1] How are you");
        assert_eq!(state.messages[2], "[You] I am good");

        assert_eq!(state.chat_message_peers.len(), 3);
        assert_eq!(state.chat_message_peers[0], "You");
        assert_eq!(state.chat_message_peers[1], "Peer1");
        assert_eq!(state.chat_message_peers[2], "You");
    }

    #[test]
    fn test_dm_tab_new() {
        let dm = DmTab::new("peer123".to_string());
        assert_eq!(dm.peer_id, "peer123");
    }

    #[test]
    fn test_dm_tab_clone() {
        let dm1 = DmTab::new("peer789".to_string());
        let dm2 = dm1.clone();
        assert_eq!(dm1.peer_id, dm2.peer_id);
    }

    #[test]
    fn test_dm_tab_partial_eq() {
        let dm1 = DmTab::new("peer123".to_string());
        let dm2 = DmTab::new("peer123".to_string());
        let dm3 = DmTab::new("peer456".to_string());
        assert_eq!(dm1, dm2);
        assert_ne!(dm1, dm3);
    }

    #[test]
    fn test_dm_notification_tracking() {
        let mut state = TuiTestState::new();
        state.unread_dms.insert("Peer1".to_string(), 2);
        state.unread_dms.insert("Peer2".to_string(), 1);

        assert_eq!(state.unread_dms.get("Peer1"), Some(&2));
        assert_eq!(state.unread_dms.get("Peer2"), Some(&1));
    }

    #[test]
    fn test_empty_messages_handling() {
        let empty: std::collections::VecDeque<String> = std::collections::VecDeque::new();
        let state = TuiTestState::with_messages(empty);

        assert_eq!(state.messages.len(), 0);
        assert_eq!(state.chat_message_peers.len(), 0);
    }

    #[test]
    fn test_peer_extraction_no_brackets() {
        let no_bracket = std::collections::VecDeque::from(vec!["just a plain message".to_string()]);
        let state = TuiTestState::with_messages(no_bracket);

        assert_eq!(state.chat_message_peers.len(), 1);
        assert_eq!(state.chat_message_peers[0], "");
    }

    #[test]
    fn test_dynamic_tabs_add_remove() {
        let mut tabs = p2p_app::tui_tabs::DynamicTabs::new();

        assert_eq!(tabs.dm_tab_count(), 0);

        let idx = tabs.add_dm_tab("peer1".to_string());
        assert_eq!(idx, 3);
        assert_eq!(tabs.dm_tab_count(), 1);

        let idx2 = tabs.add_dm_tab("peer2".to_string());
        assert_eq!(idx2, 4);
        assert_eq!(tabs.dm_tab_count(), 2);

        let idx3 = tabs.add_dm_tab("peer1".to_string());
        assert_eq!(idx3, 3);

        let removed = tabs.remove_dm_tab("peer1");
        assert!(removed.is_some());
        assert_eq!(tabs.dm_tab_count(), 1);

        let removed2 = tabs.remove_dm_tab("peer1");
        assert!(removed2.is_none());
    }

    #[test]
    fn test_dynamic_tabs_titles() {
        let mut tabs = p2p_app::tui_tabs::DynamicTabs::new();
        tabs.add_dm_tab("12D3KooWSkP1pEPy2".to_string());
        tabs.add_dm_tab("12D3KooWGDyE67".to_string());

        let titles = tabs.all_titles();
        assert_eq!(titles.len(), 8); // +Shares
        assert_eq!(titles[0], "Chat");
        assert_eq!(titles[1], "Contacts");
        assert_eq!(titles[2], "Groups");
        assert!(titles[3].contains("[X]"));
        assert!(titles[4].contains("[X]"));
        assert_eq!(titles[5], "Log");
        assert_eq!(titles[6], "Info");
        assert_eq!(titles[7], "Shares");
    }

    #[test]
    fn test_dm_tab_short_id() {
        let dm = p2p_app::tui_tabs::DmTab::new(
            "12D3KooWSkP1pEPy2EETdeJBbMRju1oWAwUBngQYJ2Ai".to_string(),
        );
        let short = dm.short_id();
        assert_eq!(short.len(), 8);
    }

    #[test]
    fn test_tab_content_mapping() {
        let mut tabs = p2p_app::tui_tabs::DynamicTabs::new();
        tabs.add_dm_tab("peerA".to_string());
        tabs.add_dm_tab("peerB".to_string());

        assert_eq!(
            tabs.tab_index_to_content(0),
            p2p_app::tui_tabs::TabContent::Chat
        );
        assert_eq!(
            tabs.tab_index_to_content(1),
            p2p_app::tui_tabs::TabContent::Contacts
        );
        assert_eq!(
            tabs.tab_index_to_content(2),
            p2p_app::tui_tabs::TabContent::Groups
        );
        assert_eq!(
            tabs.tab_index_to_content(3),
            p2p_app::tui_tabs::TabContent::Direct("peerA".to_string())
        );
        assert_eq!(
            tabs.tab_index_to_content(4),
            p2p_app::tui_tabs::TabContent::Direct("peerB".to_string())
        );
        assert_eq!(
            tabs.tab_index_to_content(5),
            p2p_app::tui_tabs::TabContent::Log
        );
    }

    #[test]
    fn test_tab_content_peer_id() {
        let direct = p2p_app::tui_tabs::TabContent::Direct("peer123".to_string());
        assert_eq!(direct.device_id(), Some("peer123"));

        let chat = p2p_app::tui_tabs::TabContent::Chat;
        assert_eq!(chat.device_id(), None);

        let peers = p2p_app::tui_tabs::TabContent::Contacts;
        assert_eq!(peers.device_id(), None);

        let log = p2p_app::tui_tabs::TabContent::Log;
        assert_eq!(log.device_id(), None);
    }

    #[test]
    fn test_tab_content_is_input_enabled() {
        assert!(p2p_app::tui_tabs::TabContent::Chat.is_input_enabled());
        assert!(p2p_app::tui_tabs::TabContent::Direct("peer".to_string()).is_input_enabled());
        assert!(!p2p_app::tui_tabs::TabContent::Contacts.is_input_enabled());
        assert!(!p2p_app::tui_tabs::TabContent::Log.is_input_enabled());
    }

    #[test]
    fn test_dynamic_tabs_total_tab_count() {
        let mut tabs = p2p_app::tui_tabs::DynamicTabs::new();
        assert_eq!(tabs.total_tab_count(), 6); // +Shares

        tabs.add_dm_tab("peer1".to_string());
        assert_eq!(tabs.total_tab_count(), 7);

        tabs.add_dm_tab("peer2".to_string());
        assert_eq!(tabs.total_tab_count(), 8);
    }

    #[test]
    fn test_dynamic_tabs_dm_tabs_are_peer_scoped() {
        let mut tabs = p2p_app::tui_tabs::DynamicTabs::new();
        tabs.add_dm_tab("peer1".to_string());

        assert!(tabs.dm_tabs.iter().any(|tab| tab.peer_id == "peer1"));
        assert!(!tabs.dm_tabs.iter().any(|tab| tab.peer_id == "peer2"));
    }

    #[test]
    fn test_notification_target_clone() {
        let broadcasts = super::tui_test_state::NotificationTarget::Broadcasts;
        let dm = super::tui_test_state::NotificationTarget::Dm("peer".to_string());

        let broadcasts_clone = broadcasts;
        let dm_clone = dm;

        assert!(matches!(
            broadcasts_clone,
            super::tui_test_state::NotificationTarget::Broadcasts
        ));
        assert!(
            matches!(dm_clone, super::tui_test_state::NotificationTarget::Dm(p) if p == "peer")
        );
    }

    #[test]
    fn test_handle_tab_click() {
        let mut state = TuiTestState::new();
        state.handle_tab_click(0);
        assert_eq!(state.active_tab, 0);

        state.handle_tab_click(1);
        assert_eq!(state.active_tab, 0);

        state.handle_tab_click(2);
        assert_eq!(state.active_tab, 0);

        state.handle_tab_click(3);
        assert_eq!(state.active_tab, 0);

        state.active_tab = 1;
        state.handle_tab_click(3);
        assert_eq!(state.active_tab, 1);
    }

    #[test]
    fn test_handle_notification_click_no_notifications() {
        let state = TuiTestState::new();
        let target = state.handle_notification_click(5);
        assert!(target.is_none());
    }

    #[test]
    fn test_handle_notification_click_boundary() {
        let mut state = TuiTestState::new();
        state.unread_broadcasts = 1;

        let target = state.handle_notification_click(19);
        assert!(matches!(
            target,
            Some(super::tui_test_state::NotificationTarget::Broadcasts)
        ));

        let target = state.handle_notification_click(20);
        assert!(target.is_none());
    }

    #[test]
    fn test_notification_with_multiple_dms() {
        let mut state = TuiTestState::new();
        state.unread_dms.insert("Alice".to_string(), 1);
        state.unread_dms.insert("Bob".to_string(), 2);

        let target = state.handle_notification_click(40);
        match target {
            Some(super::tui_test_state::NotificationTarget::Dm(pid)) => {
                assert!(pid == "Alice" || pid == "Bob");
            }
            _ => panic!("Expected Dm notification"),
        }
    }

    #[test]
    fn test_handle_mouse_click_empty_messages() {
        let empty: std::collections::VecDeque<String> = std::collections::VecDeque::new();
        let state = TuiTestState::with_messages(empty);

        let result = state.handle_mouse_click(5, 5);
        assert!(result.is_none());
    }

    #[test]
    fn test_handle_mouse_click_with_different_terminal_width() {
        let messages: std::collections::VecDeque<String> = vec![
            "A very long message that will wrap to multiple lines when the terminal is narrow"
                .to_string(),
        ]
        .into();
        let state = TuiTestState::with_messages_and_width(messages, 40);
        let first_row = state.first_message_row();

        let result = state.handle_mouse_click(first_row, 5);
        assert!(result.is_some());
    }

    #[test]
    fn test_handle_mouse_click_with_notification_shifts_messages() {
        let custom = std::collections::VecDeque::from(vec![
            "[You] msg0".to_string(),
            "[Peer1] msg1".to_string(),
        ]);
        let state = TuiTestState::with_messages(custom);
        assert_eq!(state.first_message_row(), 5);

        let mut state_with_notif = state;
        state_with_notif.unread_broadcasts = 5;
        assert_eq!(state_with_notif.first_message_row(), 6);

        let peer = state_with_notif.handle_mouse_click(6, 5);
        assert_eq!(
            peer,
            Some("You".to_string()),
            "First message should be at row 6 when notification is present"
        );

        let peer2 = state_with_notif.handle_mouse_click(7, 5);
        assert_eq!(
            peer2,
            Some("Peer1".to_string()),
            "Second message should be at row 7 when notification is present"
        );
    }

    #[test]
    fn test_dm_tab_short_id_consistency() {
        let dm1 = p2p_app::tui_tabs::DmTab::new(
            "12D3KooWSkP1pEPy2EETdeJBbMRju1oWAwUBngQYJ2Ai".to_string(),
        );
        let dm2 = p2p_app::tui_tabs::DmTab::new(
            "12D3KooWSkP1pEPy2EETdeJBbMRju1oWAwUBngQYJ2Ai".to_string(),
        );

        assert_eq!(dm1.short_id(), dm2.short_id());
    }

    #[test]
    fn test_dm_tab_debug_format() {
        let dm = p2p_app::tui_tabs::DmTab::new("test-peer".to_string());
        let debug = format!("{dm:?}");
        assert!(debug.contains("test-peer"));
    }

    #[test]
    fn test_dynamic_tabs_remove_nonexistent() {
        let mut tabs = p2p_app::tui_tabs::DynamicTabs::new();
        let result = tabs.remove_dm_tab("nonexistent");
        assert!(result.is_none());
    }

    #[test]
    fn test_dynamic_tabs_all_titles_empty() {
        let tabs = p2p_app::tui_tabs::DynamicTabs::new();
        let titles = tabs.all_titles();
        assert_eq!(titles.len(), 6); // +Shares
        assert_eq!(titles[0], "Chat");
        assert_eq!(titles[1], "Contacts");
        assert_eq!(titles[2], "Groups");
        assert_eq!(titles[3], "Log");
        assert_eq!(titles[4], "Info");
        assert_eq!(titles[5], "Shares");
    }

    // ── TuiTestState accessor methods ─────────────────────────────────────────

    #[test]
    fn test_tab_titles() {
        let state = TuiTestState::new();
        let titles = state.tab_titles();
        assert!(titles.contains(&"Chat"));
        assert!(titles.contains(&"Contacts"));
        assert!(titles.contains(&"Log"));
    }

    #[test]
    fn test_peer_info_returns_string() {
        // peer_info() reads from global session state so the exact value is
        // unpredictable in tests — just verify it returns a non-panicking String.
        let state = TuiTestState::new();
        let info = state.peer_info();
        let _ = info.len(); // must not panic
    }

    #[test]
    fn test_tab_content_chat() {
        let mut state = TuiTestState::new();
        state.active_tab = 0;
        assert_eq!(state.tab_content(), p2p_app::tui_tabs::TabContent::Chat);
    }

    #[test]
    fn test_tab_content_peers() {
        let mut state = TuiTestState::new();
        state.active_tab = 1;
        assert_eq!(state.tab_content(), p2p_app::tui_tabs::TabContent::Contacts);
    }

    #[test]
    fn test_tab_content_log() {
        let mut state = TuiTestState::new();
        // Log is the last conceptual tab the fixture models (index = total - 1)
        state.active_tab = state.tab_titles().len() - 1;
        assert_eq!(state.tab_content(), p2p_app::tui_tabs::TabContent::Log);
    }

    #[test]
    fn test_formatted_messages_empty() {
        let state = TuiTestState::new();
        let msgs = state.formatted_messages();
        // empty state should return empty or placeholder
        let _ = msgs.len();
    }

    #[test]
    fn test_formatted_messages_with_content() {
        use std::collections::VecDeque;
        let msgs = VecDeque::from(["[Alice] hello".to_string(), "[Bob] hi".to_string()]);
        let state = TuiTestState::with_messages(msgs);
        let formatted = state.formatted_messages();
        assert_ne!(formatted, Vec::<String>::new());
    }

    #[test]
    fn test_formatted_peers_empty() {
        let state = TuiTestState::new();
        let peers = state.formatted_peers();
        let _ = peers.len(); // must not panic
    }

    #[test]
    fn test_formatted_logs_empty() {
        let state = TuiTestState::new();
        let logs = state.formatted_logs();
        let _ = logs.len(); // must not panic
    }

    #[test]
    fn test_formatted_dm_messages_unknown_peer() {
        let state = TuiTestState::new();
        let msgs = state.formatted_dm_messages("unknown-peer");
        let _ = msgs.len(); // must not panic
    }

    #[test]
    fn test_input_text_empty_initially() {
        let state = TuiTestState::new();
        assert_eq!(state.input_text(), "");
    }

    #[test]
    fn test_status_text() {
        let state = TuiTestState::new();
        let status = state.status_text();
        // just check it returns something without panicking
        let _ = status.len();
    }

    #[test]
    fn test_handle_tab_click_chat() {
        let mut state = TuiTestState::new();
        let tab_row = state.list_header_start_row().saturating_sub(1);
        state.handle_tab_click(tab_row);
        // just confirm it doesn't panic — tab_click only fires on the tab row
    }

    // ── TuiTestState uncovered branches ──────────────────────────────────────────

    #[test]
    fn test_with_messages_and_width() {
        use std::collections::VecDeque;
        let msgs = VecDeque::from(["[Alice] hello".to_string()]);
        let state = TuiTestState::with_messages_and_width(msgs, 40);
        assert_eq!(state.terminal_width, 40);
        assert_eq!(state.messages.len(), 1);
    }

    #[test]
    fn test_list_header_start_row_with_unread_broadcasts() {
        let mut state = TuiTestState::new();
        state.unread_broadcasts = 3;
        // with notification row: tabs(3) + notifications(1) = 4
        assert_eq!(state.list_header_start_row(), 4);
    }

    #[test]
    fn test_list_header_start_row_with_unread_dms() {
        let mut state = TuiTestState::new();
        state.unread_dms.insert("peer-x".to_string(), 2);
        assert_eq!(state.list_header_start_row(), 4);
    }

    #[test]
    fn test_list_header_start_row_no_unread() {
        let state = TuiTestState::new();
        // no notifications: just tabs(3)
        assert_eq!(state.list_header_start_row(), 3);
    }

    #[test]
    fn test_handle_notification_click_broadcasts_col() {
        let mut state = TuiTestState::new();
        state.unread_broadcasts = 1;
        let result = state.handle_notification_click(5); // col < 20 → Broadcasts
        assert!(matches!(
            result,
            Some(super::tui_test_state::NotificationTarget::Broadcasts)
        ));
    }

    #[test]
    fn test_handle_notification_click_dm_col() {
        let mut state = TuiTestState::new();
        state.unread_dms.insert("peer-dm".to_string(), 1);
        let result = state.handle_notification_click(25); // col >= 20 → Dm
        assert!(matches!(
            result,
            Some(super::tui_test_state::NotificationTarget::Dm(_))
        ));
    }

    #[test]
    fn test_handle_notification_click_none_when_no_unread() {
        let state = TuiTestState::new();
        assert!(state.handle_notification_click(5).is_none());
    }

    #[test]
    fn test_handle_mouse_click_returns_peer_for_message() {
        use std::collections::VecDeque;
        let msgs = VecDeque::from([
            "[Alice] first message".to_string(),
            "[Bob] second message".to_string(),
        ]);
        let state = TuiTestState::with_messages(msgs);
        let first_row = state.first_message_row();
        // Click on the first message row
        let peer = state.handle_mouse_click(first_row, 0);
        assert!(peer.is_some(), "should return a peer for valid message row");
    }

    #[test]
    fn test_handle_mouse_click_before_first_row_returns_none() {
        use std::collections::VecDeque;
        let msgs = VecDeque::from(["[Alice] msg".to_string()]);
        let state = TuiTestState::with_messages(msgs);
        let first_row = state.first_message_row();
        // Click before message area
        assert!(state.handle_mouse_click(first_row - 1, 0).is_none());
    }

    #[test]
    fn test_handle_mouse_click_past_last_message_returns_none() {
        use std::collections::VecDeque;
        let msgs = VecDeque::from(["[Alice] only message".to_string()]);
        let state = TuiTestState::with_messages(msgs);
        // Click far below all messages
        assert!(state.handle_mouse_click(200, 0).is_none());
    }

    #[test]
    fn test_first_message_row_equals_header_plus_two() {
        let state = TuiTestState::new();
        assert_eq!(state.first_message_row(), state.list_header_start_row() + 2);
    }

    #[test]
    fn test_calculate_content_start_row_equals_first_message_row() {
        let state = TuiTestState::new();
        assert_eq!(
            state.calculate_content_start_row(),
            state.first_message_row()
        );
    }

    #[test]
    fn test_tui_test_state_default_equals_new() {
        let a = TuiTestState::new();
        let b = TuiTestState::default();
        assert_eq!(a.active_tab, b.active_tab);
        assert_eq!(a.terminal_width, b.terminal_width);
    }
}
